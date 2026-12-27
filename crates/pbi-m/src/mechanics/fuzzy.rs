//! Fuzzy similarity (REIMPLEMENTED from 04-fuzzy-matching/README.md).
//! Simplifications are labelled: tokeniser and candidate search are not the
//! native ones (no LSH, no edit-transformation search).

use std::collections::HashMap;

pub struct Options {
    pub threshold: f64,
    pub ignore_case: bool,
    pub ignore_space: bool,
    pub number_of_matches: usize,
    pub transformations: Vec<(String, String)>,
}

impl Default for Options {
    fn default() -> Self {
        Options { threshold: crate::constants::FUZZY_THRESHOLD, ignore_case: crate::constants::FUZZY_IGNORE_CASE, ignore_space: crate::constants::FUZZY_IGNORE_SPACE, number_of_matches: usize::MAX, transformations: vec![] }
    }
}

pub use crate::constants::{CONTAINMENT_BIAS, STATIC_TRANSFORMATION_PENALTY};

fn fold(c: char) -> char {
    // diacritic folding (IgnoreNonSpacing = true) for common Latin letters
    match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' => 'a',
        'Á' | 'À' | 'Â' | 'Ã' | 'Ä' | 'Å' => 'A',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'É' | 'È' | 'Ê' | 'Ë' => 'E',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'Í' | 'Ì' | 'Î' | 'Ï' => 'I',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'Ó' | 'Ò' | 'Ô' | 'Õ' | 'Ö' => 'O',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'Ú' | 'Ù' | 'Û' | 'Ü' => 'U',
        'ç' => 'c',
        'Ç' => 'C',
        'ñ' => 'n',
        'Ñ' => 'N',
        _ => c,
    }
}

pub fn tokenize(s: &str, o: &Options) -> Vec<String> {
    let norm: String = s.chars().map(fold).collect();
    let norm = if o.ignore_case { norm.to_lowercase() } else { norm };
    let mut toks: Vec<String> = norm
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .map(|t| t.to_string())
        .collect();
    if o.ignore_space && toks.len() > 1 {
        // token merge: also treat the space-free string as one token alternative
        toks = vec![toks.concat()];
    }
    toks
}

pub struct Index {
    df: HashMap<String, usize>,
    n: usize,
}

impl Index {
    pub fn new(reference: &[&str], o: &Options) -> Index {
        let mut df = HashMap::new();
        for r in reference {
            let mut seen: Vec<String> = tokenize(r, o);
            seen.sort();
            seen.dedup();
            for t in seen {
                *df.entry(t).or_insert(0) += 1;
            }
        }
        Index { df, n: reference.len().max(1) }
    }
    /// w(t) = max(1, ln(N/df)); unseen: max(1, ln(N/2)).
    pub fn weight(&self, t: &str) -> f64 {
        let n = self.n as f64;
        match self.df.get(t) {
            Some(&d) => (n / d as f64).ln().max(1.0),
            None => (n / 2.0).ln().max(1.0),
        }
    }
}

pub fn similarity(left: &str, right: &str, idx: &Index, o: &Options) -> f64 {
    let mut l = tokenize(left, o);
    let r = tokenize(right, o);
    let mut penalty = 0.0;
    for (from, to) in &o.transformations {
        let f = tokenize(from, o).concat();
        let t = tokenize(to, o).concat();
        for tok in l.iter_mut() {
            if *tok == f && r.contains(&t) {
                *tok = t.clone();
                penalty += idx.weight(&t) * STATIC_TRANSFORMATION_PENALTY;
            }
        }
    }
    if l.is_empty() && r.is_empty() {
        return 1.0;
    }
    if l.is_empty() || r.is_empty() {
        return 0.0;
    }
    let ws = |v: &Vec<String>| -> f64 { v.iter().map(|t| idx.weight(t)).sum() };
    let inter: Vec<String> = l.iter().filter(|t| r.contains(t)).cloned().collect();
    let mut union = l.clone();
    for t in &r {
        if !union.contains(t) {
            union.push(t.clone());
        }
    }
    let wi = ws(&inter);
    let jacc = wi / (ws(&union) + penalty);
    let cont = wi / (ws(&l) + penalty);
    CONTAINMENT_BIAS * cont + (1.0 - CONTAINMENT_BIAS) * jacc
}

/// Matches for one input: (reference row, similarity), similarity desc then row asc.
pub fn matches(input: &str, reference: &[&str], o: &Options) -> Vec<(usize, f64)> {
    let idx = Index::new(reference, o);
    let mut m: Vec<(usize, f64)> = reference
        .iter()
        .enumerate()
        .map(|(i, r)| (i, similarity(input, r, &idx, o)))
        .filter(|(_, s)| *s >= o.threshold)
        .collect();
    m.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap().then(a.0.cmp(&b.0)));
    m.truncate(o.number_of_matches);
    m
}
