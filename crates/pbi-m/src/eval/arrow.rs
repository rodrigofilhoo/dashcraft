//! Conversion of M tables to Arrow record batches.
//!
//! | Arrow type | Accepted cell values |
//! |---|---|
//! | `Utf8` / `LargeUtf8` | any scalar (`Text.From` formatting) |
//! | `Int64` | numbers (rounded half to even), numeric text, logicals |
//! | `Float64` | numbers, numeric text, logicals |
//! | `Boolean` | logicals, `"true"`/`"false"`, numbers |
//! | `Timestamp(Microsecond, tz)` | datetime (as UTC when `tz` is set), date, datetimezone (UTC instant), text |
//! | `Date32` | date, datetime, datetimezone (local date), text |
//! | `Time64(Microsecond)` | time, datetime, text |
//! | `Duration(Microsecond)` | duration, text |
//!
//! `null` cells become Arrow nulls. A cell holding an M error, or a value that cannot be
//! coerced, fails the conversion with an error naming the row and column (Power BI Desktop
//! instead loads such cells as blanks and reports an error count; DashCraft surfaces the error).

use std::collections::HashSet;
use std::sync::Arc;

use arrow::array::{
    ArrayRef, BooleanBuilder, Date32Builder, DurationMicrosecondBuilder, Float64Builder,
    Int64Builder, LargeStringBuilder, StringBuilder, Time64MicrosecondBuilder,
    TimestampMicrosecondBuilder,
};
use arrow::datatypes::{DataType, Field, Schema, TimeUnit};
use arrow::record_batch::{RecordBatch, RecordBatchOptions};
use chrono::{Offset, Timelike, Utc};

use crate::ast::PrimitiveType;
use crate::merror::MError;
use crate::stdlib::convert::{
    self, date_to_epoch_days, datetime_to_epoch_micros, parse_number, round_half_even,
};
use crate::value::{Lazy, TableValue, TypeValue, Value};

/// The Arrow type DashCraft uses for an M column type.
pub fn arrow_type_for(ty: &TypeValue) -> DataType {
    match ty.base() {
        PrimitiveType::Text => DataType::Utf8,
        PrimitiveType::Number => match ty.facet_kind() {
            Some(f) if f.is_integer() => DataType::Int64,
            _ => DataType::Float64,
        },
        PrimitiveType::Logical => DataType::Boolean,
        PrimitiveType::Date => DataType::Date32,
        PrimitiveType::DateTime => DataType::Timestamp(TimeUnit::Microsecond, None),
        PrimitiveType::DateTimeZone => {
            DataType::Timestamp(TimeUnit::Microsecond, Some("UTC".into()))
        }
        PrimitiveType::Time => DataType::Time64(TimeUnit::Microsecond),
        PrimitiveType::Duration => DataType::Duration(TimeUnit::Microsecond),
        _ => DataType::Utf8,
    }
}

fn infer_column_type(ty: &TypeValue, cells: &[Lazy]) -> DataType {
    if !matches!(ty.base(), PrimitiveType::Any | PrimitiveType::AnyNonNull) {
        return arrow_type_for(ty);
    }
    let mut kind = None;
    for c in cells {
        if let Lazy::Value(v) = c {
            if v.is_null() {
                continue;
            }
            let k = v.kind();
            match kind {
                None => kind = Some(k),
                Some(prev) if prev == k => {}
                Some(_) => return DataType::Utf8,
            }
        }
    }
    match kind {
        Some(k) => arrow_type_for(&TypeValue::primitive(k.primitive())),
        None => DataType::Utf8,
    }
}

/// Maximum number of detailed cell errors retained per table conversion.
const MAX_SAMPLE_CELL_ERRORS: usize = 1_000;

/// One cell-level evaluation or type-coercion error recorded during tolerant Arrow load.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellError {
    pub row_index: usize,
    pub column: String,
    pub reason: String,
    pub message: String,
}

/// Result of [`table_to_record_batch_tolerant`].
#[derive(Debug, Clone)]
pub struct TolerantBatchResult {
    pub batch: RecordBatch,
    pub error_row_count: usize,
    pub sample_errors: Vec<CellError>,
}

fn resolve_arrow_columns(
    table: &TableValue,
    expected: Option<&[(String, DataType)]>,
) -> Result<Vec<(String, usize, DataType)>, MError> {
    match expected {
        Some(expected) => {
            let missing: Vec<&str> = expected
                .iter()
                .filter(|(n, _)| table.column_index(n).is_none())
                .map(|(n, _)| n.as_str())
                .collect();
            let extra: Vec<&str> = table
                .column_names()
                .iter()
                .filter(|n| !expected.iter().any(|(e, _)| e.as_str() == &***n))
                .map(|n| &**n)
                .collect();
            if !missing.is_empty() || !extra.is_empty() {
                let mut parts = Vec::new();
                if !missing.is_empty() {
                    parts.push(format!("missing column(s): {}", quote_list(&missing)));
                }
                if !extra.is_empty() {
                    parts.push(format!("unexpected column(s): {}", quote_list(&extra)));
                }
                return Err(MError::expression(format!(
                    "The query result does not match the table's columns: {}.",
                    parts.join("; ")
                )));
            }
            Ok(expected
                .iter()
                .filter_map(|(n, t)| table.column_index(n).map(|i| (n.clone(), i, t.clone())))
                .collect())
        }
        None => Ok((0..table.column_count())
            .map(|i| {
                let ty = table.column_type(i).cloned().unwrap_or_else(TypeValue::any);
                let cells = table.column(i).unwrap_or(&[]);
                (
                    table.column_names()[i].to_string(),
                    i,
                    infer_column_type(&ty, cells),
                )
            })
            .collect()),
    }
}

/// Converts a resolved table to a record batch. With `expected`, the batch has exactly those
/// columns (by name, in that order) coerced to those types; missing and extra columns are
/// reported together in one error. Without it, types are derived from the column types (or
/// from the values for `any` columns).
pub fn table_to_record_batch(
    table: &TableValue,
    expected: Option<&[(String, DataType)]>,
) -> Result<RecordBatch, MError> {
    let columns = resolve_arrow_columns(table, expected)?;
    let mut fields = Vec::with_capacity(columns.len());
    let mut arrays: Vec<ArrayRef> = Vec::with_capacity(columns.len());
    for (name, index, dt) in columns {
        let cells = table.column(index).unwrap_or(&[]);
        arrays.push(build_array(&name, cells, &dt, None)?);
        fields.push(Field::new(name, dt, true));
    }
    let options = RecordBatchOptions::new().with_row_count(Some(table.row_count()));
    RecordBatch::try_new_with_options(Arc::new(Schema::new(fields)), arrays, &options)
        .map_err(|e| MError::Internal(format!("building the Arrow batch failed: {e}")))
}

/// Converts a resolved table to an Arrow `RecordBatch`, replacing cell-level errors and
/// scalar coercion failures with `NULL` and collecting a [`TolerantBatchResult`].
pub fn table_to_record_batch_tolerant(
    table: &TableValue,
    expected: Option<&[(String, DataType)]>,
) -> Result<TolerantBatchResult, MError> {
    let columns = resolve_arrow_columns(table, expected)?;
    let mut fields = Vec::with_capacity(columns.len());
    let mut arrays: Vec<ArrayRef> = Vec::with_capacity(columns.len());
    let mut errors = Vec::new();
    let mut error_rows = HashSet::new();
    for (name, index, dt) in columns {
        let cells = table.column(index).unwrap_or(&[]);
        let mut sink = ErrorSink {
            errors: &mut errors,
            error_rows: &mut error_rows,
        };
        arrays.push(build_array(&name, cells, &dt, Some(&mut sink))?);
        fields.push(Field::new(name, dt, true));
    }
    let options = RecordBatchOptions::new().with_row_count(Some(table.row_count()));
    let batch = RecordBatch::try_new_with_options(Arc::new(Schema::new(fields)), arrays, &options)
        .map_err(|e| MError::Internal(format!("building the Arrow batch failed: {e}")))?;
    Ok(TolerantBatchResult {
        batch,
        error_row_count: error_rows.len(),
        sample_errors: errors,
    })
}

struct ErrorSink<'a> {
    errors: &'a mut Vec<CellError>,
    error_rows: &'a mut HashSet<usize>,
}

impl ErrorSink<'_> {
    fn record(&mut self, row: usize, column: &str, reason: &str, message: String) {
        self.error_rows.insert(row);
        if self.errors.len() < MAX_SAMPLE_CELL_ERRORS {
            self.errors.push(CellError {
                row_index: row,
                column: column.to_owned(),
                reason: reason.to_owned(),
                message,
            });
        }
    }
}

fn quote_list(names: &[&str]) -> String {
    names
        .iter()
        .map(|n| format!("'{n}'"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn cell_value(column: &str, row: usize, cell: &Lazy) -> Result<Value, MError> {
    cell.resolved()
        .map(Value::into_plain)
        .map_err(|e| e.with_context(&format!("Row {}, column '{column}'", row + 1)))
}

fn coerce_error(column: &str, row: usize, v: &Value, target: &str) -> MError {
    MError::data_format(format!(
        "Row {}, column '{column}': cannot convert {} to {target}.",
        row + 1,
        crate::value::format::describe(v)
    ))
}

fn build_array(
    column: &str,
    cells: &[Lazy],
    dt: &DataType,
    mut sink: Option<&mut ErrorSink<'_>>,
) -> Result<ArrayRef, MError> {
    let utc = Utc.fix();
    macro_rules! fill {
        ($builder:expr, $target:expr, |$v:ident| $conv:expr) => {{
            let mut b = $builder;
            for (row, cell) in cells.iter().enumerate() {
                let $v = match cell_value(column, row, cell) {
                    Ok(v) => v,
                    Err(e) => {
                        if let Some(s) = sink.as_deref_mut() {
                            s.record(row, column, "Evaluation.Error", e.to_string());
                            b.append_null();
                            continue;
                        }
                        return Err(e);
                    }
                };
                if $v.is_null() {
                    b.append_null();
                    continue;
                }
                let converted: Option<_> = $conv;
                match converted {
                    Some(x) => b.append_value(x),
                    None => {
                        let err = coerce_error(column, row, &$v, $target);
                        if let Some(s) = sink.as_deref_mut() {
                            s.record(row, column, "DataFormat.Error", err.to_string());
                            b.append_null();
                            continue;
                        }
                        return Err(err);
                    }
                }
            }
            Arc::new(b.finish()) as ArrayRef
        }};
    }
    Ok(match dt {
        DataType::Utf8 => fill!(StringBuilder::new(), "text", |v| text_of(&v)),
        DataType::LargeUtf8 => fill!(LargeStringBuilder::new(), "text", |v| text_of(&v)),
        DataType::Int64 => fill!(Int64Builder::new(), "Int64", |v| number_of(&v)
            .map(|n| round_half_even(n, 0))
            .filter(|n| n.is_finite() && n.abs() < 9.2e18)
            .map(|n| n as i64)),
        DataType::Float64 => fill!(Float64Builder::new(), "Float64", |v| number_of(&v)),
        DataType::Boolean => fill!(BooleanBuilder::new(), "Boolean", |v| match &v {
            Value::Logical(b) => Some(*b),
            Value::Number(n) => Some(*n != 0.0),
            Value::Decimal(d) => Some(d.mantissa != 0),
            Value::Text(_) => convert::to_logical(&v).ok().and_then(|x| x.as_logical()),
            _ => None,
        }),
        DataType::Timestamp(TimeUnit::Microsecond, tz) => {
            let builder = match tz {
                Some(tz) => TimestampMicrosecondBuilder::new().with_timezone(tz.clone()),
                None => TimestampMicrosecondBuilder::new(),
            };
            fill!(builder, "datetime", |v| match &v {
                Value::DateTimeZone(d) => Some(d.timestamp_micros()),
                _ => match convert::to_datetime(&v, utc) {
                    Ok(Value::DateTime(d)) => Some(datetime_to_epoch_micros(d)),
                    _ => None,
                },
            })
        }
        DataType::Date32 => fill!(
            Date32Builder::new(),
            "date",
            |v| match convert::to_date(&v) {
                Ok(Value::Date(d)) => Some(date_to_epoch_days(d)),
                _ => None,
            }
        ),
        DataType::Time64(TimeUnit::Microsecond) => {
            fill!(
                Time64MicrosecondBuilder::new(),
                "time",
                |v| match convert::to_time(&v) {
                    Ok(Value::Time(t)) => Some(
                        i64::from(t.num_seconds_from_midnight()) * 1_000_000
                            + i64::from(t.nanosecond() % 1_000_000_000) / 1_000,
                    ),
                    _ => None,
                }
            )
        }
        DataType::Duration(TimeUnit::Microsecond) => {
            fill!(
                DurationMicrosecondBuilder::new(),
                "duration",
                |v| match convert::to_duration(&v) {
                    Ok(Value::Duration(d)) => d.num_microseconds(),
                    _ => None,
                }
            )
        }
        other => {
            return Err(MError::expression(format!(
                "Column '{column}': Arrow type {other} is not supported (use Utf8, Int64, Float64, Boolean, Timestamp(µs), Date32, Time64(µs) or Duration(µs))."
            )));
        }
    })
}

fn text_of(v: &Value) -> Option<String> {
    crate::value::format::value_to_text(v)
}

fn number_of(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => Some(*n),
        Value::Decimal(d) => Some(crate::value::decimal::decimal_to_f64(*d)),
        Value::Logical(b) => Some(if *b { 1.0 } else { 0.0 }),
        Value::Text(t) => parse_number(t),
        _ => None,
    }
}

/// Converts an Arrow `RecordBatch` into an M [`TableValue`].
pub fn record_batch_to_table(batch: &RecordBatch) -> Result<TableValue, MError> {
    use ::arrow::array::{
        Array as _, BooleanArray, Date32Array, Date64Array, Float32Array, Float64Array, Int8Array,
        Int16Array, Int32Array, Int64Array, LargeStringArray, StringArray, Time64MicrosecondArray,
        TimestampMicrosecondArray, UInt8Array, UInt16Array, UInt32Array, UInt64Array,
    };
    use chrono::{DateTime, NaiveDate, TimeDelta, Utc};

    let schema = batch.schema();
    let names: Vec<Arc<str>> = schema
        .fields()
        .iter()
        .map(|f| Arc::<str>::from(f.name().as_str()))
        .collect();
    let n_rows = batch.num_rows();
    let n_cols = batch.num_columns();
    let mut rows: Vec<Vec<Lazy>> = (0..n_rows).map(|_| Vec::with_capacity(n_cols)).collect();

    for col_idx in 0..n_cols {
        let arr = batch.column(col_idx);
        for (row_idx, row) in rows.iter_mut().enumerate() {
            if arr.is_null(row_idx) {
                row.push(Lazy::Value(Value::Null));
                continue;
            }
            let val = if let Some(a) = arr.as_any().downcast_ref::<StringArray>() {
                Value::text(a.value(row_idx).to_owned())
            } else if let Some(a) = arr.as_any().downcast_ref::<LargeStringArray>() {
                Value::text(a.value(row_idx).to_owned())
            } else if let Some(a) = arr.as_any().downcast_ref::<Int64Array>() {
                Value::Number(a.value(row_idx) as f64)
            } else if let Some(a) = arr.as_any().downcast_ref::<Int32Array>() {
                Value::Number(f64::from(a.value(row_idx)))
            } else if let Some(a) = arr.as_any().downcast_ref::<Int16Array>() {
                Value::Number(f64::from(a.value(row_idx)))
            } else if let Some(a) = arr.as_any().downcast_ref::<Int8Array>() {
                Value::Number(f64::from(a.value(row_idx)))
            } else if let Some(a) = arr.as_any().downcast_ref::<UInt64Array>() {
                Value::Number(a.value(row_idx) as f64)
            } else if let Some(a) = arr.as_any().downcast_ref::<UInt32Array>() {
                Value::Number(f64::from(a.value(row_idx)))
            } else if let Some(a) = arr.as_any().downcast_ref::<UInt16Array>() {
                Value::Number(f64::from(a.value(row_idx)))
            } else if let Some(a) = arr.as_any().downcast_ref::<UInt8Array>() {
                Value::Number(f64::from(a.value(row_idx)))
            } else if let Some(a) = arr.as_any().downcast_ref::<Float64Array>() {
                Value::Number(a.value(row_idx))
            } else if let Some(a) = arr.as_any().downcast_ref::<Float32Array>() {
                Value::Number(f64::from(a.value(row_idx)))
            } else if let Some(a) = arr.as_any().downcast_ref::<BooleanArray>() {
                Value::Logical(a.value(row_idx))
            } else if let Some(a) = arr.as_any().downcast_ref::<Date32Array>() {
                let d = NaiveDate::from_num_days_from_ce_opt(a.value(row_idx) + 719_163)
                    .unwrap_or_default();
                Value::Date(d)
            } else if let Some(a) = arr.as_any().downcast_ref::<Date64Array>() {
                let dt = DateTime::<Utc>::from_timestamp_millis(a.value(row_idx))
                    .unwrap_or_default()
                    .naive_utc();
                Value::DateTime(dt)
            } else if let Some(a) = arr.as_any().downcast_ref::<TimestampMicrosecondArray>() {
                let dt = DateTime::<Utc>::from_timestamp_micros(a.value(row_idx))
                    .unwrap_or_default()
                    .naive_utc();
                Value::DateTime(dt)
            } else if let Some(a) = arr.as_any().downcast_ref::<Time64MicrosecondArray>() {
                let secs = (a.value(row_idx) / 1_000_000) as u32;
                let micros = (a.value(row_idx) % 1_000_000) as u32;
                let t = chrono::NaiveTime::from_num_seconds_from_midnight_opt(secs, micros * 1_000)
                    .unwrap_or_default();
                Value::Time(t)
            } else {
                let formatted =
                    ::arrow::util::display::array_value_to_string(arr, row_idx).unwrap_or_default();
                Value::text(formatted)
            };
            let _ = TimeDelta::zero();
            row.push(Lazy::Value(val));
        }
    }
    TableValue::from_rows(names, rows)
}
