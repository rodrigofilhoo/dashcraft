//! Data-source connectors.
//!
//! M code never touches the file system or the network directly. The only data source is
//! `AzureStorage.Blobs(containerUrl)`, served by a [`BlobResolver`]:
//!
//! * [`MapBlobResolver`] — offline: maps container URLs and blob names to local files listed in
//!   a `blob-map.json`;
//! * [`NoBlobResolver`] — no data source configured (the default);
//! * a future Azure resolver (SAS token or `az` token from the OS keychain) implements the same
//!   trait; [`BlobResolver::open_limited`] lets it stream with a size cap.
//!
//! Other connectors (`File.Contents`, `Web.Contents`, `Sql.Database`, ...) evaluate to
//! [`MError::Unsupported`].

mod azure;
pub mod excel_legacy;
pub mod host;
mod local;
mod map;
pub mod pdf;

use std::fmt;

use chrono::{DateTime, Utc};

pub(crate) use azure::azure_storage_blobs;
pub use host::{
    DataSourceHost, FoldAgg, FoldAggFn, FoldBinOp, FoldDialect, FoldExpr, FoldHandle,
    FoldInspection, FoldJoinKind, FoldPlan, FoldStatus, FoldStep, NativeQueryResult,
    NoDataSourceHost,
};
pub(crate) use local::{
    excel_workbook, file_contents, folder_contents, folder_files, parquet_document, xml_document,
    xml_tables,
};
pub use map::MapBlobResolver;
pub(crate) use pdf::pdf_tables;

use crate::merror::{LimitKind, MError, ResolverError, ResolverErrorKind};

/// A blob in a container listing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlobEntry {
    /// The full blob name, e.g. `sales/orders.csv`.
    pub name: String,
    pub size: Option<u64>,
    pub modified: Option<DateTime<Utc>>,
}

/// Lists and reads blobs of Azure Storage containers.
pub trait BlobResolver: Send + Sync + fmt::Debug {
    /// Lists the blobs of a container (`https://account.blob.core.windows.net/container`).
    fn list(&self, container_url: &str) -> Result<Vec<BlobEntry>, ResolverError>;

    /// Reads a blob's content.
    fn open(&self, container_url: &str, name: &str) -> Result<Vec<u8>, ResolverError>;

    /// Reads a blob's content, failing with [`MError::LimitExceeded`] if it is larger than
    /// `max_bytes`. Implementations should check the size before reading.
    fn open_limited(
        &self,
        container_url: &str,
        name: &str,
        max_bytes: u64,
    ) -> Result<Vec<u8>, MError> {
        let bytes = self.open(container_url, name)?;
        if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > max_bytes {
            return Err(MError::limit(LimitKind::Bytes, max_bytes));
        }
        Ok(bytes)
    }
}

/// An entry returned by [`LocalFileResolver::list_folder`] (`Folder.Files` / `Folder.Contents`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalFileEntry {
    pub name: String,
    pub extension: String,
    pub folder_path: String,
    pub full_path: String,
    pub date_accessed: Option<DateTime<Utc>>,
    pub date_modified: Option<DateTime<Utc>>,
    pub date_created: Option<DateTime<Utc>>,
    pub size: Option<u64>,
    pub hidden: bool,
}

/// Resolves local files and folders for `File.Contents`, `Folder.Files`, and `Folder.Contents`
/// when explicitly enabled (for example through `PathPolicy` in `pbi-ops`).
pub trait LocalFileResolver: Send + Sync + fmt::Debug {
    fn read_file(&self, path: &str, max_bytes: u64) -> Result<Vec<u8>, MError>;
    fn list_folder(&self, path: &str, recursive: bool) -> Result<Vec<LocalFileEntry>, MError>;
    fn open_file(&self, _path: &str) -> Result<std::fs::File, MError> {
        Err(MError::expression(
            "Direct file handle opening is not supported by this resolver.",
        ))
    }
}

/// The resolver used when no blob mapping is configured: every request fails with a clear
/// "offline" error.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoBlobResolver;

impl NoBlobResolver {
    fn error(container_url: &str) -> ResolverError {
        ResolverError::new(
            ResolverErrorKind::Offline,
            format!(
                "offline: no blob mapping configured for AzureStorage.Blobs(\"{container_url}\"). Provide a blob-map.json (--blob-map) or use \"Load CSV manually…\"."
            ),
        )
    }
}

impl BlobResolver for NoBlobResolver {
    fn list(&self, container_url: &str) -> Result<Vec<BlobEntry>, ResolverError> {
        Err(Self::error(container_url))
    }

    fn open(&self, container_url: &str, _name: &str) -> Result<Vec<u8>, ResolverError> {
        Err(Self::error(container_url))
    }
}

/// Normalizes a container URL for lookups: trims whitespace and trailing slashes and lowercases
/// the scheme and host.
pub fn normalize_container_url(url: &str) -> String {
    let url = url.trim().trim_end_matches('/');
    match url.find("://") {
        Some(i) => {
            let host_end = url[i + 3..].find('/').map_or(url.len(), |j| i + 3 + j);
            let mut s = url[..host_end].to_ascii_lowercase();
            s.push_str(&url[host_end..]);
            s
        }
        None => url.to_owned(),
    }
}
