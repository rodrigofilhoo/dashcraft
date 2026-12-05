//! Typed visual capabilities catalog (59 visuals, 188 `dataRoles`,
//! `conditions`, and `dataReductionAlgorithm`).

use std::collections::HashMap;

use serde::Serialize;

#[path = "catalog_data.rs"]
mod data;

pub use data::VISUAL_CAPABILITIES;

/// Kind of data role (`Grouping`, `Measure`, or `GroupingOrMeasure`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RoleKind {
    Grouping,
    Measure,
    GroupingOrMeasure,
}

/// Required field data type constraint on a data role.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RequiredType {
    Numeric,
    Integer,
    Text,
    DateTime,
}

/// Definition of a visual's data role (field well / bucket).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DataRoleDef {
    pub name: &'static str,
    pub kind: RoleKind,
    pub label: &'static str,
    pub description: &'static str,
    pub required_types: &'static [RequiredType],
    pub no_join: bool,
}

/// Data view mapping kind, evaluated in priority order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DataMappingKind {
    Categorical,
    Matrix,
    Table,
    Single,
    ScriptResult,
}

/// Constraint on one role within a `dataViewMappings` condition alternative.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleCondition {
    pub role: &'static str,
    pub min: Option<u16>,
    pub max: Option<u16>,
    pub kind: Option<RoleKind>,
}

/// One `dataViewMappings` entry with its OR-of-ANDs `conditions` and reduction rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DataMappingRule {
    pub kind: DataMappingKind,
    pub conditions: &'static [&'static [RoleCondition]],
    pub reduction: &'static str,
}

/// Full capability definition for one visual type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VisualCapabilityDef {
    pub id: &'static str,
    pub title: &'static str,
    pub roles: &'static [DataRoleDef],
    pub mappings: &'static [DataMappingRule],
    pub flags: &'static [&'static str],
}

impl VisualCapabilityDef {
    /// Looks up a data role by internal name (e.g. `"Category"`, `"Y"`, `"Values"`).
    pub fn role(&self, name: &str) -> Option<&'static DataRoleDef> {
        self.roles.iter().find(|r| r.name == name)
    }

    /// Returns `true` if `flag` is present in `self.flags`.
    pub fn has_flag(&self, flag: &str) -> bool {
        self.flags.contains(&flag)
    }

    /// Evaluates `dataViewMappings` in order and returns the first mapping whose
    /// `conditions` are satisfied by `counts` (or has no conditions).
    pub fn active_mapping(&self, counts: &HashMap<&str, usize>) -> Option<DataMappingKind> {
        for rule in self.mappings {
            if rule.conditions.is_empty() {
                return Some(rule.kind);
            }
            let any_alt = rule.conditions.iter().any(|alt| {
                alt.iter().all(|cond| {
                    let count = counts.get(cond.role).copied().unwrap_or(0);
                    let min_ok = cond.min.is_none_or(|m| count >= usize::from(m));
                    let max_ok = cond.max.is_none_or(|m| count <= usize::from(m));
                    min_ok && max_ok
                })
            });
            if any_alt {
                return Some(rule.kind);
            }
        }
        self.mappings.first().map(|m| m.kind)
    }

    /// Returns the maximum number of projections permitted for `role_name` across
    /// the visual's conditions, or `None` if unbounded.
    pub fn role_max(&self, role_name: &str, counts: &HashMap<&str, usize>) -> Option<u16> {
        // First check if any alternative compatible with all *other* roles allows this role.
        let mut found_constraint = false;
        let mut best_max: Option<u16> = None;

        for rule in self.mappings {
            for alt in rule.conditions {
                let others_ok = alt.iter().all(|c| {
                    if c.role == role_name {
                        return true;
                    }
                    let cnt = counts.get(c.role).copied().unwrap_or(0);
                    c.min.is_none_or(|m| cnt >= usize::from(m))
                        && c.max.is_none_or(|m| cnt <= usize::from(m))
                });
                if !others_ok {
                    continue;
                }
                if let Some(cond) = alt.iter().find(|c| c.role == role_name) {
                    found_constraint = true;
                    match (best_max, cond.max) {
                        (_, None) => return None,
                        (None, Some(m)) => best_max = Some(m),
                        (Some(cur), Some(m)) => best_max = Some(cur.max(m)),
                    }
                }
            }
        }

        if found_constraint {
            return best_max;
        }

        // Fall back to global max across all conditions for this role.
        let mut global_found = false;
        let mut global_max: Option<u16> = None;
        for rule in self.mappings {
            for alt in rule.conditions {
                if let Some(cond) = alt.iter().find(|c| c.role == role_name) {
                    global_found = true;
                    match (global_max, cond.max) {
                        (_, None) => return None,
                        (None, Some(m)) => global_max = Some(m),
                        (Some(cur), Some(m)) => global_max = Some(cur.max(m)),
                    }
                }
            }
        }

        if global_found { global_max } else { None }
    }

    /// Checks whether a field (`is_measure`, optional `data_type`) is accepted by `role_name`.
    pub fn accepts_field(
        &self,
        role_name: &str,
        is_measure: bool,
        data_type: Option<&str>,
    ) -> Result<(), String> {
        let role = self.role(role_name).ok_or_else(|| {
            format!(
                "visual '{}' does not have data role '{}'",
                self.id, role_name
            )
        })?;

        if role.kind == RoleKind::Grouping && is_measure {
            return Err(format!(
                "role '{}' on '{}' only accepts grouping columns, not measures",
                role_name, self.id
            ));
        }

        if !role.required_types.is_empty()
            && let Some(dt) = data_type
            && !matches_required_types(dt, role.required_types)
        {
            return Err(format!(
                "role '{}' on '{}' does not accept data type '{}'",
                role_name, self.id, dt
            ));
        }

        Ok(())
    }
}

fn matches_required_types(data_type: &str, required: &[RequiredType]) -> bool {
    let dt = data_type.to_ascii_lowercase();
    required.iter().any(|req| match req {
        RequiredType::Numeric => matches!(
            dt.as_str(),
            "int64" | "integer" | "double" | "decimal" | "currency" | "number" | "numeric"
        ),
        RequiredType::Integer => matches!(dt.as_str(), "int64" | "integer"),
        RequiredType::Text => matches!(dt.as_str(), "string" | "text"),
        RequiredType::DateTime => matches!(dt.as_str(), "datetime" | "date" | "time"),
    })
}

/// Looks up a visual capability definition by `visualType` id.
pub fn visual_capability(id: &str) -> Option<&'static VisualCapabilityDef> {
    VISUAL_CAPABILITIES.iter().find(|v| v.id == id)
}

/// Returns all 59 built-in visual capability definitions.
pub fn all_visual_capabilities() -> &'static [VisualCapabilityDef] {
    VISUAL_CAPABILITIES
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_has_59_visuals_and_188_roles() {
        assert_eq!(VISUAL_CAPABILITIES.len(), 59);
        let total_roles: usize = VISUAL_CAPABILITIES.iter().map(|v| v.roles.len()).sum();
        assert_eq!(total_roles, 188);
    }

    #[test]
    fn clustered_bar_chart_mapping_and_limits() {
        let cap = visual_capability("clusteredBarChart").expect("clusteredBarChart");
        let mut counts = HashMap::new();
        counts.insert("Category", 1usize);
        counts.insert("Y", 1usize);
        assert_eq!(cap.active_mapping(&counts), Some(DataMappingKind::Matrix));
        counts.insert("Rows", 1usize);
        assert_eq!(
            cap.active_mapping(&counts),
            Some(DataMappingKind::Categorical)
        );

        assert!(cap.accepts_field("Category", true, None).is_err());
        assert!(cap.accepts_field("Y", true, Some("Double")).is_ok());
        assert!(cap.accepts_field("Y", false, Some("String")).is_err());
    }

    #[test]
    fn card_role_max_is_one() {
        let cap = visual_capability("card").expect("card");
        let counts = HashMap::new();
        assert_eq!(cap.role_max("Values", &counts), Some(1));
    }
}
