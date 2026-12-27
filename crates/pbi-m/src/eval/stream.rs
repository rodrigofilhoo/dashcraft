//! Lazy chunked table streaming in batches of [`STREAM_BATCH_ROWS`] rows.
//!
//! Enables pipelines such as `Csv.Document(500k rows) |> Table.SelectRows(...) |> Table.FirstN(100)`
//! to execute in bounded memory without materializing all intermediate rows.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::merror::{LimitKind, MError};
use crate::value::{Lazy, TableValue, TypeValue, Value};

type Column = (Arc<str>, TypeValue, Arc<Vec<Lazy>>);

/// Standard Power Query streaming chunk size (within the 4,096–16,384 row window).
pub const STREAM_BATCH_ROWS: usize = 8_192;

/// One materialized chunk of rows produced by a [`TableStream`].
#[derive(Debug, Clone)]
pub struct TableChunk {
    pub names: Vec<Arc<str>>,
    pub types: Vec<TypeValue>,
    pub columns: Vec<Vec<Lazy>>,
    pub row_count: usize,
}

impl TableChunk {
    /// Converts a [`TableValue`] slice `[offset..offset+len]` into a chunk.
    #[must_use]
    pub fn from_table_slice(table: &TableValue, offset: usize, len: usize) -> Self {
        let end = (offset + len).min(table.row_count());
        let actual_len = end.saturating_sub(offset);
        let names = table.column_names().to_vec();
        let types: Vec<TypeValue> = (0..table.column_count())
            .map(|c| table.column_type(c).cloned().unwrap_or_else(TypeValue::any))
            .collect();
        let columns: Vec<Vec<Lazy>> = (0..table.column_count())
            .map(|c| {
                table
                    .column(c)
                    .map(|col| col[offset..end].to_vec())
                    .unwrap_or_default()
            })
            .collect();
        Self {
            names,
            types,
            columns,
            row_count: actual_len,
        }
    }

    /// Converts this single chunk into a [`TableValue`].
    pub fn into_table(self) -> Result<TableValue, MError> {
        let cols: Vec<Arc<Vec<Lazy>>> = self.columns.into_iter().map(Arc::new).collect();
        TableValue::new(self.names, self.types, cols)
    }
}

/// A lazy, pull-based stream of [`TableChunk`]s.
pub struct TableStream {
    source: Box<dyn ChunkSource>,
}

impl std::fmt::Debug for TableStream {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TableStream").finish_non_exhaustive()
    }
}

/// Pull-based chunk producer.
pub trait ChunkSource: Send {
    fn next_chunk(&mut self, cancel: Option<&AtomicBool>) -> Result<Option<TableChunk>, MError>;
}

fn check_cancel(cancel: Option<&AtomicBool>) -> Result<(), MError> {
    if let Some(flag) = cancel
        && flag.load(Ordering::Relaxed)
    {
        return Err(MError::Cancelled);
    }
    Ok(())
}

impl TableStream {
    /// Wraps a [`ChunkSource`].
    #[must_use]
    pub fn new(source: impl ChunkSource + 'static) -> Self {
        Self {
            source: Box::new(source),
        }
    }

    /// Streams an existing [`TableValue`] in chunks of [`STREAM_BATCH_ROWS`].
    #[must_use]
    pub fn from_table(table: TableValue) -> Self {
        Self::new(TableSliceSource {
            table,
            offset: 0,
            batch_size: STREAM_BATCH_ROWS,
        })
    }

    /// Streams CSV bytes lazily in chunks of [`STREAM_BATCH_ROWS`] rows.
    pub fn from_csv_bytes(bytes: &[u8], delimiter: u8, has_headers: bool) -> Result<Self, MError> {
        let text = String::from_utf8_lossy(bytes)
            .trim_start_matches('\u{feff}')
            .to_owned();
        let mut reader = csv::ReaderBuilder::new()
            .delimiter(delimiter)
            .has_headers(false)
            .flexible(true)
            .from_reader(std::io::Cursor::new(text.into_bytes()));
        let mut records = reader.records();
        let names: Vec<Arc<str>> = if has_headers {
            match records.next() {
                Some(Ok(hdr)) => hdr.iter().map(Arc::<str>::from).collect(),
                Some(Err(e)) => return Err(MError::data_format(format!("CSV header error: {e}"))),
                None => Vec::new(),
            }
        } else {
            Vec::new()
        };
        Ok(Self::new(CsvChunkSource {
            records: records
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| MError::data_format(format!("CSV parse error: {e}")))?,
            names,
            pos: 0,
            batch_size: STREAM_BATCH_ROWS,
        }))
    }

    /// Pulls the next chunk of up to [`STREAM_BATCH_ROWS`] rows.
    pub fn next_chunk(
        &mut self,
        cancel: Option<&AtomicBool>,
    ) -> Result<Option<TableChunk>, MError> {
        check_cancel(cancel)?;
        self.source.next_chunk(cancel)
    }

    /// Filters rows lazily per chunk using `pred(row_values) -> Result<bool, MError>`.
    #[must_use]
    pub fn select_rows<F>(self, pred: F) -> Self
    where
        F: Fn(&[Value]) -> Result<bool, MError> + Send + 'static,
    {
        Self::new(FilterSource {
            inner: self.source,
            pred: Box::new(pred),
        })
    }

    /// Takes at most `limit` rows, stopping upstream iteration immediately once reached.
    #[must_use]
    pub fn first_n(self, limit: usize) -> Self {
        Self::new(FirstNSource {
            inner: self.source,
            remaining: limit,
        })
    }

    /// Skips the first `skip` rows lazily across chunks.
    #[must_use]
    pub fn skip(self, skip: usize) -> Self {
        Self::new(SkipSource {
            inner: self.source,
            remaining: skip,
        })
    }

    /// Selects a subset of columns by name.
    #[must_use]
    pub fn select_columns(self, columns: Vec<String>) -> Self {
        Self::new(SelectColumnsSource {
            inner: self.source,
            columns,
        })
    }

    /// Combines multiple streams sequentially.
    #[must_use]
    pub fn combine(streams: Vec<TableStream>) -> Self {
        Self::new(CombineSource {
            streams: streams.into_iter().map(|s| s.source).collect(),
            index: 0,
        })
    }

    /// Materializes remaining chunks into a [`TableValue`], enforcing an optional row limit.
    pub fn collect_all(
        mut self,
        max_rows: Option<usize>,
        cancel: Option<&AtomicBool>,
    ) -> Result<TableValue, MError> {
        let mut names: Option<Vec<Arc<str>>> = None;
        let mut types: Vec<TypeValue> = Vec::new();
        let mut columns: Vec<Vec<Lazy>> = Vec::new();
        let mut total_rows = 0usize;

        while let Some(chunk) = self.next_chunk(cancel)? {
            if chunk.row_count == 0 {
                continue;
            }
            total_rows = total_rows.saturating_add(chunk.row_count);
            if let Some(limit) = max_rows
                && total_rows > limit
            {
                return Err(MError::limit(LimitKind::Rows, limit as u64));
            }
            if names.is_none() {
                names = Some(chunk.names);
                types = chunk.types;
                columns = chunk.columns;
            } else {
                for (ci, col) in chunk.columns.into_iter().enumerate() {
                    if let Some(dst) = columns.get_mut(ci) {
                        dst.extend(col);
                    }
                }
            }
        }

        let names = names.unwrap_or_default();
        let built: Vec<Column> = names
            .into_iter()
            .zip(types)
            .zip(columns)
            .map(|((n, t), c)| (n, t, Arc::new(c)))
            .collect();
        let col_names = built.iter().map(|(n, _, _)| n.clone()).collect();
        let col_types = built.iter().map(|(_, t, _)| t.clone()).collect();
        let col_cells = built.into_iter().map(|(_, _, c)| c).collect();
        TableValue::new(col_names, col_types, col_cells)
    }
}

struct TableSliceSource {
    table: TableValue,
    offset: usize,
    batch_size: usize,
}

impl ChunkSource for TableSliceSource {
    fn next_chunk(&mut self, cancel: Option<&AtomicBool>) -> Result<Option<TableChunk>, MError> {
        check_cancel(cancel)?;
        if self.offset >= self.table.row_count() {
            return Ok(None);
        }
        let chunk = TableChunk::from_table_slice(&self.table, self.offset, self.batch_size);
        self.offset += chunk.row_count;
        Ok(Some(chunk))
    }
}

struct CsvChunkSource {
    records: Vec<csv::StringRecord>,
    names: Vec<Arc<str>>,
    pos: usize,
    batch_size: usize,
}

impl ChunkSource for CsvChunkSource {
    fn next_chunk(&mut self, cancel: Option<&AtomicBool>) -> Result<Option<TableChunk>, MError> {
        check_cancel(cancel)?;
        if self.pos >= self.records.len() {
            return Ok(None);
        }
        let end = (self.pos + self.batch_size).min(self.records.len());
        let slice = &self.records[self.pos..end];
        self.pos = end;

        if self.names.is_empty() && !slice.is_empty() {
            let width = slice.iter().map(csv::StringRecord::len).max().unwrap_or(0);
            self.names = (1..=width)
                .map(|i| Arc::<str>::from(format!("Column{i}")))
                .collect();
        }
        let n_cols = self.names.len();
        let mut columns = vec![Vec::with_capacity(slice.len()); n_cols];
        for rec in slice {
            for (ci, col) in columns.iter_mut().enumerate() {
                let cell = rec.get(ci).unwrap_or("");
                col.push(Lazy::Value(Value::text(cell)));
            }
        }
        let types = vec![TypeValue::any(); n_cols];
        Ok(Some(TableChunk {
            names: self.names.clone(),
            types,
            columns,
            row_count: slice.len(),
        }))
    }
}

type RowPred = Box<dyn Fn(&[Value]) -> Result<bool, MError> + Send>;

struct FilterSource {
    inner: Box<dyn ChunkSource>,
    pred: RowPred,
}

impl ChunkSource for FilterSource {
    fn next_chunk(&mut self, cancel: Option<&AtomicBool>) -> Result<Option<TableChunk>, MError> {
        while let Some(chunk) = self.inner.next_chunk(cancel)? {
            check_cancel(cancel)?;
            let n_cols = chunk.columns.len();
            let mut out_cols = vec![Vec::new(); n_cols];
            let mut kept = 0usize;
            let mut row_vals = Vec::with_capacity(n_cols);

            for r in 0..chunk.row_count {
                row_vals.clear();
                for col in &chunk.columns {
                    let v = col[r].resolved()?;
                    row_vals.push(v);
                }
                if (self.pred)(&row_vals)? {
                    for (ci, col) in chunk.columns.iter().enumerate() {
                        out_cols[ci].push(col[r].clone());
                    }
                    kept += 1;
                }
            }
            if kept > 0 {
                return Ok(Some(TableChunk {
                    names: chunk.names,
                    types: chunk.types,
                    columns: out_cols,
                    row_count: kept,
                }));
            }
        }
        Ok(None)
    }
}

struct FirstNSource {
    inner: Box<dyn ChunkSource>,
    remaining: usize,
}

impl ChunkSource for FirstNSource {
    fn next_chunk(&mut self, cancel: Option<&AtomicBool>) -> Result<Option<TableChunk>, MError> {
        if self.remaining == 0 {
            return Ok(None);
        }
        let Some(mut chunk) = self.inner.next_chunk(cancel)? else {
            return Ok(None);
        };
        if chunk.row_count > self.remaining {
            let take = self.remaining;
            for col in &mut chunk.columns {
                col.truncate(take);
            }
            chunk.row_count = take;
            self.remaining = 0;
        } else {
            self.remaining -= chunk.row_count;
        }
        Ok(Some(chunk))
    }
}

struct SkipSource {
    inner: Box<dyn ChunkSource>,
    remaining: usize,
}

impl ChunkSource for SkipSource {
    fn next_chunk(&mut self, cancel: Option<&AtomicBool>) -> Result<Option<TableChunk>, MError> {
        while let Some(mut chunk) = self.inner.next_chunk(cancel)? {
            if self.remaining == 0 {
                return Ok(Some(chunk));
            }
            if self.remaining >= chunk.row_count {
                self.remaining -= chunk.row_count;
                continue;
            }
            let drop_n = self.remaining;
            self.remaining = 0;
            for col in &mut chunk.columns {
                col.drain(..drop_n);
            }
            chunk.row_count -= drop_n;
            return Ok(Some(chunk));
        }
        Ok(None)
    }
}

struct SelectColumnsSource {
    inner: Box<dyn ChunkSource>,
    columns: Vec<String>,
}

impl ChunkSource for SelectColumnsSource {
    fn next_chunk(&mut self, cancel: Option<&AtomicBool>) -> Result<Option<TableChunk>, MError> {
        let Some(chunk) = self.inner.next_chunk(cancel)? else {
            return Ok(None);
        };
        let mut names = Vec::with_capacity(self.columns.len());
        let mut types = Vec::with_capacity(self.columns.len());
        let mut cols = Vec::with_capacity(self.columns.len());
        for wanted in &self.columns {
            let idx = chunk
                .names
                .iter()
                .position(|n| n.as_ref() == wanted.as_str())
                .ok_or_else(|| {
                    MError::expression(format!("The column '{wanted}' of the table wasn't found."))
                })?;
            names.push(chunk.names[idx].clone());
            types.push(chunk.types[idx].clone());
            cols.push(chunk.columns[idx].clone());
        }
        Ok(Some(TableChunk {
            names,
            types,
            columns: cols,
            row_count: chunk.row_count,
        }))
    }
}

struct CombineSource {
    streams: Vec<Box<dyn ChunkSource>>,
    index: usize,
}

impl ChunkSource for CombineSource {
    fn next_chunk(&mut self, cancel: Option<&AtomicBool>) -> Result<Option<TableChunk>, MError> {
        while self.index < self.streams.len() {
            if let Some(chunk) = self.streams[self.index].next_chunk(cancel)? {
                return Ok(Some(chunk));
            }
            self.index += 1;
        }
        Ok(None)
    }
}
