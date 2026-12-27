//! Canonical TOM-like semantic model, report AST, document and command
//! (undo) layer for DashCraft.
//!
//! # Design
//!
//! - **TOM-like model** ([`semantic`]): [`Model`] → [`Table`] →
//!   [`Column`]/[`Measure`]/[`Partition`]/[`Hierarchy`], plus relationships,
//!   named expressions (M queries and parameters), query groups, roles,
//!   cultures and perspectives. Readers for TMDL (`pbi-tmdl`), TMSL
//!   (`pbi-tmsl`) and VertiPaq metadata all produce these types.
//! - **Format-agnostic report AST** ([`report`], [`query`]): PBIR,
//!   PBIR-Legacy and the PBIX `Layout` map to [`Report`] → [`Page`] →
//!   [`Visual`], with resolved [`FieldExpr`] references (table names, not
//!   query aliases) and typed [`Filter`]s/[`Condition`]s.
//! - **Lossless-friendly**: every object has an `extra` [`PropertyBag`]
//!   (insertion-ordered) for properties the typed model does not cover, plus
//!   `annotations`, `description` and `lineage_tag` where the source format
//!   has them. Report objects also keep verbatim JSON (`objects`,
//!   `Filter::raw`). Byte-exact round-tripping is the writers' job (e.g. a
//!   TMDL CST); the model only guarantees nothing is dropped.
//! - **Stable identity** ([`ids`]): every object has an [`ObjectId`] assigned
//!   on load ([`Document::assign_ids`]) that survives renames; UI selection,
//!   diagnostics and commands use it.
//! - **Command layer** ([`command`]): edits are [`Command`]s whose `apply`
//!   returns the exact inverse; [`History`] provides undo/redo and dirty
//!   tracking, and commands emit [`ChangeEvent`]s for the UI. Renames
//!   rewrite structured references ([`rewrite`]).
//! - **Names are case-insensitive** everywhere ([`names::names_eq`]);
//!   [`names`] also has DAX/TMDL quoting helpers.
//!
//! All data types derive `Debug, Clone, PartialEq, Serialize, Deserialize`
//! with camelCase JSON (used by `inspect --json` and the Tauri IPC). Default
//! values are omitted when serializing and restored when deserializing.

mod macros;
mod serde_util;

pub mod command;
pub mod document;
pub mod ids;
pub mod mechanics_spec02;
pub mod names;
pub mod props;
pub mod query;
pub mod report;
pub mod rewrite;
pub mod semantic;

#[cfg(test)]
pub(crate) mod test_support;

pub use command::{
    AddResourceItem, AddVisuals, AlignDirection, AlignVisuals, AnalyticsKind, Applied,
    ApplySyncMatrix, CALENDAR_OPTIONS_KEY, CalendarOptions, ChangeEvent, ClearAllFilters, Command,
    CommandError, CommandGroup, CreateBookmark, CreateCalculationGroup, CreateColumn,
    CreateDataGroup, CreateFilter, CreateHierarchy, CreateMeasure, CreatePage, CreateRelationship,
    CreateRole, CreateTable, DATA_GROUP_ANNOTATION, DataGroupBucket, DataGroupSpec, DeleteBookmark,
    DeleteColumn, DeleteFilter, DeleteHierarchy, DeleteMeasure, DeletePage, DeleteRelationship,
    DeleteRole, DeleteTable, DeleteVisuals, DistributeAxis, DistributeVisuals, DuplicatePage,
    EnableLocalModeling, GroupBookmarks, GroupVisuals, History, HistoryResult, MergeVisualGroups,
    MoveMeasure, MoveVisual, MoveVisualInTree, PageCanvasLayer, PageSizeType, RenameBookmark,
    RenameColumn, RenameExpression, RenameMeasure, RenamePage, RenameTable, RenameVisualOrGroup,
    ReorderBookmarks, ReorderFilters, ReorderPages, ReorderVisualZ, ReplaceModel, ReplaceObjects,
    SMALL_MULTIPLES_MAX_CELLS, SetBookmarkOptions, SetCalculationGroup, SetColumnDataType,
    SetColumnProperties, SetColumnSummarizeBy, SetDataCategory, SetDateTable, SetDescription,
    SetFilterDefinition, SetFilterSortOrder, SetLinguisticMetadata, SetMeasureExpression,
    SetMeasureProperties, SetPageBinding, SetPageCanvas, SetPageExtraProp, SetPageFormat,
    SetPageMobileLayout, SetPageVisibility, SetRelationshipProperties, SetReportExtra,
    SetReportTheme, SetSmallMultiplesLayout, SetSortByColumn, SetStructuredFormat, SetTabOrder,
    SetTableDefinition, SetVisualAction, SetVisualAnalytics, SetVisualExtraProp, SetVisualFormat,
    SetVisualFormatting, SetVisualInteractions, SetVisualObjects, SetVisualPosition,
    SetVisualProjections, SetVisualSortDefinition, SetVisualTextRuns, SetVisualTooltipConfig,
    SetVisualType, SetVisualVisibility, SetVisualZOrder, Snapshot, StructuredFormat,
    SyncPageTarget, UngroupBookmarks, UngroupVisuals, UpdateBookmark, UpdateDataGroup,
    UpdateFilter, UpdateRole, ZOrderMode, order_model_changes,
};
pub use document::{
    Diagnostic, Document, ModelStatus, ObjectKind, ObjectPath, ObjectRef, PartInfo, Severity,
    SourceFormat, SourceInfo,
};
pub use ids::{IdGen, ObjectId};
pub use names::{
    closest_name, dax_column_ref, dax_measure_ref, dax_table_ref, name_edit_distance,
    name_match_score, names_eq, tmdl_name,
};
pub use props::{Annotation, Origin, PropValue, PropertyBag, RawObject};
pub use query::{
    AggregationFunction, ComparisonKind, Condition, FieldExpr, Filter, FilterKind, FilterSortOrder,
    Literal, LiteralError, LiteralValue, PropertyVariation, SortDirection, SortItem,
};
pub use report::{
    Bookmark, DatasetReference, DisplayOption, InteractionKind, MAX_GROUP_DEPTH, MeasureReference,
    Page, PageRect, Position, Projection, Report, ReportMeasure, ResourceItem, ResourcePackage,
    ResourceRef, SyncGroup, ThemeRef, Visual, VisualInteraction, VisualKind, VisualMobileState,
    generate_pbir_id,
};
pub use rewrite::{Rename, renames_between};
pub use semantic::{
    CalculationGroup, CalculationGroupExpression, CalculationItem, Cardinality, Column, ColumnKind,
    ColumnRef, CrossFilter, Culture, DataType, Database, ExpressionKind, FieldKind, Hierarchy,
    Level, Measure, Model, NamedExpression, Partition, PartitionMode, PartitionSource, Perspective,
    QueryGroup, Relationship, Role, SecurityFilteringBehavior, SummarizeBy, Table, TableKind,
    TablePermission,
};
