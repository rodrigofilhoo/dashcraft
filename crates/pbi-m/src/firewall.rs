//! Formula Firewall and data-source Privacy Levels (Spec 06 §13).

use std::collections::{BTreeSet, HashMap, HashSet};

use crate::ast::{Expr, ExprKind, ListItem, Literal, TryHandler};
use crate::merror::MError;
use crate::refs::free_names;

/// Extracted `FirewallGroupType` enum values (`0..=7`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum FirewallGroupType {
    None = 0,
    Public = 1,
    Organizational = 2,
    SeparatePrivate = 3,
    Named = 4,
    CombinedPrivate = 5,
    SingleUnclassified = 6,
    MultipleUnclassified = 7,
}

/// Extracted `GlobalPrivacyLevel` enum values (`0..=2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(u8)]
pub enum GlobalPrivacyLevel {
    FirewallDisabled = 0,
    #[default]
    UsePackageSettings = 1,
    FirewallEnabled = 2,
}

/// Per-source privacy level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PrivacyLevel {
    #[default]
    None,
    Public,
    Organizational,
    Private,
}

impl PrivacyLevel {
    /// Parses a privacy level name case-insensitively.
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "none" | "unclassified" => Some(Self::None),
            "public" => Some(Self::Public),
            "organizational" => Some(Self::Organizational),
            "private" | "separateprivate" => Some(Self::Private),
            _ => None,
        }
    }

    /// Canonical display string.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Public => "Public",
            Self::Organizational => "Organizational",
            Self::Private => "Private",
        }
    }

    /// Maps to [`FirewallGroupType`].
    #[must_use]
    pub const fn to_group_type(self) -> FirewallGroupType {
        match self {
            Self::None => FirewallGroupType::None,
            Self::Public => FirewallGroupType::Public,
            Self::Organizational => FirewallGroupType::Organizational,
            Self::Private => FirewallGroupType::SeparatePrivate,
        }
    }
}

/// A data-source reference discovered statically in an M expression.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DataSourceRef {
    /// Connector function name (e.g. `File.Contents`, `AzureStorage.Blobs`, `Web.Contents`).
    pub kind: String,
    /// Canonical key (e.g. `file:///data/sales.csv` or `https://...`).
    pub key: String,
    /// Human-readable label.
    pub display_name: String,
}

/// Privacy policy for evaluating a workspace/package.
#[derive(Debug, Clone, Default)]
pub struct FirewallPolicy {
    pub global_mode: GlobalPrivacyLevel,
    pub levels: HashMap<String, PrivacyLevel>,
}

impl FirewallPolicy {
    /// Looks up the privacy level for `source_key`, defaulting to [`PrivacyLevel::None`].
    #[must_use]
    pub fn level_for(&self, source_key: &str) -> PrivacyLevel {
        self.levels
            .get(source_key)
            .or_else(|| {
                self.levels
                    .iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case(source_key))
                    .map(|(_, v)| v)
            })
            .copied()
            .unwrap_or(PrivacyLevel::None)
    }
}

/// Result of [`validate_firewall`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FirewallReport {
    pub sources: Vec<DataSourceRef>,
    pub group_type: Option<FirewallGroupType>,
}

const DATA_SOURCE_CONNECTORS: &[&str] = &[
    "File.Contents",
    "Folder.Files",
    "Folder.Contents",
    "AzureStorage.Blobs",
    "AzureStorage.Tables",
    "Web.Contents",
    "Sql.Database",
    "Sql.Databases",
    "OData.Feed",
    "SharePoint.Files",
    "SharePoint.Tables",
    "PostgreSQL.Database",
    "MySQL.Database",
];

fn extract_string_arg(expr: &Expr) -> Option<String> {
    match expr.unparenthesized().kind {
        ExprKind::Literal(Literal::Text(ref s)) => Some(s.clone()),
        _ => None,
    }
}

fn collect_sources_in_expr(expr: &Expr, out: &mut BTreeSet<DataSourceRef>) {
    match &expr.kind {
        ExprKind::Invoke { function, args } => {
            if let ExprKind::Identifier { name, .. } = &function.unparenthesized().kind
                && let Some(&connector) = DATA_SOURCE_CONNECTORS
                    .iter()
                    .find(|c| c.eq_ignore_ascii_case(&name.text))
            {
                let arg0 = args
                    .first()
                    .and_then(extract_string_arg)
                    .unwrap_or_default();
                let key = if arg0.is_empty() {
                    connector.to_ascii_lowercase()
                } else {
                    format!("{}:{}", connector.to_ascii_lowercase(), arg0)
                };
                let display_name = if arg0.is_empty() {
                    connector.to_owned()
                } else {
                    format!("{connector} ({arg0})")
                };
                out.insert(DataSourceRef {
                    kind: connector.to_owned(),
                    key,
                    display_name,
                });
            }
            collect_sources_in_expr(function, out);
            for a in args {
                collect_sources_in_expr(a, out);
            }
        }
        ExprKind::Parenthesized(inner)
        | ExprKind::Unary { operand: inner, .. }
        | ExprKind::Each(inner) => {
            collect_sources_in_expr(inner, out);
        }
        ExprKind::Binary { lhs, rhs, .. } => {
            collect_sources_in_expr(lhs, out);
            collect_sources_in_expr(rhs, out);
        }
        ExprKind::If {
            condition,
            then_branch,
            else_branch,
        } => {
            collect_sources_in_expr(condition, out);
            collect_sources_in_expr(then_branch, out);
            collect_sources_in_expr(else_branch, out);
        }
        ExprKind::Let { bindings, body } => {
            for b in bindings {
                collect_sources_in_expr(&b.value, out);
            }
            collect_sources_in_expr(body, out);
        }
        ExprKind::List(items) => {
            for item in items {
                match item {
                    ListItem::Single(e) => collect_sources_in_expr(e, out),
                    ListItem::Range { start, end } => {
                        collect_sources_in_expr(start, out);
                        collect_sources_in_expr(end, out);
                    }
                }
            }
        }
        ExprKind::Record(fields) => {
            for f in fields {
                collect_sources_in_expr(&f.value, out);
            }
        }
        ExprKind::Function { body, .. } => collect_sources_in_expr(body, out),
        ExprKind::FieldAccess {
            target: Some(t), ..
        } => {
            collect_sources_in_expr(t, out);
        }
        ExprKind::ItemAccess {
            target, selector, ..
        } => {
            collect_sources_in_expr(target, out);
            collect_sources_in_expr(selector, out);
        }
        ExprKind::Try {
            expr: inner,
            handler,
        } => {
            collect_sources_in_expr(inner, out);
            match handler {
                None => {}
                Some(TryHandler::Otherwise(o)) => collect_sources_in_expr(o, out),
                Some(TryHandler::Catch { body, .. }) => collect_sources_in_expr(body, out),
            }
        }
        ExprKind::As { expr: inner, .. } | ExprKind::Is { expr: inner, .. } => {
            collect_sources_in_expr(inner, out);
        }
        _ => {}
    }
}

/// Collects all direct data-source references in a single M expression.
#[must_use]
pub fn extract_data_sources(expr: &Expr) -> Vec<DataSourceRef> {
    let mut set = BTreeSet::new();
    collect_sources_in_expr(expr, &mut set);
    set.into_iter().collect()
}

fn collect_transitive_sources(
    expr: &Expr,
    deps: &HashMap<String, Expr>,
    visited: &mut HashSet<String>,
    out: &mut BTreeSet<DataSourceRef>,
) {
    collect_sources_in_expr(expr, out);
    for name in free_names(expr).free {
        let key = name.text.to_ascii_lowercase();
        if visited.insert(key.clone())
            && let Some((_, dep_expr)) = deps.iter().find(|(k, _)| k.to_ascii_lowercase() == key)
        {
            collect_transitive_sources(dep_expr, deps, visited, out);
        }
    }
}

/// Validates Formula Firewall rules for `query_name` given its AST, dependency ASTs, and `policy`.
pub fn validate_firewall(
    expr: &Expr,
    query_name: &str,
    query_deps: &HashMap<String, Expr>,
    policy: &FirewallPolicy,
) -> Result<FirewallReport, MError> {
    let mut visited = HashSet::new();
    visited.insert(query_name.to_ascii_lowercase());
    let mut sources_set = BTreeSet::new();
    collect_transitive_sources(expr, query_deps, &mut visited, &mut sources_set);
    let sources: Vec<DataSourceRef> = sources_set.into_iter().collect();

    if policy.global_mode == GlobalPrivacyLevel::FirewallDisabled || sources.is_empty() {
        return Ok(FirewallReport {
            sources,
            group_type: Some(FirewallGroupType::None),
        });
    }

    let levels: Vec<PrivacyLevel> = sources.iter().map(|s| policy.level_for(&s.key)).collect();
    if policy.global_mode == GlobalPrivacyLevel::FirewallEnabled
        && levels.contains(&PrivacyLevel::None)
    {
        return Err(MError::Evaluation {
            reason: "Formula.Firewall".into(),
            message: format!(
                "Query '{query_name}' requires privacy levels to be set before combining data (FirewallRuleRequired)."
            ),
            detail: None,
            location: None,
            fields: None,
        });
    }

    if sources.len() > 1 {
        let has_private = levels.contains(&PrivacyLevel::Private);
        if has_private {
            return Err(MError::Evaluation {
                reason: "Formula.Firewall".into(),
                message: format!(
                    "Query '{query_name}' references other queries or steps, so it may not directly access a Private data source (FirewallFlow_CantCreateGroup)."
                ),
                detail: None,
                location: None,
                fields: None,
            });
        }
    }

    let group_type = if sources.len() == 1 {
        levels[0].to_group_type()
    } else if levels.contains(&PrivacyLevel::Organizational) {
        FirewallGroupType::Organizational
    } else if levels.iter().all(|&l| l == PrivacyLevel::Public) {
        FirewallGroupType::Public
    } else {
        FirewallGroupType::MultipleUnclassified
    };

    Ok(FirewallReport {
        sources,
        group_type: Some(group_type),
    })
}
