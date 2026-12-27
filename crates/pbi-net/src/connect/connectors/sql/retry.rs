//! SQL retry guard. Every constant and rule here was read from the IL of
//! Microsoft.MashupEngine.dll 2.160.776.0 (the Power BI Desktop mashup engine;
//! PBIDesktop.exe itself is IL-only and has no native functions). Method
//! tokens are given so each value can be re-checked; see MECHANICS.md.
//!
//! Rules reproduced:
//! * `DbEnvironment.RunWithRetryGuard<T>` (0x06007cee): loop `for attempt in 0..4`;
//!   only `DbException`s are considered; other exceptions are rethrown at once.
//! * `DbEnvironment.ShouldRetry(3, attempt, e)` (0x06007cf1): retry only when
//!   `attempt < 3` and the error is retryable; waits
//!   `(int)(BaseDelay.TotalMilliseconds * (attempt + 1))` ms with `Thread.Sleep`.
//! * After the third failure (`attempt == 2`) and before the last attempt,
//!   `FinalizeOnRetry` runs → `SqlEnvironment.FinalizeOnRetryStatic` (0x0600245b)
//!   → `ISqlClient.ClearAllPools()`.
//! * `SqlEnvironment.RetryAfterSqlError` (0x06002456): inside a transaction the
//!   transaction is rolled back and the error is NOT retried.
//! * `SqlEnvironment.RetryAfterSqlErrorStatic` (0x06002457): retryable when the
//!   error number is in RetryableConnectionErrors or RetryableSqlErrors; base
//!   delay = `DbEnvironment.RetryDelay` (0.1 s, `.cctor` 0x06007d5f), raised to the
//!   per-code value in RetryAfterBySQLErrorCodes when that value is larger.
//! * Tables: `SqlEnvironment..cctor` (0x060024a3).

use crate::connect::diagnostics::Diagnostics;
use crate::connect::sdk::{CancellationToken, ConnectorError, Result};
use std::sync::atomic::Ordering;
use std::time::Duration;

/// `RunWithRetryGuard`: `ldc.i4.4` → total attempts.
pub const MAX_ATTEMPTS: u32 = 4;
/// `ShouldRetry(maxRetryAttempts: 3, …)`: retries allowed while `attempt < 3`.
pub const MAX_RETRY_ATTEMPTS: u32 = 3;
/// `RunWithRetryGuard`: `ldloc.1; ldc.i4.2; bne.un` → pools cleared after this failed attempt index.
pub const CLEAR_POOLS_AFTER_ATTEMPT: u32 = 2;
/// `DbEnvironment.RetryDelay = TimeSpan.FromSeconds(0.1)`.
pub const BASE_RETRY_DELAY: Duration = Duration::from_millis(100);

/// `SqlEnvironment.RetryableConnectionErrors`. (-2 is the client timeout number.)
pub const RETRYABLE_CONNECTION_ERRORS: [i32; 11] = [
    64, 121, 233, 258, 10053, 10054, 10060, 40613, 42109, -2, 6005,
];
/// `SqlEnvironment.RetryableSqlErrors`.
pub const RETRYABLE_SQL_ERRORS: [i32; 23] = [
    40197, 40501, 40544, 40549, 40550, 40551, 40552, 40553, 1205, 3960, 40613, 10928, 10929, 41301,
    41302, 41305, 41325, 41839, 49918, 49919, 49920, 9756, 70001,
];
/// `SqlEnvironment.FatalSqlErrors` (used by `IsFatalSqlException` 0x06002458: the connection is not reusable).
pub const FATAL_SQL_ERRORS: [i32; 3] = [121, 10053, 10054];
/// `SqlEnvironment.CapacitySqlErrors` (`ProcessDbException` 0x06002463 → capacity-exceeded data source error).
pub const CAPACITY_SQL_ERRORS: [i32; 3] = [24800, 24801, 24802];
/// `SqlEnvironment.RetryAfterBySQLErrorCodes` (seconds).
pub const RETRY_AFTER_BY_SQL_ERROR_CODES: [(i32, f64); 6] = [
    (40613, 0.5),
    (40501, 10.0),
    (42109, 10.0),
    (9756, 10.0),
    (6005, 10.0),
    (121, 10.0),
];

pub fn is_retryable_number(n: i32) -> bool {
    RETRYABLE_CONNECTION_ERRORS.contains(&n) || RETRYABLE_SQL_ERRORS.contains(&n)
}
pub fn is_fatal_number(n: i32) -> bool {
    FATAL_SQL_ERRORS.contains(&n)
}
pub fn is_capacity_number(n: i32) -> bool {
    CAPACITY_SQL_ERRORS.contains(&n)
}

/// An error from one SQL attempt, with the server/client error number when known
/// (the original reads it through `ISqlClient.TryGetErrorInfo`).
#[derive(Debug)]
pub struct SqlFailure {
    pub number: Option<i32>,
    pub error: ConnectorError,
}

impl From<ConnectorError> for SqlFailure {
    fn from(error: ConnectorError) -> Self {
        SqlFailure {
            number: None,
            error,
        }
    }
}

/// `RetryBehavior(bool retry, TimeSpan baseDelay, int? retryErrorCode)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RetryBehavior {
    pub retry: bool,
    pub base_delay: Duration,
    pub error_code: Option<i32>,
}

/// `RetryAfterSqlError` + `RetryAfterSqlErrorStatic`.
pub fn retry_after_sql_error(number: Option<i32>, in_transaction: bool) -> RetryBehavior {
    let mut b = RetryBehavior {
        retry: false,
        base_delay: BASE_RETRY_DELAY,
        error_code: None,
    };
    if in_transaction {
        return b; // rollback, never retry
    }
    if let Some(n) = number
        && is_retryable_number(n)
    {
        b.retry = true;
        b.error_code = Some(n);
        if let Some((_, secs)) = RETRY_AFTER_BY_SQL_ERROR_CODES.iter().find(|(c, _)| *c == n) {
            let d = Duration::from_secs_f64(*secs);
            if d > b.base_delay {
                b.base_delay = d;
            }
        }
    }
    b
}

/// `ShouldRetry` wait: `(int)(BaseDelay.TotalMilliseconds * (attempt + 1))`.
pub fn retry_wait(base: Duration, attempt: u32) -> Duration {
    Duration::from_millis((base.as_secs_f64() * 1000.0 * (attempt as f64 + 1.0)) as i32 as u64)
}

/// `ShouldRetry`: `Some(wait)` when the attempt may be repeated.
pub fn should_retry(attempt: u32, b: &RetryBehavior) -> Option<Duration> {
    if attempt < MAX_RETRY_ATTEMPTS && b.retry {
        Some(retry_wait(b.base_delay, attempt))
    } else {
        None
    }
}

/// `RunWithRetryGuard`. `action(attempt)` runs one attempt; `clear_pools` is
/// `FinalizeOnRetry`. Waits go through the cancellation token so a user cancel
/// interrupts them (the original uses an uninterruptible `Thread.Sleep`).
pub fn run_with_retry_guard<T>(
    cancel: &CancellationToken,
    diag: &Diagnostics,
    in_transaction: bool,
    mut action: impl FnMut(u32) -> std::result::Result<T, SqlFailure>,
    mut clear_pools: impl FnMut(),
) -> Result<T> {
    let mut attempt = 0;
    while attempt < MAX_ATTEMPTS {
        match action(attempt) {
            Ok(v) => {
                if attempt > 0 {
                    diag.trace(
                        "RunWithRetry/Success",
                        format!("Attempt={attempt} MaxAttempt={MAX_RETRY_ATTEMPTS}"),
                    );
                }
                return Ok(v);
            }
            Err(f) => {
                if matches!(f.error, ConnectorError::Cancelled) || f.number.is_none() {
                    // Not a DbException with a number: rethrown without retry.
                    return Err(f.error);
                }
                let b = retry_after_sql_error(f.number, in_transaction);
                let wait = should_retry(attempt, &b);
                diag.trace(
                    "RunWithRetry/Exception",
                    format!("Attempt={attempt} MaxAttempt={MAX_RETRY_ATTEMPTS} IsRetryable={} RetryErrorCode={:?} RetryWaitTimeMs={}", b.retry, b.error_code, wait.map(|w| w.as_millis()).unwrap_or(0)),
                );
                let Some(wait) = wait else {
                    return Err(f.error);
                };
                diag.retries.fetch_add(1, Ordering::Relaxed);
                cancel.sleep(wait)?;
                if attempt == CLEAR_POOLS_AFTER_ATTEMPT {
                    clear_pools();
                }
            }
        }
        attempt += 1;
    }
    unreachable!("RunWithRetryGuard: loop always returns")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fail(n: i32) -> SqlFailure {
        SqlFailure {
            number: Some(n),
            error: ConnectorError::Transient(format!("error {n}")),
        }
    }

    #[test]
    fn delay_table_and_base() {
        assert_eq!(
            retry_after_sql_error(Some(1205), false).base_delay,
            Duration::from_millis(100)
        );
        assert_eq!(
            retry_after_sql_error(Some(40613), false).base_delay,
            Duration::from_millis(500)
        );
        assert_eq!(
            retry_after_sql_error(Some(40501), false).base_delay,
            Duration::from_secs(10)
        );
        assert!(!retry_after_sql_error(Some(208), false).retry);
        assert!(
            !retry_after_sql_error(Some(1205), true).retry,
            "never retried inside a transaction"
        );
        // 121 is both fatal and a retryable connection error with a 10 s delay.
        let b = retry_after_sql_error(Some(121), false);
        assert!(b.retry && b.base_delay == Duration::from_secs(10) && is_fatal_number(121));
    }

    #[test]
    fn linear_wait_formula() {
        assert_eq!(retry_wait(BASE_RETRY_DELAY, 0), Duration::from_millis(100));
        assert_eq!(retry_wait(BASE_RETRY_DELAY, 2), Duration::from_millis(300));
        assert_eq!(
            retry_wait(Duration::from_millis(500), 1),
            Duration::from_millis(1000)
        );
        let b = retry_after_sql_error(Some(1205), false);
        assert!(should_retry(3, &b).is_none());
    }

    #[test]
    fn four_attempts_and_pool_clear_before_last() {
        let d = Diagnostics::default();
        let mut calls = vec![];
        let mut cleared_before = None;
        let r: Result<()> = run_with_retry_guard(
            &CancellationToken::new(),
            &d,
            false,
            |a| {
                calls.push(a);
                Err(fail(1205))
            },
            || cleared_before = Some(3),
        );
        assert!(r.is_err());
        assert_eq!(calls, vec![0, 1, 2, 3]);
        assert_eq!(cleared_before, Some(3));
        assert_eq!(d.retries.load(Ordering::Relaxed), 3);
    }

    #[test]
    fn success_after_retry_and_no_retry_for_unknown() {
        let d = Diagnostics::default();
        let mut n = 0;
        let r = run_with_retry_guard(
            &CancellationToken::new(),
            &d,
            false,
            |_| {
                n += 1;
                if n < 2 { Err(fail(10054)) } else { Ok(7) }
            },
            || {},
        );
        assert_eq!(r.unwrap(), 7);
        let mut m = 0;
        let r: Result<()> = run_with_retry_guard(
            &CancellationToken::new(),
            &d,
            false,
            |_| {
                m += 1;
                Err(fail(208))
            },
            || {},
        );
        assert!(r.is_err());
        assert_eq!(m, 1);
        let mut k = 0;
        let r: Result<()> = run_with_retry_guard(
            &CancellationToken::new(),
            &d,
            false,
            |_| {
                k += 1;
                Err(ConnectorError::DataSource("x".into()).into())
            },
            || {},
        );
        assert!(r.is_err());
        assert_eq!(k, 1, "errors without a SQL number are not retried");
    }
}
