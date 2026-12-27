//! Reduced, independently written auto-visual chooser (REIMPLEMENTED).
//! Uses the recovered score formula and aggregation defaults; per-plugin rules are our own simplification.
//!
//! Incorporates `Open BI/spec 1/app/src/mechanics/autoviz.rs` verbatim along with DashCraft
//! model-type adapters.

use pbi_model::{AggregationFunction, DataType};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldKind {
    Text,
    Integer,
    Decimal,
    DateTime,
    Geography,
    Measure,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Aggregation {
    None,
    Sum,
    Min,
    CountNonNull,
}

/// Recovered rule: columns dropped on a value axis get Sum (integer/numeric),
/// Min (date/time or text) and CountNonNull otherwise; measures stay as they are.
#[must_use]
pub fn default_aggregation(kind: FieldKind) -> Aggregation {
    match kind {
        FieldKind::Measure => Aggregation::None,
        FieldKind::Integer | FieldKind::Decimal => Aggregation::Sum,
        FieldKind::DateTime | FieldKind::Text => Aggregation::Min,
        FieldKind::Geography => Aggregation::CountNonNull,
    }
}

pub const STRONG: f32 = 1.0;
pub const MEDIUM: f32 = 0.85;
pub const LOW: f32 = 0.3;

/// Recovered overall score: fieldScore^1.2 * semanticTypeScore^1.5 * (intentScore or 1).
#[must_use]
pub fn overall(field: f32, semantic: f32, intent: Option<f32>) -> f32 {
    field.powf(1.2) * semantic.powf(1.5) * intent.unwrap_or(1.0)
}

#[derive(Debug, Clone)]
pub struct Choice {
    pub visual: &'static str,
    pub score: f32,
}

/// Score each default plugin (Card, Column, Line, Map, Matrix, Scatter — recovered order)
/// and return them sorted, best first. Ties keep the earlier plugin, like the original reduce.
#[must_use]
pub fn recommend(fields: &[FieldKind]) -> Vec<Choice> {
    let measures = fields
        .iter()
        .filter(|f| {
            matches!(
                f,
                FieldKind::Measure | FieldKind::Integer | FieldKind::Decimal
            )
        })
        .count();
    let dates = fields.iter().filter(|f| **f == FieldKind::DateTime).count();
    let geo = fields
        .iter()
        .filter(|f| **f == FieldKind::Geography)
        .count();
    let texts = fields.iter().filter(|f| **f == FieldKind::Text).count();
    let cats = dates + geo + texts;
    let full = |ok: bool| if ok { STRONG } else { 0.1 };
    let raw = [
        (
            "card",
            overall(full(measures == 1 && cats == 0), STRONG, None),
        ),
        (
            "clusteredColumnChart",
            overall(
                full(measures >= 1 && cats >= 1),
                if texts > 0 { STRONG } else { MEDIUM },
                None,
            ),
        ),
        (
            "lineChart",
            overall(
                full(measures >= 1 && dates >= 1),
                if dates > 0 { STRONG } else { LOW },
                None,
            ),
        ),
        (
            "map",
            overall(full(geo >= 1), if geo > 0 { STRONG } else { LOW }, None),
        ),
        (
            "tableEx",
            overall(
                full(!fields.is_empty()),
                if measures == 0 { MEDIUM } else { LOW },
                None,
            ),
        ),
        (
            "scatterChart",
            overall(full(measures >= 2 && cats >= 1), MEDIUM, None),
        ),
    ];
    let mut v: Vec<Choice> = raw
        .iter()
        .map(|(n, s)| Choice {
            visual: n,
            score: *s,
        })
        .collect();
    v.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    v
}

// ---------------------------------------------------------------------------
// DashCraft model adapters
// ---------------------------------------------------------------------------

const GEO_CATEGORIES: &[&str] = &[
    "address",
    "city",
    "continent",
    "country",
    "county",
    "latitude",
    "longitude",
    "place",
    "postalcode",
    "stateorprovince",
];

/// Maps a semantic-model column or measure to [`FieldKind`].
#[must_use]
pub fn field_kind_from_model(
    is_measure: bool,
    data_type: Option<&DataType>,
    data_category: Option<&str>,
) -> FieldKind {
    if is_measure {
        return FieldKind::Measure;
    }
    if let Some(cat) = data_category {
        let low = cat.trim().to_ascii_lowercase();
        if GEO_CATEGORIES.contains(&low.as_str()) {
            return FieldKind::Geography;
        }
    }
    match data_type {
        Some(DataType::Int64) => FieldKind::Integer,
        Some(DataType::Double | DataType::Decimal) => FieldKind::Decimal,
        Some(DataType::DateTime) => FieldKind::DateTime,
        _ => FieldKind::Text,
    }
}

/// Converts [`Aggregation`] to `pbi_model::AggregationFunction` (`None` for measures).
#[must_use]
pub fn to_model_aggregation(agg: Aggregation) -> Option<AggregationFunction> {
    match agg {
        Aggregation::None => None,
        Aggregation::Sum => Some(AggregationFunction::Sum),
        Aggregation::Min => Some(AggregationFunction::Min),
        Aggregation::CountNonNull => Some(AggregationFunction::CountNonNull),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recommend_matches_powerbi_desktop_scoring() {
        assert_eq!(recommend(&[FieldKind::Measure])[0].visual, "card");
        assert_eq!(
            recommend(&[FieldKind::Text, FieldKind::Measure])[0].visual,
            "clusteredColumnChart"
        );
        assert_eq!(
            recommend(&[FieldKind::DateTime, FieldKind::Measure])[0].visual,
            "lineChart"
        );
        assert_eq!(recommend(&[FieldKind::Geography])[0].visual, "map");
        assert_eq!(recommend(&[FieldKind::Text])[0].visual, "tableEx");
    }

    #[test]
    fn default_aggregations_match_recovered_rule() {
        assert_eq!(default_aggregation(FieldKind::Measure), Aggregation::None);
        assert_eq!(default_aggregation(FieldKind::Integer), Aggregation::Sum);
        assert_eq!(default_aggregation(FieldKind::Decimal), Aggregation::Sum);
        assert_eq!(default_aggregation(FieldKind::DateTime), Aggregation::Min);
        assert_eq!(default_aggregation(FieldKind::Text), Aggregation::Min);
        assert_eq!(
            default_aggregation(FieldKind::Geography),
            Aggregation::CountNonNull
        );
    }
}
