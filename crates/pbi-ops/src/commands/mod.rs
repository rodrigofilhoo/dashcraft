//! The v1 command catalog, one module per category. Each command is a unit
//! struct implementing [`Command`](crate::Command); [`catalog`] registers
//! them in catalog order.

pub mod ai_prep;
pub mod analytics;
pub mod canvas;
pub mod clipboard;
pub mod data;
pub mod dax;
pub mod edit;
pub mod export;
pub mod filters;
pub mod format;
pub mod governance;
pub mod inspect;
pub mod lint;
pub mod m;
pub mod meta;
pub mod modeling;
pub mod modeling_adv;
pub mod pq;
pub mod recovery;
pub mod render;
pub mod report;
pub mod security;
pub mod selection;
pub mod tmdl;
pub mod transform;
pub mod workspace;

use std::sync::Arc;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::command::{Category, CommandMeta};
use crate::ctx::Ctx;
use crate::error::OpError;
use crate::registry::Registry;
use crate::workspace::{DocEntry, Workspace};

/// Version that introduced the v1 catalog.
pub const SINCE: &str = "0.3.0";

/// Defaults of [`CommandMeta`]: agent-safe, read-only, quick.
pub(crate) const BASE: CommandMeta = CommandMeta {
    id: "",
    title: "",
    summary: "",
    category: Category::Meta,
    mutates_document: false,
    long_running: false,
    agent_safe: true,
    writes_files: false,
    invokes_other_commands: false,
    since: SINCE,
    examples: &[],
};

/// The v1 catalog.
#[must_use]
pub fn catalog() -> Registry {
    Registry::new()
        // meta
        .with::<meta::CommandsList>()
        .with::<meta::CommandsDescribe>()
        .with::<meta::CommandsBatch>()
        .with::<meta::HelpSamples>()
        // AI preparation & verified answers (model annotations)
        .with::<ai_prep::AiPrepGet>()
        .with::<ai_prep::AiPrepSet>()
        .with::<ai_prep::AiVerifiedAnswersList>()
        .with::<ai_prep::AiVerifiedAnswersUpsert>()
        .with::<ai_prep::AiVerifiedAnswersRemove>()
        // workspace
        .with::<workspace::DocDetect>()
        .with::<workspace::DocNew>()
        .with::<workspace::DocOpen>()
        .with::<workspace::DocClose>()
        .with::<workspace::DocList>()
        .with::<workspace::DocStatus>()
        .with::<workspace::DocExternalChanges>()
        .with::<workspace::DocReload>()
        .with::<workspace::DocDiff>()
        .with::<recovery::RecoveryList>()
        .with::<recovery::RecoveryRestore>()
        .with::<recovery::RecoveryDiscard>()
        // inspect
        .with::<inspect::DocInspect>()
        .with::<inspect::ModelTables>()
        .with::<inspect::ModelMeasures>()
        .with::<inspect::ModelRelationships>()
        .with::<inspect::ReportList>()
        .with::<inspect::ReportPages>()
        .with::<inspect::ReportBookmarks>()
        .with::<inspect::ReportVisuals>()
        .with::<inspect::ReportFilters>()
        .with::<security::SecurityRoles>()
        // edit
        .with::<edit::ModelSetMeasureExpression>()
        .with::<edit::ModelObjectRename>()
        .with::<edit::ModelObjectSetDescription>()
        .with::<edit::ModelMeasureCreate>()
        .with::<edit::ModelMeasureUpdate>()
        .with::<edit::ModelMeasureDelete>()
        .with::<edit::ModelRelationshipCreate>()
        .with::<edit::ModelRelationshipUpdate>()
        .with::<edit::ModelRelationshipDelete>()
        .with::<edit::ModelColumnCreate>()
        .with::<edit::ModelColumnUpdate>()
        .with::<edit::ModelColumnDelete>()
        .with::<edit::ModelTableCreate>()
        .with::<edit::ModelTableUpdate>()
        .with::<edit::ModelTableDelete>()
        .with::<edit::ModelHierarchyCreate>()
        .with::<edit::ModelHierarchyDelete>()
        .with::<edit::ModelDependencies>()
        .with::<modeling::ModelMeasureMove>()
        .with::<modeling::ModelColumnSetDataType>()
        .with::<modeling::ModelColumnSetSortByColumn>()
        .with::<modeling::ModelObjectSetFormat>()
        .with::<modeling::ModelObjectSetDataCategory>()
        .with::<modeling::ModelColumnSetSummarizeBy>()
        .with::<modeling::ModelTableMarkAsDateTable>()
        .with::<modeling::ModelTableCreateDateTable>()
        .with::<modeling::ModelTableUpdateDateTable>()
        .with::<modeling::ModelDataGroupCreate>()
        .with::<modeling::ModelDataGroupUpdate>()
        .with::<modeling_adv::ModelRelationshipAutodetect>()
        .with::<modeling_adv::ModelParameterCreateNumericRange>()
        .with::<modeling_adv::ModelParameterCreateFields>()
        .with::<modeling_adv::ModelCalcGroupCreate>()
        .with::<modeling_adv::ModelCalcGroupUpdate>()
        .with::<modeling_adv::ModelMeasureQuickTemplates>()
        .with::<modeling_adv::ModelMeasureCreateQuick>()
        .with::<modeling_adv::QnaSchemaGet>()
        .with::<modeling_adv::QnaSchemaUpdate>()
        .with::<modeling_adv::QnaSchemaImportYaml>()
        .with::<modeling_adv::QnaSchemaExportYaml>()
        .with::<security::SecurityRoleCreate>()
        .with::<security::SecurityRoleUpdate>()
        .with::<security::SecurityRoleDelete>()
        .with::<governance::ModelSensitivityGet>()
        .with::<governance::ModelSensitivitySet>()
        .with::<governance::ModelChangeDetectionGet>()
        .with::<governance::ModelChangeDetectionSet>()
        .with::<governance::ModelEnableLocalModeling>()
        .with::<edit::ReportVisualMove>()
        .with::<edit::ReportVisualResize>()
        .with::<clipboard::ReportVisualDelete>()
        .with::<clipboard::ReportClipboardCopy>()
        .with::<clipboard::ReportClipboardCut>()
        .with::<clipboard::ReportClipboardPaste>()
        .with::<clipboard::ReportFormatPainterApply>()
        .with::<report::ReportPageCreate>()
        .with::<report::ReportPageDuplicate>()
        .with::<report::ReportPageRename>()
        .with::<report::ReportPageDelete>()
        .with::<report::ReportPageReorder>()
        .with::<report::ReportPageSetVisibility>()
        .with::<report::ReportPageSetBinding>()
        .with::<report::ReportVisualCapabilities>()
        .with::<report::ReportVisualCreate>()
        .with::<report::ReportVisualAutoBindField>()
        .with::<report::ReportVisualTextboxSet>()
        .with::<report::ReportVisualActionSet>()
        .with::<report::ReportVisualSortSet>()
        .with::<report::ReportVisualTooltipSet>()
        .with::<report::ReportResourceAddImage>()
        .with::<report::ReportVisualSetType>()
        .with::<report::ReportVisualProjectionAdd>()
        .with::<report::ReportVisualProjectionRemove>()
        .with::<report::ReportVisualProjectionMove>()
        .with::<report::ReportVisualProjectionSetAggregation>()
        .with::<report::ReportVisualProjectionRename>()
        .with::<report::ReportThemeListBuiltIn>()
        .with::<report::ReportThemeSetBuiltIn>()
        .with::<report::ReportThemeImport>()
        .with::<report::ReportThemeExport>()
        .with::<report::ReportThemeCustomize>()
        .with::<report::ReportThemeExportSchema>()
        .with::<report::ReportSettingsSetOptimizationPreset>()
        .with::<report::ReportVisualCalcSet>()
        .with::<report::ReportVisualSparklineSet>()
        .with::<format::ReportVisualFormatCatalog>()
        .with::<format::ReportVisualFormatSet>()
        .with::<format::ReportVisualFormatReset>()
        .with::<format::ReportVisualFormatSetConditional>()
        .with::<format::ReportVisualFormatClearConditional>()
        .with::<format::ReportPageFormatSet>()
        .with::<format::ReportPageSetCanvas>()
        .with::<analytics::ReportVisualAnalyticsList>()
        .with::<analytics::ReportVisualAnalyticsUpsert>()
        .with::<analytics::ReportVisualAnalyticsDelete>()
        .with::<format::ReportInteractionsSet>()
        .with::<format::ReportVisualSetDrillFilterOtherVisuals>()
        .with::<format::ReportVisualReorderZ>()
        .with::<format::ReportVisualAlign>()
        .with::<format::ReportVisualDistribute>()
        .with::<format::ReportVisualGroup>()
        .with::<format::ReportVisualUngroup>()
        .with::<format::ReportVisualMergeGroups>()
        .with::<format::ReportPageGetMobileLayout>()
        .with::<format::ReportPageSetMobileLayout>()
        .with::<format::ReportBookmarkCreate>()
        .with::<format::ReportBookmarkUpdate>()
        .with::<format::ReportBookmarkRename>()
        .with::<format::ReportBookmarkDelete>()
        .with::<format::ReportBookmarkGroup>()
        .with::<format::ReportBookmarkSetOptions>()
        .with::<format::ReportBookmarkReorder>()
        .with::<format::ReportBookmarkUngroup>()
        .with::<format::ReportSlicerSetSyncGroup>()
        .with::<format::ReportSlicerGetSyncMatrix>()
        .with::<format::ReportSlicerApplySyncMatrix>()
        .with::<filters::ReportFilterCreate>()
        .with::<filters::ReportFilterUpdate>()
        .with::<filters::ReportFilterDelete>()
        .with::<filters::ReportFilterReorder>()
        .with::<filters::ReportFilterSetSortOrder>()
        .with::<filters::ReportFilterClearAll>()
        .with::<filters::ReportFilterValues>()
        .with::<selection::ReportSelectionSetVisibility>()
        .with::<selection::ReportSelectionRename>()
        .with::<selection::ReportSelectionSetZOrder>()
        .with::<selection::ReportSelectionSetTabOrder>()
        .with::<selection::ReportSelectionMoveInTree>()
        .with::<edit::ReportStatePersist>()
        .with::<edit::DocumentApplyEdits>()
        .with::<edit::DocumentUndo>()
        .with::<edit::DocumentRedo>()
        .with::<edit::DocumentHistory>()
        .with::<edit::DocumentSave>()
        .with::<edit::DocumentSaveAs>()
        // lint
        .with::<lint::DocLint>()
        // data
        .with::<data::DataRefresh>()
        .with::<data::DataTables>()
        .with::<data::DataPage>()
        .with::<data::DataColumnStats>()
        .with::<data::DataLoadCsv>()
        .with::<data::DataAddDerivedColumn>()
        .with::<data::DataRemoveDerivedColumn>()
        .with::<security::SecurityViewAs>()
        // dax
        .with::<dax::DaxQuery>()
        .with::<dax::DaxEvaluateMeasure>()
        .with::<dax::MeasuresValues>()
        .with::<dax::DaxDiagnostics>()
        .with::<dax::DaxSignatureHelp>()
        .with::<dax::DaxHover>()
        .with::<dax::DaxComplete>()
        .with::<dax::DaxTokens>()
        .with::<dax::DaxReferences>()
        .with::<dax::DaxFormat>()
        // m
        .with::<m::MDiagnostics>()
        .with::<m::MHover>()
        .with::<m::MSignatureHelp>()
        .with::<m::MComplete>()
        .with::<m::MFormat>()
        .with::<pq::QueryList>()
        .with::<pq::QueryCreate>()
        .with::<pq::QueryUpdate>()
        .with::<pq::QueryDelete>()
        .with::<pq::QuerySteps>()
        .with::<pq::QueryPreview>()
        .with::<pq::QueryApplyTransform>()
        .with::<pq::QueryEnterData>()
        .with::<pq::QueryMerge>()
        .with::<pq::QueryAppend>()
        .with::<pq::QueryPivot>()
        .with::<pq::QueryUnpivot>()
        .with::<pq::QueryAddConditionalColumn>()
        .with::<pq::QueryAddIndexColumn>()
        .with::<pq::QueryColumnFromExamplesInfer>()
        .with::<pq::QueryDuplicate>()
        .with::<pq::QueryReference>()
        .with::<pq::QuerySetProperties>()
        .with::<pq::QueryGroupManage>()
        .with::<pq::QueryDependenciesCmd>()
        .with::<pq::QueryPrivacyList>()
        .with::<pq::QueryPrivacySet>()
        .with::<pq::QueryErrorsList>()
        .with::<pq::QueryCloseAndApply>()
        .with::<pq::DataPreviewLocalSource>()
        .with::<pq::DataImportLocalSource>()
        .with::<pq::DataRecentSourcesList>()
        .with::<pq::DataRecentSourcesRemove>()
        .with::<pq::DataRecentSourcesClear>()
        .with::<tmdl::TmdlDiagnostics>()
        .with::<tmdl::TmdlComplete>()
        .with::<tmdl::TmdlHover>()
        .with::<tmdl::TmdlFormat>()
        .with::<tmdl::TmdlApply>()
        // render
        .with::<render::RenderPage>()
        .with::<render::RenderVisual>()
        // canvas
        .with::<canvas::CanvasRender>()
        .with::<canvas::CanvasClick>()
        .with::<canvas::CanvasScroll>()
        .with::<canvas::CanvasSetSlicer>()
        .with::<canvas::CanvasSetRange>()
        .with::<canvas::CanvasSetRelativeDate>()
        .with::<canvas::CanvasFocus>()
        .with::<canvas::CanvasShowAsTable>()
        .with::<canvas::CanvasSetSpotlight>()
        .with::<canvas::CanvasSortVisual>()
        .with::<canvas::CanvasClearSelections>()
        .with::<canvas::CanvasApplySlicers>()
        .with::<canvas::CanvasSetSlicerSearch>()
        .with::<canvas::CanvasToggleMatrixRow>()
        .with::<canvas::CanvasClosePopups>()
        .with::<canvas::CanvasReset>()
        .with::<canvas::CanvasApplyBookmark>()
        .with::<canvas::CanvasTooltip>()
        .with::<canvas::CanvasTooltipPage>()
        .with::<canvas::CanvasContextMenu>()
        .with::<canvas::CanvasDrill>()
        .with::<canvas::CanvasDrillthroughTargets>()
        .with::<canvas::CanvasDrillthrough>()
        .with::<canvas::CanvasState>()
        .with::<canvas::CanvasSetPaused>()
        .with::<canvas::CanvasRefreshVisuals>()
        // export / convert
        .with::<export::ExportTable>()
        .with::<export::ExportVisualData>()
        .with::<export::ExportModel>()
        .with::<export::ExportPdf>()
        .with::<export::ExportPptx>()
        .with::<export::ExportPrint>()
        .with::<export::ConvertPbip>()
        .with::<export::ConvertPbit>()
        // transform
        .with::<transform::TextParsePeople>()
        .with::<transform::TextPreviewPeople>()
}

/// Parameters of commands that only need a document.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocParams {
    /// The document id returned by `doc.open` (`d1`, …).
    pub doc_id: String,
}

/// The document `id` of `ws`.
pub(crate) fn doc(ws: &Workspace, id: &str) -> Result<Arc<DocEntry>, OpError> {
    ws.get(id)
}

/// The document, its data loaded (automatic first refresh).
pub(crate) async fn loaded_doc(
    ws: &Workspace,
    id: &str,
    ctx: &Ctx,
) -> Result<Arc<DocEntry>, OpError> {
    let entry = ws.get(id)?;
    entry.ensure_loaded(ctx).await?;
    Ok(entry)
}

/// Rejects limits above `max` with a helpful message.
pub(crate) fn bounded(name: &str, value: usize, max: usize) -> Result<usize, OpError> {
    if value > max {
        Err(OpError::invalid_params(format!(
            "{name} is {value}; the maximum is {max}"
        )))
    } else {
        Ok(value)
    }
}

/// Milliseconds since `start`.
pub(crate) fn millis(start: std::time::Instant) -> u64 {
    u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX)
}
