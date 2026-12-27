//! Query API: measures (with formatting), grid pages, column statistics,
//! SQL and DAX queries.

use std::collections::HashMap;
use std::sync::Arc;

use arrow::record_batch::RecordBatch;
use pbi_dax::{DaxError, EvalContext};
use pbi_engine::value::fold_text;
use pbi_engine::{ColumnStats, EngineSnapshot, FilterContext, PageRequest, Value};
use pbi_model::{Measure, Model, dax_column_ref, names_eq};
use serde::{Deserialize, Serialize, Serializer};
use serde_json::Value as Json;
use tokio_util::sync::CancellationToken;

use crate::error::SessionError;
use crate::filters::{FilterSpec, resolve_top_n_filter};
use crate::refresh::runtime;
use crate::session::Session;

/// One distinct value of a column with its display label and row count.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DistinctValueItem {
    /// Raw JSON value (`null` for BLANK).
    pub value: Json,
    /// Display label formatted in the column's format string and model
    /// culture (`"(Blank)"` for BLANK).
    pub label: String,
    /// Number of visible rows with this value.
    pub count: usize,
}

/// Paginated distinct values of a column for the categorical filter card.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DistinctValuesPage {
    pub values: Vec<DistinctValueItem>,
    pub total_distinct: usize,
    pub has_more: bool,
}

/// The value of one measure in a filter context. Evaluation errors are
/// reported here (never as a panic): the UI shows "⚠ + `error` + `dax`".
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MeasureValue {
    /// Home table of the measure.
    pub table: String,
    /// Measure name.
    pub name: String,
    /// The value (`Some(Value::Blank)` for BLANK); `None` on error.
    #[serde(serialize_with = "serialize_value")]
    pub value: Option<Value>,
    /// `value` formatted with `format_string` (BLANK → `""`).
    pub formatted: Option<String>,
    /// The effective format string: a calculation item's or the measure's
    /// dynamic format string (`formatStringDefinition`) in this filter
    /// context, else the measure's `formatString`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format_string: Option<String>,
    /// Error message when the measure could not be evaluated.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// The error is an unsupported DAX feature (not a model/data problem).
    pub unsupported: bool,
    /// The measure's DAX expression.
    pub dax: String,
    /// Hidden measure.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
    /// Display folder.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_folder: Option<String>,
}

impl MeasureValue {
    /// `true` if the measure failed.
    #[must_use]
    pub fn is_error(&self) -> bool {
        self.error.is_some()
    }

    /// Display text: the formatted value, or `⚠ <error>`.
    #[must_use]
    pub fn display(&self) -> String {
        match (&self.formatted, &self.error) {
            (_, Some(e)) => format!("⚠ {e}"),
            (Some(f), None) => f.clone(),
            (None, None) => String::new(),
        }
    }
}

fn serialize_value<S: Serializer>(value: &Option<Value>, s: S) -> Result<S::Ok, S::Error> {
    match value {
        Some(v) => value_to_json(v).serialize(s),
        None => s.serialize_none(),
    }
}

/// JSON form of an engine value: BLANK → `null`, numbers as numbers
/// (non-finite doubles as `"NaN"`, `"Infinity"`, `"-Infinity"`), dates as
/// ISO text `YYYY-MM-DDThh:mm:ss[.ffffff]`.
#[must_use]
pub fn value_to_json(value: &Value) -> Json {
    match value {
        Value::Blank => Json::Null,
        Value::Boolean(b) => Json::Bool(*b),
        Value::Integer(i) => Json::from(*i),
        Value::Double(_) | Value::Decimal(_) => match value.as_f64() {
            Some(f) if f.is_finite() => {
                serde_json::Number::from_f64(f).map_or(Json::Null, Json::Number)
            }
            Some(f) if f.is_nan() => Json::String("NaN".into()),
            Some(f) if f > 0.0 => Json::String("Infinity".into()),
            Some(_) => Json::String("-Infinity".into()),
            None => Json::Null,
        },
        Value::String(s) => Json::String(s.to_string()),
        Value::DateTime(_) => Json::String(value.to_string().replacen(' ', "T", 1)),
    }
}

/// Evaluates one measure; errors become the entry's `error`.
fn measure_value(
    ctx: &EvalContext,
    table: &str,
    measure: &Measure,
    culture: &str,
) -> Result<MeasureValue, SessionError> {
    let mut out = MeasureValue {
        table: table.to_owned(),
        name: measure.name.clone(),
        value: None,
        formatted: None,
        format_string: measure.format_string.clone(),
        error: None,
        unsupported: false,
        dax: measure.expression.clone(),
        hidden: measure.is_hidden,
        display_folder: measure.display_folder.clone(),
    };
    match ctx.evaluate_measure_formatted(&dax_column_ref(table, &measure.name)) {
        Ok((v, format)) => {
            out.formatted = Some(pbi_dax::format_value(&v, format.as_deref(), culture));
            out.format_string = format;
            out.value = Some(v);
        }
        Err(DaxError::Cancelled) => return Err(SessionError::Cancelled),
        Err(e) => {
            out.unsupported = e.is_unsupported();
            out.error = Some(e.to_string());
        }
    }
    Ok(out)
}

impl Session {
    /// Resolves `filter` (Categorical, Advanced, RelativeDate/Time, Tuple,
    /// and Top N) into an engine [`FilterContext`] against `snapshot`, `model`,
    /// and `now`.
    pub(crate) fn resolve_filter_context_for(
        snapshot: &Arc<EngineSnapshot>,
        model: &Arc<Model>,
        filter: &FilterSpec,
        now: chrono::NaiveDateTime,
        cancel: &CancellationToken,
    ) -> Result<FilterContext, SessionError> {
        Self::resolve_filter_context_with(snapshot, model, filter, now, cancel)
    }

    /// Resolves `filter` (including `Advanced`, `TopN`, `RelativeDate`,
    /// `RelativeTime`, and `Tuple`) into an engine [`FilterContext`] using
    /// the current session snapshot and clock.
    ///
    /// # Errors
    /// [`SessionError::UnknownTable`] / [`SessionError::UnknownColumn`] /
    /// [`SessionError::InvalidFilter`] / [`SessionError::Cancelled`] /
    /// [`SessionError::Dax`].
    pub async fn resolve_filter_context(
        &self,
        filter: &FilterSpec,
        cancel: CancellationToken,
    ) -> Result<FilterContext, SessionError> {
        let handle = runtime()?;
        let cancel = cancel.child_token();
        let _stop_on_drop = cancel.clone().drop_guard();
        let rev = self.revision_snapshot();
        let now = rev.local_now();
        let filter = filter.clone();
        handle
            .spawn_blocking(move || {
                Self::resolve_filter_context_with(&rev.snapshot, &rev.model, &filter, now, &cancel)
            })
            .await?
    }

    fn resolve_filter_context_with(
        snapshot: &Arc<EngineSnapshot>,
        model: &Arc<Model>,
        filter: &FilterSpec,
        now: chrono::NaiveDateTime,
        cancel: &CancellationToken,
    ) -> Result<FilterContext, SessionError> {
        let mut ctx = filter.to_filter_context_with_snapshot(model, snapshot, now)?;
        for spec in filter.top_n_specs() {
            let filters = resolve_top_n_filter(snapshot, model, &ctx, &spec, cancel)?;
            for f in filters {
                ctx.add(f);
            }
        }
        Ok(ctx)
    }

    fn eval_context(
        &self,
        filter: &FilterSpec,
        cancel: &CancellationToken,
    ) -> Result<(EvalContext, String, Arc<Model>, u64), SessionError> {
        let rev = self.revision_snapshot();
        let now = rev.local_now();
        let culture = rev.culture();
        let ctx: FilterContext =
            Self::resolve_filter_context_for(&rev.snapshot, &rev.model, filter, now, cancel)?;
        Ok((
            EvalContext::new(rev.snapshot, Arc::clone(&rev.model))
                .with_filter(ctx)
                .with_cancellation_token(cancel.clone()),
            culture,
            rev.model,
            rev.revision,
        ))
    }

    /// Evaluates every model measure (model order) in `filter`. A measure
    /// that fails is returned with `error` set (and `unsupported` for DAX
    /// features DashCraft does not implement); it never aborts the call.
    ///
    /// # Errors
    /// An invalid `filter` ([`FilterSpec::to_filter_context`]),
    /// [`SessionError::Cancelled`].
    pub async fn measures(
        &self,
        filter: &FilterSpec,
        cancel: CancellationToken,
    ) -> Result<Vec<MeasureValue>, SessionError> {
        let (_, measures) = self.measures_with_revision(filter, cancel).await?;
        Ok(measures)
    }

    /// Like [`measures`](Self::measures), returning the semantic revision
    /// captured with the model and engine snapshot.
    pub async fn measures_with_revision(
        &self,
        filter: &FilterSpec,
        cancel: CancellationToken,
    ) -> Result<(u64, Vec<MeasureValue>), SessionError> {
        let handle = runtime()?;
        let cancel = cancel.child_token();
        let _stop_on_drop = cancel.clone().drop_guard();
        let (ctx, culture, model, revision) = self.eval_context(filter, &cancel)?;
        let measures = handle
            .spawn_blocking(move || {
                let mut out = Vec::new();
                for t in &model.tables {
                    for m in &t.measures {
                        if cancel.is_cancelled() {
                            return Err(SessionError::Cancelled);
                        }
                        out.push(measure_value(&ctx, &t.name, m, &culture)?);
                    }
                }
                Ok(out)
            })
            .await??;
        Ok((revision, measures))
    }

    /// Evaluates one measure (`Name`, `[Name]` or `Table[Name]`) in `filter`.
    ///
    /// # Errors
    /// [`SessionError::UnknownMeasure`], an invalid `filter`,
    /// [`SessionError::Cancelled`]. Evaluation errors are in the result.
    pub async fn evaluate_measure(
        &self,
        name: &str,
        filter: &FilterSpec,
        cancel: CancellationToken,
    ) -> Result<MeasureValue, SessionError> {
        let (_, value) = self
            .evaluate_measure_with_revision(name, filter, cancel)
            .await?;
        Ok(value)
    }

    /// Like [`evaluate_measure`](Self::evaluate_measure), returning the
    /// semantic revision captured with the model and engine snapshot.
    pub async fn evaluate_measure_with_revision(
        &self,
        name: &str,
        filter: &FilterSpec,
        cancel: CancellationToken,
    ) -> Result<(u64, MeasureValue), SessionError> {
        let handle = runtime()?;
        let cancel = cancel.child_token();
        let _stop_on_drop = cancel.clone().drop_guard();
        let (ctx, culture, model, revision) = self.eval_context(filter, &cancel)?;
        let wanted = name.trim();
        let (table_part, measure_part) = match wanted.find('[') {
            Some(i) if wanted.ends_with(']') => (
                Some(
                    wanted
                        .get(..i)
                        .unwrap_or_default()
                        .trim()
                        .trim_matches('\'')
                        .replace("''", "'"),
                ),
                wanted
                    .get(i + 1..wanted.len() - 1)
                    .unwrap_or_default()
                    .replace("]]", "]"),
            ),
            _ => (None, wanted.to_owned()),
        };
        let found = model.tables.iter().find_map(|t| {
            let table_ok = table_part
                .as_deref()
                .is_none_or(|tp| tp.is_empty() || names_eq(tp, &t.name));
            t.measures
                .iter()
                .find(|m| table_ok && names_eq(&m.name, &measure_part))
                .map(|m| (t.name.clone(), m.clone()))
        });
        let Some((table, measure)) = found else {
            return Err(SessionError::UnknownMeasure(name.to_owned()));
        };
        let value = handle
            .spawn_blocking(move || measure_value(&ctx, &table, &measure, &culture))
            .await??;
        Ok((revision, value))
    }

    /// Evaluates a DAX query (`EVALUATE …`, with `DEFINE` / `ORDER BY`) with
    /// `filter` as the outer filter context; one batch per `EVALUATE`.
    ///
    /// # Errors
    /// DAX syntax/evaluation errors ([`SessionError::Dax`]), an invalid
    /// `filter`, [`SessionError::Cancelled`].
    pub async fn dax_query(
        &self,
        query: &str,
        filter: &FilterSpec,
        cancel: CancellationToken,
    ) -> Result<Vec<RecordBatch>, SessionError> {
        let (_, _, tables) = self.dax_query_with_revision(query, filter, cancel).await?;
        Ok(tables)
    }

    /// Like [`dax_query`](Self::dax_query), returning the semantic revision
    /// and model captured with the engine snapshot.
    pub async fn dax_query_with_revision(
        &self,
        query: &str,
        filter: &FilterSpec,
        cancel: CancellationToken,
    ) -> Result<(u64, Arc<Model>, Vec<RecordBatch>), SessionError> {
        let handle = runtime()?;
        let cancel = cancel.child_token();
        let _stop_on_drop = cancel.clone().drop_guard();
        let (ctx, _, model, revision) = self.eval_context(filter, &cancel)?;
        let query = query.to_owned();
        let tables = handle
            .spawn_blocking(move || {
                let tables = ctx.evaluate_query(&query)?;
                Ok::<_, SessionError>(tables.iter().map(pbi_dax::to_record_batch).collect())
            })
            .await??;
        Ok((revision, model, tables))
    }

    /// [`dax_query`](Self::dax_query) returning the typed result tables
    /// (DAX values and `Table[Column]` / `[Name]` column names) instead of
    /// Arrow batches; used where exact DAX types matter (ground-truth
    /// comparison against Power BI Desktop).
    ///
    /// # Errors
    /// As [`dax_query`](Self::dax_query).
    pub async fn dax_query_tables(
        &self,
        query: &str,
        filter: &FilterSpec,
        cancel: CancellationToken,
    ) -> Result<Vec<pbi_dax::VirtualTable>, SessionError> {
        let handle = runtime()?;
        let cancel = cancel.child_token();
        let _stop_on_drop = cancel.clone().drop_guard();
        let (ctx, _, _, _) = self.eval_context(filter, &cancel)?;
        let query = query.to_owned();
        handle
            .spawn_blocking(move || Ok(ctx.evaluate_query(&query)?))
            .await?
    }

    /// One page of a table for the grid (sorted / filtered with SQL
    /// expressions; see [`PageRequest`]).
    ///
    /// # Errors
    /// Unknown table or column, invalid filter expression,
    /// [`SessionError::Cancelled`].
    pub async fn page(
        &self,
        request: &PageRequest,
        cancel: CancellationToken,
    ) -> Result<RecordBatch, SessionError> {
        runtime()?;
        let snapshot = self.snapshot();
        Ok(snapshot.page(request, cancel).await?)
    }

    /// Number of rows of `table` passing the optional SQL `filter` (the
    /// grid's total).
    ///
    /// # Errors
    /// As [`page`](Self::page).
    pub async fn row_count(
        &self,
        table: &str,
        filter: Option<&str>,
        cancel: CancellationToken,
    ) -> Result<usize, SessionError> {
        runtime()?;
        let snapshot = self.snapshot();
        Ok(snapshot.page_row_count(table, filter, cancel).await?)
    }

    /// Column statistics (rows, blanks, distinct count, min, max).
    ///
    /// # Errors
    /// Unknown table or column.
    pub async fn column_stats(
        &self,
        table: &str,
        column: &str,
    ) -> Result<ColumnStats, SessionError> {
        let handle = runtime()?;
        let snapshot = self.snapshot();
        let (table, column) = (table.to_owned(), column.to_owned());
        Ok(handle
            .spawn_blocking(move || snapshot.column_stats(&table, &column))
            .await??)
    }

    /// Runs a read-only SQL query over the model tables (DataFusion; quote
    /// names with spaces: `SELECT "Store Name" FROM "Stores"`).
    ///
    /// # Errors
    /// SQL errors ([`SessionError::Engine`]), [`SessionError::Cancelled`].
    pub async fn sql(
        &self,
        query: &str,
        cancel: CancellationToken,
    ) -> Result<Vec<RecordBatch>, SessionError> {
        runtime()?;
        let snapshot = self.snapshot();
        Ok(snapshot.sql(query, cancel).await?)
    }

    /// Formats a value with a format string in the model culture (see
    /// [`pbi_dax::format`]).
    #[must_use]
    pub fn format_value(&self, value: &Value, format_string: Option<&str>) -> String {
        pbi_dax::format_value(value, format_string, &self.culture())
    }

    /// Paginated distinct values of `table[column]` with row counts under
    /// optional `context_filters`, sorted deterministically (respecting
    /// `sortByColumn` when configured).
    ///
    /// # Errors
    /// [`SessionError::UnknownTable`], [`SessionError::UnknownColumn`],
    /// [`SessionError::InvalidFilter`], [`SessionError::Cancelled`].
    #[allow(clippy::too_many_arguments)]
    pub async fn column_distinct_values(
        &self,
        table: &str,
        column: &str,
        search: Option<&str>,
        offset: usize,
        limit: usize,
        context_filters: Option<&FilterSpec>,
        cancel: CancellationToken,
    ) -> Result<DistinctValuesPage, SessionError> {
        let handle = runtime()?;
        let cancel = cancel.child_token();
        let _stop_on_drop = cancel.clone().drop_guard();
        let rev = self.revision_snapshot();
        let now = rev.local_now();
        let culture = rev.culture();
        let snapshot = rev.snapshot;
        let model = rev.model;
        let table_name = table.to_owned();
        let column_name = column.to_owned();
        let search = search
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(fold_text);
        let context_filters = context_filters.cloned();

        handle
            .spawn_blocking(move || {
                if cancel.is_cancelled() {
                    return Err(SessionError::Cancelled);
                }
                let t = model
                    .table(&table_name)
                    .ok_or_else(|| SessionError::UnknownTable(table_name.clone()))?;
                let c = t
                    .column(&column_name)
                    .ok_or_else(|| SessionError::UnknownColumn {
                        table: t.name.clone(),
                        column: column_name.clone(),
                    })?;
                let ctx = match context_filters {
                    Some(ref spec) => {
                        Self::resolve_filter_context_with(&snapshot, &model, spec, now, &cancel)?
                    }
                    None => FilterContext::new(),
                };
                let visible = snapshot.visible(&ctx, &t.name)?;
                let data = snapshot.table(&t.name)?;
                let enc = data.encoded(&c.name)?;
                let counts = enc.counts(Some(&visible.rows));

                let sort_enc = c
                    .sort_by_column
                    .as_deref()
                    .and_then(|sc| t.column(sc))
                    .and_then(|sc| data.encoded(&sc.name).ok());
                let mut sort_keys: HashMap<u32, Value> = HashMap::new();
                if let Some(s_enc) = sort_enc {
                    for row in visible.rows.iter() {
                        if let Some(id) = enc.id_at(row)
                            && !sort_keys.contains_key(&id)
                            && let Some(sv) = s_enc.value_at(row)
                        {
                            sort_keys.insert(id, sv.clone());
                        }
                    }
                }

                struct Entry {
                    value: Value,
                    label: String,
                    count: usize,
                    sort_key: Option<Value>,
                }

                let mut entries: Vec<Entry> = Vec::new();
                let mut has_blank = false;
                for (id, (val, &cnt)) in enc.values().iter().zip(&counts).enumerate() {
                    if cnt == 0 {
                        continue;
                    }
                    let extra = if val.is_blank() && visible.blank_row {
                        has_blank = true;
                        1
                    } else {
                        0
                    };
                    let label = if val.is_blank() {
                        "(Blank)".to_owned()
                    } else {
                        pbi_dax::format_value(val, c.format_string.as_deref(), &culture)
                    };
                    if let Some(ref q) = search
                        && !fold_text(&label).contains(q.as_str())
                    {
                        continue;
                    }
                    let sort_key = u32::try_from(id)
                        .ok()
                        .and_then(|uid| sort_keys.get(&uid).cloned());
                    entries.push(Entry {
                        value: val.clone(),
                        label,
                        count: usize::try_from(cnt)
                            .unwrap_or(usize::MAX)
                            .saturating_add(extra),
                        sort_key,
                    });
                }
                if visible.blank_row && !has_blank {
                    let label = "(Blank)".to_owned();
                    if search
                        .as_ref()
                        .is_none_or(|q| fold_text(&label).contains(q.as_str()))
                    {
                        entries.push(Entry {
                            value: Value::Blank,
                            label,
                            count: 1,
                            sort_key: None,
                        });
                    }
                }

                entries.sort_by(|a, b| match (&a.sort_key, &b.sort_key) {
                    (Some(sa), Some(sb)) => {
                        sa.total_cmp(sb).then_with(|| a.value.total_cmp(&b.value))
                    }
                    (Some(_), None) => std::cmp::Ordering::Greater,
                    (None, Some(_)) => std::cmp::Ordering::Less,
                    (None, None) => a.value.total_cmp(&b.value),
                });

                let total_distinct = entries.len();
                let start = offset.min(total_distinct);
                let end = start.saturating_add(limit).min(total_distinct);
                let has_more = end < total_distinct;
                let values = entries[start..end]
                    .iter()
                    .map(|e| DistinctValueItem {
                        value: value_to_json(&e.value),
                        label: e.label.clone(),
                        count: e.count,
                    })
                    .collect();

                Ok(DistinctValuesPage {
                    values,
                    total_distinct,
                    has_more,
                })
            })
            .await?
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_serialize_to_json() {
        assert_eq!(value_to_json(&Value::Blank), Json::Null);
        assert_eq!(
            value_to_json(&Value::Integer(2024)),
            serde_json::json!(2024)
        );
        assert_eq!(value_to_json(&Value::Double(0.5)), serde_json::json!(0.5));
        assert_eq!(
            value_to_json(&Value::Decimal(12_500)),
            serde_json::json!(1.25)
        );
        assert_eq!(
            value_to_json(&Value::Double(f64::INFINITY)),
            serde_json::json!("Infinity")
        );
        assert_eq!(
            value_to_json(&Value::datetime(2026, 10, 21, 14, 5, 0).unwrap_or_default()),
            serde_json::json!("2026-10-21T14:05:00")
        );
    }

    #[test]
    fn error_entries_display_a_warning() {
        let v = MeasureValue {
            table: "T".into(),
            name: "M".into(),
            value: None,
            formatted: None,
            format_string: None,
            error: Some("The DAX function RANKX is not supported yet.".into()),
            unsupported: true,
            dax: "RANKX(T, [x])".into(),
            hidden: false,
            display_folder: None,
        };
        assert!(v.is_error());
        assert_eq!(
            v.display(),
            "⚠ The DAX function RANKX is not supported yet."
        );
        let json = serde_json::to_value(&v).unwrap_or_default();
        assert_eq!(json["value"], Json::Null);
        assert_eq!(json["unsupported"], Json::Bool(true));
    }
}
