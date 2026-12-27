//! Diagnostics: timed trace events, request/byte counters. Event names mirror
//! the engine's trace vocabulary where it was observed (e.g. the retry policy
//! emits "RunWithRetry/Exception", "RunWithRetry/Failure" with Attempt,
//! MaxAttempt and RetryWaitTimeMs fields — verified string literals in
//! Microsoft.Mashup.Engine1.Library.Http.RetryPolicy).

use serde::Serialize;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

#[derive(Debug, Clone, Serialize)]
pub struct TraceEvent {
    pub at_ms: u128,
    pub name: String,
    pub detail: String,
}

#[derive(Debug)]
pub struct Diagnostics {
    start: Instant,
    events: Mutex<Vec<TraceEvent>>,
    pub requests: AtomicUsize,
    pub bytes: AtomicUsize,
    pub retries: AtomicUsize,
}

impl Default for Diagnostics {
    fn default() -> Self {
        Diagnostics {
            start: Instant::now(),
            events: Mutex::new(vec![]),
            requests: AtomicUsize::new(0),
            bytes: AtomicUsize::new(0),
            retries: AtomicUsize::new(0),
        }
    }
}

impl Diagnostics {
    pub fn trace(&self, name: &str, detail: impl Into<String>) {
        let mut ev = self
            .events
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        ev.push(TraceEvent {
            at_ms: self.start.elapsed().as_millis(),
            name: name.into(),
            detail: detail.into(),
        });
        if ev.len() > 10_000 {
            ev.drain(..1_000);
        }
    }
    pub fn count_request(&self, bytes: usize) {
        self.requests.fetch_add(1, Ordering::Relaxed);
        self.bytes.fetch_add(bytes, Ordering::Relaxed);
    }
    pub fn events(&self) -> Vec<TraceEvent> {
        self.events
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
    pub fn snapshot(&self) -> (usize, usize, usize) {
        (
            self.requests.load(Ordering::Relaxed),
            self.bytes.load(Ordering::Relaxed),
            self.retries.load(Ordering::Relaxed),
        )
    }
}
