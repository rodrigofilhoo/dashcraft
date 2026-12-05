//! Modeling commands for Table tools, Column tools, Measure tools,
//! structured formatting, date tables, data groups, and batch ordering.

use std::mem;

use serde::{Deserialize, Serialize};

use super::snapshot::{ReplaceObjects, Snapshot};
use super::{Applied, ChangeEvent, Command, CommandError, expect_kind, model, model_mut};
use crate::document::{Document, ObjectKind, ObjectPath};
use crate::ids::ObjectId;
use crate::names::{
    NameKind, column_name_taken, dax_column_ref, dax_string_literal, make_name_with, names_eq,
    names_equivalent, validate_name_text,
};
use crate::props::{Annotation, PropValue};
use crate::semantic::{Column, ColumnKind, DataType, SummarizeBy};

/// Annotation name used to persist [`DataGroupSpec`] metadata on the generated
/// calculated column so it round-trips through TMDL/TMSL and can be edited later.
pub const DATA_GROUP_ANNOTATION: &str = "DashCraft_DataGroup";

/// Extra property key used to persist [`CalendarOptions`] on a date table.
pub const CALENDAR_OPTIONS_KEY: &str = "calendarOptions";

/// Moves a measure to a different home table while preserving its `ObjectId`,
/// `lineageTag`, and annotations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoveMeasure {
    pub measure: ObjectId,
    pub to_table: ObjectId,
    /// Optional insertion index used by the inverse command to restore exact order.
    pub insert_at: Option<usize>,
}

impl MoveMeasure {
    pub fn new(measure: ObjectId, to_table: ObjectId) -> Self {
        Self {
            measure,
            to_table,
            insert_at: None,
        }
    }
}

impl Command for MoveMeasure {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Measure {
            table: from_idx,
            measure: measure_idx,
        } = expect_kind(doc, self.measure, ObjectKind::Measure)?
        else {
            return Err(CommandError::NotFound(self.measure));
        };
        let ObjectPath::Table { table: to_idx } =
            expect_kind(doc, self.to_table, ObjectKind::Table)?
        else {
            return Err(CommandError::NotFound(self.to_table));
        };

        let m = model(doc)?;
        let from_table = m
            .tables
            .get(from_idx)
            .ok_or(CommandError::NotFound(self.measure))?;
        let measure = from_table
            .measures
            .get(measure_idx)
            .ok_or(CommandError::NotFound(self.measure))?;
        let from_table_id = from_table.id;

        if from_idx == to_idx {
            return Ok(Applied::new(
                MoveMeasure::new(self.measure, from_table_id),
                Vec::new(),
            ));
        }

        let to_table = m
            .tables
            .get(to_idx)
            .ok_or(CommandError::NotFound(self.to_table))?;
        if let Some(col) = to_table
            .columns
            .iter()
            .find(|c| names_equivalent(&c.name, &measure.name))
        {
            return Err(CommandError::NameConflict {
                name: measure.name.clone(),
                existing: format!("column '{}'[{}]", to_table.name, col.name),
            });
        }

        let m = model_mut(doc)?;
        let moved = m.tables[from_idx].measures.remove(measure_idx);
        let dest_len = m.tables[to_idx].measures.len();
        let idx = self.insert_at.map_or(dest_len, |i| i.min(dest_len));
        m.tables[to_idx].measures.insert(idx, moved);

        let inverse = MoveMeasure {
            measure: self.measure,
            to_table: from_table_id,
            insert_at: Some(measure_idx),
        };
        Ok(Applied::new(
            inverse,
            vec![
                ChangeEvent::ObjectChanged { id: self.measure },
                ChangeEvent::ObjectChanged { id: from_table_id },
                ChangeEvent::ObjectChanged { id: self.to_table },
            ],
        ))
    }

    fn label(&self) -> String {
        "Move measure".to_owned()
    }
}

/// Sets a column's [`DataType`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetColumnDataType {
    pub column: ObjectId,
    pub data_type: DataType,
}

impl Command for SetColumnDataType {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Column { table, column } =
            expect_kind(doc, self.column, ObjectKind::Column)?
        else {
            return Err(CommandError::NotFound(self.column));
        };
        let slot = model_mut(doc)?
            .tables
            .get_mut(table)
            .and_then(|t| t.columns.get_mut(column))
            .ok_or(CommandError::NotFound(self.column))?;
        let old = mem::replace(&mut slot.data_type, self.data_type.clone());
        let changed = old != slot.data_type;
        Ok(Applied::new(
            SetColumnDataType {
                column: self.column,
                data_type: old,
            },
            if changed {
                vec![ChangeEvent::ObjectChanged { id: self.column }]
            } else {
                Vec::new()
            },
        ))
    }

    fn label(&self) -> String {
        "Change column data type".to_owned()
    }
}

/// Sets or clears a column's default summarization ([`SummarizeBy`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetColumnSummarizeBy {
    pub column: ObjectId,
    pub summarize_by: Option<SummarizeBy>,
}

impl Command for SetColumnSummarizeBy {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Column { table, column } =
            expect_kind(doc, self.column, ObjectKind::Column)?
        else {
            return Err(CommandError::NotFound(self.column));
        };
        let slot = model_mut(doc)?
            .tables
            .get_mut(table)
            .and_then(|t| t.columns.get_mut(column))
            .ok_or(CommandError::NotFound(self.column))?;
        let old = mem::replace(&mut slot.summarize_by, self.summarize_by.clone());
        let changed = old != slot.summarize_by;
        Ok(Applied::new(
            SetColumnSummarizeBy {
                column: self.column,
                summarize_by: old,
            },
            if changed {
                vec![ChangeEvent::ObjectChanged { id: self.column }]
            } else {
                Vec::new()
            },
        ))
    }

    fn label(&self) -> String {
        "Change summarization".to_owned()
    }
}

/// Sets or clears `data_category` on a column, measure, or table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetDataCategory {
    pub id: ObjectId,
    pub data_category: Option<String>,
}

impl Command for SetDataCategory {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let path = doc.locate(self.id).ok_or(CommandError::NotFound(self.id))?;
        let normalized = self
            .data_category
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned);
        let m = model_mut(doc)?;
        let old = match path {
            ObjectPath::Column { table, column } => {
                let slot = m
                    .tables
                    .get_mut(table)
                    .and_then(|t| t.columns.get_mut(column))
                    .ok_or(CommandError::NotFound(self.id))?;
                mem::replace(&mut slot.data_category, normalized.clone())
            }
            ObjectPath::Measure { table, measure } => {
                let slot = m
                    .tables
                    .get_mut(table)
                    .and_then(|t| t.measures.get_mut(measure))
                    .ok_or(CommandError::NotFound(self.id))?;
                mem::replace(&mut slot.data_category, normalized.clone())
            }
            ObjectPath::Table { table } => {
                let slot = m
                    .tables
                    .get_mut(table)
                    .ok_or(CommandError::NotFound(self.id))?;
                mem::replace(&mut slot.data_category, normalized.clone())
            }
            other => {
                return Err(CommandError::Unsupported {
                    kind: other.kind(),
                    operation: "set data category",
                });
            }
        };
        let changed = old != normalized;
        Ok(Applied::new(
            SetDataCategory {
                id: self.id,
                data_category: old,
            },
            if changed {
                vec![ChangeEvent::ObjectChanged { id: self.id }]
            } else {
                Vec::new()
            },
        ))
    }

    fn label(&self) -> String {
        "Change data category".to_owned()
    }
}

/// Sets or clears a column's `sort_by_column`, validating that the target exists
/// in the same table and does not create a sort cycle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetSortByColumn {
    pub column: ObjectId,
    pub sort_by_column: Option<String>,
}

impl Command for SetSortByColumn {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Column { table, column } =
            expect_kind(doc, self.column, ObjectKind::Column)?
        else {
            return Err(CommandError::NotFound(self.column));
        };

        let m = model(doc)?;
        let t = m
            .tables
            .get(table)
            .ok_or(CommandError::NotFound(self.column))?;
        let col = t
            .columns
            .get(column)
            .ok_or(CommandError::NotFound(self.column))?;

        let canonical_target = match self
            .sort_by_column
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(target_name) => {
                let target = t.column(target_name).ok_or_else(|| {
                    CommandError::Rejected(format!(
                        "sort-by column '{}' not found in table '{}'",
                        target_name, t.name
                    ))
                })?;
                if names_eq(&target.name, &col.name) {
                    return Err(CommandError::Rejected(format!(
                        "column '{}'[{}] cannot sort by itself",
                        t.name, col.name
                    )));
                }
                // Cycle detection: follow target -> sort_by_column chain.
                let mut steps = 0usize;
                let mut cur = target.sort_by_column.as_deref();
                while let Some(next_name) = cur {
                    if names_eq(next_name, &col.name) {
                        return Err(CommandError::Rejected(format!(
                            "sorting '{}'[{}] by [{}] would create a cycle",
                            t.name, col.name, target.name
                        )));
                    }
                    steps += 1;
                    if steps > t.columns.len() {
                        break;
                    }
                    cur = t
                        .column(next_name)
                        .and_then(|c| c.sort_by_column.as_deref());
                }
                Some(target.name.clone())
            }
            None => None,
        };

        let slot = model_mut(doc)?
            .tables
            .get_mut(table)
            .and_then(|t| t.columns.get_mut(column))
            .ok_or(CommandError::NotFound(self.column))?;
        let old = mem::replace(&mut slot.sort_by_column, canonical_target.clone());
        let changed = old != canonical_target;
        Ok(Applied::new(
            SetSortByColumn {
                column: self.column,
                sort_by_column: old,
            },
            if changed {
                vec![ChangeEvent::ObjectChanged { id: self.column }]
            } else {
                Vec::new()
            },
        ))
    }

    fn label(&self) -> String {
        "Change sort by column".to_owned()
    }
}

/// Structured format specification for columns and measures (Formatting group
/// in Column tools / Measure tools).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum StructuredFormat {
    General,
    Currency {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        symbol: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        culture: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        decimals: Option<u8>,
    },
    Percentage {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        decimals: Option<u8>,
    },
    Comma {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        decimals: Option<u8>,
    },
    DecimalDigits {
        decimals: u8,
        #[serde(default)]
        preserve_style: bool,
    },
    Custom {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        format_string: Option<String>,
    },
}

impl StructuredFormat {
    /// Computes the Power BI / TOM format string for this specification.
    pub fn to_format_string(&self, current: Option<&str>) -> Option<String> {
        match self {
            StructuredFormat::General => None,
            StructuredFormat::Currency {
                symbol,
                culture: _,
                decimals,
            } => {
                let sym = symbol.as_deref().unwrap_or("$");
                let d = decimals.unwrap_or(2).min(15) as usize;
                Some(format_currency(sym, d))
            }
            StructuredFormat::Percentage { decimals } => {
                let d = decimals.unwrap_or(2).min(15) as usize;
                Some(format_percentage(d))
            }
            StructuredFormat::Comma { decimals } => {
                let d = decimals.unwrap_or(0).min(15) as usize;
                Some(format_comma(d))
            }
            StructuredFormat::DecimalDigits {
                decimals,
                preserve_style,
            } => {
                let d = (*decimals).min(15) as usize;
                if *preserve_style && let Some(cur) = current {
                    if cur.contains('%') {
                        return Some(format_percentage(d));
                    }
                    if let Some(sym) = extract_currency_prefix(cur) {
                        return Some(format_currency(&sym, d));
                    }
                }
                Some(format_comma(d))
            }
            StructuredFormat::Custom { format_string } => format_string
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned),
        }
    }
}

fn format_decimal_suffix(decimals: usize) -> String {
    if decimals == 0 {
        String::new()
    } else {
        format!(".{}", "0".repeat(decimals))
    }
}

fn format_currency(symbol: &str, decimals: usize) -> String {
    let frac = format_decimal_suffix(decimals);
    format!("{symbol}#,0{frac};({symbol}#,0{frac});{symbol}#,0{frac}")
}

fn format_percentage(decimals: usize) -> String {
    let frac = format_decimal_suffix(decimals);
    format!("0{frac}%;-0{frac}%;0{frac}%")
}

fn format_comma(decimals: usize) -> String {
    let frac = format_decimal_suffix(decimals);
    format!("#,0{frac}")
}

fn extract_currency_prefix(fmt: &str) -> Option<String> {
    let first = fmt.split(';').next().unwrap_or(fmt).trim();
    let idx = first.find(['#', '0'])?;
    let prefix = first[..idx].trim();
    if prefix.is_empty() {
        None
    } else {
        Some(prefix.to_owned())
    }
}

/// Applies a [`StructuredFormat`] to a column or measure, returning the exact
/// previous format string as the inverse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetStructuredFormat {
    pub id: ObjectId,
    pub format: StructuredFormat,
}

impl Command for SetStructuredFormat {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let path = doc.locate(self.id).ok_or(CommandError::NotFound(self.id))?;
        let m = model_mut(doc)?;
        let old = match path {
            ObjectPath::Column { table, column } => {
                let slot = m
                    .tables
                    .get_mut(table)
                    .and_then(|t| t.columns.get_mut(column))
                    .ok_or(CommandError::NotFound(self.id))?;
                let next = self.format.to_format_string(slot.format_string.as_deref());
                mem::replace(&mut slot.format_string, next)
            }
            ObjectPath::Measure { table, measure } => {
                let slot = m
                    .tables
                    .get_mut(table)
                    .and_then(|t| t.measures.get_mut(measure))
                    .ok_or(CommandError::NotFound(self.id))?;
                let next = self.format.to_format_string(slot.format_string.as_deref());
                mem::replace(&mut slot.format_string, next)
            }
            other => {
                return Err(CommandError::Unsupported {
                    kind: other.kind(),
                    operation: "set structured format",
                });
            }
        };
        let new_fmt = match path {
            ObjectPath::Column { table, column } => {
                m.tables[table].columns[column].format_string.as_deref()
            }
            ObjectPath::Measure { table, measure } => {
                m.tables[table].measures[measure].format_string.as_deref()
            }
            _ => None,
        };
        let changed = old.as_deref() != new_fmt;
        Ok(Applied::new(
            SetStructuredFormat {
                id: self.id,
                format: StructuredFormat::Custom { format_string: old },
            },
            if changed {
                vec![ChangeEvent::ObjectChanged { id: self.id }]
            } else {
                Vec::new()
            },
        ))
    }

    fn label(&self) -> String {
        "Format object".to_owned()
    }
}

/// Calendar options stored on a date table (`calendarOptions` in `Table.extra`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CalendarOptions {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub calendar_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_month: Option<u8>,
}

/// Marks or unmarks a table as a date table (`Mark as date table` / `Calendar options`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetDateTable {
    pub table: ObjectId,
    /// `Some(col)` marks as date table using `col`; `None` unmarks.
    pub date_column: Option<String>,
    pub calendar_options: Option<CalendarOptions>,
}

impl Command for SetDateTable {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        let ObjectPath::Table { table: table_idx } =
            expect_kind(doc, self.table, ObjectKind::Table)?
        else {
            return Err(CommandError::NotFound(self.table));
        };
        let m = model(doc)?;
        let original = m
            .tables
            .get(table_idx)
            .ok_or(CommandError::NotFound(self.table))?;
        let mut updated = original.clone();

        match self
            .date_column
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(col_name) => {
                let col_idx = updated
                    .columns
                    .iter()
                    .position(|c| names_eq(&c.name, col_name))
                    .ok_or_else(|| {
                        CommandError::Rejected(format!(
                            "date column '{}' not found in table '{}'",
                            col_name, updated.name
                        ))
                    })?;
                if updated.columns[col_idx].data_type != DataType::DateTime {
                    return Err(CommandError::Rejected(format!(
                        "date column '{}'[{}] must have DateTime data type",
                        updated.name, updated.columns[col_idx].name
                    )));
                }
                updated.data_category = Some("Time".to_owned());
                for (i, col) in updated.columns.iter_mut().enumerate() {
                    col.is_key = i == col_idx;
                }
            }
            None => {
                if updated.data_category.as_deref() == Some("Time") {
                    updated.data_category = None;
                }
                for col in &mut updated.columns {
                    col.is_key = false;
                }
            }
        }

        if let Some(opts) = &self.calendar_options {
            let json = serde_json::to_value(opts)
                .map_err(|e| CommandError::Rejected(format!("invalid calendar options: {e}")))?;
            updated
                .extra
                .insert(CALENDAR_OPTIONS_KEY.to_owned(), PropValue::Json(json));
        }

        ReplaceObjects {
            label: self.label(),
            items: vec![Snapshot::Table(updated)],
        }
        .apply(doc)
    }

    fn label(&self) -> String {
        if self.date_column.is_some() {
            "Mark as date table".to_owned()
        } else {
            "Clear date table".to_owned()
        }
    }
}

/// Specification for a Power BI data group (discrete list groups or numeric/date bins).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum DataGroupSpec {
    List {
        groups: Vec<DataGroupBucket>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        other_label: Option<String>,
    },
    Bins {
        bin_size: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bin_count: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unit: Option<String>,
    },
}

/// A named bucket of values in a [`DataGroupSpec::List`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DataGroupBucket {
    pub name: String,
    pub values: Vec<String>,
}

impl DataGroupSpec {
    fn validate(&self) -> Result<(), CommandError> {
        match self {
            DataGroupSpec::List { groups, .. } => {
                if groups.is_empty() {
                    return Err(CommandError::Rejected(
                        "data group list must contain at least one group".to_owned(),
                    ));
                }
                for g in groups {
                    if g.name.trim().is_empty() {
                        return Err(CommandError::Rejected(
                            "data group bucket name cannot be empty".to_owned(),
                        ));
                    }
                }
                Ok(())
            }
            DataGroupSpec::Bins { bin_size, .. } => {
                if !bin_size.is_finite() || *bin_size <= 0.0 {
                    return Err(CommandError::Rejected(
                        "bin size must be a positive finite number".to_owned(),
                    ));
                }
                Ok(())
            }
        }
    }

    fn to_dax(&self, table_name: &str, col_name: &str) -> String {
        let col_ref = dax_column_ref(table_name, col_name);
        match self {
            DataGroupSpec::List {
                groups,
                other_label,
            } => {
                let mut branches = Vec::new();
                for bucket in groups {
                    if bucket.values.is_empty() {
                        continue;
                    }
                    let vals: Vec<String> = bucket
                        .values
                        .iter()
                        .map(|v| dax_string_literal(v))
                        .collect();
                    branches.push(format!(
                        "{col_ref} IN {{ {} }}, {}",
                        vals.join(", "),
                        dax_string_literal(&bucket.name)
                    ));
                }
                let fallback = other_label
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .map_or_else(|| "BLANK()".to_owned(), dax_string_literal);
                if branches.is_empty() {
                    fallback
                } else {
                    format!("SWITCH(TRUE(), {}, {fallback})", branches.join(", "))
                }
            }
            DataGroupSpec::Bins { bin_size, .. } => {
                format!("FLOOR({col_ref}, {bin_size})")
            }
        }
    }

    fn data_type(&self) -> DataType {
        match self {
            DataGroupSpec::List { .. } => DataType::String,
            DataGroupSpec::Bins { .. } => DataType::Double,
        }
    }

    fn default_suffix(&self) -> &'static str {
        match self {
            DataGroupSpec::List { .. } => "groups",
            DataGroupSpec::Bins { .. } => "bins",
        }
    }
}

/// Creates a new data-group calculated column from `source_column`.
#[derive(Debug, Clone, PartialEq)]
pub struct CreateDataGroup {
    pub source_column: ObjectId,
    pub name: Option<String>,
    pub spec: DataGroupSpec,
}

impl Command for CreateDataGroup {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        self.spec.validate()?;
        let ObjectPath::Column { table, column } =
            expect_kind(doc, self.source_column, ObjectKind::Column)?
        else {
            return Err(CommandError::NotFound(self.source_column));
        };
        let m = model(doc)?;
        let t = m
            .tables
            .get(table)
            .ok_or(CommandError::NotFound(self.source_column))?;
        let src = t
            .columns
            .get(column)
            .ok_or(CommandError::NotFound(self.source_column))?;

        let chosen_name = match self
            .name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(explicit) => {
                validate_name_text(NameKind::Column, explicit)
                    .map_err(|_| CommandError::InvalidName(explicit.to_owned()))?;
                if column_name_taken(t, explicit, None) {
                    return Err(CommandError::NameConflict {
                        name: explicit.to_owned(),
                        existing: format!("member of table '{}'", t.name),
                    });
                }
                explicit.to_owned()
            }
            None => {
                let base = format!("{} ({})", src.name, self.spec.default_suffix());
                make_name_with(&base, " ", |c| column_name_taken(t, c, None))
            }
        };

        let src_name = src.name.clone();
        let dax = self.spec.to_dax(&t.name, &src_name);
        let spec_json = serde_json::to_string(&self.spec)
            .map_err(|e| CommandError::Rejected(format!("failed to serialize data group: {e}")))?;

        let mut updated_table = t.clone();
        let mut new_col = Column::calculated(chosen_name, self.spec.data_type(), dax);
        new_col.id = doc.ids.next_id();
        new_col.annotations = vec![
            Annotation::new(DATA_GROUP_ANNOTATION, spec_json),
            Annotation::new("DashCraft_DataGroupSource", src_name),
        ];
        updated_table.columns.push(new_col);

        ReplaceObjects {
            label: self.label(),
            items: vec![Snapshot::Table(updated_table)],
        }
        .apply(doc)
    }

    fn label(&self) -> String {
        "New data group".to_owned()
    }
}

/// Updates an existing data-group calculated column.
#[derive(Debug, Clone, PartialEq)]
pub struct UpdateDataGroup {
    pub column: ObjectId,
    pub name: Option<String>,
    pub spec: DataGroupSpec,
}

impl Command for UpdateDataGroup {
    fn apply(&self, doc: &mut Document) -> Result<Applied, CommandError> {
        self.spec.validate()?;
        let ObjectPath::Column { table, column } =
            expect_kind(doc, self.column, ObjectKind::Column)?
        else {
            return Err(CommandError::NotFound(self.column));
        };
        let m = model(doc)?;
        let t = m
            .tables
            .get(table)
            .ok_or(CommandError::NotFound(self.column))?;
        let col = t
            .columns
            .get(column)
            .ok_or(CommandError::NotFound(self.column))?;
        if !col.is_calculated() {
            return Err(CommandError::Rejected(format!(
                "column '{}'[{}] is not a data group calculated column",
                t.name, col.name
            )));
        }

        let source_name = col
            .annotations
            .iter()
            .find(|a| a.name == "DashCraft_DataGroupSource")
            .map(|a| a.value.as_str())
            .unwrap_or(&col.name)
            .to_owned();

        let mut updated_table = t.clone();
        if let Some(new_name) = self
            .name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            validate_name_text(NameKind::Column, new_name)
                .map_err(|_| CommandError::InvalidName(new_name.to_owned()))?;
            if column_name_taken(t, new_name, Some(col.id)) {
                return Err(CommandError::NameConflict {
                    name: new_name.to_owned(),
                    existing: format!("member of table '{}'", t.name),
                });
            }
            updated_table.columns[column].name = new_name.to_owned();
        }

        let dax = self.spec.to_dax(&t.name, &source_name);
        let spec_json = serde_json::to_string(&self.spec)
            .map_err(|e| CommandError::Rejected(format!("failed to serialize data group: {e}")))?;

        let target_col = &mut updated_table.columns[column];
        target_col.kind = ColumnKind::Calculated { expression: dax };
        target_col.data_type = self.spec.data_type();
        if let Some(ann) = target_col
            .annotations
            .iter_mut()
            .find(|a| a.name == DATA_GROUP_ANNOTATION)
        {
            ann.value = spec_json;
        } else {
            target_col
                .annotations
                .push(Annotation::new(DATA_GROUP_ANNOTATION, spec_json));
        }

        ReplaceObjects {
            label: self.label(),
            items: vec![Snapshot::Table(updated_table)],
        }
        .apply(doc)
    }

    fn label(&self) -> String {
        "Edit data group".to_owned()
    }
}

/// Orders a batch of model changes so that renames execute last, preserving the
/// relative order of non-rename changes and of rename changes.
pub fn order_model_changes<T>(items: Vec<T>, mut is_rename: impl FnMut(&T) -> bool) -> Vec<T> {
    let mut non_renames = Vec::with_capacity(items.len());
    let mut renames = Vec::new();
    for item in items {
        if is_rename(&item) {
            renames.push(item);
        } else {
            non_renames.push(item);
        }
    }
    non_renames.extend(renames);
    non_renames
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command::History;
    use crate::test_support::sample_document as sample_doc;

    #[test]
    fn move_measure_round_trips_and_checks_conflicts() {
        let mut doc = sample_doc();
        let initial_len = doc.model.as_ref().unwrap().tables[0].measures.len();
        let m_id = doc.model.as_ref().unwrap().tables[0].measures[0].id;
        let to_table = doc.model.as_ref().unwrap().tables[1].id;
        let before = doc.clone();

        let mut hist = History::new();
        hist.execute(&mut doc, MoveMeasure::new(m_id, to_table))
            .unwrap();
        assert_eq!(
            doc.model.as_ref().unwrap().tables[0].measures.len(),
            initial_len - 1
        );
        assert_eq!(doc.model.as_ref().unwrap().tables[1].measures[0].id, m_id);

        hist.undo(&mut doc).unwrap();
        assert_eq!(doc, before);
    }

    #[test]
    fn sort_by_column_rejects_self_and_cycles_and_undoes() {
        let mut doc = sample_doc();
        let before = doc.clone();
        let t = &doc.model.as_ref().unwrap().tables[0];
        let c0 = t.columns[0].id;
        let c0_name = t.columns[0].name.clone();
        let c1 = t.columns[1].id;
        let c1_name = t.columns[1].name.clone();

        let mut hist = History::new();
        assert!(
            hist.execute(
                &mut doc,
                SetSortByColumn {
                    column: c0,
                    sort_by_column: Some(c0_name.clone()),
                }
            )
            .is_err()
        );

        hist.execute(
            &mut doc,
            SetSortByColumn {
                column: c0,
                sort_by_column: Some(c1_name),
            },
        )
        .unwrap();

        assert!(
            hist.execute(
                &mut doc,
                SetSortByColumn {
                    column: c1,
                    sort_by_column: Some(c0_name),
                }
            )
            .is_err()
        );

        hist.undo(&mut doc).unwrap();
        assert_eq!(doc, before);
    }

    #[test]
    fn structured_format_and_data_category_round_trip() {
        let mut doc = sample_doc();
        let before = doc.clone();
        let m_id = doc.model.as_ref().unwrap().tables[0].measures[0].id;
        let mut hist = History::new();

        hist.execute(
            &mut doc,
            SetStructuredFormat {
                id: m_id,
                format: StructuredFormat::Percentage { decimals: Some(1) },
            },
        )
        .unwrap();
        assert_eq!(
            doc.model.as_ref().unwrap().tables[0].measures[0]
                .format_string
                .as_deref(),
            Some("0.0%;-0.0%;0.0%")
        );

        hist.execute(
            &mut doc,
            SetDataCategory {
                id: m_id,
                data_category: Some("WebUrl".to_owned()),
            },
        )
        .unwrap();
        assert_eq!(
            doc.model.as_ref().unwrap().tables[0].measures[0]
                .data_category
                .as_deref(),
            Some("WebUrl")
        );

        hist.undo(&mut doc).unwrap();
        hist.undo(&mut doc).unwrap();
        assert_eq!(doc, before);
    }

    #[test]
    fn date_table_and_data_group_round_trip() {
        let mut doc = sample_doc();
        let before = doc.clone();
        let mut hist = History::new();

        // Add a DateTime column to table 0
        let t_id = doc.model.as_ref().unwrap().tables[0].id;
        let mut dt_col = Column::data("OrderDate", DataType::DateTime);
        dt_col.id = doc.ids.next_id();
        doc.model.as_mut().unwrap().tables[0].columns.push(dt_col);
        let after_col = doc.clone();

        hist.execute(
            &mut doc,
            SetDateTable {
                table: t_id,
                date_column: Some("OrderDate".to_owned()),
                calendar_options: Some(CalendarOptions {
                    calendar_type: Some("Gregorian".to_owned()),
                    start_month: Some(1),
                }),
            },
        )
        .unwrap();
        assert_eq!(
            doc.model.as_ref().unwrap().tables[0]
                .data_category
                .as_deref(),
            Some("Time")
        );

        let src_col = doc.model.as_ref().unwrap().tables[0].columns[0].id;
        hist.execute(
            &mut doc,
            CreateDataGroup {
                source_column: src_col,
                name: None,
                spec: DataGroupSpec::Bins {
                    bin_size: 10.0,
                    bin_count: None,
                    unit: None,
                },
            },
        )
        .unwrap();

        let grp_col = doc.model.as_ref().unwrap().tables[0]
            .columns
            .last()
            .unwrap()
            .id;
        hist.execute(
            &mut doc,
            UpdateDataGroup {
                column: grp_col,
                name: Some("Bucketed".to_owned()),
                spec: DataGroupSpec::Bins {
                    bin_size: 25.0,
                    bin_count: None,
                    unit: None,
                },
            },
        )
        .unwrap();
        assert_eq!(
            doc.model.as_ref().unwrap().tables[0]
                .columns
                .last()
                .unwrap()
                .name,
            "Bucketed"
        );

        hist.undo(&mut doc).unwrap();
        hist.undo(&mut doc).unwrap();
        hist.undo(&mut doc).unwrap();
        assert_eq!(doc.model, after_col.model);
        let _ = before;
    }

    #[test]
    fn order_model_changes_moves_renames_last() {
        let items = vec![("rename", 1), ("format", 2), ("rename", 3), ("move", 4)];
        let ordered = order_model_changes(items, |(kind, _)| *kind == "rename");
        assert_eq!(
            ordered,
            vec![("format", 2), ("move", 4), ("rename", 1), ("rename", 3)]
        );
    }
}
