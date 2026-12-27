//! Typed Tauri events (tauri-specta): registered in [`crate::specta_builder`] and exported to
//! `bindings.ts` as `events.*`.

use serde::Serialize;
use specta::Type;

/// Progress of a running `ops_execute` request (`pbi_ops::ProgressEvent`), emitted as the
/// `ops://progress` event.
#[derive(Debug, Clone, PartialEq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct OpsProgress {
    /// The `requestId` given to `ops_execute`.
    pub request_id: String,
    /// The command id (`data.refresh`).
    pub command: String,
    /// What is happening, for people (`Orders: 3900 rows in 120 ms`).
    pub message: String,
    /// Completion between 0 and 1, when known.
    pub fraction: Option<f64>,
    /// Structured details: for `data.refresh` and `data.loadCsv` the `pbi-session` refresh
    /// event (`{ "event": "tableFinished", "table": { … } }`).
    #[specta(type = Option<crate::ops::JsonValue>)]
    pub data: Option<serde_json::Value>,
}

// Hand-written instead of `#[derive(tauri_specta::Event)]`, which would pull in the
// `tauri-specta-macros` crate for a single constant.
impl tauri_specta::Event for OpsProgress {
    const NAME: &'static str = "ops://progress";
}

/// A file the operating system asked the running app to open (macOS Finder double-click or
/// "Open With" on an associated document), emitted as the `open-file-requested` event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct OpenFileRequested {
    /// Absolute path of the file to open.
    pub path: String,
}

impl tauri_specta::Event for OpenFileRequested {
    const NAME: &'static str = "open-file-requested";
}

/// Sent to the `power-query` window when it is already open and the user clicks *Transform data*
/// again in the main window, so it updates its active document/query and comes to the front.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PowerQueryFocus {
    /// Open document id in the shared `Workspace`.
    pub doc_id: String,
    /// Document title shown in the window titlebar.
    pub title: String,
    /// Optional query name to select when focusing.
    pub initial_query: Option<String>,
}

impl tauri_specta::Event for PowerQueryFocus {
    const NAME: &'static str = "power-query://focus";
}

/// Sent to the `main` window when the Power Query Editor applies or discards changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PowerQueryApplied {
    /// Open document id in the shared `Workspace`.
    pub doc_id: String,
    /// `true` when changes were applied (*Close & Apply* or *Apply*), `false` when discarded.
    pub applied: bool,
}

impl tauri_specta::Event for PowerQueryApplied {
    const NAME: &'static str = "power-query://applied";
}
