//! Modeling commands for Table tools, Column tools, Measure tools,
//! structured formatting, date tables, and data groups.

use pbi_model::names::{NameKind, table_name_taken, validate_name_text};
use pbi_model::{
    CalendarOptions, Column, ColumnKind, CreateDataGroup, CreateTable, DataGroupBucket,
    DataGroupSpec, DataType, MoveMeasure, Partition, PartitionMode, PartitionSource,
    SetColumnDataType, SetColumnSummarizeBy, SetDataCategory, SetDateTable, SetSortByColumn,
    SetStructuredFormat, StructuredFormat, SummarizeBy, Table, UpdateDataGroup,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::edit::{
    DataTypeParam, DocumentEditOut, column_target, measure_target, model_object, table_target,
};
use super::{BASE, doc};
use crate::command::{Category, Command, CommandMeta};
use crate::ctx::Ctx;
use crate::error::OpError;
use crate::workspace::Workspace;

/// Default summarization for a column (`SummarizeBy`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum SummarizeByParam {
    Default,
    None,
    Sum,
    Min,
    Max,
    Count,
    Average,
    DistinctCount,
}

impl From<SummarizeByParam> for SummarizeBy {
    fn from(s: SummarizeByParam) -> Self {
        match s {
            SummarizeByParam::Default => SummarizeBy::Default,
            SummarizeByParam::None => SummarizeBy::None,
            SummarizeByParam::Sum => SummarizeBy::Sum,
            SummarizeByParam::Min => SummarizeBy::Min,
            SummarizeByParam::Max => SummarizeBy::Max,
            SummarizeByParam::Count => SummarizeBy::Count,
            SummarizeByParam::Average => SummarizeBy::Average,
            SummarizeByParam::DistinctCount => SummarizeBy::DistinctCount,
        }
    }
}

/// Structured format specification (`model.object.setFormat`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum StructuredFormatParam {
    General,
    Currency {
        #[serde(default)]
        symbol: Option<String>,
        #[serde(default)]
        culture: Option<String>,
        #[serde(default)]
        decimals: Option<u8>,
    },
    Percentage {
        #[serde(default)]
        decimals: Option<u8>,
    },
    Comma {
        #[serde(default)]
        decimals: Option<u8>,
    },
    DecimalDigits {
        decimals: u8,
        #[serde(default)]
        preserve_style: bool,
    },
    Custom {
        #[serde(default)]
        format_string: Option<String>,
    },
}

impl From<StructuredFormatParam> for StructuredFormat {
    fn from(f: StructuredFormatParam) -> Self {
        match f {
            StructuredFormatParam::General => StructuredFormat::General,
            StructuredFormatParam::Currency {
                symbol,
                culture,
                decimals,
            } => StructuredFormat::Currency {
                symbol,
                culture,
                decimals,
            },
            StructuredFormatParam::Percentage { decimals } => {
                StructuredFormat::Percentage { decimals }
            }
            StructuredFormatParam::Comma { decimals } => StructuredFormat::Comma { decimals },
            StructuredFormatParam::DecimalDigits {
                decimals,
                preserve_style,
            } => StructuredFormat::DecimalDigits {
                decimals,
                preserve_style,
            },
            StructuredFormatParam::Custom { format_string } => {
                StructuredFormat::Custom { format_string }
            }
        }
    }
}

/// Calendar options (`model.table.markAsDateTable`, `createDateTable`, `updateDateTable`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, Default)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CalendarOptionsParam {
    #[serde(default)]
    pub calendar_type: Option<String>,
    #[serde(default)]
    pub start_month: Option<u8>,
}

impl From<CalendarOptionsParam> for CalendarOptions {
    fn from(c: CalendarOptionsParam) -> Self {
        Self {
            calendar_type: c.calendar_type,
            start_month: c.start_month,
        }
    }
}

/// A named bucket of values in a list data group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DataGroupBucketParam {
    pub name: String,
    pub values: Vec<String>,
}

/// Data group specification (`model.dataGroup.create`, `model.dataGroup.update`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum DataGroupSpecParam {
    List {
        groups: Vec<DataGroupBucketParam>,
        #[serde(default)]
        other_label: Option<String>,
    },
    Bins {
        bin_size: f64,
        #[serde(default)]
        bin_count: Option<u32>,
        #[serde(default)]
        unit: Option<String>,
    },
}

impl From<DataGroupSpecParam> for DataGroupSpec {
    fn from(s: DataGroupSpecParam) -> Self {
        match s {
            DataGroupSpecParam::List {
                groups,
                other_label,
            } => DataGroupSpec::List {
                groups: groups
                    .into_iter()
                    .map(|g| DataGroupBucket {
                        name: g.name,
                        values: g.values,
                    })
                    .collect(),
                other_label,
            },
            DataGroupSpecParam::Bins {
                bin_size,
                bin_count,
                unit,
            } => DataGroupSpec::Bins {
                bin_size,
                bin_count,
                unit,
            },
        }
    }
}

// ---------------------------------------------------------------------------
// 1. model.measure.move
// ---------------------------------------------------------------------------

/// `model.measure.move`.
#[derive(Debug)]
pub struct ModelMeasureMove;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelMeasureMoveParams {
    pub doc_id: String,
    #[serde(default)]
    pub measure_id: Option<u64>,
    #[serde(default)]
    pub table: Option<String>,
    #[serde(default)]
    pub measure: Option<String>,
    /// Destination home table name or `toTableId`.
    #[serde(default)]
    pub to_table: Option<String>,
    #[serde(default)]
    pub to_table_id: Option<u64>,
}

impl Command for ModelMeasureMove {
    type Params = ModelMeasureMoveParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "model.measure.move",
            title: "Move measure",
            summary: "Moves a measure to a different home table while preserving its ObjectId and lineageTag.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Move a measure to another table",
                r#"{"docId": "d1", "table": "Orders", "measure": "Total Sales", "toTable": "Stores"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let session = entry.session();
        let measure_id = measure_target(
            session,
            params.measure_id,
            params.table.as_deref(),
            params.measure.as_deref(),
        )?;
        let to_table = table_target(session, params.to_table_id, params.to_table.as_deref())?;
        let result = entry
            .session()
            .execute_document_command(MoveMeasure::new(measure_id, to_table))
            .await?;
        Ok(DocumentEditOut::committed(ctx, &entry, &result))
    }
}

// ---------------------------------------------------------------------------
// 2. model.column.setDataType
// ---------------------------------------------------------------------------

/// `model.column.setDataType`.
#[derive(Debug)]
pub struct ModelColumnSetDataType;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelColumnSetDataTypeParams {
    pub doc_id: String,
    #[serde(default)]
    pub column_id: Option<u64>,
    #[serde(default)]
    pub table: Option<String>,
    #[serde(default)]
    pub column: Option<String>,
    pub data_type: DataTypeParam,
}

impl Command for ModelColumnSetDataType {
    type Params = ModelColumnSetDataTypeParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "model.column.setDataType",
            title: "Set column data type",
            summary: "Changes a column's data type.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Change a column data type to decimal",
                r#"{"docId": "d1", "table": "Orders", "column": "Amount", "dataType": "decimal"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let column = column_target(
            entry.session(),
            params.column_id,
            params.table.as_deref(),
            params.column.as_deref(),
        )?;
        let result = entry
            .session()
            .execute_document_command(SetColumnDataType {
                column,
                data_type: params.data_type.into(),
            })
            .await?;
        Ok(DocumentEditOut::committed(ctx, &entry, &result))
    }
}

// ---------------------------------------------------------------------------
// 3. model.column.setSortByColumn
// ---------------------------------------------------------------------------

/// `model.column.setSortByColumn`.
#[derive(Debug)]
pub struct ModelColumnSetSortByColumn;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelColumnSetSortByColumnParams {
    pub doc_id: String,
    #[serde(default)]
    pub column_id: Option<u64>,
    #[serde(default)]
    pub table: Option<String>,
    #[serde(default)]
    pub column: Option<String>,
    /// Target column name in the same table, or `null` to clear.
    #[serde(default)]
    pub sort_by_column: Option<String>,
}

impl Command for ModelColumnSetSortByColumn {
    type Params = ModelColumnSetSortByColumnParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "model.column.setSortByColumn",
            title: "Set sort-by column",
            summary: "Sets or clears a column's sort-by column, validating against cycles.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Sort Region by Region Rank",
                r#"{"docId": "d1", "table": "Stores", "column": "Region", "sortByColumn": "Region Rank"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let column = column_target(
            entry.session(),
            params.column_id,
            params.table.as_deref(),
            params.column.as_deref(),
        )?;
        let result = entry
            .session()
            .execute_document_command(SetSortByColumn {
                column,
                sort_by_column: params.sort_by_column,
            })
            .await?;
        Ok(DocumentEditOut::committed(ctx, &entry, &result))
    }
}

// ---------------------------------------------------------------------------
// 4. model.object.setFormat
// ---------------------------------------------------------------------------

/// `model.object.setFormat`.
#[derive(Debug)]
pub struct ModelObjectSetFormat;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelObjectSetFormatParams {
    pub doc_id: String,
    #[serde(default)]
    pub object_id: Option<u64>,
    #[serde(default)]
    pub table: Option<String>,
    #[serde(default)]
    pub column: Option<String>,
    #[serde(default)]
    pub measure: Option<String>,
    pub format: StructuredFormatParam,
}

impl Command for ModelObjectSetFormat {
    type Params = ModelObjectSetFormatParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "model.object.setFormat",
            title: "Set object format",
            summary: "Applies a structured format (currency, percentage, comma, decimal digits, or custom) to a column or measure.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Format a measure as percentage with 1 decimal",
                r#"{"docId": "d1", "table": "Orders", "measure": "Margin %", "format": {"kind": "percentage", "decimals": 1}}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let id = model_object(
            entry.session(),
            params.object_id,
            params.table.as_deref(),
            params.column.as_deref(),
            params.measure.as_deref(),
        )?;
        let result = entry
            .session()
            .execute_document_command(SetStructuredFormat {
                id,
                format: params.format.into(),
            })
            .await?;
        Ok(DocumentEditOut::committed(ctx, &entry, &result))
    }
}

// ---------------------------------------------------------------------------
// 5. model.object.setDataCategory
// ---------------------------------------------------------------------------

/// `model.object.setDataCategory`.
#[derive(Debug)]
pub struct ModelObjectSetDataCategory;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelObjectSetDataCategoryParams {
    pub doc_id: String,
    #[serde(default)]
    pub object_id: Option<u64>,
    #[serde(default)]
    pub table: Option<String>,
    #[serde(default)]
    pub column: Option<String>,
    #[serde(default)]
    pub measure: Option<String>,
    /// Data category (e.g. `WebUrl`, `City`, `Country`, `Time`) or `null` to clear.
    #[serde(default)]
    pub data_category: Option<String>,
}

impl Command for ModelObjectSetDataCategory {
    type Params = ModelObjectSetDataCategoryParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "model.object.setDataCategory",
            title: "Set data category",
            summary: "Sets or clears the data category of a column, measure, or table.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Set a column's data category to Country",
                r#"{"docId": "d1", "table": "Stores", "column": "Country", "dataCategory": "Country"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let id = model_object(
            entry.session(),
            params.object_id,
            params.table.as_deref(),
            params.column.as_deref(),
            params.measure.as_deref(),
        )?;
        let result = entry
            .session()
            .execute_document_command(SetDataCategory {
                id,
                data_category: params.data_category,
            })
            .await?;
        Ok(DocumentEditOut::committed(ctx, &entry, &result))
    }
}

// ---------------------------------------------------------------------------
// 6. model.column.setSummarizeBy
// ---------------------------------------------------------------------------

/// `model.column.setSummarizeBy`.
#[derive(Debug)]
pub struct ModelColumnSetSummarizeBy;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelColumnSetSummarizeByParams {
    pub doc_id: String,
    #[serde(default)]
    pub column_id: Option<u64>,
    #[serde(default)]
    pub table: Option<String>,
    #[serde(default)]
    pub column: Option<String>,
    #[serde(default)]
    pub summarize_by: Option<SummarizeByParam>,
}

impl Command for ModelColumnSetSummarizeBy {
    type Params = ModelColumnSetSummarizeByParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "model.column.setSummarizeBy",
            title: "Set column summarization",
            summary: "Sets or clears a column's default summarization.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Set default summarization to None",
                r#"{"docId": "d1", "table": "Orders", "column": "Order ID", "summarizeBy": "none"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let column = column_target(
            entry.session(),
            params.column_id,
            params.table.as_deref(),
            params.column.as_deref(),
        )?;
        let result = entry
            .session()
            .execute_document_command(SetColumnSummarizeBy {
                column,
                summarize_by: params.summarize_by.map(Into::into),
            })
            .await?;
        Ok(DocumentEditOut::committed(ctx, &entry, &result))
    }
}

// ---------------------------------------------------------------------------
// 7. model.table.markAsDateTable
// ---------------------------------------------------------------------------

/// `model.table.markAsDateTable`.
#[derive(Debug)]
pub struct ModelTableMarkAsDateTable;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelTableMarkAsDateTableParams {
    pub doc_id: String,
    #[serde(default)]
    pub table_id: Option<u64>,
    #[serde(default)]
    pub table: Option<String>,
    /// DateTime column name to mark as the date key, or `null` to unmark.
    #[serde(default)]
    pub date_column: Option<String>,
    #[serde(default)]
    pub calendar_options: Option<CalendarOptionsParam>,
}

impl Command for ModelTableMarkAsDateTable {
    type Params = ModelTableMarkAsDateTableParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "model.table.markAsDateTable",
            title: "Mark as date table",
            summary: "Marks or unmarks a table as a date table with an optional date key column and calendar options.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Mark Calendar as a date table on Date",
                r#"{"docId": "d1", "table": "Calendar", "dateColumn": "Date"}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let table = table_target(entry.session(), params.table_id, params.table.as_deref())?;
        let result = entry
            .session()
            .execute_document_command(SetDateTable {
                table,
                date_column: params.date_column,
                calendar_options: params.calendar_options.map(Into::into),
            })
            .await?;
        Ok(DocumentEditOut::committed(ctx, &entry, &result))
    }
}

// ---------------------------------------------------------------------------
// 8. model.table.createDateTable
// ---------------------------------------------------------------------------

/// `model.table.createDateTable`.
#[derive(Debug)]
pub struct ModelTableCreateDateTable;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelTableCreateDateTableParams {
    pub doc_id: String,
    /// Table name (default `Date`).
    #[serde(default)]
    pub name: Option<String>,
    /// Inclusive start year (when omitted, uses `CALENDARAUTO`).
    #[serde(default)]
    pub start_year: Option<i32>,
    /// Inclusive end year (used with `startYear`).
    #[serde(default)]
    pub end_year: Option<i32>,
    #[serde(default)]
    pub calendar_options: Option<CalendarOptionsParam>,
}

fn date_table_dax(
    start_year: Option<i32>,
    end_year: Option<i32>,
    fiscal_end_month: Option<u8>,
) -> String {
    match (start_year, end_year) {
        (Some(s), Some(e)) => format!("CALENDAR(DATE({s}, 1, 1), DATE({e}, 12, 31))"),
        _ => match fiscal_end_month {
            Some(m) if (1..=12).contains(&m) => format!("CALENDARAUTO({m})"),
            _ => "CALENDARAUTO()".to_owned(),
        },
    }
}

impl Command for ModelTableCreateDateTable {
    type Params = ModelTableCreateDateTableParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "model.table.createDateTable",
            title: "Create date table",
            summary: "Creates a calculated date table marked with dataCategory = Time.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Create a Date table from 2020 to 2026",
                r#"{"docId": "d1", "name": "Date", "startYear": 2020, "endYear": 2026}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let table_name = params
            .name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Date")
            .to_owned();
        validate_name_text(NameKind::Table, &table_name)
            .map_err(|e| OpError::invalid_params(e.to_string()))?;

        {
            let document = entry.session().document();
            let model = document
                .model
                .as_ref()
                .ok_or_else(|| OpError::no_document("the document has no semantic model"))?;
            if table_name_taken(model, &table_name, None) {
                return Err(OpError::invalid_params(format!(
                    "table or query '{table_name}' already exists"
                )));
            }
        }

        let fiscal_month = params
            .calendar_options
            .as_ref()
            .and_then(|o| o.start_month)
            .map(|m| if m <= 1 { 12 } else { m - 1 });
        let expr = date_table_dax(params.start_year, params.end_year, fiscal_month);

        let mut table = Table::new(&table_name);
        table.data_category = Some("Time".to_owned());
        table.partitions.push(Partition {
            name: table_name.clone(),
            mode: PartitionMode::Import,
            source: PartitionSource::Calculated { expression: expr },
            ..Partition::default()
        });
        let mut date_col = Column {
            name: "Date".to_owned(),
            data_type: DataType::DateTime,
            kind: ColumnKind::CalculatedTableColumn {
                source_column: "[Date]".to_owned(),
            },
            is_key: true,
            ..Column::default()
        };
        date_col.format_string = Some("Short Date".to_owned());
        table.columns.push(date_col);
        if let Some(opts) = &params.calendar_options {
            let json = serde_json::to_value(opts)
                .map_err(|e| OpError::invalid_params(format!("invalid calendarOptions: {e}")))?;
            table.extra.insert(
                pbi_model::CALENDAR_OPTIONS_KEY.to_owned(),
                pbi_model::PropValue::Json(json),
            );
        }

        let result = entry
            .session()
            .execute_document_command(CreateTable { table, index: None })
            .await?;
        Ok(DocumentEditOut::committed(ctx, &entry, &result))
    }
}

// ---------------------------------------------------------------------------
// 9. model.table.updateDateTable
// ---------------------------------------------------------------------------

/// `model.table.updateDateTable`.
#[derive(Debug)]
pub struct ModelTableUpdateDateTable;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelTableUpdateDateTableParams {
    pub doc_id: String,
    #[serde(default)]
    pub table_id: Option<u64>,
    #[serde(default)]
    pub table: Option<String>,
    #[serde(default)]
    pub date_column: Option<String>,
    #[serde(default)]
    pub calendar_options: Option<CalendarOptionsParam>,
}

impl Command for ModelTableUpdateDateTable {
    type Params = ModelTableUpdateDateTableParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "model.table.updateDateTable",
            title: "Update date table",
            summary: "Updates a date table's date key column and calendar options.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Update calendar options on Date",
                r#"{"docId": "d1", "table": "Date", "calendarOptions": {"calendarType": "Gregorian", "startMonth": 7}}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let table = table_target(entry.session(), params.table_id, params.table.as_deref())?;
        let date_column = if let Some(dc) = params.date_column {
            Some(dc)
        } else {
            let document = entry.session().document();
            let model = document
                .model
                .as_ref()
                .ok_or_else(|| OpError::no_document("the document has no semantic model"))?;
            let path = document
                .locate(table)
                .ok_or_else(|| OpError::not_found("table not found"))?;
            let pbi_model::ObjectPath::Table { table: idx } = path else {
                return Err(OpError::not_found("table not found"));
            };
            let t = model
                .tables
                .get(idx)
                .ok_or_else(|| OpError::not_found("table not found"))?;
            t.columns
                .iter()
                .find(|c| c.is_key && c.data_type == DataType::DateTime)
                .or_else(|| t.columns.iter().find(|c| c.data_type == DataType::DateTime))
                .map(|c| c.name.clone())
        };
        let result = entry
            .session()
            .execute_document_command(SetDateTable {
                table,
                date_column,
                calendar_options: params.calendar_options.map(Into::into),
            })
            .await?;
        Ok(DocumentEditOut::committed(ctx, &entry, &result))
    }
}

// ---------------------------------------------------------------------------
// 10. model.dataGroup.create
// ---------------------------------------------------------------------------

/// `model.dataGroup.create`.
#[derive(Debug)]
pub struct ModelDataGroupCreate;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelDataGroupCreateParams {
    pub doc_id: String,
    #[serde(default)]
    pub column_id: Option<u64>,
    #[serde(default)]
    pub table: Option<String>,
    #[serde(default)]
    pub column: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    pub spec: DataGroupSpecParam,
}

impl Command for ModelDataGroupCreate {
    type Params = ModelDataGroupCreateParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "model.dataGroup.create",
            title: "Create data group",
            summary: "Creates a new grouped or binned calculated column from a source column.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Create numeric bins of size 50 on Amount",
                r#"{"docId": "d1", "table": "Orders", "column": "Amount", "spec": {"kind": "bins", "binSize": 50.0}}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let source_column = column_target(
            entry.session(),
            params.column_id,
            params.table.as_deref(),
            params.column.as_deref(),
        )?;
        let result = entry
            .session()
            .execute_document_command(CreateDataGroup {
                source_column,
                name: params.name,
                spec: params.spec.into(),
            })
            .await?;
        Ok(DocumentEditOut::committed(ctx, &entry, &result))
    }
}

// ---------------------------------------------------------------------------
// 11. model.dataGroup.update
// ---------------------------------------------------------------------------

/// `model.dataGroup.update`.
#[derive(Debug)]
pub struct ModelDataGroupUpdate;

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ModelDataGroupUpdateParams {
    pub doc_id: String,
    #[serde(default)]
    pub column_id: Option<u64>,
    #[serde(default)]
    pub table: Option<String>,
    #[serde(default)]
    pub column: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    pub spec: DataGroupSpecParam,
}

impl Command for ModelDataGroupUpdate {
    type Params = ModelDataGroupUpdateParams;
    type Output = DocumentEditOut;

    fn meta() -> CommandMeta {
        CommandMeta {
            id: "model.dataGroup.update",
            title: "Update data group",
            summary: "Updates an existing data-group calculated column's bins or list buckets.",
            category: Category::Edit,
            mutates_document: true,
            examples: &[(
                "Update bin size to 100",
                r#"{"docId": "d1", "table": "Orders", "column": "Amount (bins)", "spec": {"kind": "bins", "binSize": 100.0}}"#,
            )],
            ..BASE
        }
    }

    async fn run(ws: &Workspace, params: Self::Params, ctx: &Ctx) -> Result<Self::Output, OpError> {
        let entry = doc(ws, &params.doc_id)?;
        let column = column_target(
            entry.session(),
            params.column_id,
            params.table.as_deref(),
            params.column.as_deref(),
        )?;
        let result = entry
            .session()
            .execute_document_command(UpdateDataGroup {
                column,
                name: params.name,
                spec: params.spec.into(),
            })
            .await?;
        Ok(DocumentEditOut::committed(ctx, &entry, &result))
    }
}
