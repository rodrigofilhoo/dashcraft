//! Exact decimal numbers (REIMPLEMENTED, see 09-numeric-precision/README.md).
//! A .NET-style decimal: integer mantissa below 2^96, scale 0..=28.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Decimal {
    pub mantissa: i128,
    pub scale: u32,
}

const MAX_MANTISSA: i128 = (1i128 << 96) - 1;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RoundingMode {
    ToEven,
    AwayFromZero,
    TowardZero,
    Up,
    Down,
}

/// Which representation the engine picks for a parsed number.
#[derive(Debug, Clone, PartialEq)]
pub enum Number {
    Int32(i32),
    Double(f64),
    Decimal(Decimal),
    DoubleDecimal(Decimal, f64),
}

impl Decimal {
    pub fn parse(s: &str) -> Option<Decimal> {
        let s = s.trim();
        let (neg, body) = match s.strip_prefix('-') {
            Some(b) => (true, b),
            None => (false, s.strip_prefix('+').unwrap_or(s)),
        };
        let (int_part, frac_part) = match body.split_once('.') {
            Some((a, b)) => (a, b),
            None => (body, ""),
        };
        if int_part.is_empty() && frac_part.is_empty() {
            return None;
        }
        if !int_part.chars().chain(frac_part.chars()).all(|c| c.is_ascii_digit()) {
            return None;
        }
        let mut frac = frac_part.to_string();
        while frac.len() > 28 {
            frac.pop();
        }
        let digits = format!("{}{}", int_part, frac);
        let mut m: i128 = 0;
        for c in digits.chars() {
            m = m.checked_mul(10)?.checked_add((c as u8 - b'0') as i128)?;
            if m > MAX_MANTISSA {
                return None;
            }
        }
        Some(Decimal { mantissa: if neg { -m } else { m }, scale: frac.len() as u32 })
    }

    fn pow10(n: u32) -> i128 {
        10i128.pow(n)
    }

    fn align(a: Decimal, b: Decimal) -> (i128, i128, u32) {
        let s = a.scale.max(b.scale);
        (a.mantissa * Self::pow10(s - a.scale), b.mantissa * Self::pow10(s - b.scale), s)
    }

    pub fn add(a: Decimal, b: Decimal) -> Decimal {
        let (x, y, s) = Self::align(a, b);
        Decimal { mantissa: x + y, scale: s }.normalize()
    }

    pub fn normalize(mut self) -> Decimal {
        while self.scale > 0 && self.mantissa % 10 == 0 {
            self.mantissa /= 10;
            self.scale -= 1;
        }
        self
    }

    pub fn to_f64(self) -> f64 {
        self.to_string().parse().unwrap()
    }

    /// Significant digits as the engine counts them (integer + trimmed fraction).
    pub fn significant_digits(self) -> usize {
        let t = self.to_string();
        let t = t.trim_start_matches('-').trim_start_matches('0');
        let (i, f) = t.split_once('.').unwrap_or((t, ""));
        i.len() + f.trim_end_matches('0').len()
    }

    pub fn round(self, digits: i32, mode: RoundingMode) -> Decimal {
        if digits < 0 || digits as u32 >= self.scale {
            return self;
        }
        let drop = self.scale - digits as u32;
        let p = Self::pow10(drop);
        let q = self.mantissa / p;
        let r = self.mantissa % p;
        let half = p / 2;
        let neg = self.mantissa < 0;
        let ar = r.abs();
        let away = |q: i128| if neg { q - 1 } else { q + 1 };
        let nq = if ar == 0 {
            q
        } else if ar > half {
            away(q)
        } else if ar < half {
            q
        } else {
            match mode {
                RoundingMode::ToEven => if q % 2 == 0 { q } else { away(q) },
                RoundingMode::AwayFromZero => away(q),
                RoundingMode::TowardZero => q,
                RoundingMode::Up => if neg { q } else { q + 1 },
                RoundingMode::Down => if neg { q - 1 } else { q },
            }
        };
        Decimal { mantissa: nq, scale: digits as u32 }
    }
}

impl std::fmt::Display for Decimal {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let neg = self.mantissa < 0;
        let mut d = self.mantissa.abs().to_string();
        let s = self.scale as usize;
        if s > 0 {
            while d.len() <= s {
                d.insert(0, '0');
            }
            d.insert(d.len() - s, '.');
        }
        write!(f, "{}{}", if neg { "-" } else { "" }, d)
    }
}

/// Mirrors the engine's text → number choice (invariant culture).
pub fn parse_number(text: &str) -> Option<Number> {
    if let Ok(i) = text.trim().parse::<i32>() {
        return Some(Number::Int32(i));
    }
    let dbl: Option<f64> = text.trim().parse().ok();
    let dec = Decimal::parse(text);
    match (dec, dbl) {
        (Some(d), Some(f)) => {
            if d.significant_digits() as u64 > crate::constants::MAX_DOUBLE_SIGNIFICANT_DIGITS as u64 {
                Some(Number::DoubleDecimal(d, f))
            } else {
                Some(Number::Double(f))
            }
        }
        (None, Some(f)) => Some(Number::Double(f)),
        (Some(d), None) => Some(Number::Decimal(d)),
        _ => None,
    }
}
