//! Shared HTTP transport with the retry policy recovered from
//! `Microsoft.Mashup.Engine1.Library.Http.RetryPolicy` (MashupEngine.dll
//! 2.160.776.0, sha256 f0fba445…; see docs/EVIDENCE.md E-HTTP-1..4):
//!
//! * `Default` policy: maxTries = 3, delay algorithm = ExponentialBackoff,
//!   maxTriesForBusy = 6 (static ctor `.cctor`, ldc.i4.3 / ldc.i4.1 / ldc.i4.6).
//! * delay(n) = min(2^n * 1000 ms, MaxClientDrivenBackoff = 8 s)
//!   (`ExponentialBackoff(int)` token 0x060059b2).
//! * transient = WebExceptionStatus Timeout(14) / ConnectionClosed(8) /
//!   KeepAliveFailure(12) or HTTP 408, 429, 503, 504, 509 (`IsTransient`).
//! * HTTP 429 is "busy" and gets maxTriesForBusy attempts (`IsBusy`).
//! * a numeric `Retry-After` header (seconds) overrides the computed delay
//!   when it is > 0 (`GetRetryAfter`).
//! * statuses listed in `ManualStatusHandling` are returned to the caller,
//!   never retried (`InManualStatusHandlingList`).

use crate::connect::diagnostics::Diagnostics;
use crate::connect::sdk::{CancellationToken, ConnectorError, Result};
use std::collections::BTreeMap;
use std::sync::atomic::Ordering;
use std::time::Duration;

pub const DEFAULT_MAX_TRIES: u32 = 3;
pub const DEFAULT_MAX_TRIES_BUSY: u32 = 6;
pub const MAX_CLIENT_BACKOFF: Duration = Duration::from_secs(8);
pub const TRANSIENT_STATUSES: [u16; 5] = [408, 429, 503, 504, 509];

#[derive(Debug, Clone)]
pub struct HttpRequest {
    pub method: String,
    pub url: String,
    pub headers: BTreeMap<String, String>,
    pub body: Option<Vec<u8>>,
    pub timeout: Duration,
    /// Status codes the caller wants to inspect itself (no error, no retry).
    pub manual_status: Vec<u16>,
}

impl HttpRequest {
    /// Default timeout 100 s: Web.Contents default in WebModule `.cctor` (0x06001db5).
    pub fn get(url: &str) -> Self {
        HttpRequest {
            method: "GET".into(),
            url: url.into(),
            headers: BTreeMap::new(),
            body: None,
            timeout: Duration::from_secs(100),
            manual_status: vec![],
        }
    }
    pub fn post_form(url: &str, form: &[(&str, &str)]) -> Self {
        let body = url::form_urlencoded::Serializer::new(String::new())
            .extend_pairs(form)
            .finish();
        let mut r = HttpRequest::get(url);
        r.method = "POST".into();
        r.headers.insert(
            "Content-Type".into(),
            "application/x-www-form-urlencoded".into(),
        );
        r.headers.insert("Accept".into(), "application/json".into());
        r.body = Some(body.into_bytes());
        r
    }
    pub fn header(mut self, k: &str, v: &str) -> Self {
        self.headers.insert(k.into(), v.into());
        self
    }
}

#[derive(Debug, Clone)]
pub struct HttpResponse {
    pub status: u16,
    pub headers: BTreeMap<String, String>,
    pub body: Vec<u8>,
}

impl HttpResponse {
    pub fn json(&self) -> Result<serde_json::Value> {
        serde_json::from_slice(&self.body)
            .map_err(|e| ConnectorError::DataFormat(format!("invalid JSON: {e}")))
    }
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

/// Transport-level failure classes (subset of .NET WebExceptionStatus used by the policy).
#[derive(Debug, Clone, PartialEq)]
pub enum TransportError {
    Timeout,
    ConnectionClosed,
    KeepAliveFailure,
    ConnectFailure(String),
    Other(String),
}

pub trait Transport: Send + Sync {
    fn send(&self, req: &HttpRequest) -> std::result::Result<HttpResponse, TransportError>;
}

/// Real transport (ureq + rustls; zero OpenSSL, bounded response size).
#[derive(Debug, Default)]
pub struct UreqConnectTransport;

impl Transport for UreqConnectTransport {
    fn send(&self, req: &HttpRequest) -> std::result::Result<HttpResponse, TransportError> {
        use std::io::Read as _;

        let config = ureq::Agent::config_builder()
            .timeout_global(Some(req.timeout))
            .http_status_as_error(false)
            .user_agent("dashcraft-connect/0.3")
            .build();
        let agent = ureq::Agent::new_with_config(config);

        let method = req.method.to_ascii_uppercase();
        let resp = match method.as_str() {
            "GET" => {
                let mut b = agent.get(&req.url);
                for (k, v) in &req.headers {
                    b = b.header(k.as_str(), v.as_str());
                }
                b.call()
            }
            "POST" => {
                let mut b = agent.post(&req.url);
                for (k, v) in &req.headers {
                    b = b.header(k.as_str(), v.as_str());
                }
                if let Some(body) = &req.body {
                    b.send(body.as_slice())
                } else {
                    b.send_empty()
                }
            }
            "PUT" => {
                let mut b = agent.put(&req.url);
                for (k, v) in &req.headers {
                    b = b.header(k.as_str(), v.as_str());
                }
                if let Some(body) = &req.body {
                    b.send(body.as_slice())
                } else {
                    b.send_empty()
                }
            }
            "DELETE" => {
                let mut b = agent.delete(&req.url);
                for (k, v) in &req.headers {
                    b = b.header(k.as_str(), v.as_str());
                }
                b.call()
            }
            other => {
                return Err(TransportError::Other(format!(
                    "unsupported HTTP method: {other}"
                )));
            }
        }
        .map_err(|e| match e {
            ureq::Error::Timeout(_) => TransportError::Timeout,
            ureq::Error::ConnectionFailed | ureq::Error::HostNotFound => {
                TransportError::ConnectFailure(e.to_string())
            }
            ureq::Error::Tls(_)
            | ureq::Error::BadUri(_)
            | ureq::Error::InvalidProxyUrl
            | ureq::Error::Protocol(_)
            | ureq::Error::Pem(_) => TransportError::ConnectFailure(e.to_string()),
            other => TransportError::Other(other.to_string()),
        })?;

        let status = resp.status().as_u16();
        let mut headers = BTreeMap::new();
        for (k, v) in resp.headers() {
            if let Ok(val) = v.to_str() {
                headers.insert(k.as_str().to_owned(), val.to_owned());
            }
        }
        let max_bytes = crate::connectors::MAX_RESPONSE_BYTES as u64;
        let mut body = Vec::new();
        resp.into_body()
            .into_reader()
            .take(max_bytes + 1)
            .read_to_end(&mut body)
            .map_err(|_| TransportError::ConnectionClosed)?;
        if body.len() > crate::connectors::MAX_RESPONSE_BYTES {
            return Err(TransportError::Other(format!(
                "response body exceeded {} byte limit",
                crate::connectors::MAX_RESPONSE_BYTES
            )));
        }
        Ok(HttpResponse {
            status,
            headers,
            body,
        })
    }
}

#[derive(Debug, Clone)]
pub struct RetryPolicy {
    pub max_tries: u32,
    pub max_tries_busy: u32,
    pub exponential: bool,
    /// Scale factor for delays (1.0 in production; tests use 0 to run instantly).
    pub delay_scale: f64,
}

impl Default for RetryPolicy {
    fn default() -> Self {
        RetryPolicy {
            max_tries: DEFAULT_MAX_TRIES,
            max_tries_busy: DEFAULT_MAX_TRIES_BUSY,
            exponential: true,
            delay_scale: 1.0,
        }
    }
}

impl RetryPolicy {
    pub fn no_retry() -> Self {
        RetryPolicy {
            max_tries: 1,
            max_tries_busy: 1,
            exponential: false,
            delay_scale: 1.0,
        }
    }
    /// delay before retry number `n` (1-based attempt that just failed).
    pub fn backoff(&self, attempt: u32) -> Duration {
        let ms = if self.exponential {
            2f64.powi(attempt as i32) * 1000.0
        } else {
            1000.0
        };
        Duration::from_millis(ms as u64).min(MAX_CLIENT_BACKOFF)
    }
}

fn retry_after(resp: &HttpResponse) -> Option<Duration> {
    resp.header("Retry-After")
        .and_then(|v| v.trim().parse::<f64>().ok())
        .filter(|s| *s > 0.0)
        .map(Duration::from_secs_f64)
}

/// Send with the retry policy; non-success statuses not in `manual_status` become errors.
pub fn send_with_retry(
    t: &dyn Transport,
    req: &HttpRequest,
    policy: &RetryPolicy,
    cancel: &CancellationToken,
    diag: &Diagnostics,
) -> Result<HttpResponse> {
    let mut attempt: u32 = 1;
    loop {
        cancel.check()?;
        let outcome = t.send(req);
        let (retryable, busy, wait_hint, final_err) = match outcome {
            Ok(resp) => {
                diag.count_request(resp.body.len());
                if (200..300).contains(&resp.status) || req.manual_status.contains(&resp.status) {
                    if attempt > 1 {
                        diag.trace("RunWithRetry/Succeeded", format!("Attempt={attempt}"));
                    }
                    return Ok(resp);
                }
                let msg = format!(
                    "{} {} -> HTTP {}: {}",
                    req.method,
                    redact(&req.url),
                    resp.status,
                    String::from_utf8_lossy(&resp.body)
                        .chars()
                        .take(300)
                        .collect::<String>()
                );
                let e = match resp.status {
                    401 | 403 => ConnectorError::Credential(msg),
                    s if TRANSIENT_STATUSES.contains(&s) => ConnectorError::Transient(msg),
                    _ => ConnectorError::DataSource(msg),
                };
                (
                    TRANSIENT_STATUSES.contains(&resp.status),
                    resp.status == 429,
                    retry_after(&resp),
                    e,
                )
            }
            Err(te) => {
                diag.count_request(0);
                let retry = matches!(
                    te,
                    TransportError::Timeout
                        | TransportError::ConnectionClosed
                        | TransportError::KeepAliveFailure
                );
                let e = match te {
                    TransportError::Timeout => {
                        ConnectorError::Timeout(format!("{} timed out", redact(&req.url)))
                    }
                    other => ConnectorError::Transient(format!("{}: {other:?}", redact(&req.url))),
                };
                (retry, false, None, e)
            }
        };
        let max = if busy {
            policy.max_tries_busy
        } else {
            policy.max_tries
        };
        if !retryable || attempt >= max {
            diag.trace(
                "RunWithRetry/Failure",
                format!("Attempt={attempt} MaxAttempt={max} {final_err}"),
            );
            return Err(final_err);
        }
        let wait = wait_hint.unwrap_or_else(|| policy.backoff(attempt));
        let wait = Duration::from_secs_f64(wait.as_secs_f64() * policy.delay_scale);
        diag.retries.fetch_add(1, Ordering::Relaxed);
        diag.trace(
            "RunWithRetry/Exception",
            format!(
                "Attempt={attempt} MaxAttempt={max} RetryWaitTimeMs={}",
                wait.as_millis()
            ),
        );
        cancel.sleep(wait)?;
        attempt += 1;
    }
}

/// Strip query strings (may carry keys) from URLs before they reach logs.
pub fn redact(url: &str) -> String {
    match url.split_once('?') {
        Some((base, _)) => format!("{base}?…"),
        None => url.to_string(),
    }
}

/// Handler closure type for [`MockTransport`].
pub type MockTransportHandler =
    Box<dyn Fn(&HttpRequest) -> std::result::Result<HttpResponse, TransportError> + Send + Sync>;

/// Scripted transport for tests and the offline demo.
pub struct MockTransport {
    pub handler: MockTransportHandler,
}

impl std::fmt::Debug for MockTransport {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MockTransport").finish_non_exhaustive()
    }
}

impl Transport for MockTransport {
    fn send(&self, req: &HttpRequest) -> std::result::Result<HttpResponse, TransportError> {
        (self.handler)(req)
    }
}

pub fn json_response(status: u16, v: &serde_json::Value) -> HttpResponse {
    HttpResponse {
        status,
        headers: BTreeMap::new(),
        body: serde_json::to_vec(v).unwrap_or_default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::AtomicU32;

    fn fast() -> RetryPolicy {
        RetryPolicy {
            delay_scale: 0.0,
            ..Default::default()
        }
    }

    #[test]
    fn backoff_matches_recovered_formula() {
        let p = RetryPolicy::default();
        assert_eq!(p.backoff(1), Duration::from_secs(2));
        assert_eq!(p.backoff(2), Duration::from_secs(4));
        assert_eq!(p.backoff(3), Duration::from_secs(8));
        assert_eq!(p.backoff(5), Duration::from_secs(8));
    }

    fn counting(status_seq: Vec<u16>) -> (MockTransport, Arc<AtomicU32>) {
        let n = Arc::new(AtomicU32::new(0));
        let n2 = n.clone();
        let t = MockTransport {
            handler: Box::new(move |_| {
                let i = n2.fetch_add(1, Ordering::SeqCst) as usize;
                let s = *status_seq.get(i).unwrap_or(status_seq.last().unwrap());
                Ok(json_response(s, &serde_json::json!({"ok": s == 200})))
            }),
        };
        (t, n)
    }

    #[test]
    fn transient_503_retries_three_times() {
        let (t, n) = counting(vec![503]);
        let d = Diagnostics::default();
        let r = send_with_retry(
            &t,
            &HttpRequest::get("http://x/"),
            &fast(),
            &CancellationToken::new(),
            &d,
        );
        assert!(matches!(r, Err(ConnectorError::Transient(_))));
        assert_eq!(n.load(Ordering::SeqCst), 3);
    }

    #[test]
    fn busy_429_gets_six_tries_then_succeeds() {
        let (t, n) = counting(vec![429, 429, 429, 429, 429, 200]);
        let r = send_with_retry(
            &t,
            &HttpRequest::get("http://x/"),
            &fast(),
            &CancellationToken::new(),
            &Diagnostics::default(),
        )
        .unwrap();
        assert_eq!(r.status, 200);
        assert_eq!(n.load(Ordering::SeqCst), 6);
    }

    #[test]
    fn non_transient_and_manual_status() {
        let (t, n) = counting(vec![404]);
        assert!(matches!(
            send_with_retry(
                &t,
                &HttpRequest::get("http://x/"),
                &fast(),
                &CancellationToken::new(),
                &Diagnostics::default()
            ),
            Err(ConnectorError::DataSource(_))
        ));
        assert_eq!(n.load(Ordering::SeqCst), 1);
        let (t, _) = counting(vec![404]);
        let mut req = HttpRequest::get("http://x/");
        req.manual_status = vec![404];
        assert_eq!(
            send_with_retry(
                &t,
                &req,
                &fast(),
                &CancellationToken::new(),
                &Diagnostics::default()
            )
            .unwrap()
            .status,
            404
        );
    }

    #[test]
    fn retry_after_header_and_cancel() {
        let mut resp = json_response(429, &serde_json::json!({}));
        resp.headers.insert("retry-after".into(), "3".into());
        assert_eq!(retry_after(&resp), Some(Duration::from_secs(3)));
        let (t, _) = counting(vec![503]);
        let c = CancellationToken::new();
        c.cancel();
        assert_eq!(
            send_with_retry(
                &t,
                &HttpRequest::get("http://x/"),
                &fast(),
                &c,
                &Diagnostics::default()
            )
            .unwrap_err(),
            ConnectorError::Cancelled
        );
    }
}
