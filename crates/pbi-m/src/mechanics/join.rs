//! Join kinds over hashed keys (REIMPLEMENTED, see 03-query-transformations/merge).

use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum JoinKind {
    Inner,
    LeftOuter,
    RightOuter,
    FullOuter,
    LeftAnti,
    RightAnti,
}

pub type Row = Vec<Option<String>>;

/// Output rows as (left index, right index) pairs; None = no partner.
pub fn join(left: &[Row], lk: &[usize], right: &[Row], rk: &[usize], kind: JoinKind) -> Vec<(Option<usize>, Option<usize>)> {
    let key = |r: &Row, k: &[usize]| -> Vec<Option<String>> { k.iter().map(|&i| r[i].clone()).collect() };
    let mut rmap: HashMap<Vec<Option<String>>, Vec<usize>> = HashMap::new();
    for (i, r) in right.iter().enumerate() {
        rmap.entry(key(r, rk)).or_default().push(i);
    }
    let mut used = vec![false; right.len()];
    let mut out = vec![];
    for (i, l) in left.iter().enumerate() {
        match rmap.get(&key(l, lk)) {
            Some(rs) => {
                for &j in rs {
                    used[j] = true;
                    if matches!(kind, JoinKind::Inner | JoinKind::LeftOuter | JoinKind::RightOuter | JoinKind::FullOuter) {
                        out.push((Some(i), Some(j)));
                    }
                }
            }
            None => {
                if matches!(kind, JoinKind::LeftOuter | JoinKind::FullOuter | JoinKind::LeftAnti) {
                    out.push((Some(i), None));
                }
            }
        }
    }
    if matches!(kind, JoinKind::RightOuter | JoinKind::FullOuter | JoinKind::RightAnti) {
        for (j, u) in used.iter().enumerate() {
            if !u {
                out.push((None, Some(j)));
            }
        }
    }
    out
}

/// Native DynamicJoinAlgorithm heuristic (constants recovered from the engine).
pub fn should_index(enum_total: i64, enum_matched: i64, other_total: i64) -> bool {
    use crate::constants::{JOIN_MATCH_RATIO, JOIN_MEDIUM_OTHER, JOIN_SMALL_OTHER};
    if other_total > 0 && other_total < JOIN_SMALL_OTHER {
        true
    } else if other_total <= JOIN_MEDIUM_OTHER {
        JOIN_MATCH_RATIO * enum_matched < enum_total
    } else {
        false
    }
}
