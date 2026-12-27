//! Mathematical primitives for chart analytics overlays:
//! summary statistics, OLS trend, error-bar bounds, small-multiples grid limits,
//! confidence intervals, Holt / Holt-Winters forecasting, and anomaly detection.

/// Returns all finite values from `v` in input order, skipping `None` and non-finite floats.
pub fn finite(v: &[Option<f64>]) -> Vec<f64> {
    v.iter()
        .flatten()
        .copied()
        .filter(|x| x.is_finite())
        .collect()
}

/// Minimum finite value in `v`, or `None` if no finite values exist.
pub fn min_v(v: &[Option<f64>]) -> Option<f64> {
    finite(v).into_iter().reduce(f64::min)
}

/// Maximum finite value in `v`, or `None` if no finite values exist.
pub fn max_v(v: &[Option<f64>]) -> Option<f64> {
    finite(v).into_iter().reduce(f64::max)
}

/// Arithmetic mean of finite values in `v`, or `None` if no finite values exist.
pub fn mean_v(v: &[Option<f64>]) -> Option<f64> {
    let f = finite(v);
    if f.is_empty() {
        None
    } else {
        Some(f.iter().sum::<f64>() / f.len() as f64)
    }
}

/// Linear-interpolated inclusive percentile (`p` clamped to `[0.0, 1.0]`).
pub fn percentile_v(v: &[Option<f64>], p: f64) -> Option<f64> {
    if p.is_nan() {
        return None;
    }
    let mut f = finite(v);
    if f.is_empty() {
        return None;
    }
    f.sort_by(f64::total_cmp);
    let r = p.clamp(0.0, 1.0) * (f.len() - 1) as f64;
    let lo = r.floor() as usize;
    let hi = r.ceil() as usize;
    Some(f[lo] + (f[hi] - f[lo]) * (r - lo as f64))
}

/// Ordinary least squares regression over valid `(x, y)` pairs; returns `(slope, intercept)`.
pub fn ols(pts: &[(f64, Option<f64>)]) -> Option<(f64, f64)> {
    let p: Vec<(f64, f64)> = pts
        .iter()
        .filter_map(|(x, y)| {
            if !x.is_finite() {
                return None;
            }
            y.filter(|y| y.is_finite()).map(|y| (*x, y))
        })
        .collect();
    if p.len() < 2 {
        return None;
    }
    let n = p.len() as f64;
    let mx = p.iter().map(|q| q.0).sum::<f64>() / n;
    let my = p.iter().map(|q| q.1).sum::<f64>() / n;
    let sxx: f64 = p.iter().map(|q| (q.0 - mx).powi(2)).sum();
    if sxx == 0.0 {
        return None;
    }
    let sxy: f64 = p.iter().map(|q| (q.0 - mx) * (q.1 - my)).sum();
    let b = sxy / sxx;
    Some((b, my - b * mx))
}

/// Error-bar bounds from percentage deltas: `(v - l * |v|, v + u * |v|)`.
pub fn error_pct(v: f64, l: f64, u: f64) -> (f64, f64) {
    (v - l * v.abs(), v + u * v.abs())
}

/// Small-multiples grid limit (`rows * cols <= 36`), returning `(max_rows, max_cols)`.
pub fn sm_max(rows: u32, cols: u32) -> (u32, u32) {
    (36 / cols.max(1), 36 / rows.max(1))
}

/// Linear scale mapping `v` from domain `[d0, d1]` to range `[r0, r1]`.
pub fn scale(v: f64, d0: f64, d1: f64, r0: f64, r1: f64) -> f64 {
    r0 + (v - d0) / (d1 - d0) * (r1 - r0)
}

/// Two-sided normal z-score for confidence level `conf` using Abramowitz-Stegun 26.2.23.
pub fn conf_to_z(conf: f64) -> f64 {
    let p = 1.0 - (1.0 - conf) / 2.0;
    let tail = |t: f64| {
        let num = 2.515517 + t * (0.802853 + t * 0.010328);
        let den = 1.0 + t * (1.432788 + t * (0.189269 + t * 0.001308));
        t - num / den
    };
    if p < 0.5 {
        -tail((-2.0 * p.ln()).sqrt())
    } else {
        tail((-2.0 * (1.0 - p).ln()).sqrt())
    }
}

/// Train/validation split for forecasting: returns `(train_len, val_len)`.
pub fn forecast_windows(n: u32, season: u32) -> (u32, u32) {
    let mut train = if n > 10 {
        (0.8 * n as f64).floor() as u32
    } else {
        n
    };
    let mut val = n - train;
    if val > 0 {
        val = val
            .max(season.saturating_mul(2))
            .max(10)
            .min((0.4 * n as f64).floor() as u32);
        train = n - val;
    }
    (train, val)
}

/// Confidence band `(lower, upper)` around point forecast `f` for horizon variance `var_h`.
pub fn band(f: f64, var_h: f64, conf: f64) -> (f64, f64) {
    let w = conf_to_z(conf) * var_h.max(0.0).sqrt();
    (f - w, f + w)
}

/// Additive Holt double exponential smoothing with fixed parameters `(alpha, beta)`.
/// Returns `(forecasts, one_step_variance)`.
pub fn holt(data: &[f64], alpha: f64, beta: f64, h: usize) -> (Vec<f64>, f64) {
    let Some(&first) = data.first() else {
        return (Vec::new(), 0.0);
    };
    let mut l = first;
    let mut b = data.get(1).map(|x| x - first).unwrap_or(0.0);
    let mut sse = 0.0;
    for &y in &data[1..] {
        let e = y - (l + b);
        sse += e * e;
        let nl = l + b + alpha * e;
        b += alpha * beta * e;
        l = nl;
    }
    let var = sse / data.len().saturating_sub(1).max(1) as f64;
    ((1..=h).map(|k| l + b * k as f64).collect(), var)
}

/// Single forecasted point with its confidence interval.
#[derive(Debug, Clone, PartialEq)]
pub struct ForecastPoint {
    /// Zero-based index along the x-axis, starting at `data.len() - ignore_last`.
    pub index: usize,
    /// Point forecast value.
    pub value: f64,
    /// Lower confidence bound.
    pub lower: f64,
    /// Upper confidence bound.
    pub upper: f64,
}

/// Output of [`holt_winters`].
#[derive(Debug, Clone, PartialEq)]
pub struct ForecastResult {
    /// Forecasted points with confidence bounds.
    pub points: Vec<ForecastPoint>,
    /// Estimated one-step-ahead residual variance.
    pub variance: f64,
    /// Seasonal period used (`0` when non-seasonal Holt smoothing was used).
    pub season_length: usize,
}

/// Forecasts `horizon` steps ahead using additive Holt-Winters seasonal smoothing
/// (or non-seasonal Holt when no seasonality applies), ignoring the trailing `ignore_last`
/// observations and computing two-sided confidence bands at `confidence` (typically `0.95`).
pub fn holt_winters(
    data: &[f64],
    horizon: usize,
    season_length: Option<usize>,
    ignore_last: usize,
    confidence: f64,
) -> ForecastResult {
    if horizon == 0 || ignore_last >= data.len() {
        return ForecastResult {
            points: Vec::new(),
            variance: 0.0,
            season_length: 0,
        };
    }

    let start_idx = data.len() - ignore_last;
    let train: Vec<f64> = data[..start_idx]
        .iter()
        .copied()
        .filter(|x| x.is_finite())
        .collect();
    if train.len() < 2 {
        return ForecastResult {
            points: Vec::new(),
            variance: 0.0,
            season_length: 0,
        };
    }

    let conf = if confidence.is_finite() && confidence > 0.0 && confidence < 1.0 {
        confidence
    } else {
        0.95
    };

    let resolved_season = match season_length {
        Some(s) if s >= 2 && train.len() >= 2 * s => s,
        Some(_) => 0,
        None => detect_seasonality(&train),
    };

    let (fc, var) = if resolved_season >= 2 && train.len() >= 2 * resolved_season {
        fit_and_forecast_hw(&train, resolved_season, horizon)
    } else {
        fit_and_forecast_holt(&train, horizon)
    };

    let points = fc
        .into_iter()
        .enumerate()
        .map(|(k, value)| {
            let (lower, upper) = band(value, var * (k + 1) as f64, conf);
            ForecastPoint {
                index: start_idx + k,
                value,
                lower,
                upper,
            }
        })
        .collect();

    ForecastResult {
        points,
        variance: var,
        season_length: resolved_season,
    }
}

fn detect_seasonality(data: &[f64]) -> usize {
    let n = data.len();
    if n < 6 {
        return 0;
    }
    let diffs: Vec<f64> = data.windows(2).map(|w| w[1] - w[0]).collect();
    let mean = diffs.iter().sum::<f64>() / diffs.len() as f64;
    let denom: f64 = diffs.iter().map(|d| (d - mean).powi(2)).sum();
    if denom <= 1e-12 {
        return 0;
    }

    let max_lag = (n / 2).min(24);
    let mut best_lag = 0usize;
    let mut best_acf = 0.3_f64;
    for lag in 2..=max_lag {
        let count = diffs.len().saturating_sub(lag);
        if count < 2 {
            break;
        }
        let num: f64 = (0..count)
            .map(|i| (diffs[i] - mean) * (diffs[i + lag] - mean))
            .sum();
        let acf = num / denom;
        if acf > best_acf {
            best_acf = acf;
            best_lag = lag;
        }
    }
    best_lag
}

fn fit_and_forecast_holt(train: &[f64], horizon: usize) -> (Vec<f64>, f64) {
    let (split_train, val_len) = forecast_windows(train.len() as u32, 0);
    let split = split_train as usize;
    if val_len == 0 || split < 2 {
        return holt(train, 0.4, 0.2, horizon);
    }

    let sub_train = &train[..split];
    let sub_val = &train[split..];
    let mut best_params = (0.4_f64, 0.2_f64);
    let mut best_mse = f64::INFINITY;

    for &alpha in &[0.2, 0.4, 0.6, 0.8] {
        for &beta in &[0.05, 0.2, 0.4] {
            let (preds, _) = holt(sub_train, alpha, beta, sub_val.len());
            let mse = preds
                .iter()
                .zip(sub_val.iter())
                .map(|(p, a)| (p - a).powi(2))
                .sum::<f64>()
                / sub_val.len() as f64;
            if mse.is_finite() && mse < best_mse {
                best_mse = mse;
                best_params = (alpha, beta);
            }
        }
    }

    holt(train, best_params.0, best_params.1, horizon)
}

fn holt_winters_additive(
    data: &[f64],
    season: usize,
    alpha: f64,
    beta: f64,
    gamma: f64,
    horizon: usize,
) -> (Vec<f64>, f64) {
    if data.len() < 2 * season || season < 2 {
        return holt(data, alpha, beta, horizon);
    }

    let mut l = data[..season].iter().sum::<f64>() / season as f64;
    let mut b = (0..season)
        .map(|i| (data[season + i] - data[i]) / season as f64)
        .sum::<f64>()
        / season as f64;
    let mut seasonals: Vec<f64> = (0..season).map(|i| data[i] - l).collect();

    let mut sse = 0.0;
    let mut count = 0usize;
    for (t, &y) in data.iter().enumerate().skip(season) {
        let s_idx = t % season;
        let prev_s = seasonals[s_idx];
        let e = y - (l + b + prev_s);
        sse += e * e;
        count += 1;

        let nl = alpha * (y - prev_s) + (1.0 - alpha) * (l + b);
        let nb = beta * (nl - l) + (1.0 - beta) * b;
        let ns = gamma * (y - nl) + (1.0 - gamma) * prev_s;
        l = nl;
        b = nb;
        seasonals[s_idx] = ns;
    }

    let var = sse / count.max(1) as f64;
    let n = data.len();
    let forecasts = (1..=horizon)
        .map(|k| {
            let s_idx = (n + k - 1) % season;
            l + b * k as f64 + seasonals[s_idx]
        })
        .collect();
    (forecasts, var)
}

fn fit_and_forecast_hw(train: &[f64], season: usize, horizon: usize) -> (Vec<f64>, f64) {
    let (split_train, val_len) = forecast_windows(train.len() as u32, season as u32);
    let split = split_train as usize;
    if val_len == 0 || split < 2 * season {
        return holt_winters_additive(train, season, 0.4, 0.2, 0.2, horizon);
    }

    let sub_train = &train[..split];
    let sub_val = &train[split..];
    let mut best_params = (0.4_f64, 0.2_f64, 0.2_f64);
    let mut best_mse = f64::INFINITY;

    for &alpha in &[0.2, 0.4, 0.6, 0.8] {
        for &beta in &[0.05, 0.2, 0.4] {
            for &gamma in &[0.1, 0.3, 0.5] {
                let (preds, _) =
                    holt_winters_additive(sub_train, season, alpha, beta, gamma, sub_val.len());
                let mse = preds
                    .iter()
                    .zip(sub_val.iter())
                    .map(|(p, a)| (p - a).powi(2))
                    .sum::<f64>()
                    / sub_val.len() as f64;
                if mse.is_finite() && mse < best_mse {
                    best_mse = mse;
                    best_params = (alpha, beta, gamma);
                }
            }
        }
    }

    holt_winters_additive(
        train,
        season,
        best_params.0,
        best_params.1,
        best_params.2,
        horizon,
    )
}

/// Per-point anomaly evaluation result.
#[derive(Debug, Clone, PartialEq)]
pub struct AnomalyPoint {
    /// Zero-based index in the input slice.
    pub index: usize,
    /// Observed value (`None` when missing or non-finite).
    pub observed: Option<f64>,
    /// Expected baseline value at this index.
    pub expected: f64,
    /// Lower bound of the expected band.
    pub lower: f64,
    /// Upper bound of the expected band.
    pub upper: f64,
    /// `true` when `observed` is `Some(v)` and `v < lower || v > upper`.
    pub is_anomaly: bool,
}

/// Output of [`detect_anomalies`].
#[derive(Debug, Clone, PartialEq)]
pub struct AnomalyResult {
    /// Per-point evaluations aligned with the input slice.
    pub points: Vec<AnomalyPoint>,
    /// Z-score multiplier derived from `sensitivity`.
    pub threshold_z: f64,
    /// Estimated residual scale (robust MAD, or standard deviation fallback).
    pub scale: f64,
}

/// Detects anomalies in `data` using a leave-one-out local median baseline and
/// a robust residual band controlled by `sensitivity` in `[0.0, 1.0]`.
///
/// Higher `sensitivity` produces a narrower expected band (`threshold_z` ranges
/// from `4.0` at `sensitivity = 0.0` down to `1.0` at `sensitivity = 1.0`).
pub fn detect_anomalies(data: &[Option<f64>], sensitivity: f64) -> AnomalyResult {
    let s = if sensitivity.is_nan() {
        0.5
    } else {
        sensitivity.clamp(0.0, 1.0)
    };
    let threshold_z = 4.0 - 3.0 * s;

    if data.is_empty() {
        return AnomalyResult {
            points: Vec::new(),
            threshold_z,
            scale: 0.0,
        };
    }

    let valid_count = data
        .iter()
        .filter(|v| v.is_some_and(f64::is_finite))
        .count();
    if valid_count < 3 {
        let fallback = mean_v(data).unwrap_or(0.0);
        let points = data
            .iter()
            .enumerate()
            .map(|(index, &v)| {
                let observed = v.filter(|x| x.is_finite());
                let expected = observed.unwrap_or(fallback);
                AnomalyPoint {
                    index,
                    observed,
                    expected,
                    lower: expected,
                    upper: expected,
                    is_anomaly: false,
                }
            })
            .collect();
        return AnomalyResult {
            points,
            threshold_z,
            scale: 0.0,
        };
    }

    let radius = (data.len() / 10).clamp(2, 6);
    let mut expected_vals = Vec::with_capacity(data.len());
    let global_median = percentile_v(data, 0.5).unwrap_or(0.0);

    for i in 0..data.len() {
        let lo = i.saturating_sub(radius);
        let hi = (i + radius + 1).min(data.len());
        let mut neighbors: Vec<f64> = Vec::with_capacity(hi - lo);
        for (j, &val) in data.iter().enumerate().take(hi).skip(lo) {
            if j != i
                && let Some(v) = val.filter(|x| x.is_finite())
            {
                neighbors.push(v);
            }
        }
        let exp = if neighbors.is_empty() {
            global_median
        } else {
            neighbors.sort_by(f64::total_cmp);
            let mid = neighbors.len() / 2;
            if neighbors.len() % 2 == 1 {
                neighbors[mid]
            } else {
                0.5 * (neighbors[mid - 1] + neighbors[mid])
            }
        };
        expected_vals.push(exp);
    }

    let residuals: Vec<f64> = data
        .iter()
        .zip(expected_vals.iter())
        .filter_map(|(&obs, &exp)| obs.filter(|x| x.is_finite()).map(|v| v - exp))
        .collect();

    let scale = robust_residual_scale(&residuals);
    let margin = threshold_z * scale;

    let points = data
        .iter()
        .zip(expected_vals)
        .enumerate()
        .map(|(index, (&obs, expected))| {
            let observed = obs.filter(|x| x.is_finite());
            let lower = expected - margin;
            let upper = expected + margin;
            let is_anomaly = observed.is_some_and(|v| v < lower || v > upper);
            AnomalyPoint {
                index,
                observed,
                expected,
                lower,
                upper,
                is_anomaly,
            }
        })
        .collect();

    AnomalyResult {
        points,
        threshold_z,
        scale,
    }
}

fn robust_residual_scale(residuals: &[f64]) -> f64 {
    if residuals.is_empty() {
        return 0.0;
    }
    let mut sorted = residuals.to_vec();
    sorted.sort_by(f64::total_cmp);
    let med = median_sorted(&sorted);
    let mut abs_devs: Vec<f64> = sorted.iter().map(|r| (r - med).abs()).collect();
    abs_devs.sort_by(f64::total_cmp);
    let mad = 1.4826 * median_sorted(&abs_devs);
    if mad > 1e-12 {
        return mad;
    }
    let mean = residuals.iter().sum::<f64>() / residuals.len() as f64;
    let var = residuals.iter().map(|r| (r - mean).powi(2)).sum::<f64>() / residuals.len() as f64;
    var.sqrt()
}

fn median_sorted(sorted: &[f64]) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let mid = sorted.len() / 2;
    if sorted.len() % 2 == 1 {
        sorted[mid]
    } else {
        0.5 * (sorted[mid - 1] + sorted[mid])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Vector {
        name: &'static str,
        expected: f64,
        got: f64,
        tol: f64,
    }

    #[test]
    fn spec03_reference_vectors() {
        let d = [
            Some(4.0),
            None,
            Some(1.0),
            Some(f64::NAN),
            Some(3.0),
            Some(2.0),
            Some(10.0),
        ];
        let (b, a) = ols(&[
            (1.0, Some(2.0)),
            (2.0, Some(4.1)),
            (3.0, None),
            (4.0, Some(7.9)),
        ])
        .unwrap();
        let (lo, hi) = error_pct(-50.0, 0.1, 0.2);
        let (mr, mc) = sm_max(4, 5);

        let vectors = [
            Vector {
                name: "minimum (nulls/NaN skipped)",
                expected: 1.0,
                got: min_v(&d).unwrap(),
                tol: 1e-9,
            },
            Vector {
                name: "maximum",
                expected: 10.0,
                got: max_v(&d).unwrap(),
                tol: 1e-9,
            },
            Vector {
                name: "average",
                expected: 4.0,
                got: mean_v(&d).unwrap(),
                tol: 1e-9,
            },
            Vector {
                name: "median",
                expected: 3.0,
                got: percentile_v(&d, 0.5).unwrap(),
                tol: 1e-9,
            },
            Vector {
                name: "percentile 0.25 (linear)",
                expected: 2.0,
                got: percentile_v(&d, 0.25).unwrap(),
                tol: 1e-9,
            },
            Vector {
                name: "OLS slope",
                expected: 1.9571428571428573,
                got: b,
                tol: 1e-9,
            },
            Vector {
                name: "OLS intercept",
                expected: 0.1,
                got: a,
                tol: 1e-9,
            },
            Vector {
                name: "error bar % lower",
                expected: -55.0,
                got: lo,
                tol: 1e-9,
            },
            Vector {
                name: "error bar % upper",
                expected: -40.0,
                got: hi,
                tol: 1e-9,
            },
            Vector {
                name: "small multiples max rows (cols=5)",
                expected: 7.0,
                got: mr as f64,
                tol: 1e-9,
            },
            Vector {
                name: "small multiples max cols (rows=4)",
                expected: 9.0,
                got: mc as f64,
                tol: 1e-9,
            },
            Vector {
                name: "z for 95% (A&S, err<4.5e-4)",
                expected: 1.959964,
                got: conf_to_z(0.95),
                tol: 4.5e-4,
            },
            Vector {
                name: "windows n=24 season=12: train",
                expected: 15.0,
                got: forecast_windows(24, 12).0 as f64,
                tol: 0.0,
            },
            Vector {
                name: "windows n=24 season=12: validation",
                expected: 9.0,
                got: forecast_windows(24, 12).1 as f64,
                tol: 0.0,
            },
            Vector {
                name: "windows n=8: validation",
                expected: 0.0,
                got: forecast_windows(8, 0).1 as f64,
                tol: 0.0,
            },
            Vector {
                name: "band 100 +/- z*2 upper",
                expected: 103.920792,
                got: band(100.0, 4.0, 0.95).1,
                tol: 1e-5,
            },
            Vector {
                name: "scale 25 in [0,100] -> [400,0]",
                expected: 300.0,
                got: scale(25.0, 0.0, 100.0, 400.0, 0.0),
                tol: 1e-9,
            },
        ];

        assert_eq!(vectors.len(), 17);
        for v in &vectors {
            assert!(
                (v.expected - v.got).abs() <= v.tol,
                "{}: expected {} got {} (tol {})",
                v.name,
                v.expected,
                v.got,
                v.tol
            );
        }
    }

    #[test]
    fn holt_winters_seasonal_and_ignore_last() {
        let mut data = Vec::new();
        let season_pattern = [10.0, 20.0, 30.0, 15.0];
        for cycle in 0..5 {
            for (idx, &s) in season_pattern.iter().enumerate() {
                let t = (cycle * 4 + idx) as f64;
                data.push(s + 2.0 * t);
            }
        }
        // Append two incomplete trailing points that should be ignored.
        data.push(0.0);
        data.push(0.0);

        let res = holt_winters(&data, 4, Some(4), 2, 0.95);
        assert_eq!(res.season_length, 4);
        assert_eq!(res.points.len(), 4);
        assert_eq!(res.points[0].index, 20);
        assert_eq!(res.points[3].index, 23);

        for (k, pt) in res.points.iter().enumerate() {
            let expected = season_pattern[k] + 2.0 * (20 + k) as f64;
            assert!(
                (pt.value - expected).abs() < 2.0,
                "step {k}: expected ~{expected}, got {}",
                pt.value
            );
            assert!(pt.lower <= pt.value && pt.value <= pt.upper);
        }
    }

    #[test]
    fn holt_winters_handles_edge_cases() {
        assert!(holt_winters(&[], 5, None, 0, 0.95).points.is_empty());
        assert!(
            holt_winters(&[1.0, 2.0], 0, None, 0, 0.95)
                .points
                .is_empty()
        );
        assert!(
            holt_winters(&[1.0, 2.0], 3, None, 2, 0.95)
                .points
                .is_empty()
        );
        assert!(holt(&[], 0.5, 0.3, 3).0.is_empty());
    }

    #[test]
    fn detect_anomalies_flags_spike_and_respects_sensitivity() {
        let mut series: Vec<Option<f64>> = (0..15).map(|i| Some(10.0 + (i % 3) as f64)).collect();
        series[7] = Some(65.0);

        let high_sens = detect_anomalies(&series, 0.9);
        let low_sens = detect_anomalies(&series, 0.1);

        assert_eq!(high_sens.points.len(), series.len());
        assert!(high_sens.points[7].is_anomaly);
        assert!(!high_sens.points[0].is_anomaly);
        assert!(
            high_sens.points[0].upper - high_sens.points[0].lower
                < low_sens.points[0].upper - low_sens.points[0].lower
        );
    }

    #[test]
    fn detect_anomalies_handles_empty_and_constant() {
        assert!(detect_anomalies(&[], 0.5).points.is_empty());
        let constant = vec![Some(5.0); 6];
        let res = detect_anomalies(&constant, 0.8);
        assert!(res.points.iter().all(|p| !p.is_anomaly));
    }
}
