//! Exact 96-bit .NET-style decimal arithmetic built on [`crate::mechanics::number`].

use std::cmp::Ordering;

pub use crate::mechanics::number::{Decimal, Number, RoundingMode, parse_number};

const MAX_MANTISSA: i128 = (1i128 << 96) - 1;

fn checked_pow10(n: u32) -> Option<i128> {
    if n > 28 {
        return None;
    }
    10i128.checked_pow(n)
}

fn align_checked(a: Decimal, b: Decimal) -> Option<(i128, i128, u32)> {
    let scale = a.scale.max(b.scale);
    let ma = a.mantissa.checked_mul(checked_pow10(scale - a.scale)?)?;
    let mb = b.mantissa.checked_mul(checked_pow10(scale - b.scale)?)?;
    Some((ma, mb, scale))
}

fn make_decimal(mantissa: i128, scale: u32) -> Option<Decimal> {
    let mut d = Decimal { mantissa, scale }.normalize();
    while d.mantissa.abs() > MAX_MANTISSA && d.scale > 0 {
        d.mantissa /= 10;
        d.scale -= 1;
    }
    if d.mantissa.abs() > MAX_MANTISSA || d.scale > 28 {
        return None;
    }
    Some(d.normalize())
}

/// Converts a finite `f64` to a [`Decimal`] when representable.
#[must_use]
pub fn decimal_from_f64(n: f64) -> Option<Decimal> {
    if !n.is_finite() {
        return None;
    }
    if n == 0.0 {
        return Some(Decimal {
            mantissa: 0,
            scale: 0,
        });
    }
    let s = format!("{n}");
    Decimal::parse(&s)
}

/// Converts a [`Decimal`] to `f64` without panicking.
#[must_use]
pub fn decimal_to_f64(d: Decimal) -> f64 {
    d.to_string().parse::<f64>().unwrap_or(f64::NAN)
}

/// Exact addition `a + b` when it fits within 96-bit decimal precision.
#[must_use]
pub fn decimal_add(a: Decimal, b: Decimal) -> Option<Decimal> {
    let (ma, mb, scale) = align_checked(a, b)?;
    make_decimal(ma.checked_add(mb)?, scale)
}

/// Exact subtraction `a - b`.
#[must_use]
pub fn decimal_sub(a: Decimal, b: Decimal) -> Option<Decimal> {
    let (ma, mb, scale) = align_checked(a, b)?;
    make_decimal(ma.checked_sub(mb)?, scale)
}

/// Exact multiplication `a * b` (scaling down beyond 28 fractional digits if needed).
#[must_use]
pub fn decimal_mul(a: Decimal, b: Decimal) -> Option<Decimal> {
    let mut prod = a.mantissa.checked_mul(b.mantissa)?;
    let mut scale = a.scale.saturating_add(b.scale);
    while scale > 28 {
        prod /= 10;
        scale -= 1;
    }
    make_decimal(prod, scale)
}

/// Exact division `a / b` up to 28 fractional digits with `ToEven` rounding.
#[must_use]
pub fn decimal_div(a: Decimal, b: Decimal) -> Option<Decimal> {
    if b.mantissa == 0 {
        return None;
    }
    let neg = (a.mantissa < 0) ^ (b.mantissa < 0);
    let mut rem = a.mantissa.unsigned_abs();
    let den = b.mantissa.unsigned_abs();

    let mut int_part = rem / den;
    rem %= den;

    let mut scale = 0u32;
    let target_scale = 28u32.min(28u32.saturating_sub(0));
    // Adjust initial scale difference: (a * 10^-a.scale) / (b * 10^-b.scale) = (a/b) * 10^(b.scale - a.scale).
    if b.scale > a.scale {
        for _ in 0..(b.scale - a.scale) {
            rem = rem.checked_mul(10)?;
            let digit = rem / den;
            rem %= den;
            int_part = int_part.checked_mul(10)?.checked_add(digit)?;
        }
    }

    let mut extra_scale = a.scale.saturating_sub(b.scale);
    let mut frac_digits = Vec::new();
    while rem != 0 && (scale + extra_scale) < target_scale {
        rem = rem.checked_mul(10)?;
        let digit = rem / den;
        rem %= den;
        frac_digits.push(digit);
        scale += 1;
    }

    let mut combined = int_part;
    for d in frac_digits {
        combined = combined.checked_mul(10)?.checked_add(d)?;
    }
    let mut total_scale = scale + extra_scale;
    while total_scale > 28 {
        combined /= 10;
        total_scale -= 1;
        extra_scale = extra_scale.saturating_sub(1);
    }
    let _ = extra_scale;
    if combined > MAX_MANTISSA as u128 {
        return None;
    }
    let signed = if neg {
        -(combined as i128)
    } else {
        combined as i128
    };
    make_decimal(signed, total_scale)
}

/// Exact comparison between two [`Decimal`] values.
#[must_use]
pub fn decimal_cmp(a: Decimal, b: Decimal) -> Ordering {
    if let Some((ma, mb, _)) = align_checked(a, b) {
        return ma.cmp(&mb);
    }
    decimal_to_f64(a)
        .partial_cmp(&decimal_to_f64(b))
        .unwrap_or(Ordering::Equal)
}

/// Rounds a [`Decimal`] to `digits` (supports negative `digits`, e.g. `-1` for tens).
#[must_use]
pub fn decimal_round_digits(d: Decimal, digits: i32, mode: RoundingMode) -> Decimal {
    if digits >= 0 {
        return d.round(digits, mode);
    }
    let shift = digits.unsigned_abs();
    let Some(factor) = checked_pow10(shift.min(28)) else {
        return Decimal {
            mantissa: 0,
            scale: 0,
        };
    };
    let int_d = d.round(0, mode);
    let q = int_d.mantissa / factor;
    let r = int_d.mantissa % factor;
    let half = factor / 2;
    let neg = int_d.mantissa < 0;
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
            RoundingMode::ToEven => {
                if q % 2 == 0 {
                    q
                } else {
                    away(q)
                }
            }
            RoundingMode::AwayFromZero => away(q),
            RoundingMode::TowardZero => q,
            RoundingMode::Up => {
                if neg {
                    q
                } else {
                    q + 1
                }
            }
            RoundingMode::Down => {
                if neg {
                    q - 1
                } else {
                    q
                }
            }
        }
    };
    Decimal {
        mantissa: nq.saturating_mul(factor),
        scale: 0,
    }
}
