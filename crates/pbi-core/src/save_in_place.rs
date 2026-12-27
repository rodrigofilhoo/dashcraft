//! In-place save of a PBIP project (M6; ADR-0013, ADR-0014).
//!
//! [`save_in_place`] writes the edits of a document back into the PBIP
//! project folder it was opened from:
//!
//! - **Only what changed.** The project is serialized twice with
//!   [`pbip_files`](crate::pbip_files): as it was opened or last saved (the
//!   baseline) and as it is now. Only files whose bytes differ are written,
//!   and files the baseline produced that the current state no longer does
//!   (the `.tmdl` file of a renamed table) are deleted. Files DashCraft does
//!   not produce (`.pbi/` settings and caches, unknown files) are never
//!   touched.
//! - **Report references follow renames.** Net table, column and measure
//!   renames (matched by object id; for objects deleted since, read from
//!   the report fields that still name them) are applied to the PBIR files
//!   (`report.json`, `page.json`, `visual.json` and other JSON files under
//!   `definition/`, such as bookmarks), and moved or resized visuals get
//!   their `position` patched. Report-level measures
//!   (`reportExtensions.json`) get their tables, measure references and
//!   DAX (rewritten by the rename) written back. Report changes that cannot
//!   be written yet (a legacy `report.json` layout, whose report-level
//!   measures are not read) are refused, never dropped.
//! - **External changes are conflicts.** A [`ProjectFingerprint`] of the
//!   project files is taken at open and updated by every save; if the files
//!   changed on disk since, the save is refused with the changed paths
//!   ([`CoreError::Conflict`]) unless `overwrite` is set. With `overwrite`,
//!   files DashCraft writes get the document's version; files it does not
//!   know are left alone.
//! - **Atomic files.** Each file is written to a temporary file in its
//!   folder and renamed into place. A failure part-way returns
//!   [`CoreError::PartialSave`] with the files already written; the next
//!   save writes the rest.
//!
//! [`save_as_project`] writes an edited document from any readable source
//! (PBIP, PBIX, PBIT, `model.bim`, …) as a new PBIP project and reads it
//! back as the baseline of later in-place saves; [`edited_document`] is the
//! edited document both saves (and the exports) write.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs::{self, File};
use std::hash::{DefaultHasher, Hasher};
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use pbi_model::{
    Document, FieldExpr, Filter, Model, ObjectId, Position, Rename, Report, SourceFormat, Visual,
    names_eq,
};
use pbi_pbir::pbir::VisualInteractionJson;
use pbi_pbir::{
    JsonStyle, PbirFile, PbirFileKind, PbirReport, PbirVisual, ReportExtensionsJson,
    mobile_to_pbir, visual_to_pbir,
};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Number, Value};
use walkdir::WalkDir;

use crate::error::CoreError;
use crate::reader::{ModelSource, OpenOptions, OpenedDocument, ReportSource};
use crate::save::{PbipOutput, pbip_output};

/// Most files a fingerprint tracks.
const MAX_FILES: usize = 100_000;
/// Most bytes a fingerprint reads.
const MAX_BYTES: u64 = 4 << 30;
/// Folders never tracked or written: Desktop's local settings and caches,
/// version control.
const IGNORED_DIRS: &[&str] = &[".pbi", ".git", "node_modules"];
/// Project structure files an in-place save never creates (they are
/// generated with random ids when missing).
const STRUCTURE_FILES: &[&str] = &[
    ".platform",
    "definition.pbism",
    "definition.pbir",
    "diagramLayout.json",
];

/// How a project file changed on disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ChangeKind {
    Added,
    Modified,
    Removed,
}

/// A project file that changed on disk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileChange {
    /// Path relative to the project folder (`/`-separated).
    pub path: String,
    pub change: ChangeKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FileStamp {
    len: u64,
    hash: u64,
}

/// Length and content hash of every file of a PBIP project (the `.pbip`
/// file, `.gitignore` and the model and report folders, without `.pbi/`),
/// to detect changes made by other programs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProjectFingerprint {
    /// Comparison key (lowercase on case-insensitive file systems) →
    /// (path as found, stamp).
    files: BTreeMap<String, (String, FileStamp)>,
}

impl ProjectFingerprint {
    /// Scans the project `doc` was opened from.
    ///
    /// # Errors
    /// [`CoreError::Save`] if `doc` is not a PBIP project opened from a
    /// folder, or has too many files; [`CoreError::Io`] on read failures.
    pub fn scan(doc: &OpenedDocument) -> Result<Self, CoreError> {
        Project::of(doc)?.scan()
    }

    /// Number of files tracked.
    #[must_use]
    pub fn len(&self) -> usize {
        self.files.len()
    }

    /// `true` if no file is tracked.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// The files that differ between `self` and `newer`, by path.
    #[must_use]
    pub fn changes(&self, newer: &Self) -> Vec<FileChange> {
        let mut out = Vec::new();
        for (key, (path, stamp)) in &self.files {
            match newer.files.get(key) {
                None => out.push(FileChange {
                    path: path.clone(),
                    change: ChangeKind::Removed,
                }),
                Some((_, now)) if now != stamp => out.push(FileChange {
                    path: path.clone(),
                    change: ChangeKind::Modified,
                }),
                Some(_) => {}
            }
        }
        for (key, (path, _)) in &newer.files {
            if !self.files.contains_key(key) {
                out.push(FileChange {
                    path: path.clone(),
                    change: ChangeKind::Added,
                });
            }
        }
        out.sort_by(|a, b| a.path.cmp(&b.path));
        out
    }

    fn record(&mut self, path: &str, bytes: &[u8]) {
        if let Ok(stamp) = stamp(bytes, &mut [0u8; 8 * 1024]) {
            self.files.insert(key(path), (path.to_owned(), stamp));
        }
    }

    fn forget(&mut self, path: &str) {
        self.files.remove(&key(path));
    }
}

fn key(path: &str) -> String {
    if cfg!(any(windows, target_os = "macos")) {
        path.to_lowercase()
    } else {
        path.to_owned()
    }
}

fn stamp(mut reader: impl Read, buf: &mut [u8]) -> io::Result<FileStamp> {
    let mut hasher = DefaultHasher::new();
    let mut len = 0u64;
    loop {
        let n = reader.read(buf)?;
        if n == 0 {
            break;
        }
        let chunk = buf.get(..n).unwrap_or_default();
        hasher.write(chunk);
        len = len.saturating_add(n as u64);
    }
    hasher.write_u64(len);
    Ok(FileStamp {
        len,
        hash: hasher.finish(),
    })
}

/// Stamps `files` (absolute path, relative path), in order. Opening files
/// dominates (an antivirus scans each one on Windows), so larger projects
/// are read on a few threads.
fn stamp_files(files: &[(PathBuf, String)]) -> Result<Vec<FileStamp>, CoreError> {
    const MIN_FILES_PER_THREAD: usize = 16;
    fn stamp_all(files: &[(PathBuf, String)]) -> Result<Vec<FileStamp>, CoreError> {
        let mut buf = vec![0u8; 64 * 1024];
        files
            .iter()
            .map(|(abs, _)| {
                let file = File::open(abs).map_err(|e| CoreError::io(abs, e))?;
                stamp(file, &mut buf).map_err(|e| CoreError::io(abs, e))
            })
            .collect()
    }
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(8));
    let per_thread = files.len().div_ceil(threads).max(MIN_FILES_PER_THREAD);
    if files.len() <= per_thread {
        return stamp_all(files);
    }
    std::thread::scope(|scope| {
        let handles: Vec<_> = files
            .chunks(per_thread)
            .map(|chunk| scope.spawn(move || stamp_all(chunk)))
            .collect();
        let mut out = Vec::with_capacity(files.len());
        for handle in handles {
            let stamps = handle
                .join()
                .map_err(|_| CoreError::Save("the project scan stopped unexpectedly".into()))??;
            out.extend(stamps);
        }
        Ok(out)
    })
}

/// The result of [`save_in_place`].
#[derive(Debug)]
pub struct SaveOutcome {
    /// Files written, relative to the project folder.
    pub written: Vec<String>,
    /// Files deleted (e.g. the `.tmdl` file of a renamed table).
    pub deleted: Vec<String>,
    /// External changes found before the save (and overwritten or kept,
    /// since the save had `overwrite`).
    pub overwritten: Vec<FileChange>,
    /// The saved state: the baseline of the next save.
    pub saved: OpenedDocument,
}

/// Saves `current` (an edited state of `baseline.document`) into the PBIP
/// project `baseline` was opened from. `fingerprint` is the project's
/// fingerprint at open or after the last save; it is updated to the state
/// after this save (also when the save fails part-way).
///
/// # Errors
/// - [`CoreError::Conflict`] when project files changed on disk since the
///   fingerprint and `overwrite` is not set (nothing is written);
/// - [`CoreError::Save`] when `baseline` is not a PBIP project opened from
///   a folder, or the edits contain report changes that cannot be written
///   in place yet (nothing is written);
/// - [`CoreError::PartialSave`] when a write or delete failed part-way;
/// - [`CoreError::Io`] when the project cannot be scanned.
pub fn save_in_place(
    baseline: &OpenedDocument,
    fingerprint: &mut ProjectFingerprint,
    current: &Document,
    overwrite: bool,
) -> Result<SaveOutcome, CoreError> {
    let project = Project::of(baseline)?;
    let now = project.scan()?;
    let changes = fingerprint.changes(&now);
    if !changes.is_empty() && !overwrite {
        return Err(CoreError::Conflict { changes });
    }

    let mut synced = edited_document(baseline, current)?;
    let before = pbip_output(baseline)?;
    let after = pbip_output(&synced)?;
    check_layout(&before)?;
    check_layout(&after)?;
    let plan = Plan::new(baseline, &before, &after, &changes, overwrite);

    let mut next = now;
    let mut written = Vec::new();
    let mut deleted = Vec::new();
    let result = (|| {
        for path in &plan.early_deletes {
            project.delete(path)?;
            next.forget(path);
            deleted.push(path.clone());
        }
        for (path, bytes) in &plan.writes {
            let abs = project.path(path)?;
            let same = fs::read(&abs).is_ok_and(|disk| disk == *bytes);
            if !same {
                write_atomic(&abs, bytes).map_err(|e| (path.clone(), e.to_string()))?;
                written.push(path.clone());
            }
            next.record(path, bytes);
        }
        for path in &plan.late_deletes {
            if project.delete(path)? {
                deleted.push(path.clone());
            }
            next.forget(path);
        }
        Ok::<(), (String, String)>(())
    })();
    *fingerprint = next;
    if let Err((failed, message)) = result {
        return Err(CoreError::PartialSave {
            written,
            deleted,
            failed,
            message,
        });
    }
    refresh_sources(&mut synced, &after);
    Ok(SaveOutcome {
        written,
        deleted,
        overwritten: changes,
        saved: synced,
    })
}

/// `baseline` (a document as opened or last saved) with the model and
/// reports of `current` (an edited state of `baseline.document`), its PBIR
/// and legacy report sources updated to match: net table, column and measure
/// renames applied, moved or resized visuals patched, formatting (`objects`,
/// `container_objects`), filter definitions, visual additions/deletions and
/// `visualInteractions` synced. This is what [`save_in_place`] and
/// [`save_as_project`] write, and what [`pbip_files`](crate::pbip_files)
/// and [`pbit_bytes`](crate::pbit_bytes) need to export a document with
/// unsaved edits.
///
/// # Errors
/// [`CoreError::Save`] when the reports have changes that cannot be
/// written yet (such as page additions/deletions/renames, report-level
/// measure edits other than renames, or structural edits to existing visuals).
pub fn edited_document(
    baseline: &OpenedDocument,
    current: &Document,
) -> Result<OpenedDocument, CoreError> {
    let renames = match (&baseline.document.model, &current.model) {
        (Some(old), Some(new)) => {
            net_renames(old, new, &baseline.document.reports, &current.reports)
        }
        _ => Vec::new(),
    };
    let renamed = renamed_reports(&baseline.document, &renames);
    let expected = expected_reports(&renamed, current, &baseline.report_sources);
    check_reports(&expected, &current.reports)?;
    let mut edited = baseline.clone();
    edited.report_sources = sync_reports(baseline, &renamed, &expected, &renames)?;
    edited.document = current.clone();
    Ok(edited)
}

/// The result of [`save_as_project`].
#[derive(Debug)]
pub struct SaveAsOutcome {
    /// Files written, relative to the output folder.
    pub written: Vec<String>,
    /// Bytes written.
    pub bytes: u64,
    /// The `.pbip` file, relative to the output folder.
    pub pbip_file: String,
    /// The new project as read back, carrying the document `current` (its
    /// ids, model and reports): the baseline of the next in-place save.
    pub saved: OpenedDocument,
    /// Fingerprint of the new project.
    pub fingerprint: ProjectFingerprint,
}

/// Saves `current` (an edited state of `baseline.document`, from any
/// readable source) as a new PBIP project in `out_dir` (created if
/// missing), then reads the project back as the baseline of later
/// in-place saves ([`save_in_place`]). Each file is written atomically;
/// data caches and files DashCraft does not produce are not written (a
/// PBIX's imported data is not carried over).
///
/// # Errors
/// - [`CoreError::Save`] when `out_dir` is not a folder, is not empty and
///   `overwrite` is not set, or the edits contain report changes that
///   cannot be written yet ([`edited_document`]); nothing is written;
/// - [`CoreError::PartialSave`] when a write failed part-way;
/// - [`CoreError::Io`] or a reader error when the project cannot be read
///   back.
pub fn save_as_project(
    baseline: &OpenedDocument,
    current: &Document,
    out_dir: &Path,
    overwrite: bool,
    opts: &OpenOptions,
) -> Result<SaveAsOutcome, CoreError> {
    let edited = edited_document(baseline, current)?;
    let out = pbip_output(&edited)?;
    match fs::metadata(out_dir) {
        Ok(meta) if !meta.is_dir() => {
            return Err(CoreError::Save(format!(
                "{} exists and is not a folder",
                out_dir.display()
            )));
        }
        Ok(_) => {
            let mut entries = fs::read_dir(out_dir).map_err(|e| CoreError::io(out_dir, e))?;
            if !overwrite && entries.next().is_some() {
                return Err(CoreError::Save(format!(
                    "{} is not empty (set overwrite to write into it)",
                    out_dir.display()
                )));
            }
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(CoreError::io(out_dir, e)),
    }
    let pbip_file = out
        .files
        .iter()
        .map(|(path, _)| path)
        .find(|p| !p.contains('/') && p.to_ascii_lowercase().ends_with(".pbip"))
        .cloned()
        .ok_or_else(|| CoreError::Save("the project has no .pbip file".into()))?;
    fs::create_dir_all(out_dir).map_err(|e| CoreError::io(out_dir, e))?;
    let mut written = Vec::with_capacity(out.files.len());
    let mut bytes = 0u64;
    for (path, data) in &out.files {
        let result = safe_path(out_dir, path)
            .and_then(|abs| write_atomic(&abs, data).map_err(|e| (path.clone(), e.to_string())));
        if let Err((failed, message)) = result {
            return Err(CoreError::PartialSave {
                written,
                deleted: Vec::new(),
                failed,
                message,
            });
        }
        written.push(path.clone());
        bytes = bytes.saturating_add(data.len() as u64);
    }

    let mut saved = crate::reader::open_path(&out_dir.join(&pbip_file), opts)?;
    if saved.document.model.is_some() != current.model.is_some()
        || saved.report_sources.len() != current.reports.len()
    {
        return Err(CoreError::Save(format!(
            "the project written to {} does not read back with the same model and reports",
            out_dir.display()
        )));
    }
    let mut document = current.clone();
    document.source = saved.document.source.clone();
    document.model_status = saved.document.model_status.clone();
    document.diagnostics = std::mem::take(&mut saved.document.diagnostics);
    document.extra_parts = std::mem::take(&mut saved.document.extra_parts);
    // TMSL keeps typed properties in its extras too; the TMDL just written
    // has them once, as later in-place saves must.
    if let (Some(model), Some(ModelSource::Tmsl { .. })) =
        (document.model.as_mut(), &baseline.model_source)
    {
        crate::reader::strip_tmsl_shadows(model);
    }
    for (report, read) in document.reports.iter_mut().zip(&saved.document.reports) {
        report.dataset_reference = read.dataset_reference.clone();
    }
    saved.document = document;
    let fingerprint = Project::of(&saved)?.scan()?;
    Ok(SaveAsOutcome {
        written,
        bytes,
        pbip_file,
        saved,
        fingerprint,
    })
}

// ---------------------------------------------------------------------------
// The project folder
// ---------------------------------------------------------------------------

struct Project {
    root: PathBuf,
    /// Tracked files and folders, relative to `root`.
    scopes: Vec<String>,
}

impl Project {
    fn of(doc: &OpenedDocument) -> Result<Self, CoreError> {
        let refuse = |why: &str| {
            Err(CoreError::Save(format!(
                "{why}; save it as a new PBIP project instead"
            )))
        };
        if doc.document.source.format != SourceFormat::Pbip {
            return refuse("only a PBIP project can be saved in place");
        }
        let Some(root) = doc.container.root_dir() else {
            return refuse("the project was not opened from a folder");
        };
        let Some(pbip) = doc.detection.parts.pbip_file.clone() else {
            return refuse("the project has no .pbip file");
        };
        let mut scopes = vec![pbip, ".gitignore".to_owned()];
        let models = doc
            .model_source
            .iter()
            .chain(doc.extra_models.iter().map(|m| &m.source));
        for source in models {
            if !same_container(source.container(), &doc.container) {
                return refuse("a semantic model is outside the project folder");
            }
            scopes.push(source.folder().to_owned());
        }
        scopes.extend(doc.report_sources.iter().map(|s| s.folder().to_owned()));
        if scopes.iter().any(String::is_empty) {
            return refuse("an item of the project is not in its own folder");
        }
        Ok(Self {
            root: root.to_path_buf(),
            scopes,
        })
    }

    fn scan(&self) -> Result<ProjectFingerprint, CoreError> {
        // List first, refusing oversized projects before reading anything,
        // then read and hash.
        let mut found: Vec<(PathBuf, String)> = Vec::new();
        let mut listed = 0u64;
        let mut add = |abs: PathBuf, len: u64, found: &mut Vec<(PathBuf, String)>| {
            let Some(rel) = relative(&self.root, &abs) else {
                return Ok(());
            };
            if found.len() >= MAX_FILES {
                return Err(CoreError::Save(format!(
                    "the project has more than {MAX_FILES} files to track"
                )));
            }
            listed = listed.saturating_add(len);
            if listed > MAX_BYTES {
                return Err(too_many_bytes());
            }
            found.push((abs, rel));
            Ok(())
        };
        for scope in &self.scopes {
            let start = self.root.join(scope);
            let meta = match fs::symlink_metadata(&start) {
                Ok(m) => m,
                Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
                Err(e) => return Err(CoreError::io(&start, e)),
            };
            if meta.is_file() {
                add(start, meta.len(), &mut found)?;
                continue;
            }
            if !meta.is_dir() {
                continue;
            }
            let walk = WalkDir::new(&start)
                .follow_links(false)
                .into_iter()
                .filter_entry(|e| {
                    !(e.depth() > 0
                        && e.file_type().is_dir()
                        && e.file_name()
                            .to_str()
                            .is_some_and(|n| IGNORED_DIRS.contains(&n)))
                });
            for entry in walk {
                let entry = entry.map_err(|e| {
                    CoreError::Save(format!("cannot scan {}: {e}", start.display()))
                })?;
                if entry.file_type().is_file() {
                    let len = entry.metadata().map_or(0, |m| m.len());
                    add(entry.into_path(), len, &mut found)?;
                }
            }
        }
        let stamps = stamp_files(&found)?;
        let mut out = ProjectFingerprint::default();
        let mut total = 0u64;
        for ((_, rel), stamp) in found.into_iter().zip(stamps) {
            // Files may have grown since they were listed.
            total = total.saturating_add(stamp.len);
            if total > MAX_BYTES {
                return Err(too_many_bytes());
            }
            out.files.insert(key(&rel), (rel, stamp));
        }
        Ok(out)
    }

    /// The absolute path of `rel`, refusing unsafe paths and symbolic
    /// links anywhere under the project folder.
    fn path(&self, rel: &str) -> Result<PathBuf, (String, String)> {
        safe_path(&self.root, rel)
    }

    /// Deletes `rel` if it exists, then prunes empty parent directories up to
    /// (not including) the item scope folder. Returns whether the file existed.
    fn delete(&self, rel: &str) -> Result<bool, (String, String)> {
        let abs = self.path(rel)?;
        match fs::remove_file(&abs) {
            Ok(()) => {
                self.prune_empty_parents(&abs);
                Ok(true)
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err((rel.to_owned(), e.to_string())),
        }
    }

    fn prune_empty_parents(&self, file: &Path) {
        let mut dir = file.parent();
        while let Some(d) = dir {
            if d == self.root
                || self.scopes.iter().any(|s| self.root.join(s) == d)
                || fs::remove_dir(d).is_err()
            {
                break;
            }
            dir = d.parent();
        }
    }
}

fn same_container(
    a: &Arc<dyn crate::container::Container>,
    b: &Arc<dyn crate::container::Container>,
) -> bool {
    std::ptr::addr_eq(Arc::as_ptr(a), Arc::as_ptr(b))
}

/// The absolute path of `rel` under `root`, refusing unsafe paths and
/// symbolic links anywhere below `root`. Errors are `(rel, message)`.
fn safe_path(root: &Path, rel: &str) -> Result<PathBuf, (String, String)> {
    let refuse = |why: &str| (rel.to_owned(), why.to_owned());
    let rel_path = Path::new(rel);
    if rel.is_empty()
        || !rel_path
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
    {
        return Err(refuse("refusing to write an unsafe path"));
    }
    let mut abs = root.to_path_buf();
    for c in rel_path.components() {
        abs.push(c);
        if fs::symlink_metadata(&abs).is_ok_and(|m| m.file_type().is_symlink()) {
            return Err(refuse("refusing to write through a symbolic link"));
        }
    }
    Ok(abs)
}

fn too_many_bytes() -> CoreError {
    CoreError::Save(format!(
        "the project has more than {MAX_BYTES} bytes to track"
    ))
}

/// `abs` relative to `root`, `/`-separated (`None` outside `root` or for
/// non-UTF-8 names).
fn relative(root: &Path, abs: &Path) -> Option<String> {
    let rel = abs.strip_prefix(root).ok()?;
    let parts: Option<Vec<&str>> = rel
        .components()
        .map(|c| match c {
            Component::Normal(s) => s.to_str(),
            _ => None,
        })
        .collect();
    let parts = parts?;
    (!parts.is_empty()).then(|| parts.join("/"))
}

/// Writes `bytes` to a temporary file next to `path`, then renames it
/// into place.
fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let dir = path
        .parent()
        .ok_or_else(|| io::Error::other("the path has no folder"))?;
    fs::create_dir_all(dir)?;
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("file");
    let mut attempt = 0u32;
    let (temp, mut file) = loop {
        let temp = dir.join(format!(
            ".{name}.dashcraft-{}-{attempt}.tmp",
            std::process::id()
        ));
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)
        {
            Ok(file) => break (temp, file),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists && attempt < 100 => attempt += 1,
            Err(e) => return Err(e),
        }
    };
    let written = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    if let Err(e) = written.and_then(|()| fs::rename(&temp, path)) {
        let _ = fs::remove_file(&temp);
        return Err(e);
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// What to write
// ---------------------------------------------------------------------------

struct Plan {
    /// Old paths of files whose new path differs only in case: deleted
    /// before the writes so the new name sticks on any file system.
    early_deletes: Vec<String>,
    writes: Vec<(String, Vec<u8>)>,
    late_deletes: Vec<String>,
}

impl Plan {
    fn new(
        baseline: &OpenedDocument,
        before: &PbipOutput,
        after: &PbipOutput,
        changes: &[FileChange],
        overwrite: bool,
    ) -> Self {
        let before_bytes: HashMap<&str, &[u8]> = before
            .files
            .iter()
            .map(|(p, b)| (p.as_str(), b.as_slice()))
            .collect();
        let after_exact: HashSet<&str> = after.files.iter().map(|(p, _)| p.as_str()).collect();
        let after_folded: HashSet<String> =
            after.files.iter().map(|(p, _)| p.to_lowercase()).collect();
        let changed_on_disk: HashSet<String> = changes.iter().map(|c| key(&c.path)).collect();

        let mut early_deletes = Vec::new();
        let mut late_deletes = Vec::new();
        for (path, _) in &before.files {
            if after_exact.contains(path.as_str()) {
                continue;
            }
            if after_folded.contains(&path.to_lowercase()) {
                early_deletes.push(path.clone());
            } else {
                late_deletes.push(path.clone());
            }
        }
        let mut writes = Vec::new();
        for (path, bytes) in &after.files {
            let edited = before_bytes.get(path.as_str()) != Some(&bytes.as_slice());
            let restore = overwrite && changed_on_disk.contains(&key(path));
            if !(edited || restore) {
                continue;
            }
            let name = path.rsplit('/').next().unwrap_or(path);
            let structure = STRUCTURE_FILES.iter().any(|f| f.eq_ignore_ascii_case(name))
                || name.to_ascii_lowercase().ends_with(".pbip");
            if structure && !baseline.container.is_file(path) {
                continue;
            }
            writes.push((path.clone(), bytes.clone()));
        }
        Self {
            early_deletes,
            writes,
            late_deletes,
        }
    }
}

/// Refuses an output whose item folders differ from the source folders
/// (it would be written somewhere else).
fn check_layout(out: &PbipOutput) -> Result<(), CoreError> {
    for (source, output) in &out.folders {
        if source != output {
            return Err(CoreError::Save(format!(
                "the item folder `{source}` would be written as `{output}`; save it as a new PBIP project instead"
            )));
        }
    }
    Ok(())
}

/// After a save: the model CSTs and PBIR file bytes of `synced` become
/// the written files, so the next save preserves them.
fn refresh_sources(synced: &mut OpenedDocument, after: &PbipOutput) {
    if let Some(ModelSource::Tmdl {
        definition_dir,
        files,
        ..
    }) = &mut synced.model_source
    {
        let prefix = format!("{definition_dir}/");
        let parsed: Option<Vec<pbi_tmdl::TmdlFile>> = after
            .files
            .iter()
            .filter(|(p, _)| p.starts_with(&prefix) && p.to_ascii_lowercase().ends_with(".tmdl"))
            .map(|(p, b)| {
                std::str::from_utf8(b)
                    .ok()
                    .and_then(|text| pbi_tmdl::parse_file(p, text).ok())
            })
            .collect();
        match parsed {
            Some(parsed) => *files = parsed,
            None => tracing::warn!("a saved TMDL file did not parse back; keeping the old CSTs"),
        }
    }
    for source in &mut synced.report_sources {
        let ReportSource::Pbir { folder, report } = source else {
            continue;
        };
        let prefix = format!("{folder}/");
        report.files.retain(|rel, _| {
            !matches!(
                PbirFileKind::of(rel),
                PbirFileKind::Visual { .. } | PbirFileKind::Mobile { .. }
            ) || after
                .files
                .iter()
                .any(|(p, _)| p.strip_prefix(&prefix) == Some(rel.as_str()))
        });
        for (path, bytes) in &after.files {
            if let Some(rel) = path.strip_prefix(&prefix) {
                if let Some(file) = report.files.get_mut(rel) {
                    bytes.clone_into(&mut file.bytes);
                } else if matches!(
                    PbirFileKind::of(rel),
                    PbirFileKind::Visual { .. } | PbirFileKind::Mobile { .. }
                ) {
                    report.files.insert(
                        rel.to_owned(),
                        PbirFile {
                            bytes: bytes.clone(),
                            parsed: true,
                        },
                    );
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Report sync
// ---------------------------------------------------------------------------

/// The renames from `old` to `new` (tables, columns and measures matched
/// by id, plus the [renames of deleted objects](deleted_renames) read from
/// the reports), as a sequence that turns `old` references into `new` ones
/// when applied in order: every name goes through a unique placeholder
/// first, so swaps and chains work.
fn net_renames(
    old: &Model,
    new: &Model,
    old_reports: &[Report],
    new_reports: &[Report],
) -> Vec<Rename> {
    let old_tables: HashMap<ObjectId, &pbi_model::Table> = old
        .tables
        .iter()
        .filter(|t| t.id.is_assigned())
        .map(|t| (t.id, t))
        .collect();
    let mut tables: Vec<(String, String)> = Vec::new();
    // (old table name, old name, new name)
    let mut columns: Vec<(String, String, String)> = Vec::new();
    let mut measures: Vec<(String, String, String)> = Vec::new();
    for table in &new.tables {
        let Some(before) = old_tables.get(&table.id) else {
            continue;
        };
        if before.name != table.name {
            tables.push((before.name.clone(), table.name.clone()));
        }
        for c in table.columns.iter().filter(|c| c.id.is_assigned()) {
            if let Some(o) = before.columns.iter().find(|o| o.id == c.id)
                && o.name != c.name
            {
                columns.push((before.name.clone(), o.name.clone(), c.name.clone()));
            }
        }
        for m in table.measures.iter().filter(|m| m.id.is_assigned()) {
            if let Some(o) = before.measures.iter().find(|o| o.id == m.id)
                && o.name != m.name
            {
                measures.push((before.name.clone(), o.name.clone(), m.name.clone()));
            }
        }
    }
    deleted_renames(
        old,
        new,
        (old_reports, new_reports),
        &mut tables,
        &mut columns,
        &mut measures,
    );
    let mut n = 0usize;
    let mut placeholder = || {
        n += 1;
        format!("\u{1}dashcraft-rename-{n}\u{1}")
    };
    let column_slots: Vec<String> = columns.iter().map(|_| placeholder()).collect();
    let measure_slots: Vec<String> = measures.iter().map(|_| placeholder()).collect();
    let table_slots: Vec<String> = tables.iter().map(|_| placeholder()).collect();
    let mut out = Vec::new();
    for ((table, old, _), slot) in columns.iter().zip(&column_slots) {
        out.push(Rename::Column {
            table: table.clone(),
            old: old.clone(),
            new: slot.clone(),
        });
    }
    for ((table, old, _), slot) in measures.iter().zip(&measure_slots) {
        out.push(Rename::Measure {
            table: table.clone(),
            old: old.clone(),
            new: slot.clone(),
        });
    }
    for ((old, _), slot) in tables.iter().zip(&table_slots) {
        out.push(Rename::Table {
            old: old.clone(),
            new: slot.clone(),
        });
    }
    let table_now = |name: &str| {
        tables
            .iter()
            .zip(&table_slots)
            .find(|((old, _), _)| old == name)
            .map_or_else(|| name.to_owned(), |(_, slot)| slot.clone())
    };
    for ((table, _, new), slot) in columns.iter().zip(&column_slots) {
        out.push(Rename::Column {
            table: table_now(table),
            old: slot.clone(),
            new: new.clone(),
        });
    }
    for ((table, _, new), slot) in measures.iter().zip(&measure_slots) {
        out.push(Rename::Measure {
            table: table_now(table),
            old: slot.clone(),
            new: new.clone(),
        });
    }
    for ((_, new), slot) in tables.iter().zip(&table_slots) {
        out.push(Rename::Table {
            old: slot.clone(),
            new: new.clone(),
        });
    }
    out
}

/// Renames of tables, columns and measures deleted since `old`, read from
/// the report references. A rename rewrites the reports and a later delete
/// leaves them pointing at the new name (as in Power BI Desktop), so the
/// model no longer says what the object was renamed to. A report field that
/// differs from its baseline only in the name of a deleted object is taken
/// as that object's rename; [`check_reports`] still refuses the save unless
/// the renames account for every report change.
fn deleted_renames(
    old: &Model,
    new: &Model,
    (old_reports, new_reports): (&[Report], &[Report]),
    tables: &mut Vec<(String, String)>,
    columns: &mut Vec<(String, String, String)>,
    measures: &mut Vec<(String, String, String)>,
) {
    let survivors: HashMap<ObjectId, &pbi_model::Table> = new
        .tables
        .iter()
        .filter(|t| t.id.is_assigned())
        .map(|t| (t.id, t))
        .collect();
    let mut deleted_tables: Vec<&str> = Vec::new();
    // (table name, field name, is a measure)
    let mut deleted_fields: Vec<(&str, &str, bool)> = Vec::new();
    for table in old.tables.iter().filter(|t| t.id.is_assigned()) {
        let survivor = survivors.get(&table.id);
        if survivor.is_none() {
            deleted_tables.push(&table.name);
        }
        for c in table.columns.iter().filter(|c| c.id.is_assigned()) {
            if survivor.is_none_or(|t| !t.columns.iter().any(|n| n.id == c.id)) {
                deleted_fields.push((&table.name, &c.name, false));
            }
        }
        for m in table.measures.iter().filter(|m| m.id.is_assigned()) {
            if survivor.is_none_or(|t| !t.measures.iter().any(|n| n.id == m.id)) {
                deleted_fields.push((&table.name, &m.name, true));
            }
        }
    }
    if deleted_tables.is_empty() && deleted_fields.is_empty() {
        return;
    }
    let fields = |report: &Report| {
        let mut out = Vec::new();
        report.visit_fields(&mut |f| out.push(f.base().clone()));
        out
    };
    for (old_report, new_report) in old_reports.iter().zip(new_reports) {
        let (before, after) = (fields(old_report), fields(new_report));
        if before.len() != after.len() {
            continue;
        }
        for (b, a) in before.iter().zip(&after) {
            let (Some(b_entity), Some(a_entity)) = (b.entity(), a.entity()) else {
                continue;
            };
            if std::mem::discriminant(b) != std::mem::discriminant(a) {
                continue;
            }
            if b_entity != a_entity
                && let Some(table) = deleted_tables.iter().find(|t| names_eq(t, b_entity))
                && !tables.iter().any(|(o, _)| names_eq(o, table))
            {
                tables.push(((*table).to_owned(), a_entity.to_owned()));
            }
            let ((
                FieldExpr::Column {
                    property: b_name, ..
                },
                FieldExpr::Column {
                    property: a_name, ..
                },
            )
            | (
                FieldExpr::Measure {
                    property: b_name, ..
                },
                FieldExpr::Measure {
                    property: a_name, ..
                },
            )) = (b, a)
            else {
                continue;
            };
            let is_measure = matches!(b, FieldExpr::Measure { .. });
            if b_name == a_name {
                continue;
            }
            let Some(&(table, name, _)) = deleted_fields
                .iter()
                .find(|(t, n, m)| *m == is_measure && names_eq(t, b_entity) && names_eq(n, b_name))
            else {
                continue;
            };
            let list = if is_measure {
                &mut *measures
            } else {
                &mut *columns
            };
            if !list
                .iter()
                .any(|(t, o, _)| names_eq(t, table) && names_eq(o, name))
            {
                list.push((table.to_owned(), name.to_owned(), a_name.clone()));
            }
        }
    }
}

/// The baseline reports with the renames applied.
fn renamed_reports(baseline: &Document, renames: &[Rename]) -> Vec<Report> {
    let mut reports = baseline.reports.clone();
    for report in &mut reports {
        for rename in renames {
            rename.apply_to_report_measures(&mut report.measures);
            rename.apply_to_filters(&mut report.filters);
            for page in &mut report.pages {
                rename.apply_to_filters(&mut page.filters);
                for visual in &mut page.visuals {
                    rename.apply_to_visual(visual);
                }
            }
        }
    }
    reports
}

#[derive(Hash, PartialEq, Eq)]
enum VisualKey {
    Id(ObjectId),
    Name(String),
}

fn visual_key(v: &Visual) -> VisualKey {
    if v.id.is_assigned() {
        VisualKey::Id(v.id)
    } else {
        VisualKey::Name(v.name.clone())
    }
}

/// The renamed baseline reports with the current visual positions,
/// formatting (`objects`, `container_objects`), filter definitions,
/// visual additions/deletions and `visualInteractions`: what the current
/// reports must be for the save to write all of their changes.
fn expected_reports(
    renamed: &[Report],
    current: &Document,
    report_sources: &[ReportSource],
) -> Vec<Report> {
    let filters: HashMap<ObjectId, &Filter> = current
        .reports
        .iter()
        .flat_map(all_filters)
        .filter(|f| f.id.is_assigned())
        .map(|f| (f.id, f))
        .collect();
    let mut reports = renamed.to_vec();
    for (i, report) in reports.iter_mut().enumerate() {
        let Some(now_report) = current.reports.get(i) else {
            continue;
        };
        let is_legacy = matches!(report_sources.get(i), Some(ReportSource::Legacy { .. }));
        if !is_legacy {
            let mut old_pages: HashMap<String, pbi_model::Page> = std::mem::take(&mut report.pages)
                .into_iter()
                .map(|p| (p.name.clone(), p))
                .collect();
            for cp in &now_report.pages {
                if let Some(mut rp) = old_pages.remove(&cp.name) {
                    let mut old_visuals: HashMap<VisualKey, Visual> =
                        std::mem::take(&mut rp.visuals)
                            .into_iter()
                            .map(|v| (visual_key(&v), v))
                            .collect();
                    for cv in &cp.visuals {
                        if let Some(mut rv) = old_visuals.remove(&visual_key(cv)) {
                            cv.position.clone_into(&mut rv.position);
                            cv.objects.clone_into(&mut rv.objects);
                            cv.container_objects.clone_into(&mut rv.container_objects);
                            cv.visual_type.clone_into(&mut rv.visual_type);
                            cv.projections.clone_into(&mut rv.projections);
                            cv.sort.clone_into(&mut rv.sort);
                            rv.is_hidden = cv.is_hidden;
                            cv.parent_group_name.clone_into(&mut rv.parent_group_name);
                            cv.display_name.clone_into(&mut rv.display_name);
                            cv.mobile.clone_into(&mut rv.mobile);
                            if cv.filters != rv.filters {
                                cv.filters.clone_into(&mut rv.filters);
                            }
                            for key in
                                ["isDefaultSort", "groupMode", "syncGroup", "filterSortOrder"]
                            {
                                if let Some(val) = cv.extra.get(key) {
                                    rv.extra.insert(key.to_owned(), val.clone());
                                } else {
                                    rv.extra.shift_remove(key);
                                }
                            }
                            rp.visuals.push(rv);
                        } else {
                            rp.visuals.push(cv.clone());
                        }
                    }
                    cp.visual_interactions
                        .clone_into(&mut rp.visual_interactions);
                    cp.display_name.clone_into(&mut rp.display_name);
                    rp.is_hidden = cp.is_hidden;
                    rp.width = cp.width;
                    rp.height = cp.height;
                    cp.objects.clone_into(&mut rp.objects);
                    for key in ["pageBinding", "type", "filterSortOrder"] {
                        if let Some(val) = cp.extra.get(key) {
                            rp.extra.insert(key.to_owned(), val.clone());
                        } else {
                            rp.extra.shift_remove(key);
                        }
                    }
                    if cp.filters != rp.filters {
                        cp.filters.clone_into(&mut rp.filters);
                    }
                    report.pages.push(rp);
                } else {
                    report.pages.push(cp.clone());
                }
            }
            report.active_page.clone_from(&now_report.active_page);
            now_report.bookmarks.clone_into(&mut report.bookmarks);
            if now_report.filters != report.filters {
                now_report.filters.clone_into(&mut report.filters);
            }
            if let Some(val) = now_report.extra.get("filterSortOrder") {
                report
                    .extra
                    .insert("filterSortOrder".to_owned(), val.clone());
            } else {
                report.extra.shift_remove("filterSortOrder");
            }
        } else if report.pages.len() == now_report.pages.len() {
            for (page, cp) in report.pages.iter_mut().zip(&now_report.pages) {
                let mut old_visuals: HashMap<VisualKey, Visual> = std::mem::take(&mut page.visuals)
                    .into_iter()
                    .map(|v| (visual_key(&v), v))
                    .collect();
                for cv in &cp.visuals {
                    if let Some(mut rv) = old_visuals.remove(&visual_key(cv)) {
                        cv.position.clone_into(&mut rv.position);
                        cv.objects.clone_into(&mut rv.objects);
                        cv.container_objects.clone_into(&mut rv.container_objects);
                        cv.visual_type.clone_into(&mut rv.visual_type);
                        cv.projections.clone_into(&mut rv.projections);
                        cv.mobile.clone_into(&mut rv.mobile);
                        page.visuals.push(rv);
                    } else {
                        page.visuals.push(cv.clone());
                    }
                }
                cp.visual_interactions
                    .clone_into(&mut page.visual_interactions);
            }
        }
        for filter in all_filters_mut(report) {
            if let Some(now) = filters.get(&filter.id) {
                now.condition.clone_into(&mut filter.condition);
                now.raw.clone_into(&mut filter.raw);
            }
        }
        // The DAX of report-level measures is rewritten by renames (and
        // only by them): take it as it is now.
        if now_report.measures.len() == report.measures.len() {
            for (m, now) in report.measures.iter_mut().zip(&now_report.measures) {
                now.expression.clone_into(&mut m.expression);
            }
        }
    }
    reports
}

fn all_filters(report: &Report) -> impl Iterator<Item = &Filter> {
    report
        .filters
        .iter()
        .chain(report.pages.iter().flat_map(|p| {
            p.filters
                .iter()
                .chain(p.visuals.iter().flat_map(|v| &v.filters))
        }))
}

fn all_filters_mut(report: &mut Report) -> impl Iterator<Item = &mut Filter> {
    report
        .filters
        .iter_mut()
        .chain(report.pages.iter_mut().flat_map(|p| {
            p.filters
                .iter_mut()
                .chain(p.visuals.iter_mut().flat_map(|v| &mut v.filters))
        }))
}

/// Refuses report changes the save cannot write.
fn check_reports(expected: &[Report], current: &[Report]) -> Result<(), CoreError> {
    if expected == current {
        return Ok(());
    }
    let refuse = |what: String| {
        Err(CoreError::Save(format!(
            "{what} has changes DashCraft cannot write yet"
        )))
    };
    if expected.len() != current.len() {
        return refuse("the list of reports".into());
    }
    for (e, c) in expected.iter().zip(current) {
        if e == c {
            continue;
        }
        if e.measures != c.measures {
            return refuse(format!("the report-level measures of report `{}`", c.name));
        }
        if e.pages.len() == c.pages.len() {
            for (ep, cp) in e.pages.iter().zip(&c.pages) {
                if ep == cp {
                    continue;
                }
                if ep.visuals.len() == cp.visuals.len()
                    && let Some((_, cv)) = ep.visuals.iter().zip(&cp.visuals).find(|(a, b)| a != b)
                {
                    return refuse(format!(
                        "visual `{}` on page `{}` of report `{}`",
                        cv.name, cp.display_name, c.name
                    ));
                }
                return refuse(format!("page `{}` of report `{}`", cp.display_name, c.name));
            }
        }
        return refuse(format!("report `{}`", c.name));
    }
    Ok(())
}

/// The baseline report sources with `renames` applied and the visual
/// positions, visual `objects` and filter definitions of `expected`
/// (`renamed`: the baseline reports with the renames applied).
fn sync_reports(
    baseline: &OpenedDocument,
    renamed: &[Report],
    expected: &[Report],
    renames: &[Rename],
) -> Result<Vec<ReportSource>, CoreError> {
    let mut out = baseline.report_sources.clone();
    for (i, source) in out.iter_mut().enumerate() {
        let (Some(before), Some(after)) = (baseline.document.reports.get(i), expected.get(i))
        else {
            continue;
        };
        match source {
            ReportSource::Pbir { report, .. } => {
                if !renames.is_empty() {
                    rename_pbir(report, renames)?;
                }
                for (page, visual, old, new) in moved_visuals(before, after) {
                    patch_position(report, page, visual, old, new)?;
                }
                if let Some(renamed) = renamed.get(i) {
                    patch_state(report, renamed, after)?;
                }
                if before.measures != after.measures {
                    let Some(extensions) = report.extensions.as_mut() else {
                        return Err(CoreError::Save(format!(
                            "report `{}`: the report-level measures changed but reportExtensions.json is missing",
                            after.name
                        )));
                    };
                    patch_report_measures(extensions, after, renames)?;
                }
            }
            ReportSource::Legacy { report: legacy, .. } => {
                if !renames.is_empty() {
                    legacy
                        .apply_renames(renames)
                        .map_err(|e| CoreError::Save(e.to_string()))?;
                }
                for (page, visual, old, new) in moved_visuals(before, after) {
                    legacy
                        .patch_visual_position(page, visual, old, new)
                        .map_err(|e| CoreError::Save(e.to_string()))?;
                }
                if let Some(renamed) = renamed.get(i) {
                    sync_legacy_state(legacy, renamed, after)?;
                }
                if before.measures != after.measures {
                    return Err(CoreError::Save(format!(
                        "report `{}` uses the legacy layout and cannot store report-level measures",
                        after.name
                    )));
                }
            }
        }
    }
    Ok(out)
}

/// Writes the tables, measure references and DAX of `report`'s report-level
/// measures into `reportExtensions.json`, whose measures they are in order
/// (entity by entity, as the reader lists them).
fn patch_report_measures(
    extensions: &mut ReportExtensionsJson,
    report: &Report,
    renames: &[Rename],
) -> Result<(), CoreError> {
    let mismatch = || {
        CoreError::Save(format!(
            "report `{}`: reportExtensions.json does not match its report-level measures",
            report.name
        ))
    };
    let mut measures = report.measures.iter();
    for entity in extensions.entities.iter_mut().flatten() {
        if let Some(name) = entity.name.as_mut() {
            for rename in renames {
                if let Rename::Table { old, new } = rename
                    && names_eq(name, old)
                {
                    new.clone_into(name);
                }
            }
        }
        let table = entity.name.clone().unwrap_or_default();
        for json in entity.measures.iter_mut().flatten() {
            let m = measures.next().ok_or_else(mismatch)?;
            if m.table != table || json.name.as_deref().unwrap_or_default() != m.name {
                return Err(mismatch());
            }
            if json.expression.as_deref() != Some(m.expression.as_str()) {
                json.expression = Some(m.expression.clone());
            }
            let refs = json
                .references
                .as_mut()
                .and_then(|r| r.measures.as_mut())
                .map(Vec::as_mut_slice)
                .unwrap_or_default();
            if refs.len() != m.references.len() {
                return Err(mismatch());
            }
            for (json, r) in refs.iter_mut().zip(&m.references) {
                for (slot, value) in [(&mut json.entity, &r.table), (&mut json.name, &r.name)] {
                    if slot.as_deref().unwrap_or_default() != value {
                        *slot = Some(value.clone());
                    }
                }
            }
        }
    }
    if measures.next().is_some() {
        return Err(mismatch());
    }
    Ok(())
}

/// `(page name, visual name, old position, new position)` of every visual
/// whose position differs between two states of a report.
fn moved_visuals<'a>(
    before: &'a Report,
    after: &'a Report,
) -> Vec<(&'a str, &'a str, &'a Position, &'a Position)> {
    let old: HashMap<ObjectId, &Position> = before
        .pages
        .iter()
        .flat_map(|p| &p.visuals)
        .map(|v| (v.id, &v.position))
        .collect();
    let mut out = Vec::new();
    for page in &after.pages {
        for visual in &page.visuals {
            if let Some(old) = old.get(&visual.id)
                && **old != visual.position
            {
                out.push((
                    page.name.as_str(),
                    visual.name.as_str(),
                    *old,
                    &visual.position,
                ));
            }
        }
    }
    out
}

fn rename_pbir(report: &mut PbirReport, renames: &[Rename]) -> Result<(), CoreError> {
    if let Some(json) = &report.report
        && let Some(renamed) = renamed(json, renames, "report.json")?
    {
        report.report = Some(renamed);
    }
    for page in &mut report.pages {
        let path = page.path();
        if let Some(renamed) = renamed(&page.page, renames, &path)? {
            page.page = renamed;
        }
        for i in 0..page.visuals.len() {
            let Some(visual) = page.visuals.get(i) else {
                continue;
            };
            let path = page.visual_path(visual);
            if let Some(renamed) = renamed(&visual.visual, renames, &path)?
                && let Some(slot) = page.visuals.get_mut(i)
            {
                slot.visual = renamed;
            }
        }
    }
    // Other JSON of the definition (bookmarks, …), kept verbatim otherwise.
    for (path, file) in &mut report.files {
        if file.parsed
            || !path.starts_with("definition/")
            || !path.to_ascii_lowercase().ends_with(".json")
        {
            continue;
        }
        let body = file
            .bytes
            .strip_prefix(b"\xEF\xBB\xBF")
            .unwrap_or(&file.bytes);
        let Ok(mut value) = serde_json::from_slice::<Value>(body) else {
            continue;
        };
        if rename_json(&mut value, renames)
            && let Ok(bytes) = JsonStyle::detect(&file.bytes).to_vec(&value)
        {
            file.bytes = bytes;
        }
    }
    Ok(())
}

/// `value` with `renames` applied, or `None` if nothing changed.
fn renamed<T: Serialize + DeserializeOwned>(
    value: &T,
    renames: &[Rename],
    path: &str,
) -> Result<Option<T>, CoreError> {
    let fail = |e: serde_json::Error| CoreError::Save(format!("{path}: {e}"));
    let mut json = serde_json::to_value(value).map_err(fail)?;
    if !rename_json(&mut json, renames) {
        return Ok(None);
    }
    serde_json::from_value(json).map(Some).map_err(fail)
}

/// Applies `renames` to PBIR JSON. Each filter of `filterConfig.filters`
/// is rewritten on its own (its `From` aliases are its own).
fn rename_json(value: &mut Value, renames: &[Rename]) -> bool {
    let mut filters = value
        .get_mut("filterConfig")
        .and_then(|c| c.get_mut("filters"))
        .map(Value::take);
    let mut changed = false;
    for rename in renames {
        changed |= rename_native_query_refs(value, rename);
        changed |= rename.apply_to_json(value);
        if let Some(Value::Array(items)) = &mut filters {
            for filter in items {
                changed |= rename.apply_to_json(filter);
            }
        }
    }
    if let Some(filters) = filters
        && let Some(slot) = value
            .get_mut("filterConfig")
            .and_then(|c| c.get_mut("filters"))
    {
        *slot = filters;
    }
    changed
}

/// Renames the `nativeQueryRef` (the bare field name) of projections of a
/// renamed column or measure. Runs before the field itself is renamed.
fn rename_native_query_refs(value: &mut Value, rename: &Rename) -> bool {
    let (table, old, new, kind) = match rename {
        Rename::Column { table, old, new } => (table, old, new, "Column"),
        Rename::Measure { table, old, new } => (table, old, new, "Measure"),
        Rename::Table { .. } => return false,
    };
    walk_native(value, table, old, new, kind)
}

fn walk_native(value: &mut Value, table: &str, old: &str, new: &str, kind: &str) -> bool {
    match value {
        Value::Object(map) => {
            let mut changed = false;
            let names_field = |f: &Value| {
                let entity = f
                    .get("Expression")
                    .and_then(|e| e.get("SourceRef"))
                    .and_then(|s| s.get("Entity"))
                    .and_then(Value::as_str);
                let property = f.get("Property").and_then(Value::as_str);
                entity.is_some_and(|e| names_eq(e, table))
                    && property.is_some_and(|p| names_eq(p, old))
            };
            let field = map.get("field");
            let plain = field.and_then(|f| f.get(kind)).is_some_and(names_field);
            let aggregated = kind == "Column"
                && field
                    .and_then(|f| f.get("Aggregation"))
                    .and_then(|a| a.get("Expression"))
                    .and_then(|e| e.get("Column"))
                    .is_some_and(names_field);
            if (plain || aggregated)
                && let Some(Value::String(native)) = map.get_mut("nativeQueryRef")
                && let Some(renamed) =
                    pbi_model::rewrite::renamed_native_query_ref(native, old, new, aggregated)
            {
                *native = renamed;
                changed = true;
            }
            for child in map.values_mut() {
                changed |= walk_native(child, table, old, new, kind);
            }
            changed
        }
        Value::Array(items) => items
            .iter_mut()
            .fold(false, |acc, v| walk_native(v, table, old, new, kind) | acc),
        _ => false,
    }
}

/// Patches the `position` of one visual: only the properties that changed.
fn patch_position(
    report: &mut PbirReport,
    page: &str,
    visual: &str,
    old: &Position,
    new: &Position,
) -> Result<(), CoreError> {
    let missing = || {
        CoreError::Save(format!(
            "visual `{visual}` on page `{page}` is not in the report files"
        ))
    };
    let pbir_page = report
        .pages
        .iter_mut()
        .find(|p| p.page.name.as_deref().unwrap_or(&p.dir) == page)
        .ok_or_else(missing)?;
    let pbir_visual = pbir_page
        .visuals
        .iter_mut()
        .find(|v| v.visual.name.as_deref().unwrap_or(&v.dir) == visual)
        .ok_or_else(missing)?;
    let pos = pbir_visual
        .visual
        .position
        .get_or_insert_with(Default::default);
    patch_position_json(pos, old, new)
}

fn patch_position_json(
    pos: &mut pbi_pbir::pbir::PositionJson,
    old: &Position,
    new: &Position,
) -> Result<(), CoreError> {
    for (slot, a, b) in [
        (&mut pos.x, old.x, new.x),
        (&mut pos.y, old.y, new.y),
        (&mut pos.z, old.z, new.z),
        (&mut pos.width, old.width, new.width),
        (&mut pos.height, old.height, new.height),
    ] {
        if a != b {
            *slot = Some(number(b)?);
        }
    }
    if old.tab_order != new.tab_order {
        pos.tab_order = new.tab_order.map(Number::from);
    }
    if old.angle != new.angle {
        pos.angle = new.angle.map(number).transpose()?;
    }
    Ok(())
}

/// Writes the visual `objects`, `visualContainerObjects`, filter definitions,
/// visual additions/deletions and `visualInteractions` that differ between
/// `before` (renamed baseline) and `after` into the PBIR files.
fn patch_state(report: &mut PbirReport, before: &Report, after: &Report) -> Result<(), CoreError> {
    let name = after.name.clone();
    let missing = |what: String| {
        CoreError::Save(format!(
            "report `{name}`: {what} is not in the report files"
        ))
    };
    if before.filters != after.filters
        || before.extra.get("filterSortOrder") != after.extra.get("filterSortOrder")
    {
        let json = report
            .report
            .as_mut()
            .ok_or_else(|| missing("report.json".into()))?;
        if before.filters != after.filters {
            patch_filters(&mut json.filter_config, &before.filters, &after.filters)
                .map_err(|f| missing(format!("report filter `{f}`")))?;
        }
        patch_filter_sort_order(&mut json.filter_config, &before.extra, &after.extra);
    }
    if before.bookmarks != after.bookmarks {
        pbi_pbir::bookmarks::patch_bookmarks_in_files(
            &mut report.files,
            &before.bookmarks,
            &after.bookmarks,
        )
        .map_err(|e| CoreError::Save(e.to_string()))?;
    }
    let before_pages: HashMap<&str, &pbi_model::Page> =
        before.pages.iter().map(|p| (p.name.as_str(), p)).collect();
    let after_page_names: HashSet<&str> = after.pages.iter().map(|p| p.name.as_str()).collect();

    // Remove deleted pages and their files.
    let mut removed_page_paths = Vec::new();
    report.pages.retain(|pbir_page| {
        let pname = pbir_page.page.name.as_deref().unwrap_or(&pbir_page.dir);
        if after_page_names.contains(pname) {
            true
        } else {
            removed_page_paths.push(pbir_page.path());
            for v in &pbir_page.visuals {
                removed_page_paths.push(pbir_page.visual_path(v));
            }
            false
        }
    });
    for path in removed_page_paths {
        report.files.shift_remove(&path);
    }

    // Update pages.json pageOrder / activePageName if page list or active page changed.
    let before_order: Vec<&str> = before.pages.iter().map(|p| p.name.as_str()).collect();
    let after_order: Vec<&str> = after.pages.iter().map(|p| p.name.as_str()).collect();
    if before_order != after_order || before.active_page != after.active_page {
        let meta = report.pages_meta.get_or_insert_with(Default::default);
        meta.page_order = Some(after.pages.iter().map(|p| p.name.clone()).collect());
        if before.active_page != after.active_page {
            meta.active_page_name.clone_from(&after.active_page);
        }
    }

    for ap in &after.pages {
        let Some(&bp) = before_pages.get(ap.name.as_str()) else {
            // Newly added page: construct a PbirPage from `ap`.
            let mut pj = pbi_pbir::PageJson {
                schema: ap.schema.clone().or_else(|| {
                    Some("https://developer.microsoft.com/json-schemas/fabric/item/report/definition/page/2.0.0/schema.json".to_owned())
                }),
                name: Some(ap.name.clone()),
                display_name: Some(ap.display_name.clone()),
                display_option: Some(ap.display_option.as_str().to_owned()),
                width: Some(number(ap.width)?),
                height: Some(number(ap.height)?),
                visibility: ap.is_hidden.then(|| "HiddenInViewMode".to_owned()),
                objects: (!ap.objects.is_null()).then(|| ap.objects.clone()),
                page_type: ap
                    .extra
                    .get("type")
                    .and_then(pbi_model::PropValue::as_str)
                    .map(str::to_owned),
                page_binding: match ap.extra.get("pageBinding") {
                    Some(v) => Some(serde_json::from_value(v.to_json()).map_err(|e| {
                        CoreError::Save(format!("page `{}` pageBinding: {e}", ap.name))
                    })?),
                    None => None,
                },
                ..pbi_pbir::PageJson::default()
            };
            if !ap.filters.is_empty() || ap.extra.contains_key("filterSortOrder") {
                if !ap.filters.is_empty() {
                    patch_filters(&mut pj.filter_config, &[], &ap.filters)
                        .map_err(|f| missing(format!("filter `{f}` of page `{}`", ap.name)))?;
                }
                patch_filter_sort_order(
                    &mut pj.filter_config,
                    &pbi_model::PropertyBag::default(),
                    &ap.extra,
                );
            }
            let mut visuals = Vec::with_capacity(ap.visuals.len());
            for av in &ap.visuals {
                let vc = visual_to_pbir(av).map_err(|e| CoreError::Save(e.to_string()))?;
                let mobile = av
                    .mobile
                    .as_ref()
                    .map(|m| {
                        mobile_to_pbir(
                            m,
                            &format!("page `{}` visual `{}` mobile", ap.name, av.name),
                        )
                    })
                    .transpose()
                    .map_err(|e| CoreError::Save(e.to_string()))?;
                visuals.push(PbirVisual {
                    dir: av.name.clone(),
                    visual: vc,
                    mobile,
                });
            }
            report.pages.push(pbi_pbir::PbirPage {
                dir: ap.name.clone(),
                page: pj,
                visuals,
            });
            continue;
        };
        if bp == ap {
            continue;
        }
        let page_name = ap.name.as_str();
        let pbir_page = report
            .pages
            .iter_mut()
            .find(|p| p.page.name.as_deref().unwrap_or(&p.dir) == page_name)
            .ok_or_else(|| missing(format!("page `{page_name}`")))?;
        if bp.display_name != ap.display_name {
            pbir_page.page.display_name = Some(ap.display_name.clone());
        }
        if bp.objects != ap.objects {
            pbir_page.page.objects = (!ap.objects.is_null()).then(|| ap.objects.clone());
        }
        if bp.filters != ap.filters {
            patch_filters(&mut pbir_page.page.filter_config, &bp.filters, &ap.filters)
                .map_err(|f| missing(format!("filter `{f}` of page `{page_name}`")))?;
        }
        if bp.extra.get("filterSortOrder") != ap.extra.get("filterSortOrder") {
            patch_filter_sort_order(&mut pbir_page.page.filter_config, &bp.extra, &ap.extra);
        }
        if bp.is_hidden != ap.is_hidden {
            pbir_page.page.visibility = if ap.is_hidden {
                Some("HiddenInViewMode".to_owned())
            } else {
                None
            };
        }
        if bp.width != ap.width {
            pbir_page.page.width = Some(number(ap.width)?);
        }
        if bp.height != ap.height {
            pbir_page.page.height = Some(number(ap.height)?);
        }
        if bp.extra.get("type") != ap.extra.get("type") {
            pbir_page.page.page_type = ap
                .extra
                .get("type")
                .and_then(pbi_model::PropValue::as_str)
                .map(str::to_owned);
        }
        if bp.extra.get("pageBinding") != ap.extra.get("pageBinding") {
            pbir_page.page.page_binding = match ap.extra.get("pageBinding") {
                Some(v) => Some(serde_json::from_value(v.to_json()).map_err(|e| {
                    CoreError::Save(format!("page `{page_name}` pageBinding: {e}"))
                })?),
                None => None,
            };
        }
        if bp.visual_interactions != ap.visual_interactions {
            pbir_page.page.visual_interactions = (!ap.visual_interactions.is_empty()).then(|| {
                ap.visual_interactions
                    .iter()
                    .map(|vi| VisualInteractionJson {
                        source: Some(vi.source.clone()),
                        target: Some(vi.target.clone()),
                        interaction_type: Some(vi.kind.as_str().to_owned()),
                        ..VisualInteractionJson::default()
                    })
                    .collect()
            });
        }

        let old_visuals: HashMap<VisualKey, &Visual> =
            bp.visuals.iter().map(|v| (visual_key(v), v)).collect();
        let after_keys: HashSet<VisualKey> = ap.visuals.iter().map(visual_key).collect();

        // Remove deleted visuals and drop their files from `report.files`.
        let mut removed_paths = Vec::new();
        for bv in &bp.visuals {
            if after_keys.contains(&visual_key(bv)) {
                continue;
            }
            if let Some(pos) = pbir_page
                .visuals
                .iter()
                .position(|v| v.visual.name.as_deref().unwrap_or(&v.dir) == bv.name)
            {
                let removed = pbir_page.visuals.remove(pos);
                removed_paths.push(pbir_page.visual_path(&removed));
                if removed.mobile.is_some() {
                    removed_paths.push(pbir_page.visual_mobile_path(&removed));
                }
            }
        }
        for path in removed_paths {
            report.files.shift_remove(&path);
        }

        for av in &ap.visuals {
            let Some(bv) = old_visuals.get(&visual_key(av)) else {
                let vc = visual_to_pbir(av).map_err(|e| CoreError::Save(e.to_string()))?;
                let mobile = av
                    .mobile
                    .as_ref()
                    .map(|m| {
                        mobile_to_pbir(
                            m,
                            &format!("page `{page_name}` visual `{}` mobile", av.name),
                        )
                    })
                    .transpose()
                    .map_err(|e| CoreError::Save(e.to_string()))?;
                pbir_page.visuals.push(PbirVisual {
                    dir: av.name.clone(),
                    visual: vc,
                    mobile,
                });
                continue;
            };
            if bv.objects == av.objects
                && bv.container_objects == av.container_objects
                && bv.filters == av.filters
                && bv.visual_type == av.visual_type
                && bv.projections == av.projections
                && bv.sort == av.sort
                && bv.is_hidden == av.is_hidden
                && bv.parent_group_name == av.parent_group_name
                && bv.display_name == av.display_name
                && bv.mobile == av.mobile
                && bv.extra.get("isDefaultSort") == av.extra.get("isDefaultSort")
                && bv.extra.get("groupMode") == av.extra.get("groupMode")
                && bv.extra.get("syncGroup") == av.extra.get("syncGroup")
                && bv.extra.get("filterSortOrder") == av.extra.get("filterSortOrder")
            {
                continue;
            }
            let visual_name = av.name.as_str();
            let pbir_visual = pbir_page
                .visuals
                .iter_mut()
                .find(|v| v.visual.name.as_deref().unwrap_or(&v.dir) == visual_name)
                .ok_or_else(|| missing(format!("visual `{visual_name}`")))?;
            if (bv.visual_type != av.visual_type
                || bv.projections != av.projections
                || bv.sort != av.sort
                || bv.extra.get("isDefaultSort") != av.extra.get("isDefaultSort"))
                && !av.is_group()
            {
                let rebuilt = visual_to_pbir(av).map_err(|e| CoreError::Save(e.to_string()))?;
                if let (Some(dst), Some(src)) = (pbir_visual.visual.visual.as_mut(), rebuilt.visual)
                {
                    if bv.visual_type != av.visual_type {
                        dst.visual_type = src.visual_type;
                    }
                    if bv.projections != av.projections
                        || bv.sort != av.sort
                        || bv.extra.get("isDefaultSort") != av.extra.get("isDefaultSort")
                    {
                        match (dst.query.as_mut(), src.query) {
                            (Some(dst_q), Some(src_q)) => {
                                if bv.projections != av.projections {
                                    dst_q.query_state = src_q.query_state;
                                }
                                if bv.sort != av.sort
                                    || bv.extra.get("isDefaultSort")
                                        != av.extra.get("isDefaultSort")
                                {
                                    dst_q.sort_definition = src_q.sort_definition;
                                }
                            }
                            (_, src_q) => dst.query = src_q,
                        }
                    }
                }
            }
            if bv.objects != av.objects {
                if av.is_group() {
                    let group = pbir_visual.visual.visual_group.as_mut().ok_or_else(|| {
                        missing(format!("the group configuration of visual `{visual_name}`"))
                    })?;
                    group.objects = (!av.objects.is_null()).then(|| av.objects.clone());
                } else {
                    let json = pbir_visual.visual.visual.as_mut().ok_or_else(|| {
                        missing(format!("the configuration of visual `{visual_name}`"))
                    })?;
                    json.objects = (!av.objects.is_null()).then(|| av.objects.clone());
                }
            }
            if bv.container_objects != av.container_objects && !av.is_group() {
                let json = pbir_visual.visual.visual.as_mut().ok_or_else(|| {
                    missing(format!("the configuration of visual `{visual_name}`"))
                })?;
                json.visual_container_objects =
                    (!av.container_objects.is_null()).then(|| av.container_objects.clone());
            }
            if bv.filters != av.filters {
                patch_filters(
                    &mut pbir_visual.visual.filter_config,
                    &bv.filters,
                    &av.filters,
                )
                .map_err(|f| missing(format!("filter `{f}` of visual `{visual_name}`")))?;
            }
            if bv.extra.get("filterSortOrder") != av.extra.get("filterSortOrder") {
                patch_filter_sort_order(
                    &mut pbir_visual.visual.filter_config,
                    &bv.extra,
                    &av.extra,
                );
            }
            if bv.is_hidden != av.is_hidden {
                pbir_visual.visual.is_hidden = av.is_hidden.then_some(true);
            }
            if bv.parent_group_name != av.parent_group_name {
                pbir_visual.visual.parent_group_name = av.parent_group_name.clone();
            }
            if bv.mobile != av.mobile {
                match (&bv.mobile, &av.mobile, &mut pbir_visual.mobile) {
                    (Some(bm), Some(am), Some(existing)) => {
                        if bm.position != am.position {
                            let pos = existing.position.get_or_insert_with(Default::default);
                            patch_position_json(pos, &bm.position, &am.position)?;
                        }
                        if bm.objects != am.objects {
                            existing.objects = (!am.objects.is_null()).then(|| am.objects.clone());
                        }
                        if bm.container_objects != am.container_objects {
                            existing.visual_container_objects = (!am.container_objects.is_null())
                                .then(|| am.container_objects.clone());
                        }
                    }
                    (_, Some(am), _) => {
                        pbir_visual.mobile = Some(
                            mobile_to_pbir(
                                am,
                                &format!("page `{page_name}` visual `{visual_name}` mobile"),
                            )
                            .map_err(|e| CoreError::Save(e.to_string()))?,
                        );
                    }
                    (_, None, _) => {
                        pbir_visual.mobile = None;
                    }
                }
            }
            if av.is_group() {
                if bv.display_name != av.display_name
                    || bv.extra.get("groupMode") != av.extra.get("groupMode")
                {
                    let group = pbir_visual.visual.visual_group.as_mut().ok_or_else(|| {
                        missing(format!("the group configuration of visual `{visual_name}`"))
                    })?;
                    if bv.display_name != av.display_name {
                        group.display_name = av.display_name.clone();
                    }
                    if bv.extra.get("groupMode") != av.extra.get("groupMode") {
                        group.group_mode = av
                            .extra
                            .get("groupMode")
                            .and_then(pbi_model::PropValue::as_str)
                            .map(str::to_owned);
                    }
                }
            } else if bv.extra.get("syncGroup") != av.extra.get("syncGroup") {
                let json = pbir_visual.visual.visual.as_mut().ok_or_else(|| {
                    missing(format!("the configuration of visual `{visual_name}`"))
                })?;
                json.sync_group = av.extra.get("syncGroup").map(pbi_model::PropValue::to_json);
            }
        }
    }
    Ok(())
}

fn sync_legacy_state(
    legacy: &mut pbi_pbir::LegacyReport,
    before: &Report,
    after: &Report,
) -> Result<(), CoreError> {
    let err = |e: pbi_pbir::PbirError| CoreError::Save(e.to_string());
    if before.filters != after.filters {
        legacy.set_report_filters(&after.filters).map_err(err)?;
    }
    for (bp, ap) in before.pages.iter().zip(&after.pages) {
        if bp == ap {
            continue;
        }
        if bp.filters != ap.filters {
            legacy
                .set_page_filters(&ap.name, &ap.filters)
                .map_err(err)?;
        }
        let old_visuals: HashMap<VisualKey, &Visual> =
            bp.visuals.iter().map(|v| (visual_key(v), v)).collect();
        let after_keys: HashSet<VisualKey> = ap.visuals.iter().map(visual_key).collect();

        for bv in &bp.visuals {
            if !after_keys.contains(&visual_key(bv)) {
                legacy.remove_visual(&ap.name, &bv.name).map_err(err)?;
            }
        }
        for av in &ap.visuals {
            let Some(bv) = old_visuals.get(&visual_key(av)) else {
                legacy.add_visual(&ap.name, av).map_err(err)?;
                continue;
            };
            let visual_type_changed = bv.visual_type != av.visual_type;
            let projections_changed = bv.projections != av.projections;
            if visual_type_changed || projections_changed {
                legacy
                    .sync_visual_type_and_projections(
                        &ap.name,
                        av,
                        visual_type_changed,
                        projections_changed,
                    )
                    .map_err(err)?;
            }
            let objects_changed = bv.objects != av.objects;
            let container_objects_changed = bv.container_objects != av.container_objects;
            let filters_changed = bv.filters != av.filters;
            if objects_changed || container_objects_changed || filters_changed {
                legacy
                    .sync_visual_state(
                        &ap.name,
                        av,
                        objects_changed,
                        container_objects_changed,
                        filters_changed,
                    )
                    .map_err(err)?;
            }
            if bv.mobile != av.mobile {
                legacy.sync_visual_mobile(&ap.name, av).map_err(err)?;
            }
        }
        if bp.visual_interactions != ap.visual_interactions {
            legacy
                .set_page_interactions(&ap.name, &ap.visual_interactions)
                .map_err(err)?;
        }
    }
    Ok(())
}

/// Updates `filterConfig.filterSortOrder` when `extra["filterSortOrder"]` changed.
fn patch_filter_sort_order(
    config: &mut Option<pbi_pbir::pbir::FilterConfigJson>,
    before_extra: &pbi_model::PropertyBag,
    after_extra: &pbi_model::PropertyBag,
) {
    if before_extra.get("filterSortOrder") == after_extra.get("filterSortOrder") {
        return;
    }
    let order = after_extra
        .get("filterSortOrder")
        .and_then(pbi_model::PropValue::as_str)
        .map(str::to_owned);
    if let Some(order) = order {
        let cfg = config.get_or_insert_with(Default::default);
        cfg.filter_sort_order = Some(order);
    } else if let Some(cfg) = config {
        cfg.filter_sort_order = None;
        if cfg.filters.is_none() && cfg.extra.is_empty() && cfg.schema.is_none() {
            *config = None;
        }
    }
}

/// Patches one existing [`pbi_pbir::pbir::FilterJson`] from `after`, preserving
/// unknown keys in `extra` and untouched fields.
fn patch_single_filter(
    json: &mut pbi_pbir::pbir::FilterJson,
    before: &Filter,
    after: &Filter,
) -> Result<(), String> {
    if before.display_name != after.display_name {
        json.display_name = after.display_name.clone();
    }
    if before.kind != after.kind {
        json.filter_type = Some(after.kind.as_str().to_owned());
    }
    if before.ordinal != after.ordinal {
        json.ordinal = after.ordinal.map(Number::from);
    }
    if before.is_hidden_in_view_mode != after.is_hidden_in_view_mode {
        json.is_hidden_in_view_mode = after.is_hidden_in_view_mode.then_some(true);
    }
    if before.is_locked_in_view_mode != after.is_locked_in_view_mode {
        json.is_locked_in_view_mode = after.is_locked_in_view_mode.then_some(true);
    }
    if before.require_single_select != after.require_single_select
        || before.is_inverted_selection_mode != after.is_inverted_selection_mode
    {
        json.objects = pbi_pbir::filter_builder::build_filter_objects(
            after.require_single_select,
            after.is_inverted_selection_mode,
            json.objects.as_ref(),
        );
    }
    if before.condition != after.condition || before.raw != after.raw {
        json.filter = match after.raw.get("filter") {
            Some(def) => Some(serde_json::from_value(def.clone()).map_err(|_| after.name.clone())?),
            None => after
                .condition
                .as_ref()
                .map(pbi_pbir::filter_builder::wrap_condition),
        };
    }
    Ok(())
}

/// Writes the `filter` definition and metadata of every filter in `after` that
/// differs from `before`; the error is the name of a filter not in `config`.
fn patch_filters(
    config: &mut Option<pbi_pbir::pbir::FilterConfigJson>,
    before: &[Filter],
    after: &[Filter],
) -> Result<(), String> {
    let same_names = before.len() == after.len()
        && before
            .iter()
            .zip(after)
            .all(|(b, a)| b.name == a.name && b.field == a.field && b.how_created == a.how_created);
    if same_names {
        for (b, a) in before.iter().zip(after) {
            if b == a {
                continue;
            }
            let json = config
                .as_mut()
                .and_then(|c| c.filters.as_mut())
                .and_then(|list| list.iter_mut().find(|f| f.name.as_deref() == Some(&a.name)))
                .ok_or_else(|| a.name.clone())?;
            patch_single_filter(json, b, a)?;
        }
        return Ok(());
    }

    // Filters were added, removed, reordered, or replaced: preserve existing matching
    // FilterJson entries and serialize new ones via `pbi_pbir::convert::filter_to_json`.
    let existing: HashMap<String, pbi_pbir::pbir::FilterJson> = config
        .as_mut()
        .and_then(|c| c.filters.take())
        .unwrap_or_default()
        .into_iter()
        .filter_map(|f| Some((f.name.clone()?, f)))
        .collect();
    if after.is_empty() {
        if let Some(c) = config
            && c.filter_sort_order.is_none()
            && c.extra.is_empty()
        {
            *config = None;
        }
        return Ok(());
    }
    let mut rebuilt = Vec::with_capacity(after.len());
    for (idx, a) in after.iter().enumerate() {
        if let Some(mut old) = existing.get(&a.name).cloned()
            && let Some(b) = before
                .iter()
                .find(|b| b.name == a.name && b.field == a.field && b.how_created == a.how_created)
        {
            if b != a {
                patch_single_filter(&mut old, b, a)?;
            }
            rebuilt.push(old);
        } else {
            let fj = pbi_pbir::convert::filter_to_json(a, false, &format!("filter #{idx}"))
                .map_err(|_| a.name.clone())?;
            rebuilt.push(fj);
        }
    }
    let cfg = config.get_or_insert_with(Default::default);
    cfg.filters = Some(rebuilt);
    Ok(())
}

/// A JSON number with the shortest text (`100`, not `100.0`).
fn number(v: f64) -> Result<Number, CoreError> {
    if !v.is_finite() {
        return Err(CoreError::Save(format!(
            "the visual position {v} is not a finite number"
        )));
    }
    serde_json::from_str::<Number>(&v.to_string())
        .map_err(|e| CoreError::Save(format!("the visual position {v}: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use pbi_model::{IdGen, Measure, Page, Projection, Table, Visual};
    use serde_json::json;

    fn measure_field(table: &str, name: &str) -> Value {
        json!({
            "field": {"Measure": {"Expression": {"SourceRef": {"Entity": table}}, "Property": name}},
            "queryRef": format!("{table}.{name}"),
            "nativeQueryRef": name
        })
    }

    #[test]
    fn swapped_names_and_a_renamed_table_rewrite_report_json() {
        let mut ids = IdGen::new();
        let measure = |ids: &mut IdGen, name: &str| Measure {
            id: ids.next_id(),
            name: name.into(),
            ..Measure::default()
        };
        let old = Model {
            tables: vec![Table {
                id: ids.next_id(),
                name: "Sales".into(),
                measures: vec![measure(&mut ids, "A"), measure(&mut ids, "B")],
                ..Table::default()
            }],
            ..Model::default()
        };
        let mut new = old.clone();
        let table = new.tables.first_mut().unwrap();
        table.name = "Revenue".into();
        table.measures.first_mut().unwrap().name = "B".into();
        table.measures.last_mut().unwrap().name = "A".into();

        let renames = net_renames(&old, &new, &[], &[]);
        let mut value = json!({
            "projections": [measure_field("Sales", "A"), measure_field("Sales", "B")],
            "filterConfig": {"filters": [{
                "field": {"Measure": {"Expression": {"SourceRef": {"Source": "s"}}, "Property": "A"}},
                "filter": {"From": [{"Name": "s", "Entity": "Sales"}]}
            }]}
        });
        assert!(rename_json(&mut value, &renames));
        assert_eq!(
            value,
            json!({
                "projections": [measure_field("Revenue", "B"), measure_field("Revenue", "A")],
                "filterConfig": {"filters": [{
                    "field": {"Measure": {"Expression": {"SourceRef": {"Source": "s"}}, "Property": "B"}},
                    "filter": {"From": [{"Name": "s", "Entity": "Revenue"}]}
                }]}
            })
        );
        assert!(net_renames(&old, &old, &[], &[]).is_empty());
    }

    #[test]
    fn a_rename_chain_through_a_deleted_name_rewrites_report_json() {
        // A renamed to C and deleted, then B renamed to A.
        let mut ids = IdGen::new();
        let measure = |ids: &mut IdGen, name: &str| Measure {
            id: ids.next_id(),
            name: name.into(),
            ..Measure::default()
        };
        let old = Model {
            tables: vec![Table {
                id: ids.next_id(),
                name: "Sales".into(),
                measures: vec![measure(&mut ids, "A"), measure(&mut ids, "B")],
                ..Table::default()
            }],
            ..Model::default()
        };
        let mut new = old.clone();
        let table = new.tables.first_mut().unwrap();
        table.measures.remove(0);
        table.measures.first_mut().unwrap().name = "A".into();
        let report = |names: [&str; 2]| Report {
            pages: vec![Page {
                visuals: vec![Visual {
                    projections: names
                        .iter()
                        .map(|n| Projection {
                            field: FieldExpr::measure("Sales", *n),
                            query_ref: format!("Sales.{n}"),
                            ..Projection::default()
                        })
                        .collect(),
                    ..Visual::default()
                }],
                ..Page::default()
            }],
            ..Report::default()
        };

        let renames = net_renames(&old, &new, &[report(["A", "B"])], &[report(["C", "A"])]);
        let mut value = json!({
            "projections": [measure_field("Sales", "A"), measure_field("Sales", "B")]
        });
        assert!(rename_json(&mut value, &renames));
        assert_eq!(
            value,
            json!({"projections": [measure_field("Sales", "C"), measure_field("Sales", "A")]})
        );
    }

    #[test]
    fn positions_are_shortest_json_numbers() {
        assert_eq!(number(100.0).unwrap().to_string(), "100");
        assert_eq!(number(12.25).unwrap().to_string(), "12.25");
        assert!(number(f64::NAN).is_err());
    }
}
