//! [`Workspace`]: the open documents and their per-document state, shared
//! by every command run.

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock};

use pbi_session::{
    RefreshEvent, RefreshOptions, RefreshReport, RefreshSource, Session, SessionOptions,
};

use crate::canvas::CanvasStore;
use crate::clipboard::ClipboardPayload;
use crate::ctx::Ctx;
use crate::error::OpError;
use crate::path_policy::PathPolicy;
use crate::recovery::{
    JOURNAL_FORMAT, JOURNAL_VERSION, JournalDepth, JournalEntry, JournalHeader, RecoveryStore,
};

/// Default cap on open documents.
pub const DEFAULT_MAX_DOCUMENTS: usize = 32;

pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Workspace-wide defaults.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorkspaceSettings {
    /// Blob map used by `doc.open` when it gets none.
    pub blob_map: Option<PathBuf>,
}

/// How a document was opened; drives its refreshes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocOptions {
    /// Default data source of refreshes.
    pub source: RefreshSource,
    /// Data commands refresh the document once on first use when nothing
    /// was loaded yet.
    pub auto_refresh: bool,
    /// The blob map in use.
    pub blob_map: Option<PathBuf>,
    pub load_pbix_schema: bool,
    pub include_system_tables: bool,
    /// The pinned clock (RFC 3339) M sees as "now".
    pub now: Option<String>,
}

impl Default for DocOptions {
    fn default() -> Self {
        Self {
            source: RefreshSource::Auto,
            auto_refresh: true,
            blob_map: None,
            load_pbix_schema: true,
            include_system_tables: false,
            now: None,
        }
    }
}

/// One open document: its [`Session`] plus registry-side state (data
/// generation, canvas view state, ordering lock).
pub struct DocEntry {
    id: String,
    /// Where the document lives: `(path after the path policy, path as the
    /// caller gave it)`. A Save As moves it.
    location: RwLock<(PathBuf, String)>,
    session: Session,
    options: DocOptions,
    /// Bumped by every data change (refresh, CSV load, derived columns).
    generation: AtomicU64,
    /// Data was loaded (explicitly or by the automatic first refresh).
    loaded: tokio::sync::Mutex<bool>,
    /// Orders the mutating commands of this document.
    op_lock: Arc<tokio::sync::Mutex<()>>,
    pub(crate) canvas: CanvasStore,
    /// The recovery journal of its unsaved edits ([`crate::recovery`]).
    journal: Mutex<JournalState>,
    /// Optional parameter override recorded in the recovery journal for the
    /// currently running mutating command (e.g. deterministic paste replay).
    journal_params: Mutex<Option<serde_json::Value>>,
    /// VisualAuthoringCore `conversionSourceContext`: original `(visualType, projections)`
    /// before the first type conversion, keyed by `visual_id`. Cleared on field edits.
    conversion_sources: Mutex<HashMap<u64, (String, Vec<pbi_model::Projection>)>>,
    /// Per-document Formula Firewall / data source privacy levels.
    privacy: Mutex<PrivacyState>,
}

/// Per-document Formula Firewall global mode and data source privacy levels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PrivacyState {
    pub global_mode: String,
    pub levels: BTreeMap<String, String>,
}

impl Default for PrivacyState {
    fn default() -> Self {
        Self {
            global_mode: "usePackage".to_owned(),
            levels: BTreeMap::new(),
        }
    }
}

/// Where a document's edits are journaled.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
enum JournalState {
    /// No journal yet: the first journaled edit starts one.
    #[default]
    None,
    /// Edits append to journal `id`, which holds `depth` undo/redo steps.
    Active { id: String, depth: JournalDepth },
    /// A journal is being replayed into the document: nothing is written.
    Replaying,
    /// It has edits no journal holds (made while recovery was off, or a
    /// replay that stopped early): a journal of later edits alone would not
    /// replay, so nothing is journaled until a save or reload.
    Untracked,
}

impl fmt::Debug for DocEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DocEntry")
            .field("id", &self.id)
            .field("path", &self.path())
            .field("generation", &self.generation())
            .finish_non_exhaustive()
    }
}

impl DocEntry {
    /// The document id (`d1`, `d2`, …).
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The path the document was opened from or last saved as (after the
    /// path policy).
    #[must_use]
    pub fn path(&self) -> PathBuf {
        self.location
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .0
            .clone()
    }

    /// The path as the caller gave it.
    #[must_use]
    pub fn shown_path(&self) -> String {
        self.location
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .1
            .clone()
    }

    /// Moves the document to `path` (after a Save As).
    pub(crate) fn relocate(&self, path: PathBuf, shown_path: String) {
        *self
            .location
            .write()
            .unwrap_or_else(PoisonError::into_inner) = (path, shown_path);
    }

    /// The data session.
    #[must_use]
    pub fn session(&self) -> &Session {
        &self.session
    }

    /// How it was opened.
    #[must_use]
    pub fn options(&self) -> &DocOptions {
        &self.options
    }

    /// Data generation: changes after every refresh, CSV load or derived
    /// column change.
    #[must_use]
    pub fn generation(&self) -> u64 {
        self.generation.load(Ordering::Relaxed)
    }

    pub(crate) fn bump_generation(&self) {
        self.generation.fetch_add(1, Ordering::Relaxed);
    }

    /// The lock that orders mutating commands of this document.
    #[must_use]
    pub fn op_lock(&self) -> Arc<tokio::sync::Mutex<()>> {
        Arc::clone(&self.op_lock)
    }

    /// The id of the recovery journal of its unsaved edits, if any.
    #[must_use]
    pub fn recovery_id(&self) -> Option<String> {
        match &*lock(&self.journal) {
            JournalState::Active { id, .. } => Some(id.clone()),
            JournalState::None | JournalState::Replaying | JournalState::Untracked => None,
        }
    }

    pub(crate) fn set_journal_params(&self, params: serde_json::Value) {
        *lock(&self.journal_params) = Some(params);
    }

    pub(crate) fn take_journal_params(&self) -> Option<serde_json::Value> {
        lock(&self.journal_params).take()
    }

    pub(crate) fn conversion_source(
        &self,
        visual_id: u64,
    ) -> Option<(String, Vec<pbi_model::Projection>)> {
        lock(&self.conversion_sources).get(&visual_id).cloned()
    }

    pub(crate) fn set_conversion_source(
        &self,
        visual_id: u64,
        visual_type: String,
        projections: Vec<pbi_model::Projection>,
    ) {
        lock(&self.conversion_sources).insert(visual_id, (visual_type, projections));
    }

    pub(crate) fn clear_conversion_source(&self, visual_id: u64) {
        lock(&self.conversion_sources).remove(&visual_id);
    }

    pub(crate) fn privacy_state(&self) -> PrivacyState {
        lock(&self.privacy).clone()
    }

    pub(crate) fn set_privacy_global_mode(&self, mode: String) {
        lock(&self.privacy).global_mode = mode;
    }

    pub(crate) fn set_privacy_level(&self, source_key: String, level: String) {
        lock(&self.privacy).levels.insert(source_key, level);
    }

    /// The `doc.open` parameters that reopen the document (absolute paths).
    fn open_params(&self) -> serde_json::Value {
        let absolute = |p: &Path| {
            std::path::absolute(p)
                .unwrap_or_else(|_| p.to_path_buf())
                .to_string_lossy()
                .into_owned()
        };
        let o = &self.options;
        let mut params = serde_json::json!({
            "path": absolute(&self.path()),
            "source": crate::commands::workspace::source_name(o.source),
            "loadPbixSchema": o.load_pbix_schema,
            "includeSystemTables": o.include_system_tables,
            "autoRefresh": o.auto_refresh,
        });
        if let Some(map) = &o.blob_map {
            params["blobMap"] = absolute(map).into();
        }
        if let Some(now) = &o.now {
            params["now"] = now.clone().into();
        }
        params
    }

    /// Journals `command` (it changed the revision; the document had unsaved
    /// edits before it when `dirty_before`) to `store`, starting the journal
    /// on the first edit of a saved document. Failures are logged, never
    /// returned: a journal must not make an edit fail.
    pub(crate) fn journal_edit(
        &self,
        store: &RecoveryStore,
        command: &str,
        params: serde_json::Value,
        dirty_before: bool,
    ) {
        let mut state = lock(&self.journal);
        let depth = match &*state {
            JournalState::Replaying | JournalState::Untracked => return,
            JournalState::None if dirty_before => {
                *state = JournalState::Untracked;
                return;
            }
            JournalState::None => JournalDepth::default(),
            JournalState::Active { depth, .. } => *depth,
        };
        let Some(depth) = depth.after(command) else {
            // It undid an edit made before the journal: drop the journal, which
            // can no longer be replayed.
            Self::untrack(&mut state, store);
            return;
        };
        let history = self.session.document_history();
        let entry = JournalEntry {
            command: command.to_owned(),
            params,
            revision: history.revision,
            label: history.undo_label,
        };
        let id = match &*state {
            JournalState::Active { id, .. } => id.clone(),
            _ => {
                let open = self.open_params();
                let header = JournalHeader {
                    format: JOURNAL_FORMAT.to_owned(),
                    format_version: JOURNAL_VERSION,
                    path: open["path"].as_str().unwrap_or_default().to_owned(),
                    open,
                    created: crate::recovery::rfc3339(chrono::Utc::now()),
                    dashcraft_version: env!("CARGO_PKG_VERSION").to_owned(),
                };
                match store.create(&header) {
                    Ok(id) => id,
                    Err(e) => {
                        tracing::warn!(
                            "cannot start a recovery journal in {}: {e}",
                            store.dir().display()
                        );
                        *state = JournalState::Untracked;
                        return;
                    }
                }
            }
        };
        let written = store.append(&id, &entry);
        *state = JournalState::Active { id, depth };
        if let Err(e) = written {
            tracing::warn!("cannot write a recovery journal: {e}");
            Self::untrack(&mut state, store);
        }
    }

    /// Deletes the journal, if any, and stops journaling until a save.
    fn untrack(state: &mut JournalState, store: &RecoveryStore) {
        if let JournalState::Active { id, .. } = std::mem::replace(state, JournalState::Untracked)
            && let Err(e) = store.discard(&id)
        {
            tracing::warn!("cannot delete the recovery journal {id}: {}", e.message);
        }
    }

    /// Deletes the recovery journal (after a save, reload or close).
    pub(crate) fn end_journal(&self, store: &RecoveryStore) {
        let mut state = lock(&self.journal);
        if let JournalState::Active { id, .. } = std::mem::take(&mut *state)
            && let Err(e) = store.discard(&id)
        {
            tracing::warn!("cannot delete the recovery journal {id}: {}", e.message);
        }
    }

    /// Stops journaling while a journal is replayed into the document.
    pub(crate) fn begin_replay(&self) {
        *lock(&self.journal) = JournalState::Replaying;
    }

    /// Ends a replay: later edits append to `journal` (`None`: nothing is
    /// journaled until a save).
    pub(crate) fn end_replay(&self, journal: Option<(String, JournalDepth)>) {
        *lock(&self.journal) = journal.map_or(JournalState::Untracked, |(id, depth)| {
            JournalState::Active { id, depth }
        });
    }

    /// `true` once data was loaded.
    pub async fn is_loaded(&self) -> bool {
        *self.loaded.lock().await
    }

    /// Marks the data as loaded (after a CSV load).
    pub(crate) async fn mark_loaded(&self) {
        *self.loaded.lock().await = true;
        self.bump_generation();
    }

    /// Rereads the document from its path ([`Session::reload`]): its data,
    /// canvas state and edit history are dropped. Returns the new revision
    /// and whether data had been loaded.
    ///
    /// # Errors
    /// `cancelled`, or the reader's error (nothing changed).
    pub(crate) async fn reload(&self, ctx: &Ctx) -> Result<(u64, bool), pbi_session::SessionError> {
        let mut loaded = tokio::select! {
            biased;
            () = ctx.cancel_token().cancelled() => return Err(pbi_session::SessionError::Cancelled),
            guard = self.loaded.lock() => guard,
        };
        let revision = self.session.reload(self.path()).await?;
        let was_loaded = std::mem::replace(&mut *loaded, false);
        self.bump_generation();
        self.canvas.reset();
        Ok((revision, was_loaded))
    }

    /// Refreshes the document once if it has a model, was never loaded and
    /// was opened with `autoRefresh`. Returns the refresh report when it
    /// refreshed.
    ///
    /// # Errors
    /// `cancelled`, or a refresh that fails as a whole.
    pub async fn ensure_loaded(&self, ctx: &Ctx) -> Result<Option<RefreshReport>, OpError> {
        if !self.session.has_model() || !self.options.auto_refresh {
            return Ok(None);
        }
        let mut loaded = tokio::select! {
            biased;
            () = ctx.cancel_token().cancelled() => return Err(OpError::cancelled()),
            guard = self.loaded.lock() => guard,
        };
        if *loaded {
            return Ok(None);
        }
        ctx.progress(
            format!("loading the data of {} (first use)", self.id),
            Some(0.0),
        );
        let report = self
            .refresh_unlocked(
                None,
                self.options.source,
                pbi_session::RefreshMode::SchemaAndData,
                ctx,
            )
            .await?;
        *loaded = true;
        Ok(Some(report))
    }

    /// Refreshes `tables` (all when `None`) from `source`, reporting
    /// progress to `ctx`.
    ///
    /// # Errors
    /// `cancelled`, `notFound` without a cache for `cache`, `internal`.
    pub async fn refresh(
        &self,
        tables: Option<Vec<String>>,
        source: RefreshSource,
        ctx: &Ctx,
    ) -> Result<RefreshReport, OpError> {
        self.refresh_with_mode(tables, source, pbi_session::RefreshMode::SchemaAndData, ctx)
            .await
    }

    /// Runs a refresh with an explicit [`RefreshMode`](pbi_session::RefreshMode).
    pub async fn refresh_with_mode(
        &self,
        tables: Option<Vec<String>>,
        source: RefreshSource,
        mode: pbi_session::RefreshMode,
        ctx: &Ctx,
    ) -> Result<RefreshReport, OpError> {
        let mut loaded = tokio::select! {
            biased;
            () = ctx.cancel_token().cancelled() => return Err(OpError::cancelled()),
            guard = self.loaded.lock() => guard,
        };
        let report = self.refresh_unlocked(tables, source, mode, ctx).await?;
        *loaded = true;
        Ok(report)
    }

    async fn refresh_unlocked(
        &self,
        tables: Option<Vec<String>>,
        source: RefreshSource,
        mode: pbi_session::RefreshMode,
        ctx: &Ctx,
    ) -> Result<RefreshReport, OpError> {
        let total = Arc::new(AtomicUsize::new(0));
        let done = Arc::new(AtomicUsize::new(0));
        let progress_ctx = ctx.clone();
        let options = RefreshOptions {
            tables,
            cancel: ctx.cancel_token().child_token(),
            source,
            mode,
            ..RefreshOptions::default()
        }
        .with_progress(move |event| {
            let (message, fraction) = match &event {
                RefreshEvent::Started { tables } => {
                    total.store(tables.len(), Ordering::Relaxed);
                    (format!("refreshing {} table(s)", tables.len()), Some(0.0))
                }
                RefreshEvent::TableStarted { name, .. } => (format!("{name}: loading"), None),
                RefreshEvent::TableFinished { table } => {
                    let n = done.fetch_add(1, Ordering::Relaxed) + 1;
                    let t = total.load(Ordering::Relaxed).max(1);
                    #[allow(clippy::cast_precision_loss)]
                    let f = n as f64 / t as f64;
                    (
                        format!(
                            "{}: {} rows in {} ms",
                            table.name, table.rows, table.duration_ms
                        ),
                        Some(f.min(0.99)),
                    )
                }
                RefreshEvent::ColumnStarted { table, column } => {
                    (format!("{table}[{column}]: computing"), None)
                }
                RefreshEvent::ColumnFinished { table, column } => (
                    format!("{table}[{}]: {} ms", column.name, column.duration_ms),
                    None,
                ),
                RefreshEvent::Finished { duration_ms, .. } => {
                    (format!("refresh finished in {duration_ms} ms"), Some(1.0))
                }
            };
            progress_ctx.progress_with(message, fraction, serde_json::to_value(&event).ok());
        });
        let report = self.session.refresh(options).await?;
        self.bump_generation();
        Ok(report)
    }
}

/// Adjusts the [`SessionOptions`] of `doc.open` runs without an explicit
/// `blobMap` (see [`Workspace::set_open_hook`]).
pub type OpenHook = Arc<dyn Fn(&mut SessionOptions) + Send + Sync>;

/// The open documents and workspace settings. `Send + Sync`; share it in an
/// `Arc` between concurrent command runs.
pub struct Workspace {
    docs: Mutex<BTreeMap<u64, Arc<DocEntry>>>,
    next_id: AtomicU64,
    settings: RwLock<WorkspaceSettings>,
    policy: PathPolicy,
    max_documents: usize,
    open_hook: RwLock<Option<OpenHook>>,
    recovery: RwLock<Option<RecoveryStore>>,
    clipboard: Mutex<Option<ClipboardPayload>>,
    recent_sources: Mutex<Vec<RecentSourceEntry>>,
}

/// Maximum number of entries kept in the recent data sources list.
pub const MAX_RECENT_SOURCES: usize = 15;
/// Maximum UTF-16 code units for a recent source title before appending `...`.
pub const MAX_RECENT_TITLE_UTF16: usize = 100;
/// Maximum UTF-16 code units for a recent source tooltip before appending `...`.
pub const MAX_RECENT_TOOLTIP_UTF16: usize = 512;

/// Truncates `text` to at most `max_utf16` UTF-16 code units, appending `"..."` if truncated.
#[must_use]
pub fn truncate_utf16(text: &str, max_utf16: usize) -> String {
    let mut units = 0usize;
    let mut cut = None;
    for (idx, ch) in text.char_indices() {
        let next = units + ch.len_utf16();
        if next > max_utf16 {
            cut = Some(idx);
            break;
        }
        units = next;
    }
    match cut {
        Some(idx) => format!("{}...", text.get(..idx).unwrap_or_default()),
        None => text.to_owned(),
    }
}

/// One persisted recent data source entry (`Home → Recent sources`).
#[derive(
    Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema,
)]
#[serde(rename_all = "camelCase")]
pub struct RecentSourceEntry {
    pub id: String,
    pub kind: String,
    pub path: String,
    pub title: String,
    pub tooltip: String,
    pub last_used_rfc3339: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<String>,
}

/// `PathPolicy`-backed [`pbi_session::LocalFileResolver`] for `File.Contents` / `Folder.Files`.
#[derive(Debug, Clone)]
pub struct PathPolicyLocalResolver {
    policy: PathPolicy,
}

impl PathPolicyLocalResolver {
    #[must_use]
    pub fn new(policy: PathPolicy) -> Self {
        Self { policy }
    }
}

impl pbi_session::LocalFileResolver for PathPolicyLocalResolver {
    fn read_file(&self, path: &str, max_bytes: u64) -> Result<Vec<u8>, pbi_session::MError> {
        use std::io::Read as _;
        let checked = self
            .policy
            .check_read(Path::new(path))
            .map_err(|e| pbi_session::MError::expression(format!("Access denied: {e}")))?;
        let mut f = std::fs::File::open(&checked)
            .map_err(|e| pbi_session::MError::expression(format!("Cannot open '{path}': {e}")))?;
        let meta = f
            .metadata()
            .map_err(|e| pbi_session::MError::expression(format!("Cannot stat '{path}': {e}")))?;
        if meta.len() > max_bytes {
            return Err(pbi_session::MError::limit(
                pbi_session::LimitKind::Bytes,
                max_bytes,
            ));
        }
        let mut buf = Vec::with_capacity(usize::try_from(meta.len()).unwrap_or(0));
        let mut limited = (&mut f).take(max_bytes + 1);
        limited
            .read_to_end(&mut buf)
            .map_err(|e| pbi_session::MError::expression(format!("Cannot read '{path}': {e}")))?;
        if u64::try_from(buf.len()).unwrap_or(u64::MAX) > max_bytes {
            return Err(pbi_session::MError::limit(
                pbi_session::LimitKind::Bytes,
                max_bytes,
            ));
        }
        Ok(buf)
    }

    fn list_folder(
        &self,
        path: &str,
        recursive: bool,
    ) -> Result<Vec<pbi_session::LocalFileEntry>, pbi_session::MError> {
        let checked = self
            .policy
            .check_read(Path::new(path))
            .map_err(|e| pbi_session::MError::expression(format!("Access denied: {e}")))?;
        let mut entries = Vec::new();
        let mut stack = vec![checked];
        const MAX_ENTRIES: usize = 10_000;
        while let Some(dir) = stack.pop() {
            let rd = std::fs::read_dir(&dir).map_err(|e| {
                pbi_session::MError::expression(format!("Cannot list '{}': {e}", dir.display()))
            })?;
            for item in rd {
                let item = match item {
                    Ok(i) => i,
                    Err(_) => continue,
                };
                let p = item.path();
                let Ok(meta) = item.metadata() else { continue };
                if meta.is_dir() {
                    if recursive && entries.len() < MAX_ENTRIES {
                        stack.push(p);
                    }
                    continue;
                }
                if entries.len() >= MAX_ENTRIES {
                    break;
                }
                let name = item.file_name().to_string_lossy().into_owned();
                let extension = p
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| format!(".{e}"))
                    .unwrap_or_default();
                let folder_path = p
                    .parent()
                    .map(|par| format!("{}{}", par.display(), std::path::MAIN_SEPARATOR))
                    .unwrap_or_default();
                let modified = meta
                    .modified()
                    .ok()
                    .map(chrono::DateTime::<chrono::Utc>::from);
                let created = meta
                    .created()
                    .ok()
                    .map(chrono::DateTime::<chrono::Utc>::from);
                let accessed = meta
                    .accessed()
                    .ok()
                    .map(chrono::DateTime::<chrono::Utc>::from);
                let hidden = name.starts_with('.');
                entries.push(pbi_session::LocalFileEntry {
                    name,
                    extension,
                    folder_path,
                    full_path: p.to_string_lossy().into_owned(),
                    date_accessed: accessed,
                    date_modified: modified,
                    date_created: created,
                    size: Some(meta.len()),
                    hidden,
                });
            }
        }
        entries.sort_by(|a, b| a.full_path.cmp(&b.full_path));
        Ok(entries)
    }

    fn open_file(&self, path: &str) -> Result<std::fs::File, pbi_session::MError> {
        let checked = self
            .policy
            .check_read(Path::new(path))
            .map_err(|e| pbi_session::MError::expression(format!("Access denied: {e}")))?;
        std::fs::File::open(&checked)
            .map_err(|e| pbi_session::MError::expression(format!("Cannot open '{path}': {e}")))
    }
}

impl fmt::Debug for Workspace {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Workspace")
            .field("documents", &lock(&self.docs).len())
            .field("policy", &self.policy)
            .finish_non_exhaustive()
    }
}

impl Default for Workspace {
    fn default() -> Self {
        Self::new()
    }
}

impl Workspace {
    /// An empty workspace with an unrestricted path policy (CLI default).
    #[must_use]
    pub fn new() -> Self {
        Self::with_policy(PathPolicy::unrestricted())
    }

    /// An empty workspace with `policy`.
    #[must_use]
    pub fn with_policy(policy: PathPolicy) -> Self {
        Self {
            docs: Mutex::new(BTreeMap::new()),
            next_id: AtomicU64::new(1),
            settings: RwLock::new(WorkspaceSettings::default()),
            policy,
            max_documents: DEFAULT_MAX_DOCUMENTS,
            open_hook: RwLock::new(None),
            recovery: RwLock::new(None),
            clipboard: Mutex::new(None),
            recent_sources: Mutex::new(Vec::new()),
        }
    }

    /// Lists up to [`MAX_RECENT_SOURCES`] recent data sources (most recent first).
    #[must_use]
    pub fn recent_sources(&self) -> Vec<RecentSourceEntry> {
        lock(&self.recent_sources).clone()
    }

    /// Records a data source in the recent sources list (deduped by id, max 15, truncated).
    pub fn record_recent_source(
        &self,
        kind: &str,
        path: &str,
        title: &str,
        tooltip: &str,
        item: Option<String>,
    ) -> RecentSourceEntry {
        let id = match &item {
            Some(i) => format!("{kind}::{path}::{i}"),
            None => format!("{kind}::{path}"),
        };
        let entry = RecentSourceEntry {
            id: id.clone(),
            kind: kind.to_owned(),
            path: path.to_owned(),
            title: truncate_utf16(title, MAX_RECENT_TITLE_UTF16),
            tooltip: truncate_utf16(tooltip, MAX_RECENT_TOOLTIP_UTF16),
            last_used_rfc3339: chrono::Utc::now().to_rfc3339(),
            item,
        };
        let mut list = lock(&self.recent_sources);
        list.retain(|e| e.id != id);
        list.insert(0, entry.clone());
        list.truncate(MAX_RECENT_SOURCES);
        entry
    }

    /// Removes one recent source by `id`.
    pub fn remove_recent_source(&self, id: &str) -> bool {
        let mut list = lock(&self.recent_sources);
        let before = list.len();
        list.retain(|e| e.id != id);
        list.len() < before
    }

    /// Clears all recent sources.
    pub fn clear_recent_sources(&self) {
        lock(&self.recent_sources).clear();
    }

    /// Current structured visual clipboard payload, if any.
    #[must_use]
    pub fn clipboard(&self) -> Option<ClipboardPayload> {
        lock(&self.clipboard).clone()
    }

    /// Replaces the structured visual clipboard payload.
    pub fn set_clipboard(&self, payload: Option<ClipboardPayload>) {
        *lock(&self.clipboard) = payload;
    }

    /// Mutates the structured visual clipboard payload under its lock.
    pub(crate) fn with_clipboard_mut<R>(
        &self,
        f: impl FnOnce(&mut Option<ClipboardPayload>) -> R,
    ) -> R {
        f(&mut lock(&self.clipboard))
    }

    /// Caps the number of open documents.
    #[must_use]
    pub fn with_max_documents(mut self, max: usize) -> Self {
        self.max_documents = max.max(1);
        self
    }

    /// The path policy every command applies.
    #[must_use]
    pub fn policy(&self) -> &PathPolicy {
        &self.policy
    }

    /// A copy of the settings.
    #[must_use]
    pub fn settings(&self) -> WorkspaceSettings {
        self.settings
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Sets the default blob map (checked by the path policy).
    ///
    /// # Errors
    /// `pathDenied` outside the read roots.
    pub fn set_default_blob_map(&self, path: Option<&Path>) -> Result<(), OpError> {
        let checked = path.map(|p| self.policy.check_blob_map(p)).transpose()?;
        self.settings
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .blob_map = checked;
        Ok(())
    }

    /// Lets the host adjust the session options of every `doc.open` that
    /// gets no `blobMap`, after the command set its own: the desktop app
    /// installs its switchable blob resolver this way, so changing the blob
    /// map applies to the next refresh without reopening the document. The
    /// host is trusted: what the hook installs is not checked by the
    /// [`PathPolicy`] (restricted hosts such as agents should not set one).
    pub fn set_open_hook(&self, hook: Option<OpenHook>) {
        *self
            .open_hook
            .write()
            .unwrap_or_else(PoisonError::into_inner) = hook;
    }

    /// Turns recovery journals on (`Some`: unsaved edits are journaled to
    /// the store, see [`crate::recovery`]) or off (the default; ADR-0013 §5).
    /// Turning it off, or moving it, deletes the journals of open documents;
    /// a document with unsaved edits is journaled again after its next save.
    pub fn set_recovery(&self, store: Option<RecoveryStore>) {
        let previous = std::mem::replace(
            &mut *self
                .recovery
                .write()
                .unwrap_or_else(PoisonError::into_inner),
            store.clone(),
        );
        if let Some(previous) = previous.filter(|p| Some(p) != store.as_ref()) {
            for doc in self.documents() {
                doc.end_journal(&previous);
            }
        }
    }

    /// The recovery store, when recovery is on.
    #[must_use]
    pub fn recovery(&self) -> Option<RecoveryStore> {
        self.recovery
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Applies the [open hook](Self::set_open_hook), if any.
    pub(crate) fn apply_open_hook(&self, options: &mut SessionOptions) {
        let hook = self
            .open_hook
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some(hook) = hook {
            hook(options);
        }
    }

    /// Adds an opened session as a new document.
    ///
    /// # Errors
    /// `busy` when the workspace is full.
    pub fn insert(
        &self,
        session: Session,
        path: PathBuf,
        shown_path: String,
        options: DocOptions,
    ) -> Result<Arc<DocEntry>, OpError> {
        let mut docs = lock(&self.docs);
        if docs.len() >= self.max_documents {
            return Err(OpError::busy(format!(
                "{} documents are open (the maximum); close one with doc.close",
                docs.len()
            )));
        }
        let n = self.next_id.fetch_add(1, Ordering::Relaxed);
        let entry = Arc::new(DocEntry {
            id: format!("d{n}"),
            location: RwLock::new((path, shown_path)),
            session,
            options,
            generation: AtomicU64::new(0),
            loaded: tokio::sync::Mutex::new(false),
            op_lock: Arc::new(tokio::sync::Mutex::new(())),
            canvas: CanvasStore::default(),
            journal: Mutex::new(JournalState::None),
            journal_params: Mutex::new(None),
            conversion_sources: Mutex::new(HashMap::new()),
            privacy: Mutex::new(PrivacyState::default()),
        });
        docs.insert(n, Arc::clone(&entry));
        Ok(entry)
    }

    fn key(id: &str) -> Option<u64> {
        id.trim().strip_prefix('d')?.parse().ok()
    }

    /// The document `id`, if open.
    #[must_use]
    pub fn find(&self, id: &str) -> Option<Arc<DocEntry>> {
        let key = Self::key(id)?;
        lock(&self.docs).get(&key).cloned()
    }

    /// The document `id`.
    ///
    /// # Errors
    /// `noDocument` (listing the open documents).
    pub fn get(&self, id: &str) -> Result<Arc<DocEntry>, OpError> {
        self.find(id).ok_or_else(|| {
            let open: Vec<String> = lock(&self.docs).values().map(|d| d.id.clone()).collect();
            OpError::no_document(format!(
                "no open document '{id}'{}",
                if open.is_empty() {
                    "; open one with doc.open".to_owned()
                } else {
                    format!("; open documents: {}", open.join(", "))
                }
            ))
        })
    }

    /// Removes the document `id`; its running canvas renders are cancelled.
    #[must_use]
    pub fn remove(&self, id: &str) -> Option<Arc<DocEntry>> {
        let key = Self::key(id)?;
        let entry = lock(&self.docs).remove(&key);
        if let Some(e) = &entry {
            e.canvas.cancel_all();
        }
        entry
    }

    /// The open documents, in opening order.
    #[must_use]
    pub fn documents(&self) -> Vec<Arc<DocEntry>> {
        lock(&self.docs).values().cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workspace_is_send_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<Workspace>();
        assert_send_sync::<DocEntry>();
    }

    #[test]
    fn doc_ids_parse() {
        assert_eq!(Workspace::key("d12"), Some(12));
        assert_eq!(Workspace::key("x1"), None);
        assert_eq!(Workspace::key("d"), None);
        let ws = Workspace::new();
        let err = ws.get("d1").err().map(|e| e.code);
        assert_eq!(err, Some(crate::OpErrorCode::NoDocument));
    }
}
