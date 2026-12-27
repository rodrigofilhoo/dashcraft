//! Tabular result representation and the value/type system.
//!
//! Independent design modelled on the observable Power Query type set
//! (null, logical, number, text, date, time, datetime, binary) plus an explicit
//! per-cell error value (the original connector raises cell-level errors such as
//! `DataFormat.Error` for spreadsheet `#DIV/0!` cells instead of failing the table).

use chrono::{NaiveDate, NaiveDateTime, NaiveTime};
use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DataType {
    Any,
    Null,
    Logical,
    Int64,
    Number,
    /// Fixed decimal kept as text-backed exact value (precision, scale).
    Decimal,
    Text,
    Date,
    Time,
    DateTime,
    Binary,
}

impl DataType {
    pub fn name(&self) -> &'static str {
        match self {
            DataType::Any => "any",
            DataType::Null => "null",
            DataType::Logical => "logical",
            DataType::Int64 => "Int64.Type",
            DataType::Number => "number",
            DataType::Decimal => "Decimal.Type",
            DataType::Text => "text",
            DataType::Date => "date",
            DataType::Time => "time",
            DataType::DateTime => "datetime",
            DataType::Binary => "binary",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CellError {
    pub reason: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Value {
    Null,
    Logical(bool),
    Int64(i64),
    Number(f64),
    /// Exact decimal as canonical text (e.g. "12345.6789"); never routed through f64.
    Decimal(String),
    Text(String),
    Date(NaiveDate),
    Time(NaiveTime),
    DateTime(NaiveDateTime),
    Binary(Vec<u8>),
    /// Boxed so the common variants keep `Value` at 32 bytes.
    Error(Box<CellError>),
}

impl Value {
    pub fn data_type(&self) -> DataType {
        match self {
            Value::Null => DataType::Null,
            Value::Logical(_) => DataType::Logical,
            Value::Int64(_) => DataType::Int64,
            Value::Number(_) => DataType::Number,
            Value::Decimal(_) => DataType::Decimal,
            Value::Text(_) => DataType::Text,
            Value::Date(_) => DataType::Date,
            Value::Time(_) => DataType::Time,
            Value::DateTime(_) => DataType::DateTime,
            Value::Binary(_) => DataType::Binary,
            Value::Error(_) => DataType::Any,
        }
    }
    pub fn is_null(&self) -> bool {
        matches!(self, Value::Null)
    }
    pub fn text(s: impl Into<String>) -> Value {
        Value::Text(s.into())
    }
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Int64(i) => Some(*i as f64),
            Value::Number(n) => Some(*n),
            Value::Decimal(d) => d.parse().ok(),
            _ => None,
        }
    }
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Text(s) => Some(s),
            _ => None,
        }
    }
    /// Total ordering used by local sort / group (nulls first, like ascending sort in PQ).
    pub fn cmp_total(&self, other: &Value) -> std::cmp::Ordering {
        use std::cmp::Ordering::*;
        match (self, other) {
            (Value::Null, Value::Null) => Equal,
            (Value::Null, _) => Less,
            (_, Value::Null) => Greater,
            (a, b) => {
                if let (Some(x), Some(y)) = (a.as_f64(), b.as_f64()) {
                    return x.partial_cmp(&y).unwrap_or(Equal);
                }
                match (a, b) {
                    (Value::Text(x), Value::Text(y)) => x.cmp(y),
                    (Value::Logical(x), Value::Logical(y)) => x.cmp(y),
                    (Value::Date(x), Value::Date(y)) => x.cmp(y),
                    (Value::Time(x), Value::Time(y)) => x.cmp(y),
                    (Value::DateTime(x), Value::DateTime(y)) => x.cmp(y),
                    (Value::Binary(x), Value::Binary(y)) => x.cmp(y),
                    _ => format!("{a}").cmp(&format!("{b}")),
                }
            }
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Null => write!(f, "null"),
            Value::Logical(b) => write!(f, "{}", if *b { "TRUE" } else { "FALSE" }),
            Value::Int64(i) => write!(f, "{i}"),
            Value::Number(n) => {
                if n.fract() == 0.0 && n.abs() < 1e15 {
                    write!(f, "{}", *n as i64)
                } else {
                    write!(f, "{n}")
                }
            }
            Value::Decimal(d) => write!(f, "{d}"),
            Value::Text(s) => write!(f, "{s}"),
            Value::Date(d) => write!(f, "{}", d.format("%Y-%m-%d")),
            Value::Time(t) => write!(f, "{}", t.format("%H:%M:%S")),
            Value::DateTime(dt) => write!(f, "{}", dt.format("%Y-%m-%d %H:%M:%S")),
            Value::Binary(b) => write!(f, "[Binary {} bytes]", b.len()),
            Value::Error(e) => write!(f, "Error: {}", e.reason),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Column {
    pub name: String,
    pub data_type: DataType,
    pub nullable: bool,
}

impl Column {
    pub fn new(name: impl Into<String>, data_type: DataType) -> Self {
        Column {
            name: name.into(),
            data_type,
            nullable: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Schema {
    pub columns: Vec<Column>,
    /// Key columns (primary/unique key) when the source reports them.
    pub keys: Vec<Vec<String>>,
}

impl Schema {
    pub fn new(columns: Vec<Column>) -> Self {
        Schema {
            columns,
            keys: vec![],
        }
    }
    pub fn index_of(&self, name: &str) -> Option<usize> {
        self.columns.iter().position(|c| c.name == name)
    }
    pub fn names(&self) -> Vec<String> {
        self.columns.iter().map(|c| c.name.clone()).collect()
    }
}

/// Row-major materialized table.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Table {
    pub schema: Schema,
    pub rows: Vec<Vec<Value>>,
}

impl Table {
    pub fn new(schema: Schema, rows: Vec<Vec<Value>>) -> Self {
        Table { schema, rows }
    }
    /// `Table.FromRows` equivalent: generated Column1..ColumnN names, type any.
    pub fn from_rows(rows: Vec<Vec<Value>>) -> Self {
        let width = rows.iter().map(|r| r.len()).max().unwrap_or(0);
        let columns = (1..=width)
            .map(|i| Column::new(format!("Column{i}"), DataType::Any))
            .collect();
        let rows = rows
            .into_iter()
            .map(|mut r| {
                r.resize(width, Value::Null);
                r
            })
            .collect();
        Table {
            schema: Schema::new(columns),
            rows,
        }
    }
    pub fn row_count(&self) -> usize {
        self.rows.len()
    }
    pub fn column_count(&self) -> usize {
        self.schema.columns.len()
    }
    pub fn column_values(&self, name: &str) -> Option<Vec<&Value>> {
        let i = self.schema.index_of(name)?;
        Some(self.rows.iter().map(|r| &r[i]).collect())
    }
    /// Approximate in-memory footprint, used by diagnostics and benchmarks.
    pub fn approx_bytes(&self) -> usize {
        let mut n = self.rows.len() * std::mem::size_of::<Vec<Value>>();
        for r in &self.rows {
            n += r.len() * std::mem::size_of::<Value>();
            for v in r {
                match v {
                    Value::Text(s) | Value::Decimal(s) => n += s.capacity(),
                    Value::Binary(b) => n += b.capacity(),
                    _ => {}
                }
            }
        }
        n
    }
}
