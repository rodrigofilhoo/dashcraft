<!-- Generated from the command registry (crates/pbi-ops). Do not edit by hand:
     cargo run -q -p dashcraft-cli --bin dashcraft -- commands --markdown > docs/COMMANDS.md
     (the pbi-ops test `commands_md_is_up_to_date` fails when this file is stale). -->

# Command catalog

Every DashCraft capability is a **command**: a stable dotted id, typed parameters and a typed result, both described by JSON Schema (draft 2020-12). The CLI (`dashcraft run`, `dashcraft serve`, `dashcraft mcp`), the desktop app and AI agents (MCP) all run the same commands through one registry (`pbi-ops`, [ADR-0007](adr/0007-command-registry.md)).

## Running commands

```sh
dashcraft commands                                   # the catalog (--json, --schemas, --markdown)
dashcraft run doc.detect -p path=model.pbip          # -p key=value (values parsed as JSON when they are JSON)
dashcraft run report.pages --doc model.pbip          # --doc opens the file first and passes its docId
dashcraft run measures.values --doc model.pbip --blob-map blob-map.json -p report=Stores --pretty
dashcraft run dax.query --doc model.pbip --params '{"query": "EVALUATE ROW(\"n\", [Total Sales])"}'
dashcraft run --batch steps.json                     # ordered steps sharing one workspace
dashcraft serve --stdio                              # JSON-lines RPC (below)
dashcraft mcp                                        # MCP server for AI agents (MCP.md)
```

- Parameters are camelCase JSON objects; unknown fields are rejected (`invalidParams`).
- Documents are opened with `doc.open`, which returns a `docId` (`d1`, `d2`, …) for the other commands. Data commands (`data.page`, `dax.query`, `dax.evaluateMeasure`, `measures.values`, `render.*`, `canvas.*`, `export.table`) load the data on first use unless the document was opened with `"autoRefresh": false`; `data.refresh` reloads it.
- `dashcraft run` prints the result as JSON. Exit codes: 0 success; 1 fatal or usage error; 2 the input was read but data or expressions have errors (`query` errors, or a result with `"ok": false` — failed tables, ⚠ measures, failed visuals, lint findings).

### Batches

`dashcraft run --batch FILE` (or `-` for stdin) and `commands.batch` run ordered steps on one workspace:

```json
[
  { "id": "doc.open", "params": { "path": "model.pbip", "blobMap": "blob-map.json" }, "as": "d" },
  { "id": "measures.values", "params": { "docId": "${d.docId}", "report": "Stores" } },
  { "id": "render.page", "params": { "docId": "${d.docId}", "format": "png", "outputPath": "page.png", "overwrite": true } }
]
```

A string that is exactly `${name.path}` is replaced by the referenced value of the step named `name` (any JSON type); inside a longer string the value's text is spliced in; `$${` is a literal `${`. Paths are dotted, array items by index (`${p.pages.0.name}`). Batches stop at the first error unless `"stopOnError": false` (`--stop-on-error false`); they are not atomic. The output is an array of `{ index, id, as?, ok, result?, error? }`.

### JSON-lines RPC (`dashcraft serve`)

One JSON-RPC 2.0 message per line on stdin/stdout (logs go to stderr):

```text
→ {"jsonrpc":"2.0","id":1,"method":"doc.open","params":{"path":"model.pbip"}}
← {"jsonrpc":"2.0","id":1,"result":{"docId":"d1", …}}
→ {"jsonrpc":"2.0","id":2,"method":"data.refresh","params":{"docId":"d1"}}
← {"jsonrpc":"2.0","method":"progress","params":{"id":2,"command":"data.refresh","message":"Orders: 3900 rows in 82 ms","fraction":0.25}}
→ {"jsonrpc":"2.0","method":"$/cancel","params":{"id":2}}
← {"jsonrpc":"2.0","id":2,"error":{"code":-32800,"message":"the operation was cancelled","data":{"code":"cancelled"}}}
```

- Methods are command ids; `params` is an object (absent = `{}`).
- Requests run concurrently (bounded); commands that mutate a document run one at a time per `docId`, in arrival order. Responses may arrive out of order: match them by `id`.
- Notifications (no `id`) run without a response. `$/cancel {"id": …}` cancels a running or queued request. Long-running requests send `progress` notifications (best effort).
- Every committed edit sends `{"method":"doc/changed","params":{"docId","command","revision","dirty","changes":[{"objectId","kind":"added|changed|renamed|removed","oldName"?,"newName"?}],"path"?}}` before its response: one per command, also per `commands.batch` step and for notifications. A save that clears the dirty flag sends one with no changes (`doc.saveAs` adds the new `path`); no-op and failed edits send none.
- Every 1.5 seconds the open PBIP projects are scanned for files another program changed (sizes and timestamps, what `doc.externalChanges` returns); when a document's set changes, `{"method":"doc/externalChanged","params":{"docId","changes":[{"path","change":"added|modified|removed"}]}}` is sent, with `changes: []` again after a save or `doc.reload`. A scan takes its turn among the document's mutating requests, so the server's own saves are never reported.
- Errors: `{ "code": <JSON-RPC integer>, "message", "data": { "code": "<string code>", "details"? } }`. Malformed lines get `-32700` (parse error) or `-32600` (invalid request).
- `--read-root DIR` / `--write-root DIR` restrict the files commands may read and write (agents); without them paths are unrestricted.

### Error codes

| Code | JSON-RPC | Exit | Meaning |
|---|---|---|---|
| `invalidParams` | -32602 | 1 | Parameters do not match the schema, or a value is out of range |
| `unknownCommand` | -32601 | 1 | No command with that id |
| `notFound` | -32001 | 1 | A file, table, column, measure, report, page or visual does not exist |
| `noDocument` | -32002 | 1 | The `docId` is not open, or the document has no model / report |
| `unsupported` | -32003 | 1 | Unsupported or refused input, or an operation DashCraft does not implement |
| `pathDenied` | -32004 | 1 | The path policy refused a path (outside the roots, symlink or `..` escape) |
| `io` | -32005 | 1 | A file could not be read or written (or already exists) |
| `query` | -32006 | 2 | A DAX, SQL, M or CSV evaluation failed |
| `cancelled` | -32800 | 1 | The command was cancelled |
| `busy` | -32007 | 1 | Too many requests in flight or documents open |
| `internal` | -32603 | 1 | A bug (a panic or an unexpected failure) |
| `conflict` | -32008 | 1 | Files changed on disk since the open or last save; nothing was written (`data.conflicts`) |

### Agents (MCP)

Commands marked **agent-safe** are offered to AI agents by `dashcraft mcp`, a thin adapter over this registry: `tools/list` = the agent-safe commands (`id` → tool name, `summary` → description, `paramsSchema` → `inputSchema`, `outputSchema` → `outputSchema`), `tools/call` = `Registry::execute` with an `Agent` caller and a restricted path policy; progress and cancellation map to MCP `notifications/progress` and `notifications/cancelled`. Setup, client configuration, roots and tool filters: [MCP.md](MCP.md).

## Catalog

Flags: **M** mutates an open document (ordered per document) · **L** long-running (progress, cancellable) · **A** agent-safe · **W** writes files (path policy).

| Command | Summary | Flags |
|---|---|---|
| [`commands.list`](#commandslist) | Lists every command with its metadata (and JSON Schemas with `schemas`). | A |
| [`commands.describe`](#commandsdescribe) | One command's metadata, examples and parameter/result JSON Schemas. | A |
| [`commands.batch`](#commandsbatch) | Runs ordered steps on the shared workspace; strings like "${d.docId}" reference earlier results named with "as". | A |
| [`help.samples`](#helpsamples) | Discovers the synthetic Acme Outfitters example and MIT Microsoft sample reports available locally. | A |
| [`ai.prep.get`](#aiprepget) | Reads AI preparation instructions and table scope from the model. | A |
| [`ai.prep.set`](#aiprepset) | Saves AI instructions and table allow/exclude filters to the model as a reversible edit. | M A |
| [`ai.verifiedAnswers.list`](#aiverifiedanswerslist) | Lists verified Q&A/AI answers stored on the model. | A |
| [`ai.verifiedAnswers.upsert`](#aiverifiedanswersupsert) | Creates or updates a verified answer on the model as a reversible edit. | M A |
| [`ai.verifiedAnswers.remove`](#aiverifiedanswersremove) | Removes a verified answer from the model as a reversible edit. | M A |
| [`doc.detect`](#docdetect) | Content-based format detection of a file or folder (signals, models, reports) without reading it fully. | A |
| [`doc.new`](#docnew) | Creates a new in-memory blank PBIP document (empty semantic model compatibility 1600 + PBIR report with Page 1 and base theme CY26SU08). | A |
| [`doc.open`](#docopen) | Opens a Power BI file or folder into the workspace (no data loaded yet) and returns its docId and summary. | A |
| [`doc.close`](#docclose) | Closes an open document and frees its data; unsaved edits require explicit discardChanges. | M A |
| [`doc.list`](#doclist) | The open documents of the workspace with their summaries. | A |
| [`doc.status`](#docstatus) | Revision, unsaved edits, undo/redo, whether doc.save can save in place, and the project files changed on disk by other programs since the open or last save. | A |
| [`doc.externalChanges`](#docexternalchanges) | The project files added, changed or removed on disk by other programs (Git, editors, Power BI Desktop) since the open or last save. | A |
| [`doc.reload`](#docreload) | Rereads an open document from its files (e.g. after external changes), keeping its docId; drops its undo history, loaded data and canvas state. Unsaved edits require explicit discardChanges. | M |
| [`doc.diff`](#docdiff) | Semantic diff of a document against its files on disk, another open document or a path: the objects added, removed and changed, with the differing properties. | A |
| [`doc.recovery.list`](#docrecoverylist) | The recovery journals of unsaved edits left by documents that were not saved or closed (e.g. after a crash). |  |
| [`doc.recovery.restore`](#docrecoveryrestore) | Reopens the document of a recovery journal and replays its unsaved edits; the result is unsaved until doc.save. |  |
| [`doc.recovery.discard`](#docrecoverydiscard) | Deletes a recovery journal and the unsaved edits it holds. | W |
| [`doc.inspect`](#docinspect) | The full model, reports and reader diagnostics: the `dashcraft inspect --json` schema (schemaVersion 1). | A |
| [`model.tables`](#modeltables) | Every model table with its columns, measure names, partitions, hierarchies and loaded row count. | A |
| [`model.measures`](#modelmeasures) | Every measure with its table, DAX, format string, description and display folder. | A |
| [`model.relationships`](#modelrelationships) | Every relationship: id, from/to columns, cardinalities, cross-filter direction, active flag. | A |
| [`report.list`](#reportlist) | The document's reports: name, dataset reference, theme, page and visual counts, report filters. | A |
| [`report.pages`](#reportpages) | The pages of a report: names, size, visibility, visual and filter counts. | A |
| [`report.bookmarks`](#reportbookmarks) | The bookmarks of a report in pane order: group, page shown, Data/Display/Current page options and target visuals. | A |
| [`report.visuals`](#reportvisuals) | The visuals of a page: type, title, position, bound fields and visual filters. | A |
| [`report.filters`](#reportfilters) | A report's filters (plus a page's) translated to column filters, with the ones that cannot be applied (Top N, relative date…). | A |
| [`security.roles`](#securityroles) | The model's row-level security roles (permission, DAX table filters, members, dynamic or not) and the current "View as" state. | A |
| [`model.setMeasureExpression`](#modelsetmeasureexpression) | Replaces a measure's DAX expression as one undoable document edit. | M A |
| [`model.object.rename`](#modelobjectrename) | Renames a table, column, measure or M query/parameter as one undoable edit; DAX, M and report references follow and loaded data is kept. dryRun previews it. | M A |
| [`model.object.setDescription`](#modelobjectsetdescription) | Sets or clears the description of a table, column, measure or other model object as one undoable edit. | M A |
| [`model.measure.create`](#modelmeasurecreate) | Adds a DAX measure to a table as one undoable edit and returns its id. | M A |
| [`model.measure.update`](#modelmeasureupdate) | Changes a measure's expression, format string, display folder, description or visibility as one undoable edit. | M A |
| [`model.measure.delete`](#modelmeasuredelete) | Deletes a measure as one undoable edit and lists what referred to it (DAX, report fields); dryRun only lists them. | M A |
| [`model.relationship.create`](#modelrelationshipcreate) | Adds a relationship between two columns as one undoable edit; filters follow it at once and warnings report what the engine finds in the loaded data. | M A |
| [`model.relationship.update`](#modelrelationshipupdate) | Changes a relationship's cardinality, cross-filter direction, security filtering or active state as one undoable edit; filters follow it at once. | M A |
| [`model.relationship.delete`](#modelrelationshipdelete) | Deletes a relationship as one undoable edit and lists the DAX that names it (USERELATIONSHIP, CROSSFILTER); dryRun only lists it. | M A |
| [`model.column.create`](#modelcolumncreate) | Adds a DAX calculated column to a table as one undoable edit, computes it over the loaded data and infers its data type unless dataType is given. | M A |
| [`model.column.update`](#modelcolumnupdate) | Changes a calculated column's expression or data type, or a column's format, folder, description or visibility; what depends on it is recomputed over the loaded data. | M A |
| [`model.column.delete`](#modelcolumndelete) | Deletes a calculated column as one undoable edit and lists what referred to it; refuses data columns and columns used by relationships, hierarchies or sort orders. dryRun only checks. | M A |
| [`model.table.create`](#modeltablecreate) | Adds a DAX calculated table as one undoable edit: its columns and their data types come from the expression's result over the loaded data, and it is computed at once. | M A |
| [`model.table.update`](#modeltableupdate) | Changes a calculated table's DAX expression, its columns following the result, or a table's description or visibility; the table and what depends on it are recomputed. | M A |
| [`model.table.delete`](#modeltabledelete) | Deletes a table with its columns, measures, relationships and role row filters as one undoable edit and lists what referred to it (DAX, report fields); dryRun only lists them. | M A |
| [`model.hierarchy.create`](#modelhierarchycreate) | Adds a user hierarchy over columns of a table as one undoable edit; levels are listed top first and named after their columns unless named. | M A |
| [`model.hierarchy.delete`](#modelhierarchydelete) | Deletes a user hierarchy with its levels as one undoable edit and lists the report fields that used it; dryRun only lists them. | M A |
| [`model.dependencies`](#modeldependencies) | Lists what refers to a table, column, measure or relationship: DAX, relationships, hierarchies, sort-by columns, roles and report fields. | A |
| [`model.measure.move`](#modelmeasuremove) | Moves a measure to a different home table while preserving its ObjectId and lineageTag. | M A |
| [`model.column.setDataType`](#modelcolumnsetdatatype) | Changes a column's data type. | M A |
| [`model.column.setSortByColumn`](#modelcolumnsetsortbycolumn) | Sets or clears a column's sort-by column, validating against cycles. | M A |
| [`model.object.setFormat`](#modelobjectsetformat) | Applies a structured format (currency, percentage, comma, decimal digits, or custom) to a column or measure. | M A |
| [`model.object.setDataCategory`](#modelobjectsetdatacategory) | Sets or clears the data category of a column, measure, or table. | M A |
| [`model.column.setSummarizeBy`](#modelcolumnsetsummarizeby) | Sets or clears a column's default summarization. | M A |
| [`model.table.markAsDateTable`](#modeltablemarkasdatetable) | Marks or unmarks a table as a date table with an optional date key column and calendar options. | M A |
| [`model.table.createDateTable`](#modeltablecreatedatetable) | Creates a calculated date table marked with dataCategory = Time. | M A |
| [`model.table.updateDateTable`](#modeltableupdatedatetable) | Updates a date table's date key column and calendar options. | M A |
| [`model.dataGroup.create`](#modeldatagroupcreate) | Creates a new grouped or binned calculated column from a source column. | M A |
| [`model.dataGroup.update`](#modeldatagroupupdate) | Updates an existing data-group calculated column's bins or list buckets. | M A |
| [`model.relationship.autodetect`](#modelrelationshipautodetect) | Scans model tables for matching key columns and optionally creates non-conflicting relationships. | M A |
| [`model.parameter.createNumericRange`](#modelparametercreatenumericrange) | Creates a What-if numeric range parameter table (GENERATESERIES), SELECTEDVALUE measure, and optional slicer. | M A |
| [`model.parameter.createFields`](#modelparametercreatefields) | Creates a Field Parameter calculated table using NAMEOF and ParameterMetadata. | M A |
| [`model.calcGroup.create`](#modelcalcgroupcreate) | Creates a calculation group table with calculation items. | M A |
| [`model.calcGroup.update`](#modelcalcgroupupdate) | Updates calculation items, precedence, and selection expressions of a calculation group. | M A |
| [`model.measure.quickTemplates`](#modelmeasurequicktemplates) | Returns the catalog of 30 standardized DAX quick-measure templates. | A |
| [`model.measure.createQuick`](#modelmeasurecreatequick) | Generates a standardized DAX quick measure from a template and adds it to the model. | M A |
| [`qna.schema.get`](#qnaschemaget) | Reads Q&A synonyms and reviewed terms from the model's culture linguistic metadata. | A |
| [`qna.schema.update`](#qnaschemaupdate) | Updates Q&A synonyms and reviewed terms in the model's culture linguistic metadata. | M A |
| [`qna.schema.importYaml`](#qnaschemaimportyaml) | Parses a YAML linguistic schema (Entities & Words) and saves it to the model. | M A |
| [`qna.schema.exportYaml`](#qnaschemaexportyaml) | Exports the model's Q&A synonyms as a YAML linguistic schema. | A |
| [`security.role.create`](#securityrolecreate) | Creates a row-level / object-level security role in the model. | M A |
| [`security.role.update`](#securityroleupdate) | Updates a security role's name, permissions, and RLS/OLS filters. | M A |
| [`security.role.delete`](#securityroledelete) | Removes a security role from the model. | M A |
| [`model.sensitivity.get`](#modelsensitivityget) | Reads the Microsoft Purview sensitivity label metadata from the model. | A |
| [`model.sensitivity.set`](#modelsensitivityset) | Assigns or clears the sensitivity label on the model as a reversible edit. | M A |
| [`model.changeDetection.get`](#modelchangedetectionget) | Reads automatic page refresh change-detection settings from the model. | A |
| [`model.changeDetection.set`](#modelchangedetectionset) | Configures automatic change detection (DirectQuery/composite) as a reversible edit. | M A |
| [`model.enableLocalModeling`](#modelenablelocalmodeling) | Converts a live-connected (byConnection) report into a local editable composite model. | M A |
| [`report.visual.move`](#reportvisualmove) | Moves a visual or a visual group (with the visuals in it) on its page as one undoable edit. | M A |
| [`report.visual.resize`](#reportvisualresize) | Resizes a visual or a visual group (top-left corner fixed; the visuals in a group scale with it unless it scrolls) as one undoable edit. | M A |
| [`report.visual.delete`](#reportvisualdelete) | Deletes one or more visuals or visual groups (and their internal interactions) as one undoable edit. | M A |
| [`report.clipboard.copy`](#reportclipboardcopy) | Copies one or more visuals or visual groups to the workspace clipboard and returns the structured payload. | A |
| [`report.clipboard.cut`](#reportclipboardcut) | Copies one or more visuals or visual groups to the clipboard and deletes them as one undoable edit. | M A |
| [`report.clipboard.paste`](#reportclipboardpaste) | Pastes visuals from the workspace clipboard or a payload onto a report page as one undoable edit. | M A |
| [`report.formatPainter.apply`](#reportformatpainterapply) | Copies formatting from a source visual onto a target visual or visual group (cascading to group members) in one undoable edit. | M A |
| [`report.page.create`](#reportpagecreate) | Adds a new blank page to a report as an undoable edit. | M A |
| [`report.page.duplicate`](#reportpageduplicate) | Duplicates an existing report page and all its visuals. | M A |
| [`report.page.rename`](#reportpagerename) | Renames a report page's display name. | M A |
| [`report.page.delete`](#reportpagedelete) | Deletes a report page (refuses to delete the last remaining page). | M A |
| [`report.page.reorder`](#reportpagereorder) | Reorders pages in a report using a full permutation of page IDs. | M A |
| [`report.page.setVisibility`](#reportpagesetvisibility) | Shows or hides a report page in reading view. | M A |
| [`report.page.setBinding`](#reportpagesetbinding) | Sets a page's binding type, target fields, cross-report scope and keep-all-filters option using Power BI's exact PBIR omission rules. | M A |
| [`report.visual.capabilities`](#reportvisualcapabilities) | Returns typed dataRoles, conditions, mappings, and flags for built-in visuals. | A |
| [`report.visual.create`](#reportvisualcreate) | Adds a visual, button, navigator, shape, textbox, image, or custom visual metadata container to a page. | M A |
| [`report.visual.autoBindField`](#reportvisualautobindfield) | Binds a field to the first compatible role of a selected visual, or creates the Power BI recommended visual on the canvas (using autoviz scoring and default aggregation). | M A |
| [`report.visual.textbox.set`](#reportvisualtextboxset) | Updates rich-text paragraphs, runs, styles, links, lists and dynamic DAX value runs on a textbox visual as one undoable edit. | M A |
| [`report.visual.action.set`](#reportvisualactionset) | Configures visualContainerObjects.visualLink on a button, shape or image as an undoable edit. | M A |
| [`report.visual.sort.set`](#reportvisualsortset) | Persists query.sortDefinition on a visual as an undoable edit (omitted when clauses is empty). | M A |
| [`report.visual.tooltip.set`](#reportvisualtooltipset) | Configures visualContainerObjects.visualTooltip (default, reportPage with optional page section, or off). | M A |
| [`report.resource.addImage`](#reportresourceaddimage) | Adds an image asset to the report's RegisteredResources package. | M A |
| [`report.visual.setType`](#reportvisualsettype) | Changes a visual's type and migrates compatible field projections. | M A |
| [`report.visual.projection.add`](#reportvisualprojectionadd) | Validates dataRole constraints and adds a column or measure projection to a visual. | M A |
| [`report.visual.projection.remove`](#reportvisualprojectionremove) | Removes a projection from a visual's data role. | M A |
| [`report.visual.projection.move`](#reportvisualprojectionmove) | Moves a field projection within a role or to another compatible role. | M A |
| [`report.visual.projection.setAggregation`](#reportvisualprojectionsetaggregation) | Changes or clears the implicit aggregation of a column projection. | M A |
| [`report.visual.projection.rename`](#reportvisualprojectionrename) | Sets or clears the display name of a field projection on a visual. | M A |
| [`report.theme.listBuiltIn`](#reportthemelistbuiltin) | Returns the CY26SU08 base theme and all 23 built-in Power BI report themes. | A |
| [`report.theme.setBuiltIn`](#reportthemesetbuiltin) | Applies one of the 23 built-in report themes over the CY26SU08 base theme. | M A |
| [`report.theme.import`](#reportthemeimport) | Imports a Power BI theme JSON file or object into the report. | M A |
| [`report.theme.export`](#reportthemeexport) | Returns the report's active merged theme JSON and optionally writes it to disk. | A W |
| [`report.theme.customize`](#reportthemecustomize) | Applies a JSON patch (colors, textClasses, visualStyles) to the active report theme. | M A |
| [`report.theme.exportSchema`](#reportthemeexportschema) | Returns the Power BI report theme JSON Schema and optionally writes it to disk. | A W |
| [`report.settings.setOptimizationPreset`](#reportsettingssetoptimizationpreset) | Applies an Optimize tab preset (Interactivity, Query reduction, or Customize) to the report's slowDataSourceSettings. | M A |
| [`report.visual.calc.set`](#reportvisualcalcset) | Sets the ordered list of visual calculations on a visual (newVisualCalc). | M A |
| [`report.visual.sparkline.set`](#reportvisualsparklineset) | Configures sparkline columns on a table or matrix visual (insertSparklines). | M A |
| [`report.visual.format.catalog`](#reportvisualformatcatalog) | Returns the typed formatting cards and properties (Visual, General, and Page) for a visual type. | A |
| [`report.visual.format.set`](#reportvisualformatset) | Sets or resets a formatting property on a visual's objects or containerObjects. | M A |
| [`report.visual.format.reset`](#reportvisualformatreset) | Resets a formatting property on a visual back to its theme default. | M A |
| [`report.visual.format.setConditional`](#reportvisualformatsetconditional) | Applies Gradient, Rules, Field Value, Data Bars, Icons, Web URL, or Text Expression conditional formatting (`fx`) to a visual property. | M A |
| [`report.visual.format.clearConditional`](#reportvisualformatclearconditional) | Removes conditional formatting (`fx`) from a visual property. | M A |
| [`report.page.format.set`](#reportpageformatset) | Sets or resets a page formatting property (canvas size, background, wallpaper). | M A |
| [`report.page.setCanvas`](#reportpagesetcanvas) | Configures a page's canvas size preset/dimensions, background, and wallpaper (`outspace`). | M A |
| [`report.visual.analytics.list`](#reportvisualanalyticslist) | Lists supported analytics features and configured reference lines, error bars, forecast, and anomaly detection for a visual. | A |
| [`report.visual.analytics.upsert`](#reportvisualanalyticsupsert) | Creates or updates an analytics reference line, error bars, forecast, or anomaly detection configuration on a visual. | M A |
| [`report.visual.analytics.delete`](#reportvisualanalyticsdelete) | Removes an analytics reference line, error bars, forecast, or anomaly detection entry from a visual. | M A |
| [`report.interactions.set`](#reportinteractionsset) | Sets or clears the cross-filter interaction mode (filter, highlight, none, default) between two visuals. | M A |
| [`report.visual.setDrillFilterOtherVisuals`](#reportvisualsetdrillfilterothervisuals) | Toggles whether drilling in a visual filters other visuals on the page. | M A |
| [`report.visual.reorderZ`](#reportvisualreorderz) | Brings forward, brings to front, sends backward, or sends to back selected visuals. | M A |
| [`report.visual.align`](#reportvisualalign) | Aligns selected visuals to the page (when 1 visual) or selection bounds (when 2+ visuals). | M A |
| [`report.visual.distribute`](#reportvisualdistribute) | Evenly distributes 3 or more selected visuals horizontally or vertically. | M A |
| [`report.visual.group`](#reportvisualgroup) | Groups 2 or more visuals into a visual group. | M A |
| [`report.visual.ungroup`](#reportvisualungroup) | Dissolves a visual group, returning its direct children to the page. | M A |
| [`report.visual.mergeGroups`](#reportvisualmergegroups) | Merges 2 or more visual groups into the first group. | M A |
| [`report.page.getMobileLayout`](#reportpagegetmobilelayout) | Returns the placed 9:16 mobile layout rectangles and unplaced visual names for a page. | A |
| [`report.page.setMobileLayout`](#reportpagesetmobilelayout) | Saves or clears the 9:16 mobile layout configuration for a report page. | M A |
| [`report.bookmark.create`](#reportbookmarkcreate) | Adds a new bookmark to the report, capturing current canvas state if explorationState is omitted. | M A |
| [`report.bookmark.update`](#reportbookmarkupdate) | Updates an existing bookmark's options or recaptures its exploration state from the canvas. | M A |
| [`report.bookmark.rename`](#reportbookmarkrename) | Renames a bookmark or bookmark group. | M A |
| [`report.bookmark.delete`](#reportbookmarkdelete) | Deletes a bookmark or bookmark group from the report. | M A |
| [`report.bookmark.group`](#reportbookmarkgroup) | Groups one or more bookmarks into a bookmark group. | M A |
| [`report.bookmark.setOptions`](#reportbookmarksetoptions) | Updates Data, Display, Current page, and All/Selected visuals flags on a bookmark. | M A |
| [`report.bookmark.reorder`](#reportbookmarkreorder) | Reorders bookmarks at the root level or inside a bookmark group. | M A |
| [`report.bookmark.ungroup`](#reportbookmarkungroup) | Ungroups a bookmark group, promoting its children to the root list. | M A |
| [`report.slicer.setSyncGroup`](#reportslicersetsyncgroup) | Assigns or clears a slicer's sync group across pages. | M A |
| [`report.slicer.getSyncMatrix`](#reportslicergetsyncmatrix) | Returns the multi-page Sync Slicers matrix and group options for a slicer. | A |
| [`report.slicer.applySyncMatrix`](#reportslicerapplysyncmatrix) | Applies multi-page Sync Slicers matrix changes, cloning missing slicers and propagating selections. | M A |
| [`report.filter.create`](#reportfiltercreate) | Adds a new filter card on a report, page, or visual. | M A |
| [`report.filter.update`](#reportfilterupdate) | Updates an existing filter's type, condition, visibility, lock, or display name. | M A |
| [`report.filter.delete`](#reportfilterdelete) | Removes a filter card from a report, page, or visual. | M A |
| [`report.filter.reorder`](#reportfilterreorder) | Reorders filter cards in a scope and switches its sort order to Custom. | M A |
| [`report.filter.setSortOrder`](#reportfiltersetsortorder) | Sets how filter cards in a scope are sorted (ascending, descending, or custom). | M A |
| [`report.filter.clearAll`](#reportfilterclearall) | Clears all filter conditions in a scope while keeping the filter cards. | M A |
| [`report.filter.values`](#reportfiltervalues) | Returns paginated distinct values with row counts for a categorical filter card. | A |
| [`report.selection.setVisibility`](#reportselectionsetvisibility) | Shows or hides one or more visuals on a page and clears highlights when hiding. | M A |
| [`report.selection.rename`](#reportselectionrename) | Renames a visual's title or a visual group's display name in the Selection Pane. | M A |
| [`report.selection.setZOrder`](#reportselectionsetzorder) | Moves a visual relative to neighbors or applies an explicit layer order using midpoint spacing. | M A |
| [`report.selection.setTabOrder`](#reportselectionsettaborder) | Sets explicit tab order values, hides visuals from tab order (<0), or resets by position. | M A |
| [`report.selection.moveInTree`](#reportselectionmoveintree) | Moves visuals into a group, out to the page root, or merges them into an existing group. | M A |
| [`report.state.persist`](#reportstatepersist) | Writes the applied slicer selections and changed filters into the report as one undoable edit, so a save keeps them; refused when persistent filters are off. | M A |
| [`doc.applyEdits`](#docapplyedits) | Applies a group of document edits atomically as one undoable history step. | M A |
| [`doc.undo`](#docundo) | Undoes the latest document edit. | M A |
| [`doc.redo`](#docredo) | Reapplies the latest undone document edit. | M A |
| [`doc.history`](#dochistory) | Returns the document revision, dirty state and undo/redo availability. | A |
| [`doc.save`](#docsave) | Saves the edits into the opened PBIP project, writing only changed files; files changed on disk since the open are a conflict unless overwrite. | M A W |
| [`doc.saveAs`](#docsaveas) | Saves the document, edits included, as a new PBIP project from any format and continues editing there: later doc.save writes to it; imported data is not carried over. | M L A W |
| [`doc.lint`](#doclint) | Broken-reference checks (visual fields, queryRefs, filters, DAX/M, relationships, layout) as the `lint --json` report. | A |
| [`data.refresh`](#datarefresh) | Loads the data offline (PBIP cache, M partitions with the blob map, embedded PBIX data, calculated objects); per-table rows, time and status. | M L A |
| [`data.tables`](#datatables) | Loaded rows, columns and last refresh status of every table, the derived columns and the local data cache. | A |
| [`data.page`](#datapage) | One page of a table's rows (sorted, SQL-filtered), raw or formatted; loads the data on first use. | A |
| [`data.columnStats`](#datacolumnstats) | Rows, blanks, distinct count, min and max of one column; loads the data on first use. | A |
| [`data.loadCsv`](#dataloadcsv) | Replaces a table's data with a CSV ("Load CSV manually…") and recomputes what depends on it. | M L A |
| [`data.addDerivedColumn`](#dataaddderivedcolumn) | Adds a session-only column (people parsing or a DAX expression), re-applied after every refresh; never saved to the model. | M A |
| [`data.removeDerivedColumn`](#dataremovederivedcolumn) | Removes a session derived column from the table data and the session model. | M A |
| [`security.viewAs`](#securityviewas) | Views the data as security roles and/or a user (row-level security, union of roles); empty roles and no user stop it. Visible rows per table. | M A |
| [`dax.query`](#daxquery) | Evaluates a DAX query (EVALUATE …) and returns columns and rows per result table; loads the data on first use. | L A |
| [`dax.evaluateMeasure`](#daxevaluatemeasure) | One measure's value (raw and formatted, or ⚠ error with its DAX) under report/page and column filters. | A |
| [`measures.values`](#measuresvalues) | Every measure's formatted value under optional report/page filters; failed measures show ⚠ and their DAX. | L A |
| [`dax.diagnostics`](#daxdiagnostics) | Syntax errors, unknown tables, columns and measures (with a did-you-mean suggestion), wrong argument counts and functions DashCraft cannot evaluate, for a DAX expression or query; no data is loaded. | A |
| [`dax.signatureHelp`](#daxsignaturehelp) | The DAX function call around a cursor: its signature, parameters, return type, description and the parameter the cursor is in; works on text that does not parse yet. | A |
| [`dax.hover`](#daxhover) | Describes the DAX function, table, column, measure, variable or keyword at a cursor: signature and description, data type, expression, format string; no data is loaded. | A |
| [`dax.complete`](#daxcomplete) | The DAX functions, tables, columns, measures, variables and keywords that fit at a cursor, best match first, with the text to insert; works on text that does not parse yet. | A |
| [`dax.tokens`](#daxtokens) | What every token of a DAX text is (keyword, function, table, column, measure, variable, parameter, literal, comment) for highlighting, with declarations and unknown names marked. | A |
| [`dax.references`](#daxreferences) | The symbol at a cursor in a DAX text, where the text declares it and every place it occurs (go to definition, find references); model objects carry their objectId. | A |
| [`dax.format`](#daxformat) | Lays out a DAX expression or query within a line width, keeping comments and meaning (only whitespace and keyword/function case change); idempotent, no data is loaded. | A |
| [`m.diagnostics`](#mdiagnostics) | Syntax errors, unknown names, wrong argument counts and unsupported names in an M query or section, with Power BI Desktop's messages. | A |
| [`m.hover`](#mhover) | Describes the M name at a cursor as Power BI Desktop binds it: step, parameter or field of the text, query, parameter or table of the model, library name or keyword. | A |
| [`m.signatureHelp`](#msignaturehelp) | The M function call around a cursor: library function, #date-style constructor, function step or function query, its parameters and the one the cursor is in; works on unparsed text. | A |
| [`m.complete`](#mcomplete) | The M names that fit at a cursor, best match first, with the text to insert: steps and parameters in scope, the model's queries, keywords, library names, or types after as. | A |
| [`m.format`](#mformat) | Lays out an M query or section within a line width, one let step per line, keeping comments and meaning (only whitespace changes); idempotent, nothing is evaluated. | A |
| [`query.list`](#querylist) | Lists all M-partitioned tables and named M expressions/parameters with their parsed let-steps. | A |
| [`query.create`](#querycreate) | Creates a new named M query or Power Query parameter as an undoable edit. | M A |
| [`query.update`](#queryupdate) | Updates a table's M partition or a named M expression/parameter as an undoable edit. | M A |
| [`query.delete`](#querydelete) | Deletes a named M expression/parameter or M-partitioned table as an undoable edit. | M A |
| [`query.steps`](#querysteps) | Parses an M expression into its top-level let-steps. | A |
| [`query.preview`](#querypreview) | Evaluates an M query (or an intermediate let-step) and returns preview rows, schema, and optional column quality/distribution profiles. | A |
| [`query.applyTransform`](#queryapplytransform) | Applies a structured Power Query transformation (promote headers, filter, sort, group, rename, replace, etc.) to an M expression. | A |
| [`query.enterData`](#queryenterdata) | Creates a new model table from inline grid data using Power BI Desktop's compressed Table.FromRows M pattern and loads it into the engine. | M A |
| [`query.merge`](#querymerge) | Generates Table.NestedJoin or Table.FuzzyNestedJoin across all 6 join kinds, in-place or as a new query. | M A |
| [`query.append`](#queryappend) | Generates Table.Combine across two or more queries, in-place or as a new query. | M A |
| [`query.pivot`](#querypivot) | Appends a Table.Pivot step using the specified names, values, and aggregation function. | M A |
| [`query.unpivot`](#queryunpivot) | Appends a Table.Unpivot or Table.UnpivotOtherColumns step. | M A |
| [`query.addConditionalColumn`](#queryaddconditionalcolumn) | Appends a Table.AddColumn step with an if/else if/else conditional expression. | M A |
| [`query.addIndexColumn`](#queryaddindexcolumn) | Appends a Table.AddIndexColumn step with configurable start and increment. | M A |
| [`query.columnFromExamples.infer`](#querycolumnfromexamplesinfer) | Synthesizes an M row expression from user-provided row examples and evaluates it on preview rows. | A |
| [`query.duplicate`](#queryduplicate) | Creates a new query with an independent copy of the source query's M expression. | M A |
| [`query.reference`](#queryreference) | Creates a new query whose Source step references the source query. | M A |
| [`query.setProperties`](#querysetproperties) | Updates queryGroup, description, enableLoad (Table <-> NamedExpression), and includeInReportRefresh. | M A |
| [`query.group.manage`](#querygroupmanage) | Creates, renames, or deletes a Power Query group folder. | M A |
| [`query.dependencies`](#querydependencies) | Returns the dependency graph across M tables, shared expressions, parameters, functions, and external data sources. | A |
| [`query.privacy.list`](#queryprivacylist) | Lists detected data sources, their configured privacy levels, and the global Formula Firewall mode. | A |
| [`query.privacy.set`](#queryprivacyset) | Updates a data source's privacy level (none/public/organizational/private) or the global Formula Firewall mode. | A |
| [`query.errors.list`](#queryerrorslist) | Returns cell-level errors recorded as NULL during the last refresh. | A |
| [`query.closeAndApply`](#querycloseandapply) | Applies Power Query edits by refreshing loaded tables, or rolls back to snapshotRevision when applyChanges is false. | M A |
| [`data.previewLocalSource`](#datapreviewlocalsource) | Inspects a local CSV, Excel, JSON, XML, Parquet, Folder, or PDF source through PathPolicy and returns Navigator items with preview rows and M queries. | A |
| [`data.importLocalSource`](#dataimportlocalsource) | Imports a local CSV, Excel, JSON, XML, Parquet, Folder, or PDF source into a new model table and loads its data. | M A |
| [`data.recentSources.list`](#datarecentsourceslist) | Lists up to 15 recently used data sources with UTF-16 truncated titles (100) and tooltips (512). | A |
| [`data.recentSources.remove`](#datarecentsourcesremove) | Removes an entry from the recent data sources list. | A |
| [`data.recentSources.clear`](#datarecentsourcesclear) | Clears all entries from the recent data sources list. | A |
| [`tmdl.diagnostics`](#tmdldiagnostics) | What Microsoft's TMDL reader rejects in TMDL files: unknown keywords, wrong forms and values, levels, duplicates and unresolved references, with the closest name. | A |
| [`tmdl.complete`](#tmdlcomplete) | The TMDL keywords, values and object names that fit at a cursor, as Microsoft's TMDL reader accepts them there, best match first, with the text to insert. | A |
| [`tmdl.hover`](#tmdlhover) | Describes the TMDL word at a cursor: a keyword's forms, value and level, an enumeration value, or the object a reference names and where it is declared. | A |
| [`tmdl.format`](#tmdlformat) | Lays out a TMDL file as Power BI Desktop writes it: indentation, spacing, blank lines, expression blocks; only white space changes, checked by reading the result back. | A |
| [`tmdl.apply`](#tmdlapply) | Parses edited TMDL scripts and atomically replaces the semantic model as a single undoable transaction. | M A |
| [`render.page`](#renderpage) | Renders a report page to SVG or PNG (inline, base64 for PNG, or to outputPath) with per-visual status; loads the data on first use. | L A W |
| [`render.visual`](#rendervisual) | Renders one visual of a page, cropped to its container, to SVG or PNG (with the page's filters, slicers and interactions). | L A W |
| [`canvas.render`](#canvasrender) | Renders a page with its current interaction state: SVG, hit regions, visuals, slicer/cross-filter selections and effective filters. | M L A |
| [`canvas.click`](#canvasclick) | Applies a click on a hit region (slicer item, data point, button, dropdown) and returns the re-rendered page and any button action. | M L A |
| [`canvas.scroll`](#canvasscroll) | Scrolls a table, matrix or slicer list by a delta (clamped to its range) and returns the re-rendered page. | M A |
| [`canvas.setSlicer`](#canvassetslicer) | Replaces a slicer's selection by value (no hit ids needed) and returns the re-rendered page. | M L A |
| [`canvas.setRange`](#canvassetrange) | Filters a numeric or date range slicer to a lower and/or upper bound (a date includes the whole day) and returns the re-rendered page. | M L A |
| [`canvas.setRelativeDate`](#canvassetrelativedate) | Filters a date slicer to a relative period ("Last 3 months", "This year", "Next 2 hours") of the session clock and returns the re-rendered page. | M L A |
| [`canvas.focus`](#canvasfocus) | Shows one visual filling the page (focus mode), optionally with its data as a table below it; without a visual goes back to the report. | M L A |
| [`canvas.showAsTable`](#canvasshowastable) | Shows a visual with its data as a table below it, filling the page (focus mode); without a visual goes back to the report. | M L A |
| [`canvas.setSpotlight`](#canvassetspotlight) | Spotlights a visual (the other visuals fade); without a visual ends the spotlight. | M L A |
| [`canvas.sortVisual`](#canvassortvisual) | Sorts a visual by one of its fields (the header's "Sort axis"), changes the sort direction or restores the saved sort. | M L A |
| [`canvas.clearSelections`](#canvasclearselections) | Clears a slicer's selection ("Clear selections") or the page's cross-filter, and returns the re-rendered page. | M L A |
| [`canvas.applySlicers`](#canvasapplyslicers) | Applies pending slicer selections (made while the page has an "Apply all slicers" button or the report adds an Apply button to slicers), and returns the re-rendered page. | M L A |
| [`canvas.setSlicerSearch`](#canvassetslicersearch) | Filters a slicer's list (or open dropdown) by a search text and returns the re-rendered page. | M L A |
| [`canvas.toggleMatrixRow`](#canvastogglematrixrow) | Expands or collapses the matrix row of a cell hit and returns the re-rendered page. | M L A |
| [`canvas.closePopups`](#canvasclosepopups) | Closes the open slicer dropdowns of a page. | M A |
| [`canvas.reset`](#canvasreset) | Back to the report's saved slicer selections, no cross-filter, scroll and dropdowns reset; returns the re-rendered page. | M L A |
| [`canvas.applyBookmark`](#canvasapplybookmark) | Applies a report bookmark to the canvas (page, slicers, filters, visibility, sort, drill and spotlight; all or only its target visuals) and renders the page it shows; lists the parts not applied yet. | M L A |
| [`canvas.tooltip`](#canvastooltip) | The hover tooltip (category, series, values) of a data point hit, from the last render. | A |
| [`canvas.tooltipPage`](#canvastooltippage) | Renders the report-page tooltip of a data point hit, filtered by the point and the page's filters and slicers. | A |
| [`canvas.contextMenu`](#canvascontextmenu) | What a data point's context menu can copy ("Copy value", "Copy selection"), from the last render. | A |
| [`canvas.drill`](#canvasdrill) | Drills a visual with several axis (or matrix row) fields: down on a data point, up, to the next level or expanded one level; returns the re-rendered page. | M L A |
| [`canvas.drillthroughTargets`](#canvasdrillthroughtargets) | The drillthrough pages a data point hit can drill through to (the "Drill through" menu). | A |
| [`canvas.drillthrough`](#canvasdrillthrough) | Drills through from a data point (or the page's selection) to a drillthrough page (also of another report): filters it on the point's values, keeps the source's filters if set and renders it. | M L A |
| [`canvas.state`](#canvasstate) | The page's current interaction state (slicer selections, cross-filter) and view state, as JSON. | A |
| [`canvas.setPaused`](#canvassetpaused) | Pauses or resumes visual query execution on the report canvas (Optimize → Pause visuals). | A |
| [`canvas.refreshVisuals`](#canvasrefreshvisuals) | Forces a fresh query and render of every visible visual on the page, even when visuals are paused. | L A |
| [`export.table`](#exporttable) | Writes one table's data as CSV or Parquet (with model metadata); loads the data on first use. | L A W |
| [`export.visualData`](#exportvisualdata) | Exports a visual's summarized data or its underlying rows as CSV, with the page's filters, slicers and selections applied. | L A W |
| [`export.model`](#exportmodel) | The model documentation as JSON (model doc) or a Markdown data dictionary, inline or to a file; no data needed. | A W |
| [`export.pdf`](#exportpdf) | Renders report pages to a deterministic multi-page PDF document. | L A W |
| [`export.pptx`](#exportpptx) | Renders report pages into a deterministic OOXML PowerPoint (.pptx) deck. | L A W |
| [`export.print`](#exportprint) | Renders report pages to a print-job PDF and optionally opens it in the system viewer. | L A W |
| [`convert.pbip`](#convertpbip) | Writes the document, unsaved edits included, as a PBIP project (TMDL + PBIR) into a folder; the open document keeps its source (doc.saveAs moves it). | L A W |
| [`convert.pbit`](#convertpbit) | Writes a PBIT template (model schema and one report, no data), unsaved edits included. | L A W |
| [`text.parsePeople`](#textparsepeople) | Parses one people-picker cell (a Python-style list of dicts) into `First Last` names (the "Parse people field" transform). | A |
| [`text.previewPeople`](#textpreviewpeople) | Parses every cell of a text column as a people list: outcome counts and distinct samples with their parsed form (before data.addDerivedColumn). | A |

## Meta

### `commands.list`

**List commands.** Lists every command with its metadata (and JSON Schemas with `schemas`).

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `schemas` (optional) | boolean | Include each command's parameter and result JSON Schemas. |
| `category` (optional) | `"meta"` \| `"workspace"` \| `"inspect"` \| `"lint"` \| `"data"` \| `"dax"` \| `"m"` \| `"tmdl"` \| `"render"` \| `"canvas"` \| `"export"` \| `"convert"` \| `"transform"` \| `"edit"` \| `"ai"` \| `"net"` \| null | Only this category. |
| `agentSafe` (optional) | boolean | Only the commands offered to agents. |

Result:

| Field | Type | Description |
|---|---|---|
| `count` | integer |  |
| `commands` | CommandInfo[] |  |

Examples:

- All commands: `{}`
- Agent tools with schemas: `{"schemas":true,"agentSafe":true}`

### `commands.describe`

**Describe a command.** One command's metadata, examples and parameter/result JSON Schemas.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `id` | string | Command id, e.g. `doc.open`. |

Result:

| Field | Type | Description |
|---|---|---|
| `id` | string | Stable dotted id (`doc.open`); the JSON-RPC method name. |
| `title` | string |  |
| `summary` | string | One line: what it does and returns. |
| `category` | `"meta"` \| `"workspace"` \| `"inspect"` \| `"lint"` \| `"data"` \| `"dax"` \| `"m"` \| `"tmdl"` \| `"render"` \| `"canvas"` \| `"export"` \| `"convert"` \| `"transform"` \| `"edit"` \| `"ai"` \| `"net"` | What a command is about; groups the catalog. |
| `mutatesDocument` | boolean | Changes the in-memory state of an open document (ordered per document). |
| `longRunning` | boolean | Reports progress and can take a while. |
| `agentSafe` | boolean | Offered to AI agents (MCP) by default. |
| `writesFiles` | boolean | Writes files (checked by the path policy). |
| `since` | string | Version that added it. |
| `examples` | ExampleInfo[] |  |
| `paramsSchema`? | any | JSON Schema of the parameters (with `schemas`). |
| `outputSchema`? | any | JSON Schema of the result (with `schemas`). |

Examples:

- Describe doc.open: `{"id":"doc.open"}`

### `commands.batch`

**Run a batch.** Runs ordered steps on the shared workspace; strings like "${d.docId}" reference earlier results named with "as".

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `steps` | BatchStep[] | Steps, run in order on the same workspace. |
| `stopOnError` (optional) | boolean | Stop at the first failing step (default `true`). Batches are not atomic: earlier steps stay applied. |

Result:

| Field | Type | Description |
|---|---|---|
| `ok` | boolean | Every step ran and succeeded. |
| `results` | BatchStepResult[] | One entry per step that ran, in order. |

Examples:

- Open, then list pages: `{"steps":[{"id":"doc.open","params":{"path":"examples/acme-outfitters/AcmeOutfitters.pbip"},"as":"d"},{"id":"report.pages","params":{"docId":"${d.docId}"}}]}`

### `help.samples`

**List local sample reports.** Discovers the synthetic Acme Outfitters example and MIT Microsoft sample reports available locally.

_agent-safe; since 0.3.0._

Parameters:

object

Result:

| Field | Type | Description |
|---|---|---|
| `referenceRoot` | string \| null |  |
| `samples` | SampleReportItem[] |  |

Examples:

- List samples: `{}`

## Workspace

### `doc.detect`

**Detect format.** Content-based format detection of a file or folder (signals, models, reports) without reading it fully.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `path` | string | File or folder. |

Result:

| Field | Type | Description |
|---|---|---|
| `schemaVersion` | integer |  |
| `path` | string | The path as given. |
| `sourceFormat` | string | The `source.format` `inspect` reports for this input. |
| `detection` | DetectionOut |  |
| `items` | ItemsOut | Structure found while detecting (paths relative to the input folder, the `.pbip` folder or the archive root). |

Examples:

- A PBIP project: `{"path":"examples/acme-outfitters/AcmeOutfitters.pbip"}`

### `doc.new`

**New blank report.** Creates a new in-memory blank PBIP document (empty semantic model compatibility 1600 + PBIR report with Page 1 and base theme CY26SU08).

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `name` (optional) | string \| null | Optional report / project name (defaults to `Untitled` / `Untitled (N)`). |
| `themeId` (optional) | string \| null | Optional built-in theme id (defaults to base theme `CY26SU08`). |
| `pageWidth` (optional) | number \| null | Optional first page width in page units (default `1280`). |
| `pageHeight` (optional) | number \| null | Optional first page height in page units (default `720`). |

Result:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The new document id (`d1`, …). |
| `revision` | integer | Initial document revision. |
| `dirty` | boolean | Always `true` until saved via `doc.saveAs`. |
| `reportName` | string | Report display name. |
| `pageId` | string | Internal name of the initial page (`ReportSection1`). |
| `pageName` | string | Display name of the initial page (`Page 1`). |

Examples:

- Default blank report: `{}`
- Named report with custom size: `{"name":"Sales Overview","pageWidth":1280,"pageHeight":720}`

### `doc.open`

**Open a document.** Opens a Power BI file or folder into the workspace (no data loaded yet) and returns its docId and summary.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `path` | string | File or folder: `.pbip`, `.pbix`, `.pbit`, `*.SemanticModel`, `model.bim`, a TMDL folder, … (see FORMATS.md). |
| `blobMap` (optional) | string \| null | Offline `AzureStorage.Blobs` mapping (`blob-map.json`: blob URLs → local files). Default: the workspace's blob map. |
| `source` (optional) | `"auto"` \| `"query"` \| `"cache"` \| null | Default data source of refreshes (default `auto`). |
| `loadPbixSchema` (optional) | boolean \| null | Decompress the PBIX `DataModel` / PBIP cache to read the model schema (default `true`). |
| `includeSystemTables` (optional) | boolean | Keep internal VertiPaq tables (`H$`, `R$`, `U$`) (default `false`). |
| `autoRefresh` (optional) | boolean \| null | Data commands load the data on first use when nothing was loaded (default `true`). Turn off to see empty tables until `data.refresh`. |
| `now` (optional) | string \| null | The time M sees as "now" (RFC 3339), for reproducible "last refreshed" values. Default: the system clock. |

Result:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The id to pass to other commands. |
| `path` | string | The path as given. |
| `format` | string | Source format (`pbip`, `pbix`, `pbit`, `bim`, `tmdl`, …). |
| `formatLabel` | string | Detected format, for people. |
| `hasModel` | boolean |  |
| `modelName`? | string \| null |  |
| `embeddedData` | boolean | Data comes from embedded VertiPaq storage (PBIX, ABF). |
| `hasCache` | boolean | A PBIP local data cache (`.pbi/cache.abf`) is available. |
| `blobMap` | boolean | A blob map is configured. |
| `source` | string | Default refresh source: `auto`, `query` or `cache`. |
| `autoRefresh` | boolean |  |
| `loaded` | boolean | Data was loaded. |
| `generation` | integer | Data generation (changes after every data change). |
| `tables` | integer |  |
| `measures` | integer |  |
| `relationships` | integer |  |
| `reports` | ReportBrief[] |  |
| `diagnostics` | DiagnosticCounts | Reader diagnostics. |
| `hasDiskPath` | boolean | `true` when backed by a file or folder on disk (`false` for an unsaved `doc.new`). |

Examples:

- A PBIP project: `{"path":"examples/acme-outfitters/AcmeOutfitters.pbip"}`
- With a blob map and a pinned clock: `{"path":"examples/acme-outfitters/AcmeOutfitters.pbip","blobMap":"examples/acme-outfitters/blob-map.json","now":"2026-10-21T21:35:00Z"}`

### `doc.close`

**Close a document.** Closes an open document and frees its data; unsaved edits require explicit discardChanges.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `discardChanges` (optional) | boolean | Explicitly discard unsaved in-memory edits. |

Result:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id. |
| `closed` | boolean |  |

Examples:

- Close d1: `{"docId":"d1"}`

### `doc.list`

**List open documents.** The open documents of the workspace with their summaries.

_agent-safe; since 0.3.0._

Parameters:

object

Result:

| Field | Type | Description |
|---|---|---|
| `documents` | DocSummary[] |  |

Examples:

- All open documents: `{}`

### `doc.status`

**Document status.** Revision, unsaved edits, undo/redo, whether doc.save can save in place, and the project files changed on disk by other programs since the open or last save.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id returned by `doc.open` (`d1`, …). |

Result:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id. |
| `path` | string | The path as given (moved by a Save As). |
| `format` | string | Source format (`pbip`, `pbix`, …). |
| `revision` | integer | The document revision. |
| `dirty` | boolean | The document has unsaved edits. |
| `canUndo` | boolean |  |
| `canRedo` | boolean |  |
| `canSave` | boolean | `doc.save` can save in place (a PBIP project opened from a folder); otherwise use `doc.saveAs`. |
| `tracksExternalChanges` | boolean | Project files are tracked for external changes (PBIP projects). |
| `externalChanges` | FileChangeOut[] | Project files added, changed or removed on disk by another program since the open or last save: `doc.save` refuses them as a conflict without `overwrite`; `doc.reload` rereads them. |
| `loaded` | boolean | Data was loaded. |
| `generation` | integer | Data generation (changes after every data change and reload). |

Examples:

- Status of d1: `{"docId":"d1"}`

### `doc.externalChanges`

**External changes.** The project files added, changed or removed on disk by other programs (Git, editors, Power BI Desktop) since the open or last save.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id returned by `doc.open` (`d1`, …). |

Result:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id. |
| `tracked` | boolean | Project files are tracked (PBIP projects); other documents report no changes. |
| `changes` | FileChangeOut[] | Files added, changed or removed on disk by another program since the open or last save, by path. |
| `conflict` | boolean | `doc.save` without `overwrite` would refuse these changes as a conflict. |

Examples:

- Changes under d1: `{"docId":"d1"}`

### `doc.reload`

**Reload from disk.** Rereads an open document from its files (e.g. after external changes), keeping its docId; drops its undo history, loaded data and canvas state. Unsaved edits require explicit discardChanges.

_mutates the document, not offered to agents; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `discardChanges` (optional) | boolean | Explicitly discard unsaved in-memory edits. |

Result:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id (unchanged). |
| `revision` | integer | The new revision: a saved state, newer than any before. |
| `discardedEdits` | boolean | Unsaved edits were discarded. |
| `dataUnloaded` | boolean | Loaded data was dropped: data commands load it again on first use (`autoRefresh`), or refresh with `data.refresh`. |
| `summary` | DocSummary | The reloaded document. |

Examples:

- Reload d1: `{"docId":"d1"}`
- Discard unsaved edits: `{"docId":"d1","discardChanges":true}`

### `doc.diff`

**Compare documents.** Semantic diff of a document against its files on disk, another open document or a path: the objects added, removed and changed, with the differing properties.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id (`d1`, …): its current revision, unsaved edits included, is the "after" side. |
| `againstDocId` (optional) | string \| null | Compare with another open document's current revision instead of the document's own files on disk. |
| `againstPath` (optional) | string \| null | Compare with a file or folder instead of the document's own files on disk (read with the document's reader options). |

Result:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id. |
| `revision` | integer | The compared revision of the document. |
| `against` | `"disk"` \| `"document"` \| `"path"` | What a document was compared with. |
| `againstName` | string | The other document's id or the path compared with (for `disk`, the document's path). |
| `identical` | boolean | No object differs. |
| `added` | integer |  |
| `removed` | integer |  |
| `changed` | integer |  |
| `objects` | ObjectDiffOut[] | The objects that differ, in document order (model, tables with their columns, measures, hierarchies, partitions and calculation items, relationships, expressions, …, then reports with their measures, pages and visuals). |

Examples:

- Unsaved and external changes of d1: `{"docId":"d1"}`
- Against another open document: `{"docId":"d2","againstDocId":"d1"}`
- Against another copy of the project: `{"docId":"d1","againstPath":"examples/acme-outfitters/AcmeOutfitters.pbip"}`

### `doc.recovery.list`

**List recoverable edits.** The recovery journals of unsaved edits left by documents that were not saved or closed (e.g. after a crash).

_not offered to agents; since 0.3.0._

Parameters:

object

Result:

| Field | Type | Description |
|---|---|---|
| `enabled` | boolean | Recovery is on in this workspace. |
| `location`? | string \| null | The journal folder (in the per-user data folder, never in a project). |
| `journals` | RecoveryJournalOut[] | Journals not held by an open document, oldest first. |

Examples:

- Recoverable edits: `{}`

### `doc.recovery.restore`

**Restore recoverable edits.** Reopens the document of a recovery journal and replays its unsaved edits; the result is unsaved until doc.save.

_not offered to agents; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `recoveryId` | string | A recovery id from `doc.recovery.list`. |

Result:

| Field | Type | Description |
|---|---|---|
| `recoveryId` | string |  |
| `docId` | string | The reopened document with the recovered edits (unsaved). |
| `document` | DocSummary | Summary of an open document. |
| `edits` | integer | Journaled commands. |
| `replayed` | integer | Commands replayed; fewer than `edits` when one failed. |
| `failed`? | ReplayFailureOut \| null | The command that failed; the document keeps the edits before it and the journal is kept (discard it explicitly). |
| `revision` | integer | The document revision after the replay. |
| `dirty` | boolean | The document has unsaved edits. |

Examples:

- Restore a journal: `{"recoveryId":"4f1c2a9e0b7d3e65-4242-1762898400000-0"}`

### `doc.recovery.discard`

**Discard recoverable edits.** Deletes a recovery journal and the unsaved edits it holds.

_not offered to agents, writes files; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `recoveryId` | string | A recovery id from `doc.recovery.list`. |

Result:

| Field | Type | Description |
|---|---|---|
| `recoveryId` | string |  |
| `discarded` | boolean | `false` when there was no such journal. |

Examples:

- Discard a journal: `{"recoveryId":"4f1c2a9e0b7d3e65-4242-1762898400000-0"}`

## Inspect

### `ai.prep.get`

**Get AI preparation settings.** Reads AI preparation instructions and table scope from the model.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |

Result:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `instructions` | string |  |
| `allowedTables` | string[] |  |
| `excludedTables` | string[] |  |
| `availableTables` | string[] |  |
| `revision`? | integer \| null |  |

Examples:

- Get AI prep: `{"docId":"d1"}`

### `ai.verifiedAnswers.list`

**List verified answers.** Lists verified Q&A/AI answers stored on the model.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |

Result:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `answers` | VerifiedAnswer[] |  |
| `revision`? | integer \| null |  |

Examples:

- List verified answers: `{"docId":"d1"}`

### `doc.inspect`

**Inspect a document.** The full model, reports and reader diagnostics: the `dashcraft inspect --json` schema (schemaVersion 1).

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `includeExpressions` (optional) | boolean \| null | Include DAX, M and query text (default `true`); `false` gives an outline that is safe to share. |

Result:

| Field | Type | Description |
|---|---|---|
| `schemaVersion` | integer |  |
| `source` | SourceOut |  |
| `modelStatus` | ModelStatusOut |  |
| `model` | ModelOut \| null | The document's semantic model; `null` if none is available locally. |
| `extraModels` | ModelOut[] | Other semantic models of a multi-model project. |
| `reports` | ReportOut[] |  |
| `diagnostics` | DiagnosticOut[] |  |
| `counts` | Counts | Totals over `model`, `extraModels` and `reports`. |
| `vpaxStats`? | VpaxStatsOut \| null | VertiPaq Analyzer statistics (`.vpax`). |
| `paginatedReport`? | PaginatedReportOut \| null | Paginated report outline (`.rdl`). |
| `mashup`? | MashupOut \| null | Power Query details (`.pq`, `.pqt`, dataflows). |
| `customVisual`? | CustomVisualOut \| null | Custom visual metadata (`.pbiviz`; never executed). |
| `connector`? | ConnectorOut \| null | Custom connector listing (`.mez`/`.pqx`; never executed). |

Examples:

- Everything: `{"docId":"d1"}`
- Without DAX/M: `{"docId":"d1","includeExpressions":false}`

### `model.tables`

**Model tables.** Every model table with its columns, measure names, partitions, hierarchies and loaded row count.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `includeExpressions` (optional) | boolean \| null | Include DAX and M text (default `true`). |

Result:

| Field | Type | Description |
|---|---|---|
| `tables` | ModelTableOut[] |  |

Examples:

- Tables of d1: `{"docId":"d1"}`

### `model.measures`

**Model measures.** Every measure with its table, DAX, format string, description and display folder.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `table` (optional) | string \| null | Only the measures of this table. |

Result:

| Field | Type | Description |
|---|---|---|
| `measures` | MeasureDefOut[] |  |

Examples:

- All measures: `{"docId":"d1"}`
- One table: `{"docId":"d1","table":"Orders"}`

### `model.relationships`

**Model relationships.** Every relationship: id, from/to columns, cardinalities, cross-filter direction, active flag.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id returned by `doc.open` (`d1`, …). |

Result:

| Field | Type | Description |
|---|---|---|
| `relationships` | ModelRelationshipOut[] |  |

Examples:

- Relationships of d1: `{"docId":"d1"}`

### `report.list`

**Reports.** The document's reports: name, dataset reference, theme, page and visual counts, report filters.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id returned by `doc.open` (`d1`, …). |

Result:

| Field | Type | Description |
|---|---|---|
| `reports` | ReportInfoOut[] |  |

Examples:

- Reports of d1: `{"docId":"d1"}`

### `report.pages`

**Report pages.** The pages of a report: names, size, visibility, visual and filter counts.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `report` (optional) | string \| null | Report name (exact, case-insensitive, or a unique part; or 1-based index). Default: the first report. |

Result:

| Field | Type | Description |
|---|---|---|
| `report` | string |  |
| `pages` | PageInfoOut[] |  |

Examples:

- Pages of the first report: `{"docId":"d1"}`
- Pages of a report by partial name: `{"docId":"d1","report":"Stores"}`

### `report.bookmarks`

**Report bookmarks.** The bookmarks of a report in pane order: group, page shown, Data/Display/Current page options and target visuals.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `report` (optional) | string \| null | Report name (exact, case-insensitive, or a unique part; or 1-based index). Default: the first report. |

Result:

| Field | Type | Description |
|---|---|---|
| `report` | string |  |
| `bookmarks` | BookmarkOut[] | Bookmarks in the Bookmarks pane's order, groups flattened. |

Examples:

- Bookmarks of a report: `{"docId":"d1","report":"Stores"}`

### `report.visuals`

**Page visuals.** The visuals of a page: type, title, position, bound fields and visual filters.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `report` (optional) | string \| null | Report (default: the first). |
| `page` (optional) | string \| null | Page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page. |

Result:

| Field | Type | Description |
|---|---|---|
| `report` | string |  |
| `page` | string | Page internal name. |
| `pageDisplayName` | string |  |
| `visuals` | VisualOut[] | Visuals in page order: type, position, bound fields, filters. |

Examples:

- Active page of the first report: `{"docId":"d1"}`
- A page by number: `{"docId":"d1","report":"Overview","page":"1"}`

### `report.filters`

**Report filters.** A report's filters (plus a page's) translated to column filters, with the ones that cannot be applied (Top N, relative date…).

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `report` (optional) | string \| null | Report (default: the first). |
| `page` (optional) | string \| null | Also translate this page's filters: internal name, display name, 1-based index or a unique part of the display name. Default: report filters only. |

Result:

| Field | Type | Description |
|---|---|---|
| `report` | string |  |
| `page`? | string \| null | Page internal name, when a page was given. |
| `filters` | FilterSpecOut | The filters as column filters (pass them to `measures.values` or `dax.query`), and those that cannot be translated. |

Examples:

- Report-level filters: `{"docId":"d1","report":"Stores"}`
- Report and page filters: `{"docId":"d1","report":"Stores","page":"1"}`

### `security.roles`

**Security roles.** The model's row-level security roles (permission, DAX table filters, members, dynamic or not) and the current "View as" state.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id returned by `doc.open` (`d1`, …). |

Result:

| Field | Type | Description |
|---|---|---|
| `roles` | SecurityRoleOut[] | The model's roles, in model order (empty without row-level security). |
| `viewAs` | ViewAsOut | The current "View as" state. |

Examples:

- Roles of d1: `{"docId":"d1"}`

### `model.dependencies`

**Object dependents.** Lists what refers to a table, column, measure or relationship: DAX, relationships, hierarchies, sort-by columns, roles and report fields.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `objectId` (optional) | integer \| null | The object's id (instead of `table`): also a relationship's id from `model.relationships`. |
| `table` (optional) | string \| null | The table, or the table of `column` / `measure`. |
| `column` (optional) | string \| null | A column of `table`. |
| `measure` (optional) | string \| null | A measure of `table`. |

Result:

| Field | Type | Description |
|---|---|---|
| `objectId` | integer |  |
| `kind` | string | `table`, `column`, `measure` or `relationship`. |
| `table` | string | The table, or the table of the column or measure (the from table of a relationship). |
| `name` | string |  |
| `revision` | integer | The document revision the list was computed on. |
| `dependents` | DependentOut[] | What refers to the object: DAX expressions, relationships, hierarchy levels, sort-by columns, role permissions, report, page and visual fields and filters. |
| `warnings` | string[] | References that cannot be confirmed (DAX that does not parse, ambiguous unqualified names, M queries naming a table). |

Examples:

- What uses a measure: `{"docId":"d1","table":"Orders","measure":"Total Sales"}`
- What uses a column: `{"docId":"d1","table":"Orders","column":"Line Amount"}`

### `model.measure.quickTemplates`

**List quick measure templates.** Returns the catalog of 30 standardized DAX quick-measure templates.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` (optional) | string \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `templates` | QuickTemplateOut[] |  |

Examples:

- List templates: `{}`

### `qna.schema.get`

**Get Q&A linguistic schema.** Reads Q&A synonyms and reviewed terms from the model's culture linguistic metadata.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `culture` (optional) | string \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `culture` | string |  |
| `synonyms` | QnaSynonymEntry[] |  |
| `reviewedTerms` | QnaReviewedTerm[] |  |
| `rawMetadata`? | string \| null |  |

Examples:

- Get Q&A schema: `{"docId":"d1"}`

### `model.sensitivity.get`

**Get sensitivity label.** Reads the Microsoft Purview sensitivity label metadata from the model.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |

Result:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `labelId`? | string \| null |  |
| `labelName`? | string \| null |  |
| `description`? | string \| null |  |
| `revision`? | integer \| null |  |

Examples:

- Read sensitivity label: `{"docId":"d1"}`

### `model.changeDetection.get`

**Get change detection.** Reads automatic page refresh change-detection settings from the model.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |

Result:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `enabled` | boolean |  |
| `measure`? | string \| null |  |
| `refreshIntervalSeconds`? | integer \| null |  |
| `revision`? | integer \| null |  |

Examples:

- Read change detection: `{"docId":"d1"}`

### `report.visual.capabilities`

**List visual capabilities.** Returns typed dataRoles, conditions, mappings, and flags for built-in visuals.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `visualType` (optional) | string \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `visuals` | any |  |

Examples:

- Inspect clusteredBarChart capabilities: `{"visualType":"clusteredBarChart"}`

### `report.theme.listBuiltIn`

**List built-in report themes.** Returns the CY26SU08 base theme and all 23 built-in Power BI report themes.

_agent-safe; since 0.3.0._

Parameters:

object

Result:

| Field | Type | Description |
|---|---|---|
| `baseTheme` | any |  |
| `builtIn` | any |  |

Examples:

- List built-in themes: `{}`

### `report.visual.format.catalog`

**Visual Format Catalog.** Returns the typed formatting cards and properties (Visual, General, and Page) for a visual type.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `visualType` | string | Visual type id (e.g. `"clusteredBarChart"`, `"tableEx"`). |

Result:

| Field | Type | Description |
|---|---|---|
| `visualType` | string |  |
| `visual` | FormatCardCatalogOut[] |  |
| `general` | FormatCardCatalogOut[] |  |
| `page` | FormatCardCatalogOut[] |  |

Examples:

- Get format catalog for clusteredBarChart: `{"visualType":"clusteredBarChart"}`

### `report.visual.analytics.list`

**List Visual Analytics.** Lists supported analytics features and configured reference lines, error bars, forecast, and anomaly detection for a visual.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `page` (optional) | string \| null |  |
| `pageId` (optional) | integer \| null |  |
| `visual` (optional) | string \| null |  |
| `visualId` (optional) | integer \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `supportedKinds` | `"constant"` \| `"min"` \| `"max"` \| `"average"` \| `"median"` \| `"percentile"` \| `"trend"` \| `"errorBars"` \| `"forecast"` \| `"anomalies"`[] |  |
| `lines` | AnalyticsLineOut[] |  |
| `errorBars`? | AnalyticsItemOut \| null |  |
| `forecast`? | AnalyticsItemOut \| null |  |
| `anomalies`? | AnalyticsItemOut \| null |  |

Examples:

- List analytics on a line chart: `{"docId":"d1","visual":"v1"}`

### `report.page.getMobileLayout`

**Get Page Mobile Layout.** Returns the placed 9:16 mobile layout rectangles and unplaced visual names for a page.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `page` (optional) | string \| null |  |
| `pageId` (optional) | integer \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `page` | string |  |
| `placed` | MobileRectDto[] |  |
| `unplacedVisualIds` | string[] |  |
| `canvasWidth` | number |  |
| `canvasHeight` | number |  |
| `viewportHeight` | number |  |
| `maxCanvasHeight` | number |  |

Examples:

- Get mobile layout: `{"docId":"d1","page":"Overview"}`

### `report.slicer.getSyncMatrix`

**Get Slicer Sync Matrix.** Returns the multi-page Sync Slicers matrix and group options for a slicer.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `page` (optional) | string \| null |  |
| `pageId` (optional) | integer \| null |  |
| `visual` (optional) | string \| null |  |
| `visualId` (optional) | integer \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `groupName`? | string \| null |  |
| `suggestedGroupName` | string |  |
| `fieldChanges` | boolean |  |
| `filterChanges` | boolean |  |
| `rows` | SlicerSyncRowOut[] |  |

Examples:

- Get sync matrix for a slicer: `{"docId":"d1","page":"1","visual":"slicer1"}`

## Lint

### `doc.lint`

**Lint a document.** Broken-reference checks (visual fields, queryRefs, filters, DAX/M, relationships, layout) as the `lint --json` report.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `minSeverity` (optional) | `"error"` \| `"warning"` \| `"info"` \| null | Leave out findings below this severity (default `info`: all). |
| `disable` (optional) | string[] | Rules to skip, e.g. `["LINT016"]`. |
| `layout` (optional) | boolean \| null | Run the layout rules LINT015/LINT016 (default `true`). |
| `deny` (optional) | `"error"` \| `"warning"` \| `"info"` \| null | `ok` is `false` for findings at or above this severity (default `error`), as `dashcraft lint --deny`. |

Result:

| Field | Type | Description |
|---|---|---|
| `schemaVersion` | integer |  |
| `path` | string | The document path as given. |
| `ok` | boolean | No finding at or above `deny` and no reader error. |
| `summary` | LintSummaryOut | Counts per severity and rule. |
| `findings` | FindingOut[] | Findings sorted by file, location and rule. |
| `readerErrors` | DiagnosticOut[] | Reader errors (checks that could not run). |

Examples:

- All rules: `{"docId":"d1"}`
- Warnings and worse, no overlap rule: `{"docId":"d1","minSeverity":"warning","disable":["LINT016"]}`

## Data

### `report.filter.values`

**Filter Distinct Values.** Returns paginated distinct values with row counts for a categorical filter card.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `page` (optional) | string \| null |  |
| `pageId` (optional) | integer \| null |  |
| `visual` (optional) | string \| null |  |
| `visualId` (optional) | integer \| null |  |
| `table` | string |  |
| `column` | string |  |
| `search` (optional) | string \| null |  |
| `offset` (optional) | integer \| null |  |
| `limit` (optional) | integer \| null |  |
| `applyContextFilters` (optional) | boolean \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `values` | FilterValueItemOut[] |  |
| `totalDistinct` | integer |  |
| `hasMore` | boolean |  |

Examples:

- List distinct values of Store[Region]: `{"docId":"d1","table":"Store","column":"Region","limit":50}`

### `data.refresh`

**Refresh data.** Loads the data offline (PBIP cache, M partitions with the blob map, embedded PBIX data, calculated objects); per-table rows, time and status.

_mutates the document, long-running, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `tables` (optional) | string[] \| null | Tables to refresh (what depends on them is recomputed too). Default: every table. |
| `source` (optional) | `"auto"` \| `"query"` \| `"cache"` \| null | Data source (default: the one given to `doc.open`). |
| `mode` (optional) | `"schemaAndData"` \| `"schemaOnly"` \| `"dataOnly"` \| null | Triple refresh mode: `schemaAndData`, `schemaOnly`, or `dataOnly`. |

Result:

| Field | Type | Description |
|---|---|---|
| `ok` | boolean | Every table and calculated column in scope succeeded. |
| `source` | string | The data source used: `auto`, `query` or `cache` (`manual` for CSV loads). |
| `durationMs` | integer |  |
| `summary` | RefreshCounts | Table counts of a refresh (or of the data loaded so far). |
| `tables` | TableRefreshOut[] | Tables in scope, in model order. |
| `derived` | DerivedColumnOut[] | Session derived columns after the run, with their status. |
| `diagnostics` | DiagnosticOut[] | Refresh diagnostics (cycles, decoder notes, CSV conversion warnings). |
| `generation` | integer | The data generation after the run. |

Examples:

- Every table: `{"docId":"d1"}`
- Evaluate the M queries of one table: `{"docId":"d1","tables":["Orders"],"source":"query"}`

### `data.tables`

**Data status.** Loaded rows, columns and last refresh status of every table, the derived columns and the local data cache.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id returned by `doc.open` (`d1`, …). |

Result:

| Field | Type | Description |
|---|---|---|
| `tables` | DataTableOut[] |  |
| `derived` | DerivedColumnOut[] | Session derived columns. |
| `cache`? | CacheOut \| null |  |
| `generation` | integer | Data generation. |

Examples:

- Status of d1: `{"docId":"d1"}`

### `data.page`

**Table rows.** One page of a table's rows (sorted, SQL-filtered), raw or formatted; loads the data on first use.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `table` | string | Table name (case-insensitive). |
| `offset` (optional) | integer | First row (0-based, after sorting and filtering). |
| `limit` (optional) | integer | Rows to return (default 100, at most 5000). |
| `sort` (optional) | SortParam \| null |  |
| `filter` (optional) | string \| null | SQL boolean expression over the table's columns, e.g. `"Status" = 'Completed'` (quote names with spaces). |
| `formatted` (optional) | boolean | Cells as text formatted with each column's format string instead of raw values. |
| `blankAsNull` (optional) | boolean | With `formatted`, BLANK cells are `null` instead of `""` (tells an empty text from BLANK). |

Result:

| Field | Type | Description |
|---|---|---|
| `table` | string | Table name (model spelling). |
| `offset` | integer |  |
| `totalRows` | integer | Rows passing the filter. |
| `columns` | ResultColumnOut[] |  |
| `rows` | any[][] | Row-major cells: raw values (numbers, strings, booleans, ISO dates, `null` for BLANK) or formatted text. |

Examples:

- First 20 rows: `{"docId":"d1","table":"Orders","limit":20}`
- Filtered and sorted: `{"docId":"d1","table":"Stores","filter":"\"Region\" = 'West'","sort":{"column":"Store Name"},"formatted":true}`

### `data.columnStats`

**Column statistics.** Rows, blanks, distinct count, min and max of one column; loads the data on first use.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `table` | string | Table name (case-insensitive). |
| `column` | string | Column name (case-insensitive). |

Result:

| Field | Type | Description |
|---|---|---|
| `table` | string | Table name (model spelling). |
| `column` | string | Column name (model spelling). |
| `dataType`? | string \| null |  |
| `rows` | integer |  |
| `count` | integer | Non-blank values. |
| `blanks` | integer |  |
| `distinct` | integer | Distinct non-blank values (text compared case-insensitively). |
| `min` | any | Smallest non-blank value (`null` if none). |
| `max` | any |  |
| `minFormatted` | string |  |
| `maxFormatted` | string |  |

Examples:

- Order status: `{"docId":"d1","table":"Orders","column":"Status"}`

### `data.loadCsv`

**Load a CSV.** Replaces a table's data with a CSV ("Load CSV manually…") and recomputes what depends on it.

_mutates the document, long-running, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `table` | string | Table name (case-insensitive). |
| `path` | string | The CSV file. |
| `options` (optional) | CsvParams | CSV reading options. |

Result:

| Field | Type | Description |
|---|---|---|
| `ok` | boolean | Every table and calculated column in scope succeeded. |
| `source` | string | The data source used: `auto`, `query` or `cache` (`manual` for CSV loads). |
| `durationMs` | integer |  |
| `summary` | RefreshCounts | Table counts of a refresh (or of the data loaded so far). |
| `tables` | TableRefreshOut[] | Tables in scope, in model order. |
| `derived` | DerivedColumnOut[] | Session derived columns after the run, with their status. |
| `diagnostics` | DiagnosticOut[] | Refresh diagnostics (cycles, decoder notes, CSV conversion warnings). |
| `generation` | integer | The data generation after the run. |

Examples:

- Orders from a CSV: `{"docId":"d1","table":"Orders","path":"examples/acme-outfitters/data/orders.csv"}`

### `data.addDerivedColumn`

**Add a derived column.** Adds a session-only column (people parsing or a DAX expression), re-applied after every refresh; never saved to the model.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `table` | string | Table name (case-insensitive). |
| `name` | string | New column name (unique in the table). |
| `kind` | DerivedKindParam | How a derived column is computed. |

Result:

| Field | Type | Description |
|---|---|---|
| `table` | string |  |
| `name` | string |  |
| `kind` | string | `people`, `expression` or `array`. |
| `sourceColumn`? | string \| null | The parsed text column (`people`). |
| `dax`? | string \| null | The DAX expression (`expression`). |
| `dataType` | string | Model data type of the values (`string`, `int64`, …). |
| `active` | boolean | The column is in the table data now. |
| `status` | StatusOut | Outcome of one refresh step. |

Examples:

- Parse a people field: `{"docId":"d1","table":"Customers","name":"Account Managers (parsed)","kind":{"people":{"sourceColumn":"Account Managers"}}}`
- A DAX column: `{"docId":"d1","table":"Orders","name":"Is Completed","kind":{"dax":{"expression":"Orders[Status] = \"Completed\""}}}`

### `data.removeDerivedColumn`

**Remove a derived column.** Removes a session derived column from the table data and the session model.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `table` | string | Table name (case-insensitive). |
| `name` | string |  |

Result:

| Field | Type | Description |
|---|---|---|
| `table` | string |  |
| `name` | string |  |
| `kind` | string | `people`, `expression` or `array`. |
| `sourceColumn`? | string \| null | The parsed text column (`people`). |
| `dax`? | string \| null | The DAX expression (`expression`). |
| `dataType` | string | Model data type of the values (`string`, `int64`, …). |
| `active` | boolean | The column is in the table data now. |
| `status` | StatusOut | Outcome of one refresh step. |

Examples:

- Remove a parsed column: `{"docId":"d1","table":"Customers","name":"Account Managers (parsed)"}`

### `security.viewAs`

**View as roles.** Views the data as security roles and/or a user (row-level security, union of roles); empty roles and no user stop it. Visible rows per table.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `roles` | string[] | Roles whose row filters apply (role names, case-insensitive); a row is visible if any role allows it. Empty with no `userName` and no `customData`: stop viewing as (all rows again). |
| `userName` (optional) | string \| null | The effective user ("Other user"): what `USERPRINCIPALNAME()` and `USERNAME()` return, for dynamic roles. Without roles it only sets the user. |
| `customData` (optional) | string \| null | What `CUSTOMDATA()` returns. |

Result:

| Field | Type | Description |
|---|---|---|
| `viewAs` | ViewAsOut | The view now in effect. |
| `tables` | VisibleTableOut[] | Visible rows per table, in model order. |
| `generation` | integer | Data generation after the change (bumped when the view changed: cached results and renders are stale). |

Examples:

- One role: `{"docId":"d1","roles":["East"]}`
- A dynamic role as a user: `{"docId":"d1","roles":["Managers"],"userName":"ann@contoso.com"}`
- Stop viewing as: `{"docId":"d1","roles":[]}`

### `data.previewLocalSource`

**Preview local data source (Navigator).** Inspects a local CSV, Excel, JSON, XML, Parquet, Folder, or PDF source through PathPolicy and returns Navigator items with preview rows and M queries.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `kind` | string | `csv`, `excel`, `json`, `xml`, `parquet`, `folder`, `pdf`. |
| `path` | string |  |
| `maxRows` (optional) | integer \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `kind` | string |  |
| `path` | string |  |
| `items` | NavigatorItemOut[] |  |

Examples:

- Preview CSV: `{"docId":"d1","kind":"csv","path":"data/sales.csv"}`

### `data.importLocalSource`

**Import local data source.** Imports a local CSV, Excel, JSON, XML, Parquet, Folder, or PDF source into a new model table and loads its data.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `kind` | string |  |
| `path` | string |  |
| `tableName` | string |  |
| `item` (optional) | string \| null |  |
| `mExpression` (optional) | string \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `table` | string |  |
| `rows` | integer |  |
| `mExpression` | string |  |
| `revision` | integer |  |

Examples:

- Import CSV: `{"docId":"d1","kind":"csv","path":"data/sales.csv","tableName":"Sales"}`

### `data.recentSources.list`

**List recent data sources.** Lists up to 15 recently used data sources with UTF-16 truncated titles (100) and tooltips (512).

_agent-safe; since 0.3.0._

Parameters:

object

Result:

| Field | Type | Description |
|---|---|---|
| `sources` | RecentSourceEntry[] |  |

Examples:

- List recent sources: `{}`

### `data.recentSources.remove`

**Remove a recent data source.** Removes an entry from the recent data sources list.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `id` | string |  |

Result:

| Field | Type | Description |
|---|---|---|
| `removed` | boolean |  |
| `sources` | RecentSourceEntry[] |  |

Examples:

- Remove source: `{"id":"csv::data/sales.csv"}`

### `data.recentSources.clear`

**Clear recent data sources.** Clears all entries from the recent data sources list.

_agent-safe; since 0.3.0._

Parameters:

object

Result:

| Field | Type | Description |
|---|---|---|
| `sources` | RecentSourceEntry[] |  |

Examples:

- Clear recent sources: `{}`

## Dax

### `dax.query`

**Run a DAX query.** Evaluates a DAX query (EVALUATE …) and returns columns and rows per result table; loads the data on first use.

_long-running, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `query` | string | A DAX query: `EVALUATE …`, with `DEFINE` / `ORDER BY`. |
| `maxRows` (optional) | integer | Rows returned per result table (default 1000, at most 5000). |
| `filters` (optional) | ColumnFilterParam[] | Outer filter context (`table[column] IN values`, combined with AND). |
| `formatted` (optional) | boolean | Cells as formatted text instead of raw values. |
| `blankAsNull` (optional) | boolean | With `formatted`, BLANK cells are `null` instead of `""`. |

Result:

| Field | Type | Description |
|---|---|---|
| `documentRevision` | integer | Semantic document revision captured with the query engine snapshot. |
| `tables` | DaxTableOut[] | One table per `EVALUATE`. |
| `durationMs` | integer |  |

Examples:

- One value: `{"docId":"d1","query":"EVALUATE ROW(\"n\", [Total Sales])"}`
- Grouped, under a filter: `{"docId":"d1","query":"EVALUATE SUMMARIZECOLUMNS(Stores[Region], \"Sales\", [Total Sales])","filters":[{"table":"Stores","column":"Channel","values":["Retail"]}]}`

### `dax.evaluateMeasure`

**Evaluate a measure.** One measure's value (raw and formatted, or ⚠ error with its DAX) under report/page and column filters.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `measure` | string | `Name`, `[Name]` or `Table[Name]`. |
| `report` (optional) | string \| null | Apply this report's report-level filters. |
| `page` (optional) | string \| null | Also apply this page's filters (of `report`, default the first). |
| `filters` (optional) | ColumnFilterParam[] | Extra column filters (AND). |

Result:

| Field | Type | Description |
|---|---|---|
| `documentRevision` | integer | Semantic document revision captured with the query engine snapshot. |
| `measure` | MeasureValueOut | The value of one measure. |
| `filters` | FilterSpecOut | The filters applied, and those that could not be. |

Examples:

- Unfiltered: `{"docId":"d1","measure":"Total Sales"}`
- Under a report's filters: `{"docId":"d1","measure":"[Margin %]","report":"Stores"}`

### `measures.values`

**Measure values.** Every measure's formatted value under optional report/page filters; failed measures show ⚠ and their DAX.

_long-running, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `report` (optional) | string \| null | Evaluate under this report's report-level filters. |
| `page` (optional) | string \| null | Also apply this page's filters. |
| `filters` (optional) | ColumnFilterParam[] | Extra column filters (AND). |

Result:

| Field | Type | Description |
|---|---|---|
| `documentRevision` | integer | Semantic document revision captured with the query engine snapshot. |
| `ok` | boolean | Every measure evaluated without error. |
| `report`? | string \| null | Report name. |
| `page`? | string \| null | Page display name. |
| `filters` | FilterSpecOut | Filters applied, and those that could not be (Top N, relative date…). |
| `data` | RefreshCounts | What the values were computed on (tables loaded, failed, never loaded). |
| `measures` | MeasureValueOut[] | Every measure, in model order; failures carry `error` and `⚠` in `display`, with their DAX. |

Examples:

- Unfiltered: `{"docId":"d1"}`
- Under the Stores report's filters: `{"docId":"d1","report":"Stores"}`

### `dax.diagnostics`

**Check DAX.** Syntax errors, unknown tables, columns and measures (with a did-you-mean suggestion), wrong argument counts and functions DashCraft cannot evaluate, for a DAX expression or query; no data is loaded.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` (optional) | string \| null | Check names against this document's model and report-level measures (`d1`, …). Without it only syntax and functions are checked. |
| `text` | string | The DAX text. |
| `kind` (optional) | `"auto"` \| `"expression"` \| `"query"` | `auto` (default), `expression` or `query`. |

Result:

| Field | Type | Description |
|---|---|---|
| `documentRevision`? | integer \| null | The document revision whose model names were used (with `docId`). |
| `kind` | `"expression"` \| `"query"` | How the text was checked. |
| `ok` | boolean | No errors (warnings allowed). |
| `diagnostics` | DaxDiagnosticOut[] | In source order, at most 1000. |

Examples:

- A measure against the model: `{"docId":"d1","text":"CALCULATE([Total Sales], Stores[Regoin] = \"West\")"}`
- Syntax only, without a document: `{"text":"EVALUATE ROW(\"n\", 1 +)"}`

### `dax.signatureHelp`

**DAX signature help.** The DAX function call around a cursor: its signature, parameters, return type, description and the parameter the cursor is in; works on text that does not parse yet.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `text` | string | The DAX text. |
| `position` | TextPositionIn | The cursor. |

Result:

| Field | Type | Description |
|---|---|---|
| `signature`? | DaxSignatureOut \| null | Absent outside a call of a known DAX function (or in a comment). |

Examples:

- The cursor after the first comma of IF: `{"text":"IF([Total Sales] > 0, ","position":{"offset":22}}`

### `dax.hover`

**DAX hover.** Describes the DAX function, table, column, measure, variable or keyword at a cursor: signature and description, data type, expression, format string; no data is loaded.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` (optional) | string \| null | Describe tables, columns and measures of this document's model and report-level measures (`d1`, …). Without it only functions, keywords, variables and the query's own definitions are described. |
| `text` | string | The DAX text. |
| `position` | TextPositionIn | The cursor. |

Result:

| Field | Type | Description |
|---|---|---|
| `documentRevision`? | integer \| null | The document revision whose model was used (with `docId`). |
| `hover`? | DaxHoverInfo \| null | Absent when there is nothing to describe at the cursor. |

Examples:

- A measure of the model: `{"docId":"d1","text":"[Total Sales] * 2","position":{"offset":3}}`
- A function, without a document: `{"text":"SUMX(Sales, 1)","position":{"line":1,"column":2}}`

### `dax.complete`

**DAX completion.** The DAX functions, tables, columns, measures, variables and keywords that fit at a cursor, best match first, with the text to insert; works on text that does not parse yet.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` (optional) | string \| null | Suggest the tables, columns and measures of this document's model and its report-level measures (`d1`, …). Without it only functions, keywords, variables and the query's own definitions are suggested. |
| `text` | string | The DAX text. |
| `position` | TextPositionIn | The cursor. |
| `maxItems` (optional) | integer | Most items returned, best first (default 100, at most 1000). |

Result:

| Field | Type | Description |
|---|---|---|
| `documentRevision`? | integer \| null | The document revision whose model was used (with `docId`). |
| `start` | TextPositionOut | Start of the text a chosen item replaces (the name being typed; the cursor when nothing is typed yet). |
| `end` | TextPositionOut | End (exclusive) of the replaced text. |
| `prefix` | string | The typed text the items match (`Tot` in `[Tot`). |
| `items` | DaxCompletionItemOut[] | Best match first: the same name, then names that start with the prefix, then a word that does, then names that contain it. Empty inside a comment, string or number, and after `VAR`. |
| `incomplete` | boolean | More items matched than `maxItems`. |

Examples:

- A measure of the model, inside brackets: `{"docId":"d1","text":"[Tot","position":{"offset":4}}`
- Functions, without a document: `{"text":"SUMX(Sales, SU","position":{"line":1,"column":15},"maxItems":10}`

### `dax.tokens`

**DAX semantic tokens.** What every token of a DAX text is (keyword, function, table, column, measure, variable, parameter, literal, comment) for highlighting, with declarations and unknown names marked.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` (optional) | string \| null | Resolve names against this document's model and report-level measures (`d1`, …). Without it names keep their syntactic kind and none is unresolved. |
| `text` | string | The DAX text. |

Result:

| Field | Type | Description |
|---|---|---|
| `documentRevision`? | integer \| null | The document revision whose model was used (with `docId`). |
| `tokens` | DaxTokenOut[] | In source order, without whitespace and punctuation. |

Examples:

- Names resolved against the model: `{"docId":"d1","text":"VAR x = [Total Sales] RETURN x * 2"}`
- Without a document: `{"text":"EVALUATE TOPN(5, Sales) ORDER BY Sales[Amount] DESC"}`

### `dax.references`

**DAX references.** The symbol at a cursor in a DAX text, where the text declares it and every place it occurs (go to definition, find references); model objects carry their objectId.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` (optional) | string \| null | Resolve names against this document's model and report-level measures (`d1`, …), and name model objects by `objectId`. |
| `text` | string | The DAX text. |
| `position` | TextPositionIn | The cursor. |

Result:

| Field | Type | Description |
|---|---|---|
| `documentRevision`? | integer \| null | The document revision whose model was used (with `docId`). |
| `symbol`? | DaxSymbolOut \| null | Absent when the cursor is not on a name (a keyword, literal, comment or operator). |
| `definition`? | DaxRangeOut \| null | Where the text declares the symbol (a `VAR`, a function parameter, a query `DEFINE`); absent for model objects and DAX functions. |
| `references` | DaxReferenceOut[] | Every occurrence in source order, the declaration included. |

Examples:

- A measure of the model: `{"docId":"d1","text":"[Total Sales] / CALCULATE([Total Sales], ALL(Stores))","position":{"offset":3}}`
- A variable, without a document: `{"text":"VAR x = 1 RETURN x + x","position":{"line":1,"column":5}}`

### `dax.format`

**Format DAX.** Lays out a DAX expression or query within a line width, keeping comments and meaning (only whitespace and keyword/function case change); idempotent, no data is loaded.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `text` | string | The DAX text. |
| `kind` (optional) | `"auto"` \| `"expression"` \| `"query"` | `auto` (default), `expression` or `query`. |
| `maxWidth` (optional) | integer | Preferred maximum line length in characters (default 80, at most 10000). Only a single long token, comment or unbreakable run makes a line longer. |
| `indentWidth` (optional) | integer | Spaces per indentation level (default 4, at most 16), or the width a tab counts for with `useTabs`. |
| `useTabs` (optional) | boolean | Indent with tabs instead of spaces. |
| `keywordCase` (optional) | `"upper"` \| `"lower"` \| `"keep"` | Case of keywords (`VAR`, `RETURN`, `IN`, `TRUE`, `EVALUATE`, `DESC`, parameter types, …): `upper` (default), `lower` or `keep`. |
| `functionCase` (optional) | `"upper"` \| `"lower"` \| `"keep"` | Case of built-in function names: `upper` (default), `lower` or `keep`. User-defined functions, tables, columns, measures and variables always keep their spelling. |

Result:

| Field | Type | Description |
|---|---|---|
| `kind` | `"expression"` \| `"query"` | How the text was parsed. |
| `ok` | boolean | The text parses (else `text` is the input unchanged and `diagnostic` says why). |
| `text` | string | The formatted text: `\n` line breaks, no trailing line break. |
| `changed` | boolean | `text` differs from the input. |
| `diagnostic`? | DaxDiagnosticOut \| null | The syntax error when `ok` is false. |

Examples:

- A measure: `{"text":"calculate(sum(Sales[Amount]),filter(all(Stores),Stores[Region]=\"West\"))"}`
- A query, narrow, lower-case keywords: `{"text":"EVALUATE SUMMARIZECOLUMNS(Stores[Region], \"Sales\", [Total Sales]) ORDER BY Stores[Region]","maxWidth":40,"keywordCase":"lower"}`

## M

### `m.diagnostics`

**Check M.** Syntax errors, unknown names, wrong argument counts and unsupported names in an M query or section, with Power BI Desktop's messages.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` (optional) | string \| null | Check names against this document's queries and parameters (`d1`, …). Without it, a plain name that is not in the standard library may be another query and is not reported. |
| `text` | string | The M text: a query (`let … in …`, any expression) or a section document (`section Section1; …`). |

Result:

| Field | Type | Description |
|---|---|---|
| `documentRevision`? | integer \| null | The document revision whose names were used (with `docId`). |
| `ok` | boolean | No errors (warnings allowed). |
| `diagnostics` | MDiagnosticOut[] | In source order, at most 1000. |

Examples:

- A query against the model: `{"docId":"d1","text":"let Source = Table.RowCnt(Orders) in Source"}`
- Without a document: `{"text":"let a = Text.Upper() in a"}`

### `m.hover`

**M hover.** Describes the M name at a cursor as Power BI Desktop binds it: step, parameter or field of the text, query, parameter or table of the model, library name or keyword.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` (optional) | string \| null | Describe this document's queries, parameters and tables (`d1`, …). Without it only the text's own names, the library and keywords are described. |
| `text` | string | The M text: a query or a section document. |
| `position` | TextPositionIn | The cursor. |

Result:

| Field | Type | Description |
|---|---|---|
| `documentRevision`? | integer \| null | The document revision whose queries were used (with `docId`). |
| `hover`? | MHoverInfo \| null | Absent when there is nothing to describe at the cursor. |

Examples:

- A query parameter of the model: `{"docId":"d1","text":"Web.Contents(StorageContainerUrl)","position":{"offset":15}}`
- A library function, without a document: `{"text":"Table.RowCount(Source)","position":{"line":1,"column":3}}`

### `m.signatureHelp`

**M signature help.** The M function call around a cursor: library function, #date-style constructor, function step or function query, its parameters and the one the cursor is in; works on unparsed text.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` (optional) | string \| null | Resolve calls of this document's function queries (`d1`, …). |
| `text` | string | The M text: a query or a section document. |
| `position` | TextPositionIn | The cursor. |

Result:

| Field | Type | Description |
|---|---|---|
| `documentRevision`? | integer \| null | The document revision whose queries were used (with `docId`). |
| `signature`? | MSignatureOut \| null | Absent outside a call of a known function, or in a comment. |

Examples:

- The second argument of Table.AddColumn: `{"text":"Table.AddColumn(Source, ","position":{"offset":24}}`
- A function query of the model: `{"docId":"d1","text":"fnCleanKey(","position":{"line":1,"column":12}}`

### `m.complete`

**M completion.** The M names that fit at a cursor, best match first, with the text to insert: steps and parameters in scope, the model's queries, keywords, library names, or types after as.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` (optional) | string \| null | Suggest this document's queries, parameters and tables (`d1`, …). Without it only the text's own names, the library and keywords are suggested. |
| `text` | string | The M text: a query or a section document. |
| `position` | TextPositionIn | The cursor. |
| `maxItems` (optional) | integer | Most items returned, best first (default 100, at most 1000). |

Result:

| Field | Type | Description |
|---|---|---|
| `documentRevision`? | integer \| null | The document revision whose queries were used (with `docId`). |
| `start` | TextPositionOut | Start of the text a chosen item replaces (the name being typed, a whole `#"…"` inside one; the cursor when nothing is typed yet). |
| `end` | TextPositionOut | End (exclusive) of the replaced text. |
| `prefix` | string | The typed text the items match (`Sou`, `Changed` in `#"Changed`). |
| `items` | MCompletionItemOut[] | Best match first: the same name, then names that start with the prefix, then a word that does, then names that contain it; among equals the text's names, then the model's, then keywords and the library. Empty in a comment, text or number, where a step or field name is written, and in `[…]` field access. |
| `incomplete` | boolean | More items matched than `maxItems`. |

Examples:

- A query of the model: `{"docId":"d1","text":"let Source = Ord","position":{"offset":16}}`
- Library functions, without a document: `{"text":"Table.Sel","position":{"line":1,"column":10},"maxItems":10}`

### `m.format`

**Format M.** Lays out an M query or section within a line width, one let step per line, keeping comments and meaning (only whitespace changes); idempotent, nothing is evaluated.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `text` | string | The M text: a query (`let … in …`, any expression) or a section document (`section Section1; …`). |
| `maxWidth` (optional) | integer | Preferred maximum line length in characters (default 100, at most 10000). Only a single long token, comment or unbreakable run makes a line longer. |
| `indentWidth` (optional) | integer | Spaces per indentation level (default 4, at most 16), or the width a tab counts for with `useTabs`. |
| `useTabs` (optional) | boolean | Indent with tabs instead of spaces. |

Result:

| Field | Type | Description |
|---|---|---|
| `ok` | boolean | The text parses (else `text` is the input unchanged and `diagnostic` says why). |
| `text` | string | The formatted text: `\n` line breaks, no trailing line break. |
| `changed` | boolean | `text` differs from the input. |
| `diagnostic`? | MDiagnosticOut \| null | The syntax error when `ok` is false, with Power BI Desktop's message. |

Examples:

- A query: `{"text":"let Source = Csv.Document(File.Contents(\"orders.csv\"),[Delimiter=\",\"]), Rows = Table.RowCount(Source) in Rows"}`
- Narrow, two-space indentation: `{"text":"Table.SelectRows(Orders, each [Quantity] > 1 and [Channel] = \"Online\")","maxWidth":40,"indentWidth":2}`

### `query.list`

**List Power Query queries.** Lists all M-partitioned tables and named M expressions/parameters with their parsed let-steps.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |

Result:

| Field | Type | Description |
|---|---|---|
| `queries` | QueryEntryOut[] |  |
| `groups` | QueryGroupOut[] |  |

Examples:

- List queries: `{"docId":"d1"}`

### `query.create`

**Create Power Query expression.** Creates a new named M query or Power Query parameter as an undoable edit.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `name` | string |  |
| `mExpression` (optional) | string \| null |  |
| `isParameter` (optional) | boolean |  |
| `parameterType` (optional) | string \| null |  |
| `description` (optional) | string \| null |  |
| `queryGroup` (optional) | string \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `id` | integer |  |
| `name` | string |  |
| `revision` | integer |  |

Examples:

- Create blank query: `{"docId":"d1","name":"Query1"}`

### `query.update`

**Update Power Query M expression.** Updates a table's M partition or a named M expression/parameter as an undoable edit.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `name` | string |  |
| `mExpression` | string |  |
| `meta` (optional) | string \| null |  |
| `description` (optional) | string \| null |  |
| `queryGroup` (optional) | string \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `name` | string |  |
| `revision` | integer |  |

Examples:

- Update query: `{"docId":"d1","name":"Query1","mExpression":"42"}`

### `query.delete`

**Delete Power Query query.** Deletes a named M expression/parameter or M-partitioned table as an undoable edit.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `name` | string |  |

Result:

| Field | Type | Description |
|---|---|---|
| `name` | string |  |
| `revision` | integer |  |

Examples:

- Delete query: `{"docId":"d1","name":"Query1"}`

### `query.steps`

**Parse M query steps.** Parses an M expression into its top-level let-steps.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `mExpression` | string |  |

Result:

| Field | Type | Description |
|---|---|---|
| `steps` | QueryStepOut[] |  |

Examples:

- Parse steps: `{"mExpression":"let Source = 1 in Source"}`

### `query.preview`

**Preview M query or step.** Evaluates an M query (or an intermediate let-step) and returns preview rows, schema, and optional column quality/distribution profiles.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `mExpression` | string |  |
| `stepName` (optional) | string \| null |  |
| `maxRows` (optional) | integer \| null |  |
| `includeProfiles` (optional) | boolean |  |

Result:

| Field | Type | Description |
|---|---|---|
| `valueKind` | string |  |
| `columns` | QueryColumnOut[] |  |
| `rows` | any[][] |  |
| `totalRowsSeen` | integer |  |
| `truncated` | boolean |  |
| `profiles` | QueryColumnProfileOut[] |  |
| `scalarText`? | string \| null |  |
| `evaluatedM` | string |  |

Examples:

- Preview query: `{"docId":"d1","mExpression":"let Source = #table({\"a\"}, {{1}}) in Source"}`

### `query.applyTransform`

**Apply Power Query transform step.** Applies a structured Power Query transformation (promote headers, filter, sort, group, rename, replace, etc.) to an M expression.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `mExpression` | string |  |
| `transform` | any |  |

Result:

| Field | Type | Description |
|---|---|---|
| `mExpression` | string |  |
| `steps` | QueryStepOut[] |  |

Examples:

- Promote headers: `{"mExpression":"let Source = #table({\"a\"}, {{1}}) in Source","transform":{"kind":"promoteHeaders"}}`

### `query.enterData`

**Enter data into a new table.** Creates a new model table from inline grid data using Power BI Desktop's compressed Table.FromRows M pattern and loads it into the engine.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `tableName` | string |  |
| `columns` | EnterDataColumnParam[] |  |
| `rows` | any[][] |  |

Result:

| Field | Type | Description |
|---|---|---|
| `table` | string |  |
| `rows` | integer |  |
| `mExpression` | string |  |
| `revision` | integer |  |

Examples:

- Create inline table: `{"docId":"d1","tableName":"Regions","columns":[{"name":"Region","dataType":"text"}],"rows":[["North"]]}`

### `query.merge`

**Merge Power Query queries.** Generates Table.NestedJoin or Table.FuzzyNestedJoin across all 6 join kinds, in-place or as a new query.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `leftQuery` | string |  |
| `rightQuery` | string |  |
| `leftKeys` | string[] |  |
| `rightKeys` | string[] |  |
| `joinKind` | `"leftOuter"` \| `"rightOuter"` \| `"fullOuter"` \| `"inner"` \| `"leftAnti"` \| `"rightAnti"` |  |
| `newColumnName` (optional) | string \| null |  |
| `fuzzy` (optional) | QueryFuzzyMergeParam \| null |  |
| `asNewQuery` (optional) | string \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `revision` | integer |  |
| `queryName` | string |  |
| `stepName` | string |  |
| `mExpression` | string |  |

Examples:

- Merge Orders and Customers: `{"docId":"d1","leftQuery":"Orders","rightQuery":"Customers","leftKeys":["CustomerId"],"rightKeys":["Id"],"joinKind":"leftOuter"}`

### `query.append`

**Append Power Query queries.** Generates Table.Combine across two or more queries, in-place or as a new query.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `queries` | string[] |  |
| `asNewQuery` (optional) | string \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `revision` | integer |  |
| `queryName` | string |  |
| `stepName` | string |  |
| `mExpression` | string |  |

Examples:

- Append two queries: `{"docId":"d1","queries":["Sales2025","Sales2026"],"asNewQuery":"AllSales"}`

### `query.pivot`

**Pivot column in Power Query.** Appends a Table.Pivot step using the specified names, values, and aggregation function.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `query` | string |  |
| `namesColumn` | string |  |
| `valuesColumn` | string |  |
| `aggregation` | `"sum"` \| `"count"` \| `"min"` \| `"max"` \| `"avg"` \| `"median"` \| `"dontAggregate"` |  |
| `pivotValues` (optional) | string[] \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `revision` | integer |  |
| `stepName` | string |  |
| `mExpression` | string |  |

Examples:

- Pivot Metric by Value: `{"docId":"d1","query":"Sales","namesColumn":"Metric","valuesColumn":"Amount","aggregation":"sum"}`

### `query.unpivot`

**Unpivot columns in Power Query.** Appends a Table.Unpivot or Table.UnpivotOtherColumns step.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `query` | string |  |
| `mode` | `"selected"` \| `"other"` \| `"onlySelected"` |  |
| `columns` | string[] |  |
| `attributeName` (optional) | string \| null |  |
| `valueName` (optional) | string \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `revision` | integer |  |
| `stepName` | string |  |
| `mExpression` | string |  |

Examples:

- Unpivot other columns: `{"docId":"d1","query":"Sales","mode":"other","columns":["Region"],"attributeName":"Year","valueName":"Revenue"}`

### `query.addConditionalColumn`

**Add conditional column in Power Query.** Appends a Table.AddColumn step with an if/else if/else conditional expression.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `query` | string |  |
| `newColumnName` | string |  |
| `clauses` | ConditionalClauseParam[] |  |
| `elseValue` | string |  |
| `elseIsColumn` (optional) | boolean |  |

Result:

| Field | Type | Description |
|---|---|---|
| `revision` | integer |  |
| `stepName` | string |  |
| `mExpression` | string |  |

Examples:

- Add tier column: `{"docId":"d1","query":"Sales","newColumnName":"Tier","clauses":[{"column":"Amount","operator":"greaterThan","value":"100","output":"High"}],"elseValue":"Standard"}`

### `query.addIndexColumn`

**Add index column in Power Query.** Appends a Table.AddIndexColumn step with configurable start and increment.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `query` | string |  |
| `newColumnName` (optional) | string \| null |  |
| `start` (optional) | integer \| null |  |
| `increment` (optional) | integer \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `revision` | integer |  |
| `stepName` | string |  |
| `mExpression` | string |  |

Examples:

- Add 1-based index: `{"docId":"d1","query":"Sales","newColumnName":"RowId","start":1,"increment":1}`

### `query.columnFromExamples.infer`

**Infer Column from Examples.** Synthesizes an M row expression from user-provided row examples and evaluates it on preview rows.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `query` | string |  |
| `sourceColumns` (optional) | string[] \| null |  |
| `examples` | ColumnExampleParam[] |  |

Result:

| Field | Type | Description |
|---|---|---|
| `inferredMExpression` | string |  |
| `previewValues` | string \| null[] |  |
| `confidence` | number |  |

Examples:

- Infer uppercase initials: `{"docId":"d1","query":"Customers","examples":[{"rowIndex":0,"expected":"ADA"}]}`

### `query.duplicate`

**Duplicate Power Query query.** Creates a new query with an independent copy of the source query's M expression.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `sourceQuery` | string |  |
| `newName` | string |  |

Result:

| Field | Type | Description |
|---|---|---|
| `revision` | integer |  |
| `queryName` | string |  |

Examples:

- Duplicate query: `{"docId":"d1","sourceQuery":"Orders","newName":"OrdersCopy"}`

### `query.reference`

**Reference Power Query query.** Creates a new query whose Source step references the source query.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `sourceQuery` | string |  |
| `newName` | string |  |

Result:

| Field | Type | Description |
|---|---|---|
| `revision` | integer |  |
| `queryName` | string |  |

Examples:

- Reference query: `{"docId":"d1","sourceQuery":"Orders","newName":"OrdersSummary"}`

### `query.setProperties`

**Set Power Query properties.** Updates queryGroup, description, enableLoad (Table <-> NamedExpression), and includeInReportRefresh.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `query` | string |  |
| `queryGroup` (optional) | string \| null |  |
| `enableLoad` (optional) | boolean \| null |  |
| `includeInReportRefresh` (optional) | boolean \| null |  |
| `description` (optional) | string \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `revision` | integer |  |
| `queryName` | string |  |
| `targetKind` | string |  |
| `enableLoad` | boolean |  |
| `includeInReportRefresh` | boolean |  |

Examples:

- Disable load and set group: `{"docId":"d1","query":"Staging","enableLoad":false,"queryGroup":"Staging"}`

### `query.group.manage`

**Manage Power Query groups.** Creates, renames, or deletes a Power Query group folder.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `action` | `"create"` \| `"rename"` \| `"delete"` |  |
| `folder` | string |  |
| `newFolder` (optional) | string \| null |  |
| `description` (optional) | string \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `revision` | integer |  |
| `groups` | QueryGroupOut[] |  |

Examples:

- Create query group: `{"docId":"d1","action":"create","folder":"Staging"}`

### `query.dependencies`

**Compute Power Query dependency graph.** Returns the dependency graph across M tables, shared expressions, parameters, functions, and external data sources.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |

Result:

| Field | Type | Description |
|---|---|---|
| `nodes` | QueryDepNodeOut[] |  |
| `edges` | QueryDepEdgeOut[] |  |

Examples:

- Get query dependencies: `{"docId":"d1"}`

### `query.privacy.list`

**List data source privacy levels.** Lists detected data sources, their configured privacy levels, and the global Formula Firewall mode.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |

Result:

| Field | Type | Description |
|---|---|---|
| `revision` | integer |  |
| `globalMode` | string |  |
| `sources` | PrivacySourceOut[] |  |

Examples:

- List privacy settings: `{"docId":"d1"}`

### `query.privacy.set`

**Set data source privacy level.** Updates a data source's privacy level (none/public/organizational/private) or the global Formula Firewall mode.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `sourceKey` (optional) | string \| null |  |
| `level` (optional) | string \| null |  |
| `globalMode` (optional) | string \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `revision` | integer |  |
| `globalMode` | string |  |
| `sources` | PrivacySourceOut[] |  |

Examples:

- Set privacy level: `{"docId":"d1","sourceKey":"file:data/sales.csv","level":"organizational"}`

### `query.errors.list`

**List Power Query cell load errors.** Returns cell-level errors recorded as NULL during the last refresh.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `query` (optional) | string \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `tables` | TableLoadErrorsOut[] |  |

Examples:

- List all load errors: `{"docId":"d1"}`

### `query.closeAndApply`

**Close and apply Power Query changes.** Applies Power Query edits by refreshing loaded tables, or rolls back to snapshotRevision when applyChanges is false.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `applyChanges` | boolean |  |
| `snapshotRevision` (optional) | integer \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `revision` | integer |  |
| `refreshedTables` | string[] |  |
| `totalErrorRows` | integer |  |
| `errors` | CloseAndApplyTableErrorOut[] |  |

Examples:

- Apply and refresh: `{"docId":"d1","applyChanges":true}`

## TMDL

### `tmdl.diagnostics`

**Check TMDL.** What Microsoft's TMDL reader rejects in TMDL files: unknown keywords, wrong forms and values, levels, duplicates and unresolved references, with the closest name.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `files` | TmdlFileIn[] | The files to check: a whole `definition` folder (references between files are then resolved) or single files (only their own structure and values are checked). |

Result:

| Field | Type | Description |
|---|---|---|
| `ok` | boolean | No errors (warnings allowed). |
| `diagnostics` | TmdlDiagnosticOut[] | By file (in input order), then position; at most 1000. |

Examples:

- One table file: `{"files":[{"path":"tables/Stores.tmdl","text":"table Stores\n\tcolumn Region\n\t\tdataTyp: string\n"}]}`
- A model folder: `{"files":[{"path":"model.tmdl","text":"model Model\n\tculture: en-US\n"},{"path":"tables/Stores.tmdl","text":"table Stores\n\tcolumn Region\n\t\tdataType: string\n\t\tsortByColumn: Regions\n"}]}`

### `tmdl.complete`

**TMDL completion.** The TMDL keywords, values and object names that fit at a cursor, as Microsoft's TMDL reader accepts them there, best match first, with the text to insert.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `text` | string | The TMDL text being edited. |
| `position` | TextPositionIn | The cursor. |
| `path` (optional) | string \| null | The text's path relative to the `definition` folder; the file of `files` with this path is replaced by `text`. |
| `files` (optional) | TmdlFileIn[] | The other files of the model's `definition` folder: their tables, columns, measures and other objects are suggested where a reference names one, and their `database` sets the compatibility level. |
| `maxItems` (optional) | integer | Most items returned, best first (default 100, at most 1000). |

Result:

| Field | Type | Description |
|---|---|---|
| `start` | TextPositionOut | Start of the word a chosen item replaces (the cursor when nothing is typed yet). |
| `end` | TextPositionOut | End (exclusive) of the replaced word. |
| `prefix` | string | The typed text the items match. |
| `items` | TmdlCompletionItemOut[] | Best match first: the same word, then words that start with the prefix, then a word part that does, then words that contain it. Keywords are those of the object the line belongs to, accepted at the database's compatibility level, without properties already set or properties after a child object; after `keyword:` the values of its type; after a reference keyword the objects it may name. Empty inside expressions. |
| `incomplete` | boolean | More items matched than `maxItems`. |

Examples:

- The properties of a column: `{"text":"table Stores\n\tcolumn Region\n\t\tdata","position":{"line":3,"column":7}}`
- A column of another file: `{"text":"table Stores\n\tcolumn Region\n\t\tsortByColumn: ","position":{"line":3,"column":17},"path":"tables/Stores.tmdl","files":[{"path":"tables/Stores.tmdl","text":""},{"path":"tables/More.tmdl","text":"table Stores\n\tcolumn 'Region Order'\n"}]}`

### `tmdl.hover`

**TMDL hover.** Describes the TMDL word at a cursor: a keyword's forms, value and level, an enumeration value, or the object a reference names and where it is declared.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `text` | string | The TMDL text. |
| `position` | TextPositionIn | The cursor. |
| `path` (optional) | string \| null | The text's path relative to the `definition` folder; the file of `files` with this path is replaced by `text`. |
| `files` (optional) | TmdlFileIn[] | The other files of the model's `definition` folder, where referenced objects are declared. |

Result:

| Field | Type | Description |
|---|---|---|
| `hover`? | TmdlHoverInfo \| null | Absent when there is nothing to describe at the cursor. |

Examples:

- A property keyword: `{"text":"table Stores\n\tcolumn Region\n\t\tsummarizeBy: none\n","position":{"line":3,"column":5}}`
- A column of another file: `{"text":"relationship r1\n\tfromColumn: Orders.Store\n","position":{"line":2,"column":22},"files":[{"path":"tables/Orders.tmdl","text":"table Orders\n\tcolumn Store\n"}]}`

### `tmdl.format`

**Format TMDL.** Lays out a TMDL file as Power BI Desktop writes it: indentation, spacing, blank lines, expression blocks; only white space changes, checked by reading the result back.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `text` | string | One `.tmdl` file's text. |
| `indentWidth` (optional) | integer \| null | Indent with this many spaces per level (1 to 16); absent: with tabs, as Power BI Desktop does. |
| `lineEnding` (optional) | `"lf"` \| `"crlf"` \| null | The line ending of every line; absent: the text's first one (`lf` when it has none). |

Result:

| Field | Type | Description |
|---|---|---|
| `ok` | boolean | The text parses (else `text` is the input unchanged and `diagnostic` says why). |
| `text` | string | The formatted text; every line ends with a line ending. |
| `changed` | boolean | `text` differs from the input. |
| `diagnostic`? | TmdlDiagnosticOut \| null | The syntax error (`TMDL110`) when `ok` is false. |

Examples:

- A table file: `{"text":"table Stores\n  lineageTag:s1\n  column  Region\n    dataType :string\n  measure Count=COUNTROWS(Stores)\n"}`
- Two-space indentation, CRLF: `{"text":"table Stores\n\tcolumn Region\n\t\tdataType: string\n","indentWidth":2,"lineEnding":"crlf"}`

### `tmdl.apply`

**Apply TMDL scripts.** Parses edited TMDL scripts and atomically replaces the semantic model as a single undoable transaction.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `files` | TmdlFileIn[] | Modified TMDL files (relative paths like `tables/Orders.tmdl` or `model.tmdl`). Files not listed here are preserved from the current model. |
| `label` (optional) | string \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Apply an edited table script: `{"docId":"d1","files":[{"path":"tables/Stores.tmdl","text":"table Stores\n\tcolumn Region\n\t\tdataType: string\n"}]}`

## Render

### `render.page`

**Render a page.** Renders a report page to SVG or PNG (inline, base64 for PNG, or to outputPath) with per-visual status; loads the data on first use.

_long-running, agent-safe, writes files; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `report` (optional) | string \| null | Report (default: the first). |
| `page` (optional) | string \| null | Page: internal name, display name, 1-based index or a unique part of the display name (default: the active page). |
| `format` (optional) | `"svg"` \| `"png"` | `svg` (default) or `png`. |
| `scale` (optional) | number \| null | PNG pixels per page unit (default 1; greater than 0, at most 16). |
| `slicers` (optional) | SlicerParam[] | Slicer selections replacing the saved ones. |
| `outputPath` (optional) | string \| null | Write the output to this file instead of returning it inline. |
| `overwrite` (optional) | boolean | Replace an existing `outputPath`. |
| `layout` (optional) | `"desktop"` \| `"mobile"` | Layout mode: `desktop` (default) or `mobile` (9:16). |

Result:

| Field | Type | Description |
|---|---|---|
| `ok` | boolean | No visual failed and the data loaded. |
| `report` | string |  |
| `page` | RenderedPageInfo | The rendered page. |
| `visual`? | string \| null | The rendered visual (`render.visual`). |
| `format` | `"svg"` \| `"png"` | `svg` or `png`. |
| `svg`? | string \| null | The SVG document (inline SVG renders). |
| `pngBase64`? | string \| null | The PNG, base64 (inline PNG renders). |
| `outputPath`? | string \| null | The written file (with `outputPath`). |
| `bytes` | integer | Size of the SVG or PNG in bytes. |
| `pixelWidth`? | integer \| null | PNG size in pixels. |
| `pixelHeight`? | integer \| null |  |
| `summary` | VisualCounts | Visual counts of a render. |
| `visuals` | VisualStatusOut[] | Every visual of the page (or the one visual), in page order. |
| `slicers` | SlicerOut[] | Slicer selections applied. |
| `data`? | RefreshCounts \| null | What the data looked like (failed or never-loaded tables). |
| `durationMs` | integer | Query + render + encode wall time. |

Examples:

- Active page as SVG: `{"docId":"d1"}`
- A page as PNG with a slicer selection: `{"docId":"d1","report":"Overview","page":"1","format":"png","scale":1,"slicers":[{"field":"Region","values":["West"]}]}`
- To a file: `{"docId":"d1","report":"Stores","format":"png","scale":2,"outputPath":"target/tmp/stores.png","overwrite":true}`

### `render.visual`

**Render a visual.** Renders one visual of a page, cropped to its container, to SVG or PNG (with the page's filters, slicers and interactions).

_long-running, agent-safe, writes files; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `report` (optional) | string \| null | Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. |
| `page` (optional) | string \| null | Page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page. |
| `visual` | string | The visual's name (see `report.visuals`). |
| `format` (optional) | `"svg"` \| `"png"` | Output format. |
| `scale` (optional) | number \| null |  |
| `slicers` (optional) | SlicerParam[] |  |
| `outputPath` (optional) | string \| null |  |
| `overwrite` (optional) | boolean |  |

Result:

| Field | Type | Description |
|---|---|---|
| `ok` | boolean | No visual failed and the data loaded. |
| `report` | string |  |
| `page` | RenderedPageInfo | The rendered page. |
| `visual`? | string \| null | The rendered visual (`render.visual`). |
| `format` | `"svg"` \| `"png"` | `svg` or `png`. |
| `svg`? | string \| null | The SVG document (inline SVG renders). |
| `pngBase64`? | string \| null | The PNG, base64 (inline PNG renders). |
| `outputPath`? | string \| null | The written file (with `outputPath`). |
| `bytes` | integer | Size of the SVG or PNG in bytes. |
| `pixelWidth`? | integer \| null | PNG size in pixels. |
| `pixelHeight`? | integer \| null |  |
| `summary` | VisualCounts | Visual counts of a render. |
| `visuals` | VisualStatusOut[] | Every visual of the page (or the one visual), in page order. |
| `slicers` | SlicerOut[] | Slicer selections applied. |
| `data`? | RefreshCounts \| null | What the data looked like (failed or never-loaded tables). |
| `durationMs` | integer | Query + render + encode wall time. |

Examples:

- One visual as PNG: `{"docId":"d1","page":"1","visual":"f7a9c9413fef68532313","format":"png","scale":2}`

## Canvas

### `canvas.render`

**Render the canvas.** Renders a page with its current interaction state: SVG, hit regions, visuals, slicer/cross-filter selections and effective filters.

_mutates the document, long-running, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `report` (optional) | string \| null | Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. |
| `page` (optional) | string \| null | Page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page. |
| `viewport` (optional) | ViewportParam \| null | Fit the page into this viewport (kept for later renders). |

Result:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` | string | Report name. |
| `page` | string | Page internal name. |
| `pageDisplayName` | string |  |
| `generation` | integer | Render number of this page (increasing): drop older responses. |
| `documentRevision` | integer | The semantic document revision the report, the page and its data were read at (one revision, even while edits commit). |
| `svg` | string | The page as a standalone SVG document (deterministic; `data-hit` attributes on interactive groups). |
| `overlaySvg` | string \| null | Open slicer dropdown popups, drawn above the page; `null` when none is open. |
| `width` | number |  |
| `height` | number |  |
| `hitRegions` | HitRegionOut[] | Hit regions in paint order (hit-test from the end). |
| `overlayHitRegions` | HitRegionOut[] | Hit regions of the overlay (above every page region). |
| `visuals` | CanvasVisualOut[] | Every visual of the page (hidden ones included), in page order. |
| `interactions` | CanvasInteractionOut[] |  |
| `selections` | SelectionOut[] | Slicer selections and the cross-filter. |
| `effectiveFilters` | FilterSpecOut | Report + page filters + selections as a filter spec (what cards are evaluated in, ignoring per-visual interactions). |
| `isDefault` | boolean | The state equals the report's saved state. |
| `warnings` | string[] | Unreadable saved slicer selections. |
| `durationMs` | integer | Query + render wall time. |
| `focus`? | FocusOut \| null | The visual in focus mode (`canvas.focus`). |
| `spotlight`? | string \| null | The spotlighted visual (`canvas.setSpotlight`, bookmarks). |
| `paused` | boolean | Whether visual queries are paused on this report (`Optimize → Pause visuals`). |
| `optimizationPreset` | string | Active optimization preset (`interactivity`, `queryReduction`, `customize`). |

Examples:

- Active page: `{"docId":"d1"}`
- Fit a viewport: `{"docId":"d1","report":"Stores","viewport":{"width":1280,"height":720}}`

### `canvas.click`

**Click on the canvas.** Applies a click on a hit region (slicer item, data point, button, dropdown) and returns the re-rendered page and any button action.

_mutates the document, long-running, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `report` (optional) | string \| null | Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. |
| `page` (optional) | string \| null | Page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page. |
| `hitId` (optional) | string \| null | A hit id from the last render (`hitRegions[].id`); `null` clicks the empty canvas (clears the cross-filter, closes dropdowns). |
| `ctrl` (optional) | boolean | Ctrl (⌘) held: add to / remove from the selection. |
| `additive` (optional) | boolean | Alias for `ctrl` (`Ctrl+Click` / `Cmd+Click` multi-point additive selection). |
| `shift` (optional) | boolean |  |
| `editMode` (optional) | boolean | When `true`, plain clicks on action buttons select them for editing; only `Ctrl+Click` executes the button action (matching Power BI Desktop edit mode). |
| `renderUnchanged` (optional) | boolean | Return the page even when nothing changed (default `true`). |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean | The interaction or view state changed. |
| `page` | CanvasPageOut \| null | The re-rendered page (also when unchanged, unless `renderUnchanged` is `false`). |
| `action`? | CanvasAction \| null | What a clicked button asks the caller to do. |
| `selectedPoints`? | SelectedPointOut[] | Currently selected data points across visuals after the click. |

Examples:

- Select a slicer item: `{"docId":"d1","hitId":"9a5c3f0e1b|slicerItem|1"}`
- Ctrl+click a bar: `{"docId":"d1","page":"1","hitId":"1f2e3d|dataPoint|0|2","ctrl":true}`

### `canvas.scroll`

**Scroll a visual.** Scrolls a table, matrix or slicer list by a delta (clamped to its range) and returns the re-rendered page.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `report` (optional) | string \| null | Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. |
| `page` (optional) | string \| null | Page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page. |
| `visual` | string | The table, matrix or slicer to scroll. |
| `dx` (optional) | number | Horizontal delta in page units. |
| `dy` (optional) | number | Vertical delta in page units (positive scrolls down). |
| `renderUnchanged` (optional) | boolean | Return the page even when nothing changed (default `true`). |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean | The interaction or view state changed. |
| `page` | CanvasPageOut \| null | The re-rendered page (also when unchanged, unless `renderUnchanged` is `false`). |
| `action`? | CanvasAction \| null | What a clicked button asks the caller to do. |
| `selectedPoints`? | SelectedPointOut[] | Currently selected data points across visuals after the click. |

Examples:

- Scroll a table down: `{"docId":"d1","page":"1","visual":"a1b2c3","dy":200}`

### `canvas.setSlicer`

**Set a slicer.** Replaces a slicer's selection by value (no hit ids needed) and returns the re-rendered page.

_mutates the document, long-running, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `report` (optional) | string \| null | Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. |
| `page` (optional) | string \| null | Page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page. |
| `visual` (optional) | string \| null | The slicer's visual name… |
| `field` (optional) | string \| null | …or its field (display name, column, `Table[Column]`). |
| `values` (optional) | any[] | Values to select (`null` = BLANK); empty without `invert` selects all. |
| `invert` (optional) | boolean | Select everything except `values`. |

Result:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` | string | Report name. |
| `page` | string | Page internal name. |
| `pageDisplayName` | string |  |
| `generation` | integer | Render number of this page (increasing): drop older responses. |
| `documentRevision` | integer | The semantic document revision the report, the page and its data were read at (one revision, even while edits commit). |
| `svg` | string | The page as a standalone SVG document (deterministic; `data-hit` attributes on interactive groups). |
| `overlaySvg` | string \| null | Open slicer dropdown popups, drawn above the page; `null` when none is open. |
| `width` | number |  |
| `height` | number |  |
| `hitRegions` | HitRegionOut[] | Hit regions in paint order (hit-test from the end). |
| `overlayHitRegions` | HitRegionOut[] | Hit regions of the overlay (above every page region). |
| `visuals` | CanvasVisualOut[] | Every visual of the page (hidden ones included), in page order. |
| `interactions` | CanvasInteractionOut[] |  |
| `selections` | SelectionOut[] | Slicer selections and the cross-filter. |
| `effectiveFilters` | FilterSpecOut | Report + page filters + selections as a filter spec (what cards are evaluated in, ignoring per-visual interactions). |
| `isDefault` | boolean | The state equals the report's saved state. |
| `warnings` | string[] | Unreadable saved slicer selections. |
| `durationMs` | integer | Query + render wall time. |
| `focus`? | FocusOut \| null | The visual in focus mode (`canvas.focus`). |
| `spotlight`? | string \| null | The spotlighted visual (`canvas.setSpotlight`, bookmarks). |
| `paused` | boolean | Whether visual queries are paused on this report (`Optimize → Pause visuals`). |
| `optimizationPreset` | string | Active optimization preset (`interactivity`, `queryReduction`, `customize`). |

Examples:

- Only the West region: `{"docId":"d1","field":"Region","values":["West"]}`
- Clear a slicer: `{"docId":"d1","field":"Region","values":[]}`

### `canvas.setRange`

**Set a range slicer.** Filters a numeric or date range slicer to a lower and/or upper bound (a date includes the whole day) and returns the re-rendered page.

_mutates the document, long-running, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `report` (optional) | string \| null | Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. |
| `page` (optional) | string \| null | Page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page. |
| `visual` (optional) | string \| null | The slicer's visual name… |
| `field` (optional) | string \| null | …or its field (display name, column, `Table[Column]`). |
| `low` (optional) | RangeBound \| null | Lower bound (inclusive): a number, or for dates `YYYY-MM-DD` or an OADate day number. Absent: open. |
| `high` (optional) | RangeBound \| null | Upper bound (inclusive; a date includes the whole day). Absent: open. Both absent clear the slicer. |

Result:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` | string | Report name. |
| `page` | string | Page internal name. |
| `pageDisplayName` | string |  |
| `generation` | integer | Render number of this page (increasing): drop older responses. |
| `documentRevision` | integer | The semantic document revision the report, the page and its data were read at (one revision, even while edits commit). |
| `svg` | string | The page as a standalone SVG document (deterministic; `data-hit` attributes on interactive groups). |
| `overlaySvg` | string \| null | Open slicer dropdown popups, drawn above the page; `null` when none is open. |
| `width` | number |  |
| `height` | number |  |
| `hitRegions` | HitRegionOut[] | Hit regions in paint order (hit-test from the end). |
| `overlayHitRegions` | HitRegionOut[] | Hit regions of the overlay (above every page region). |
| `visuals` | CanvasVisualOut[] | Every visual of the page (hidden ones included), in page order. |
| `interactions` | CanvasInteractionOut[] |  |
| `selections` | SelectionOut[] | Slicer selections and the cross-filter. |
| `effectiveFilters` | FilterSpecOut | Report + page filters + selections as a filter spec (what cards are evaluated in, ignoring per-visual interactions). |
| `isDefault` | boolean | The state equals the report's saved state. |
| `warnings` | string[] | Unreadable saved slicer selections. |
| `durationMs` | integer | Query + render wall time. |
| `focus`? | FocusOut \| null | The visual in focus mode (`canvas.focus`). |
| `spotlight`? | string \| null | The spotlighted visual (`canvas.setSpotlight`, bookmarks). |
| `paused` | boolean | Whether visual queries are paused on this report (`Optimize → Pause visuals`). |
| `optimizationPreset` | string | Active optimization preset (`interactivity`, `queryReduction`, `customize`). |

Examples:

- Orders in the first quarter of 2025: `{"docId":"d1","field":"Date","low":"2025-01-01","high":"2025-03-31"}`
- Quantity of at least 5: `{"docId":"d1","field":"Quantity","low":5}`

### `canvas.setRelativeDate`

**Set a relative date slicer.** Filters a date slicer to a relative period ("Last 3 months", "This year", "Next 2 hours") of the session clock and returns the re-rendered page.

_mutates the document, long-running, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `report` (optional) | string \| null | Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. |
| `page` (optional) | string \| null | Page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page. |
| `visual` (optional) | string \| null | The slicer's visual name… |
| `field` (optional) | string \| null | …or its field (display name, column, `Table[Column]`). |
| `anchor` (optional) | `"last"` \| `"next"` \| `"this"` \| null | `last`, `next` or `this`; absent clears the slicer. |
| `duration` (optional) | integer | Number of periods (not for `this`). Default 1. |
| `period` (optional) | `"minutes"` \| `"hours"` \| `"days"` \| `"weeks"` \| `"calendarWeeks"` \| `"months"` \| `"calendarMonths"` \| `"years"` \| `"calendarYears"` | `minutes`, `hours`, `days`, `weeks`, `calendarWeeks`, `months`, `calendarMonths`, `years` or `calendarYears`. Default `days`. |
| `includeToday` (optional) | boolean | Count today as one of the days (non-calendar date periods). Default `true`. |

Result:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` | string | Report name. |
| `page` | string | Page internal name. |
| `pageDisplayName` | string |  |
| `generation` | integer | Render number of this page (increasing): drop older responses. |
| `documentRevision` | integer | The semantic document revision the report, the page and its data were read at (one revision, even while edits commit). |
| `svg` | string | The page as a standalone SVG document (deterministic; `data-hit` attributes on interactive groups). |
| `overlaySvg` | string \| null | Open slicer dropdown popups, drawn above the page; `null` when none is open. |
| `width` | number |  |
| `height` | number |  |
| `hitRegions` | HitRegionOut[] | Hit regions in paint order (hit-test from the end). |
| `overlayHitRegions` | HitRegionOut[] | Hit regions of the overlay (above every page region). |
| `visuals` | CanvasVisualOut[] | Every visual of the page (hidden ones included), in page order. |
| `interactions` | CanvasInteractionOut[] |  |
| `selections` | SelectionOut[] | Slicer selections and the cross-filter. |
| `effectiveFilters` | FilterSpecOut | Report + page filters + selections as a filter spec (what cards are evaluated in, ignoring per-visual interactions). |
| `isDefault` | boolean | The state equals the report's saved state. |
| `warnings` | string[] | Unreadable saved slicer selections. |
| `durationMs` | integer | Query + render wall time. |
| `focus`? | FocusOut \| null | The visual in focus mode (`canvas.focus`). |
| `spotlight`? | string \| null | The spotlighted visual (`canvas.setSpotlight`, bookmarks). |
| `paused` | boolean | Whether visual queries are paused on this report (`Optimize → Pause visuals`). |
| `optimizationPreset` | string | Active optimization preset (`interactivity`, `queryReduction`, `customize`). |

Examples:

- The last 3 calendar months: `{"docId":"d1","field":"Date","anchor":"last","duration":3,"period":"calendarMonths"}`
- Clear a relative slicer: `{"docId":"d1","field":"Date"}`

### `canvas.focus`

**Focus mode.** Shows one visual filling the page (focus mode), optionally with its data as a table below it; without a visual goes back to the report.

_mutates the document, long-running, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `report` (optional) | string \| null | Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. |
| `page` (optional) | string \| null | Page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page. |
| `visual` (optional) | string \| null | The visual to show in focus mode; absent: back to the report. |
| `showAsTable` (optional) | boolean | Also show the visual's data as a table below it ("Show as a table"). |

Result:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` | string | Report name. |
| `page` | string | Page internal name. |
| `pageDisplayName` | string |  |
| `generation` | integer | Render number of this page (increasing): drop older responses. |
| `documentRevision` | integer | The semantic document revision the report, the page and its data were read at (one revision, even while edits commit). |
| `svg` | string | The page as a standalone SVG document (deterministic; `data-hit` attributes on interactive groups). |
| `overlaySvg` | string \| null | Open slicer dropdown popups, drawn above the page; `null` when none is open. |
| `width` | number |  |
| `height` | number |  |
| `hitRegions` | HitRegionOut[] | Hit regions in paint order (hit-test from the end). |
| `overlayHitRegions` | HitRegionOut[] | Hit regions of the overlay (above every page region). |
| `visuals` | CanvasVisualOut[] | Every visual of the page (hidden ones included), in page order. |
| `interactions` | CanvasInteractionOut[] |  |
| `selections` | SelectionOut[] | Slicer selections and the cross-filter. |
| `effectiveFilters` | FilterSpecOut | Report + page filters + selections as a filter spec (what cards are evaluated in, ignoring per-visual interactions). |
| `isDefault` | boolean | The state equals the report's saved state. |
| `warnings` | string[] | Unreadable saved slicer selections. |
| `durationMs` | integer | Query + render wall time. |
| `focus`? | FocusOut \| null | The visual in focus mode (`canvas.focus`). |
| `spotlight`? | string \| null | The spotlighted visual (`canvas.setSpotlight`, bookmarks). |
| `paused` | boolean | Whether visual queries are paused on this report (`Optimize → Pause visuals`). |
| `optimizationPreset` | string | Active optimization preset (`interactivity`, `queryReduction`, `customize`). |

Examples:

- Focus on a visual: `{"docId":"d1","visual":"9a5c3f0e1b"}`
- Back to the report: `{"docId":"d1"}`

### `canvas.showAsTable`

**Show as a table.** Shows a visual with its data as a table below it, filling the page (focus mode); without a visual goes back to the report.

_mutates the document, long-running, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `report` (optional) | string \| null | Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. |
| `page` (optional) | string \| null | Page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page. |
| `visual` (optional) | string \| null | The visual's name; absent: ends the mode. |

Result:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` | string | Report name. |
| `page` | string | Page internal name. |
| `pageDisplayName` | string |  |
| `generation` | integer | Render number of this page (increasing): drop older responses. |
| `documentRevision` | integer | The semantic document revision the report, the page and its data were read at (one revision, even while edits commit). |
| `svg` | string | The page as a standalone SVG document (deterministic; `data-hit` attributes on interactive groups). |
| `overlaySvg` | string \| null | Open slicer dropdown popups, drawn above the page; `null` when none is open. |
| `width` | number |  |
| `height` | number |  |
| `hitRegions` | HitRegionOut[] | Hit regions in paint order (hit-test from the end). |
| `overlayHitRegions` | HitRegionOut[] | Hit regions of the overlay (above every page region). |
| `visuals` | CanvasVisualOut[] | Every visual of the page (hidden ones included), in page order. |
| `interactions` | CanvasInteractionOut[] |  |
| `selections` | SelectionOut[] | Slicer selections and the cross-filter. |
| `effectiveFilters` | FilterSpecOut | Report + page filters + selections as a filter spec (what cards are evaluated in, ignoring per-visual interactions). |
| `isDefault` | boolean | The state equals the report's saved state. |
| `warnings` | string[] | Unreadable saved slicer selections. |
| `durationMs` | integer | Query + render wall time. |
| `focus`? | FocusOut \| null | The visual in focus mode (`canvas.focus`). |
| `spotlight`? | string \| null | The spotlighted visual (`canvas.setSpotlight`, bookmarks). |
| `paused` | boolean | Whether visual queries are paused on this report (`Optimize → Pause visuals`). |
| `optimizationPreset` | string | Active optimization preset (`interactivity`, `queryReduction`, `customize`). |

Examples:

- A chart's data as a table: `{"docId":"d1","visual":"9a5c3f0e1b"}`

### `canvas.setSpotlight`

**Spotlight.** Spotlights a visual (the other visuals fade); without a visual ends the spotlight.

_mutates the document, long-running, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `report` (optional) | string \| null | Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. |
| `page` (optional) | string \| null | Page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page. |
| `visual` (optional) | string \| null | The visual's name; absent: ends the mode. |

Result:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` | string | Report name. |
| `page` | string | Page internal name. |
| `pageDisplayName` | string |  |
| `generation` | integer | Render number of this page (increasing): drop older responses. |
| `documentRevision` | integer | The semantic document revision the report, the page and its data were read at (one revision, even while edits commit). |
| `svg` | string | The page as a standalone SVG document (deterministic; `data-hit` attributes on interactive groups). |
| `overlaySvg` | string \| null | Open slicer dropdown popups, drawn above the page; `null` when none is open. |
| `width` | number |  |
| `height` | number |  |
| `hitRegions` | HitRegionOut[] | Hit regions in paint order (hit-test from the end). |
| `overlayHitRegions` | HitRegionOut[] | Hit regions of the overlay (above every page region). |
| `visuals` | CanvasVisualOut[] | Every visual of the page (hidden ones included), in page order. |
| `interactions` | CanvasInteractionOut[] |  |
| `selections` | SelectionOut[] | Slicer selections and the cross-filter. |
| `effectiveFilters` | FilterSpecOut | Report + page filters + selections as a filter spec (what cards are evaluated in, ignoring per-visual interactions). |
| `isDefault` | boolean | The state equals the report's saved state. |
| `warnings` | string[] | Unreadable saved slicer selections. |
| `durationMs` | integer | Query + render wall time. |
| `focus`? | FocusOut \| null | The visual in focus mode (`canvas.focus`). |
| `spotlight`? | string \| null | The spotlighted visual (`canvas.setSpotlight`, bookmarks). |
| `paused` | boolean | Whether visual queries are paused on this report (`Optimize → Pause visuals`). |
| `optimizationPreset` | string | Active optimization preset (`interactivity`, `queryReduction`, `customize`). |

Examples:

- Spotlight a visual: `{"docId":"d1","visual":"9a5c3f0e1b"}`
- End the spotlight: `{"docId":"d1"}`

### `canvas.sortVisual`

**Sort a visual.** Sorts a visual by one of its fields (the header's "Sort axis"), changes the sort direction or restores the saved sort.

_mutates the document, long-running, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `report` (optional) | string \| null | Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. |
| `page` (optional) | string \| null | Page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page. |
| `visual` | string | The visual's name. |
| `field` (optional) | string \| null | Field to sort by: `queryRef`, display name or `Table[Column]`; absent: `direction` applies to the current sort, or (without `direction`) the saved sort returns. |
| `direction` (optional) | `"ascending"` \| `"descending"` \| null | Default: descending for values, ascending for categories. |

Result:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` | string | Report name. |
| `page` | string | Page internal name. |
| `pageDisplayName` | string |  |
| `generation` | integer | Render number of this page (increasing): drop older responses. |
| `documentRevision` | integer | The semantic document revision the report, the page and its data were read at (one revision, even while edits commit). |
| `svg` | string | The page as a standalone SVG document (deterministic; `data-hit` attributes on interactive groups). |
| `overlaySvg` | string \| null | Open slicer dropdown popups, drawn above the page; `null` when none is open. |
| `width` | number |  |
| `height` | number |  |
| `hitRegions` | HitRegionOut[] | Hit regions in paint order (hit-test from the end). |
| `overlayHitRegions` | HitRegionOut[] | Hit regions of the overlay (above every page region). |
| `visuals` | CanvasVisualOut[] | Every visual of the page (hidden ones included), in page order. |
| `interactions` | CanvasInteractionOut[] |  |
| `selections` | SelectionOut[] | Slicer selections and the cross-filter. |
| `effectiveFilters` | FilterSpecOut | Report + page filters + selections as a filter spec (what cards are evaluated in, ignoring per-visual interactions). |
| `isDefault` | boolean | The state equals the report's saved state. |
| `warnings` | string[] | Unreadable saved slicer selections. |
| `durationMs` | integer | Query + render wall time. |
| `focus`? | FocusOut \| null | The visual in focus mode (`canvas.focus`). |
| `spotlight`? | string \| null | The spotlighted visual (`canvas.setSpotlight`, bookmarks). |
| `paused` | boolean | Whether visual queries are paused on this report (`Optimize → Pause visuals`). |
| `optimizationPreset` | string | Active optimization preset (`interactivity`, `queryReduction`, `customize`). |

Examples:

- Sort by a measure: `{"docId":"d1","visual":"9a5c3f0e1b","field":"Sales.Total Sales"}`
- Ascending: `{"docId":"d1","visual":"9a5c3f0e1b","direction":"ascending"}`

### `canvas.clearSelections`

**Clear selections.** Clears a slicer's selection ("Clear selections") or the page's cross-filter, and returns the re-rendered page.

_mutates the document, long-running, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `report` (optional) | string \| null | Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. |
| `page` (optional) | string \| null | Page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page. |
| `visual` (optional) | string \| null | A slicer (clears its selection) or the cross-filter source; absent: clears the cross-filter and closes the dropdowns. |

Result:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` | string | Report name. |
| `page` | string | Page internal name. |
| `pageDisplayName` | string |  |
| `generation` | integer | Render number of this page (increasing): drop older responses. |
| `documentRevision` | integer | The semantic document revision the report, the page and its data were read at (one revision, even while edits commit). |
| `svg` | string | The page as a standalone SVG document (deterministic; `data-hit` attributes on interactive groups). |
| `overlaySvg` | string \| null | Open slicer dropdown popups, drawn above the page; `null` when none is open. |
| `width` | number |  |
| `height` | number |  |
| `hitRegions` | HitRegionOut[] | Hit regions in paint order (hit-test from the end). |
| `overlayHitRegions` | HitRegionOut[] | Hit regions of the overlay (above every page region). |
| `visuals` | CanvasVisualOut[] | Every visual of the page (hidden ones included), in page order. |
| `interactions` | CanvasInteractionOut[] |  |
| `selections` | SelectionOut[] | Slicer selections and the cross-filter. |
| `effectiveFilters` | FilterSpecOut | Report + page filters + selections as a filter spec (what cards are evaluated in, ignoring per-visual interactions). |
| `isDefault` | boolean | The state equals the report's saved state. |
| `warnings` | string[] | Unreadable saved slicer selections. |
| `durationMs` | integer | Query + render wall time. |
| `focus`? | FocusOut \| null | The visual in focus mode (`canvas.focus`). |
| `spotlight`? | string \| null | The spotlighted visual (`canvas.setSpotlight`, bookmarks). |
| `paused` | boolean | Whether visual queries are paused on this report (`Optimize → Pause visuals`). |
| `optimizationPreset` | string | Active optimization preset (`interactivity`, `queryReduction`, `customize`). |

Examples:

- Clear the cross-filter: `{"docId":"d1"}`
- Clear one slicer: `{"docId":"d1","visual":"9a5c3f0e1b"}`

### `canvas.applySlicers`

**Apply slicers.** Applies pending slicer selections (made while the page has an "Apply all slicers" button or the report adds an Apply button to slicers), and returns the re-rendered page.

_mutates the document, long-running, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `report` (optional) | string \| null | Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. |
| `page` (optional) | string \| null | Page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page. |
| `visual` (optional) | string \| null | The slicer whose pending selection to apply (its Apply button); absent: every slicer of the page ("Apply all slicers"). |

Result:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` | string | Report name. |
| `page` | string | Page internal name. |
| `pageDisplayName` | string |  |
| `generation` | integer | Render number of this page (increasing): drop older responses. |
| `documentRevision` | integer | The semantic document revision the report, the page and its data were read at (one revision, even while edits commit). |
| `svg` | string | The page as a standalone SVG document (deterministic; `data-hit` attributes on interactive groups). |
| `overlaySvg` | string \| null | Open slicer dropdown popups, drawn above the page; `null` when none is open. |
| `width` | number |  |
| `height` | number |  |
| `hitRegions` | HitRegionOut[] | Hit regions in paint order (hit-test from the end). |
| `overlayHitRegions` | HitRegionOut[] | Hit regions of the overlay (above every page region). |
| `visuals` | CanvasVisualOut[] | Every visual of the page (hidden ones included), in page order. |
| `interactions` | CanvasInteractionOut[] |  |
| `selections` | SelectionOut[] | Slicer selections and the cross-filter. |
| `effectiveFilters` | FilterSpecOut | Report + page filters + selections as a filter spec (what cards are evaluated in, ignoring per-visual interactions). |
| `isDefault` | boolean | The state equals the report's saved state. |
| `warnings` | string[] | Unreadable saved slicer selections. |
| `durationMs` | integer | Query + render wall time. |
| `focus`? | FocusOut \| null | The visual in focus mode (`canvas.focus`). |
| `spotlight`? | string \| null | The spotlighted visual (`canvas.setSpotlight`, bookmarks). |
| `paused` | boolean | Whether visual queries are paused on this report (`Optimize → Pause visuals`). |
| `optimizationPreset` | string | Active optimization preset (`interactivity`, `queryReduction`, `customize`). |

Examples:

- Apply every pending slicer: `{"docId":"d1"}`
- Apply one slicer: `{"docId":"d1","visual":"9a5c3f0e1b"}`

### `canvas.setSlicerSearch`

**Search a slicer.** Filters a slicer's list (or open dropdown) by a search text and returns the re-rendered page.

_mutates the document, long-running, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `report` (optional) | string \| null | Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. |
| `page` (optional) | string \| null | Page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page. |
| `visual` | string | The slicer. |
| `text` | string | Search text (at most 256 characters; empty clears it). |

Result:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` | string | Report name. |
| `page` | string | Page internal name. |
| `pageDisplayName` | string |  |
| `generation` | integer | Render number of this page (increasing): drop older responses. |
| `documentRevision` | integer | The semantic document revision the report, the page and its data were read at (one revision, even while edits commit). |
| `svg` | string | The page as a standalone SVG document (deterministic; `data-hit` attributes on interactive groups). |
| `overlaySvg` | string \| null | Open slicer dropdown popups, drawn above the page; `null` when none is open. |
| `width` | number |  |
| `height` | number |  |
| `hitRegions` | HitRegionOut[] | Hit regions in paint order (hit-test from the end). |
| `overlayHitRegions` | HitRegionOut[] | Hit regions of the overlay (above every page region). |
| `visuals` | CanvasVisualOut[] | Every visual of the page (hidden ones included), in page order. |
| `interactions` | CanvasInteractionOut[] |  |
| `selections` | SelectionOut[] | Slicer selections and the cross-filter. |
| `effectiveFilters` | FilterSpecOut | Report + page filters + selections as a filter spec (what cards are evaluated in, ignoring per-visual interactions). |
| `isDefault` | boolean | The state equals the report's saved state. |
| `warnings` | string[] | Unreadable saved slicer selections. |
| `durationMs` | integer | Query + render wall time. |
| `focus`? | FocusOut \| null | The visual in focus mode (`canvas.focus`). |
| `spotlight`? | string \| null | The spotlighted visual (`canvas.setSpotlight`, bookmarks). |
| `paused` | boolean | Whether visual queries are paused on this report (`Optimize → Pause visuals`). |
| `optimizationPreset` | string | Active optimization preset (`interactivity`, `queryReduction`, `customize`). |

Examples:

- Search: `{"docId":"d1","visual":"9a5c3f0e1b","text":"crit"}`

### `canvas.toggleMatrixRow`

**Expand/collapse a matrix row.** Expands or collapses the matrix row of a cell hit and returns the re-rendered page.

_mutates the document, long-running, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `report` (optional) | string \| null | Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. |
| `page` (optional) | string \| null | Page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page. |
| `hitId` | string | A hit id from the last render. |

Result:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` | string | Report name. |
| `page` | string | Page internal name. |
| `pageDisplayName` | string |  |
| `generation` | integer | Render number of this page (increasing): drop older responses. |
| `documentRevision` | integer | The semantic document revision the report, the page and its data were read at (one revision, even while edits commit). |
| `svg` | string | The page as a standalone SVG document (deterministic; `data-hit` attributes on interactive groups). |
| `overlaySvg` | string \| null | Open slicer dropdown popups, drawn above the page; `null` when none is open. |
| `width` | number |  |
| `height` | number |  |
| `hitRegions` | HitRegionOut[] | Hit regions in paint order (hit-test from the end). |
| `overlayHitRegions` | HitRegionOut[] | Hit regions of the overlay (above every page region). |
| `visuals` | CanvasVisualOut[] | Every visual of the page (hidden ones included), in page order. |
| `interactions` | CanvasInteractionOut[] |  |
| `selections` | SelectionOut[] | Slicer selections and the cross-filter. |
| `effectiveFilters` | FilterSpecOut | Report + page filters + selections as a filter spec (what cards are evaluated in, ignoring per-visual interactions). |
| `isDefault` | boolean | The state equals the report's saved state. |
| `warnings` | string[] | Unreadable saved slicer selections. |
| `durationMs` | integer | Query + render wall time. |
| `focus`? | FocusOut \| null | The visual in focus mode (`canvas.focus`). |
| `spotlight`? | string \| null | The spotlighted visual (`canvas.setSpotlight`, bookmarks). |
| `paused` | boolean | Whether visual queries are paused on this report (`Optimize → Pause visuals`). |
| `optimizationPreset` | string | Active optimization preset (`interactivity`, `queryReduction`, `customize`). |

Examples:

- Toggle a row: `{"docId":"d1","hitId":"4e5f6a|dataPoint|0|3"}`

### `canvas.closePopups`

**Close dropdowns.** Closes the open slicer dropdowns of a page.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `report` (optional) | string \| null | Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. |
| `page` (optional) | string \| null | Page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page. |
| `renderUnchanged` (optional) | boolean | Return the page even when nothing changed (default `true`). |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean | The interaction or view state changed. |
| `page` | CanvasPageOut \| null | The re-rendered page (also when unchanged, unless `renderUnchanged` is `false`). |
| `action`? | CanvasAction \| null | What a clicked button asks the caller to do. |
| `selectedPoints`? | SelectedPointOut[] | Currently selected data points across visuals after the click. |

Examples:

- Close: `{"docId":"d1","renderUnchanged":false}`

### `canvas.reset`

**Reset to default.** Back to the report's saved slicer selections, no cross-filter, scroll and dropdowns reset; returns the re-rendered page.

_mutates the document, long-running, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `report` (optional) | string \| null | Report (default: the first). |
| `page` (optional) | string \| null | Page (default: the active page). |

Result:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` | string | Report name. |
| `page` | string | Page internal name. |
| `pageDisplayName` | string |  |
| `generation` | integer | Render number of this page (increasing): drop older responses. |
| `documentRevision` | integer | The semantic document revision the report, the page and its data were read at (one revision, even while edits commit). |
| `svg` | string | The page as a standalone SVG document (deterministic; `data-hit` attributes on interactive groups). |
| `overlaySvg` | string \| null | Open slicer dropdown popups, drawn above the page; `null` when none is open. |
| `width` | number |  |
| `height` | number |  |
| `hitRegions` | HitRegionOut[] | Hit regions in paint order (hit-test from the end). |
| `overlayHitRegions` | HitRegionOut[] | Hit regions of the overlay (above every page region). |
| `visuals` | CanvasVisualOut[] | Every visual of the page (hidden ones included), in page order. |
| `interactions` | CanvasInteractionOut[] |  |
| `selections` | SelectionOut[] | Slicer selections and the cross-filter. |
| `effectiveFilters` | FilterSpecOut | Report + page filters + selections as a filter spec (what cards are evaluated in, ignoring per-visual interactions). |
| `isDefault` | boolean | The state equals the report's saved state. |
| `warnings` | string[] | Unreadable saved slicer selections. |
| `durationMs` | integer | Query + render wall time. |
| `focus`? | FocusOut \| null | The visual in focus mode (`canvas.focus`). |
| `spotlight`? | string \| null | The spotlighted visual (`canvas.setSpotlight`, bookmarks). |
| `paused` | boolean | Whether visual queries are paused on this report (`Optimize → Pause visuals`). |
| `optimizationPreset` | string | Active optimization preset (`interactivity`, `queryReduction`, `customize`). |

Examples:

- Reset the active page: `{"docId":"d1"}`

### `canvas.applyBookmark`

**Apply a bookmark.** Applies a report bookmark to the canvas (page, slicers, filters, visibility, sort, drill and spotlight; all or only its target visuals) and renders the page it shows; lists the parts not applied yet.

_mutates the document, long-running, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `report` (optional) | string \| null | Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. |
| `bookmark` | string | Bookmark: internal name, else display name (case-insensitive); see `report.bookmarks`. |
| `page` (optional) | string \| null | The page shown now, rendered when the bookmark does not change the page (internal name, display name, 1-based index or a unique part). Default: the active page. |

Result:

| Field | Type | Description |
|---|---|---|
| `bookmark` | string | Internal name of the bookmark. |
| `displayName` | string |  |
| `navigated` | boolean | The bookmark shows another page than `page` (`rendered.page`). |
| `changedPages` | string[] | Pages whose slicer or cross-filter state the bookmark changed (internal names). |
| `notApplied` | string[] | Parts of the bookmark DashCraft does not apply yet (Top N filter changes, focus mode, matrix expansion, cross-highlights, formatting, …). |
| `rendered` | CanvasPageOut | The page the bookmark shows (else `page`), rendered. |

Examples:

- By display name: `{"docId":"d1","report":"Stores","bookmark":"West region"}`
- Keep the current page: `{"docId":"d1","report":"Stores","bookmark":"831d0f1adb1c9f2ed1d0","page":"Store Performance"}`

### `canvas.tooltip`

**Data point tooltip.** The hover tooltip (category, series, values) of a data point hit, from the last render.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `report` (optional) | string \| null | Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. |
| `page` (optional) | string \| null | Page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page. |
| `hitId` | string | A hit id from the last render. |

Result:

| Field | Type | Description |
|---|---|---|
| `lines` | TooltipLineOut[] | Label/value lines; empty when the hit has no tooltip. |

Examples:

- A bar's tooltip: `{"docId":"d1","hitId":"1f2e3d|dataPoint|0|2"}`

### `canvas.tooltipPage`

**Report-page tooltip.** Renders the report-page tooltip of a data point hit, filtered by the point and the page's filters and slicers.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `report` (optional) | string \| null | Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. |
| `page` (optional) | string \| null | Page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page. |
| `hitId` | string | A hit id from the last render. |

Result:

| Field | Type | Description |
|---|---|---|
| `tooltip`? | TooltipPageOut \| null | The rendered report-page tooltip; absent when the visual shows none for this hit. |

Examples:

- Hover a column: `{"docId":"d1","report":"Stores","page":"Store Performance","hitId":"1f2e3d|dataPoint|0|2"}`

### `canvas.contextMenu`

**Data point context menu.** What a data point's context menu can copy ("Copy value", "Copy selection"), from the last render.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `report` (optional) | string \| null | Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. |
| `page` (optional) | string \| null | Page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page. |
| `hitId` | string | A hit id from the last render. |

Result:

| Field | Type | Description |
|---|---|---|
| `visual` | string | The visual (a data table's source visual). |
| `copyValue`? | string \| null | "Copy value": the value under the pointer. |
| `copySelection`? | string \| null | "Copy selection": the point's fields and values as tab-separated header and value rows. |

Examples:

- A table cell: `{"docId":"d1","hitId":"1f2e3d|dataPoint|1|4"}`

### `canvas.drill`

**Drill down or up.** Drills a visual with several axis (or matrix row) fields: down on a data point, up, to the next level or expanded one level; returns the re-rendered page.

_mutates the document, long-running, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `report` (optional) | string \| null | Report (default: the first). |
| `page` (optional) | string \| null | Page (default: the active page). |
| `visual` (optional) | string \| null | Visual: internal name or title (default: the visual of `hitId`). |
| `action` | `"down"` \| `"up"` \| `"next"` \| `"expand"` | What `canvas.drill` does. |
| `hitId` (optional) | string \| null | A data point hit id from the last render (required for `down`). |

Result:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` | string | Report name. |
| `page` | string | Page internal name. |
| `pageDisplayName` | string |  |
| `generation` | integer | Render number of this page (increasing): drop older responses. |
| `documentRevision` | integer | The semantic document revision the report, the page and its data were read at (one revision, even while edits commit). |
| `svg` | string | The page as a standalone SVG document (deterministic; `data-hit` attributes on interactive groups). |
| `overlaySvg` | string \| null | Open slicer dropdown popups, drawn above the page; `null` when none is open. |
| `width` | number |  |
| `height` | number |  |
| `hitRegions` | HitRegionOut[] | Hit regions in paint order (hit-test from the end). |
| `overlayHitRegions` | HitRegionOut[] | Hit regions of the overlay (above every page region). |
| `visuals` | CanvasVisualOut[] | Every visual of the page (hidden ones included), in page order. |
| `interactions` | CanvasInteractionOut[] |  |
| `selections` | SelectionOut[] | Slicer selections and the cross-filter. |
| `effectiveFilters` | FilterSpecOut | Report + page filters + selections as a filter spec (what cards are evaluated in, ignoring per-visual interactions). |
| `isDefault` | boolean | The state equals the report's saved state. |
| `warnings` | string[] | Unreadable saved slicer selections. |
| `durationMs` | integer | Query + render wall time. |
| `focus`? | FocusOut \| null | The visual in focus mode (`canvas.focus`). |
| `spotlight`? | string \| null | The spotlighted visual (`canvas.setSpotlight`, bookmarks). |
| `paused` | boolean | Whether visual queries are paused on this report (`Optimize → Pause visuals`). |
| `optimizationPreset` | string | Active optimization preset (`interactivity`, `queryReduction`, `customize`). |

Examples:

- Drill down on a column: `{"docId":"d1","action":"down","hitId":"1f2e3d|dataPoint|0|2"}`
- Drill up: `{"docId":"d1","visual":"1f2e3d","action":"up"}`

### `canvas.drillthroughTargets`

**Drillthrough targets.** The drillthrough pages a data point hit can drill through to (the "Drill through" menu).

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `report` (optional) | string \| null | Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. |
| `page` (optional) | string \| null | Page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page. |
| `hitId` | string | A hit id from the last render. |

Result:

| Field | Type | Description |
|---|---|---|
| `targets` | DrillthroughTargetOut[] | Pages whose drillthrough fields the data point all has, in page order; empty for other hits. |

Examples:

- A bar's drillthrough pages: `{"docId":"d1","hitId":"1f2e3d|dataPoint|0|2"}`

### `canvas.drillthrough`

**Drill through.** Drills through from a data point (or the page's selection) to a drillthrough page (also of another report): filters it on the point's values, keeps the source's filters if set and renders it.

_mutates the document, long-running, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `report` (optional) | string \| null | Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. |
| `page` (optional) | string \| null | The source page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page. |
| `hitId` (optional) | string \| null | A data point hit id from the last render of the source page. Default: the page's selected data points. |
| `target` | string | The drillthrough page (see `canvas.drillthroughTargets`). |
| `targetReport` (optional) | string \| null | The report of the drillthrough page, for a cross-report drillthrough (`report` of the target). Default: the source's report. |

Result:

| Field | Type | Description |
|---|---|---|
| `page` | string | Internal name of the drillthrough page. |
| `displayName` | string |  |
| `report`? | string \| null | The report of the drillthrough page, when it is another report. |
| `notApplied` | string[] | Parts of the source's filter context not kept (Top N filters, …). |
| `rendered` | CanvasPageOut | The drillthrough page, filtered and rendered. |

Examples:

- From a bar: `{"docId":"d1","hitId":"1f2e3d|dataPoint|0|2","target":"Store details"}`
- From the selection: `{"docId":"d1","page":"Overview","target":"Store details"}`
- To another report: `{"docId":"d1","report":"Overview","hitId":"1f2e3d|dataPoint|0|2","target":"Store Detail","targetReport":"Stores"}`

### `canvas.state`

**Canvas state.** The page's current interaction state (slicer selections, cross-filter) and view state, as JSON.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `report` (optional) | string \| null | Report (default: the first). |
| `page` (optional) | string \| null | Page (default: the active page). |

Result:

| Field | Type | Description |
|---|---|---|
| `interaction` | any | Slicer selections and selected data points (`InteractionState`). |
| `view` | any | Scroll, expansion and dropdown state per visual (`PageViewState`). |
| `isDefault` | boolean | The interaction state equals the report's saved state. |

Examples:

- State of the active page: `{"docId":"d1"}`

### `canvas.setPaused`

**Pause or resume visuals.** Pauses or resumes visual query execution on the report canvas (Optimize → Pause visuals).

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `paused` | boolean |  |

Result:

| Field | Type | Description |
|---|---|---|
| `paused` | boolean |  |

Examples:

- Pause visuals: `{"docId":"d1","paused":true}`

### `canvas.refreshVisuals`

**Refresh visuals.** Forces a fresh query and render of every visible visual on the page, even when visuals are paused.

_long-running, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `report` (optional) | string \| null | Report (default: the first). |
| `page` (optional) | string \| null | Page (default: the active page). |

Result:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` | string | Report name. |
| `page` | string | Page internal name. |
| `pageDisplayName` | string |  |
| `generation` | integer | Render number of this page (increasing): drop older responses. |
| `documentRevision` | integer | The semantic document revision the report, the page and its data were read at (one revision, even while edits commit). |
| `svg` | string | The page as a standalone SVG document (deterministic; `data-hit` attributes on interactive groups). |
| `overlaySvg` | string \| null | Open slicer dropdown popups, drawn above the page; `null` when none is open. |
| `width` | number |  |
| `height` | number |  |
| `hitRegions` | HitRegionOut[] | Hit regions in paint order (hit-test from the end). |
| `overlayHitRegions` | HitRegionOut[] | Hit regions of the overlay (above every page region). |
| `visuals` | CanvasVisualOut[] | Every visual of the page (hidden ones included), in page order. |
| `interactions` | CanvasInteractionOut[] |  |
| `selections` | SelectionOut[] | Slicer selections and the cross-filter. |
| `effectiveFilters` | FilterSpecOut | Report + page filters + selections as a filter spec (what cards are evaluated in, ignoring per-visual interactions). |
| `isDefault` | boolean | The state equals the report's saved state. |
| `warnings` | string[] | Unreadable saved slicer selections. |
| `durationMs` | integer | Query + render wall time. |
| `focus`? | FocusOut \| null | The visual in focus mode (`canvas.focus`). |
| `spotlight`? | string \| null | The spotlighted visual (`canvas.setSpotlight`, bookmarks). |
| `paused` | boolean | Whether visual queries are paused on this report (`Optimize → Pause visuals`). |
| `optimizationPreset` | string | Active optimization preset (`interactivity`, `queryReduction`, `customize`). |

Examples:

- Refresh active page: `{"docId":"d1"}`

## Export

### `qna.schema.exportYaml`

**Export Q&A linguistic schema (YAML).** Exports the model's Q&A synonyms as a YAML linguistic schema.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `culture` (optional) | string \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `culture` | string |  |
| `yaml` | string |  |

Examples:

- Export YAML: `{"docId":"d1"}`

### `report.theme.export`

**Export current report theme.** Returns the report's active merged theme JSON and optionally writes it to disk.

_agent-safe, writes files; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `outputPath` (optional) | string \| null |  |
| `overwrite` (optional) | boolean |  |

Result:

| Field | Type | Description |
|---|---|---|
| `themeName` | string |  |
| `themeJson` | any |  |
| `writtenPath`? | string \| null |  |

Examples:

- Export current theme: `{"docId":"d1"}`

### `report.theme.exportSchema`

**Export report theme JSON Schema.** Returns the Power BI report theme JSON Schema and optionally writes it to disk.

_agent-safe, writes files; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `outputPath` (optional) | string \| null |  |
| `overwrite` (optional) | boolean |  |

Result:

| Field | Type | Description |
|---|---|---|
| `schema` | any |  |
| `writtenPath`? | string \| null |  |

Examples:

- Get theme JSON Schema: `{}`

### `export.table`

**Export a table.** Writes one table's data as CSV or Parquet (with model metadata); loads the data on first use.

_long-running, agent-safe, writes files; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `table` | string | Table name (case-insensitive). |
| `format` | `"csv"` \| `"parquet"` | Table export format. |
| `path` | string | The output file. |
| `formatted` (optional) | boolean | CSV: values formatted with each column's format string (as Power BI shows them) instead of raw values. |
| `excelSafe` (optional) | boolean | CSV: prefix text cells starting with `=`, `+`, `-`, `@`, TAB or CR with `'` (spreadsheet formula-injection guard). |
| `bom` (optional) | boolean | CSV: start with a UTF-8 BOM. |
| `delimiter` (optional) | string \| null | CSV: field delimiter (default `,`). |
| `compression` (optional) | `"zstd"` \| `"snappy"` \| `"none"` | Parquet: compression (default `zstd`). |
| `overwrite` (optional) | boolean | Replace an existing file. |

Result:

| Field | Type | Description |
|---|---|---|
| `table` | string | Table name (model spelling). |
| `format` | `"csv"` \| `"parquet"` | Table export format. |
| `path` | string |  |
| `rows` | integer | Data rows (without a CSV header). |
| `columns` | integer |  |
| `bytes` | integer | File size. |

Examples:

- CSV for Excel: `{"docId":"d1","table":"Orders","format":"csv","path":"target/tmp/orders.csv","formatted":true,"excelSafe":true,"bom":true}`
- Parquet: `{"docId":"d1","table":"Returns","format":"parquet","path":"target/tmp/returns.parquet","overwrite":true}`

### `export.visualData`

**Export a visual's data.** Exports a visual's summarized data or its underlying rows as CSV, with the page's filters, slicers and selections applied.

_long-running, agent-safe, writes files; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `report` (optional) | string \| null | Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. |
| `page` (optional) | string \| null | Page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page. |
| `visual` | string | The visual's name. |
| `mode` (optional) | `"summarized"` \| `"underlying"` | What `export.visualData` exports. |
| `path` (optional) | string \| null | The CSV file to write; absent: the CSV is returned inline. |
| `formatted` (optional) | boolean | Values formatted as the visual shows them instead of raw values. |
| `excelSafe` (optional) | boolean | Prefix text cells starting with `=`, `+`, `-`, `@`, TAB or CR with `'` (spreadsheet formula-injection guard). |
| `overwrite` (optional) | boolean | Replace an existing file. |

Result:

| Field | Type | Description |
|---|---|---|
| `mode` | `"summarized"` \| `"underlying"` | What `export.visualData` exports. |
| `columns` | string[] | Column headers. |
| `rows` | integer | Data rows (without the header). |
| `truncated` | boolean | The rows were cut at the row limit (30 000). |
| `warnings` | string[] | Filters not applied, columns left out. |
| `path`? | string \| null | The written file. |
| `csv`? | string \| null | The CSV, when no `path` was given. |

Examples:

- Summarized data, inline: `{"docId":"d1","visual":"9a5c3f0e1b"}`
- Underlying rows to a file: `{"docId":"d1","visual":"9a5c3f0e1b","mode":"underlying","path":"target/tmp/rows.csv","excelSafe":true}`

### `export.model`

**Document the model.** The model documentation as JSON (model doc) or a Markdown data dictionary, inline or to a file; no data needed.

_agent-safe, writes files; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `format` | `"json"` \| `"markdown"` | Model documentation format. |
| `path` (optional) | string \| null | Write to this file; without it the documentation is returned inline. |
| `includeExpressions` (optional) | boolean \| null | Include DAX and M (default `true`). |
| `includeHidden` (optional) | boolean \| null | Include hidden objects (default `true`). |
| `title` (optional) | string \| null | Markdown title (default: the file or project name). |
| `overwrite` (optional) | boolean | Replace an existing file. |

Result:

| Field | Type | Description |
|---|---|---|
| `format` | `"json"` \| `"markdown"` | Model documentation format. |
| `path`? | string \| null | The written file. |
| `bytes` | integer | Size of the documentation. |
| `json`? | any | The model doc (inline JSON; shape in docs/CLI.md, `export --model`). |
| `markdown`? | string \| null | The data dictionary (inline Markdown). |

Examples:

- Inline Markdown: `{"docId":"d1","format":"markdown"}`
- JSON to a file, no DAX/M: `{"docId":"d1","format":"json","path":"target/tmp/model.json","includeExpressions":false,"overwrite":true}`

### `export.pdf`

**Export report to PDF.** Renders report pages to a deterministic multi-page PDF document.

_long-running, agent-safe, writes files; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `outputPath` | string |  |
| `overwrite` (optional) | boolean |  |
| `pages` (optional) | string[] \| null |  |
| `includeHidden` (optional) | boolean |  |
| `useCurrentState` (optional) | boolean |  |
| `currentPageFirst` (optional) | boolean | Place the active page first before remaining visible pages (default `true`). |
| `activePage` (optional) | string \| null | Active page name or display name used when `currentPageFirst` is `true`. |
| `now` (optional) | string \| null | Optional fixed RFC3339 timestamp for deterministic `/CreationDate`. |
| `dpi` (optional) | integer \| null |  |
| `layout` (optional) | `"desktop"` \| `"mobile"` | Layout mode for rendering (`desktop` or `mobile`). |

Result:

| Field | Type | Description |
|---|---|---|
| `outputPath` | string |  |
| `pageCount` | integer |  |
| `bytesWritten` | integer |  |
| `warnings`? | string[] |  |

Examples:

- Export all visible pages: `{"docId":"d1","outputPath":"target/tmp/report.pdf","overwrite":true}`

### `export.pptx`

**Export report to PowerPoint.** Renders report pages into a deterministic OOXML PowerPoint (.pptx) deck.

_long-running, agent-safe, writes files; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `outputPath` | string |  |
| `overwrite` (optional) | boolean |  |
| `pages` (optional) | string[] \| null |  |
| `includeHidden` (optional) | boolean |  |
| `useCurrentState` (optional) | boolean |  |
| `currentPageFirst` (optional) | boolean | Place the active page first before remaining visible pages (default `true`). |
| `activePage` (optional) | string \| null | Active page name or display name used when `currentPageFirst` is `true`. |
| `coverSlide` (optional) | boolean | Prepend a cover slide with report title and export timestamp. |
| `now` (optional) | string \| null | Optional fixed RFC3339 timestamp for deterministic `docProps/core.xml` and cover slide. |
| `dpi` (optional) | integer \| null |  |
| `layout` (optional) | `"desktop"` \| `"mobile"` | Layout mode for rendering (`desktop` or `mobile`). |

Result:

| Field | Type | Description |
|---|---|---|
| `outputPath` | string |  |
| `slideCount` | integer |  |
| `bytesWritten` | integer |  |
| `warnings`? | string[] |  |

Examples:

- Export all visible pages: `{"docId":"d1","outputPath":"target/tmp/report.pptx","overwrite":true}`

### `export.print`

**Print report (PDF).** Renders report pages to a print-job PDF and optionally opens it in the system viewer.

_long-running, agent-safe, writes files; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `outputDir` (optional) | string \| null | Parent directory where `print-job-<id>/<report>.pdf` is written (defaults to `target/tmp`). |
| `pages` (optional) | string[] \| null |  |
| `includeHidden` (optional) | boolean |  |
| `useCurrentState` (optional) | boolean |  |
| `currentPageFirst` (optional) | boolean | Place the active page first before remaining visible pages (default `true`). |
| `activePage` (optional) | string \| null | Active page name or display name used when `currentPageFirst` is `true`. |
| `dpi` (optional) | integer \| null |  |
| `layout` (optional) | `"desktop"` \| `"mobile"` | Layout mode for rendering (`desktop` or `mobile`). |
| `openAfterExport` (optional) | boolean | Open the generated PDF in the OS default viewer after 500 ms. |

Result:

| Field | Type | Description |
|---|---|---|
| `outputPath` | string |  |
| `printJobDir` | string |  |
| `pageCount` | integer |  |
| `bytesWritten` | integer |  |
| `opened` | boolean |  |
| `warnings`? | string[] |  |

Examples:

- Generate print PDF: `{"docId":"d1","outputDir":"target/tmp"}`

## Convert

### `convert.pbip`

**Save as PBIP.** Writes the document, unsaved edits included, as a PBIP project (TMDL + PBIR) into a folder; the open document keeps its source (doc.saveAs moves it).

_long-running, agent-safe, writes files; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `outDir` | string | Output folder (created if missing; must be empty unless `overwrite`). |
| `overwrite` (optional) | boolean | Write into a non-empty folder (files with the same paths are replaced). |

Result:

| Field | Type | Description |
|---|---|---|
| `outDir` | string |  |
| `files` | string[] | Files written, relative to `outDir`. |
| `bytes` | integer |  |

Examples:

- To a new folder: `{"docId":"d1","outDir":"target/tmp/project"}`

### `convert.pbit`

**Export a PBIT template.** Writes a PBIT template (model schema and one report, no data), unsaved edits included.

_long-running, agent-safe, writes files; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `outPath` | string | Output `.pbit` file. |
| `report` (optional) | string \| null | The report to include (a PBIT holds one; exact name, default the first). |
| `overwrite` (optional) | boolean | Replace an existing file. |

Result:

| Field | Type | Description |
|---|---|---|
| `outPath` | string |  |
| `report` | string | The report written. |
| `omittedReports` | string[] | Reports left out (a PBIT holds one). |
| `bytes` | integer |  |

Examples:

- One report: `{"docId":"d1","outPath":"target/tmp/stores.pbit","report":"Acme Outfitters - Stores","overwrite":true}`

## Transform

### `text.parsePeople`

**Parse a people field.** Parses one people-picker cell (a Python-style list of dicts) into `First Last` names (the "Parse people field" transform).

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `text` | string | One exported people-picker cell: a Python-style list of dicts, e.g. `[{'firstName': 'Ada', 'lastName': 'Lovelace'}]`. |

Result:

| Field | Type | Description |
|---|---|---|
| `outcome` | string | `names` (a people list), `empty` (blank or an empty list) or `unparsed` (not a people list; `display` is the trimmed text). |
| `names` | string[] | `First Last` per person. |
| `display` | string \| null | What the "Parse people field" column shows: names joined with `; `. |

Examples:

- Two people: `{"text":"[{'firstName': 'Ada', 'lastName': 'Lovelace'}, {'firstName': 'Alan', 'lastName': 'Turing'}]"}`

### `text.previewPeople`

**Preview "Parse people field".** Parses every cell of a text column as a people list: outcome counts and distinct samples with their parsed form (before data.addDerivedColumn).

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `table` | string | Table name (case-insensitive). |
| `column` | string | A text column of the table (case-insensitive). |
| `limit` (optional) | integer | Distinct samples returned (default 50, at most 200). |

Result:

| Field | Type | Description |
|---|---|---|
| `table` | string | Table name (model spelling). |
| `column` | string | Column name (stored spelling). |
| `newColumn` | string | The name `data.addDerivedColumn` should use: `<column> (parsed)`. |
| `rows` | integer |  |
| `names` | integer | Cells parsed into names. |
| `unparsed` | integer | Non-empty cells that are not a people list (shown trimmed). |
| `empty` | integer | Blank cells and empty lists. |
| `samples` | PeopleSampleOut[] | Distinct non-empty values in storage order, with their parsed form. |

Examples:

- Account managers: `{"docId":"d1","table":"Customers","column":"Account Managers","limit":20}`

## Edit

### `ai.prep.set`

**Update AI preparation settings.** Saves AI instructions and table allow/exclude filters to the model as a reversible edit.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `instructions` (optional) | string |  |
| `allowedTables` (optional) | string[] |  |
| `excludedTables` (optional) | string[] |  |

Result:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `instructions` | string |  |
| `allowedTables` | string[] |  |
| `excludedTables` | string[] |  |
| `availableTables` | string[] |  |
| `revision`? | integer \| null |  |

Examples:

- Set AI instructions: `{"docId":"d1","instructions":"Focus on net revenue and store margin.","allowedTables":["Sales","Stores"]}`

### `ai.verifiedAnswers.upsert`

**Save verified answer.** Creates or updates a verified answer on the model as a reversible edit.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `answer` | VerifiedAnswer |  |

Result:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `answers` | VerifiedAnswer[] |  |
| `revision`? | integer \| null |  |

Examples:

- Add a verified answer: `{"docId":"d1","answer":{"id":"va-1","phrases":["total sales","revenue"],"table":"Sales","measure":"Total Sales"}}`

### `ai.verifiedAnswers.remove`

**Remove verified answer.** Removes a verified answer from the model as a reversible edit.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `id` | string |  |

Result:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `answers` | VerifiedAnswer[] |  |
| `revision`? | integer \| null |  |

Examples:

- Remove a verified answer: `{"docId":"d1","id":"va-1"}`

### `model.setMeasureExpression`

**Edit a measure expression.** Replaces a measure's DAX expression as one undoable document edit.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `measureId` | integer | Stable measure id returned by `model.measures`. |
| `expression` | string | The replacement DAX expression. |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Update a measure: `{"docId":"d1","measureId":42,"expression":"SUM(Orders[Amount])"}`

### `model.object.rename`

**Rename a table, column, measure or query.** Renames a table, column, measure or M query/parameter as one undoable edit; DAX, M and report references follow and loaded data is kept. dryRun previews it.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `objectId` (optional) | integer \| null | The object's id (instead of `table`). |
| `table` (optional) | string \| null | The table, or the table of `column` / `measure`. |
| `column` (optional) | string \| null | A column of `table`. |
| `measure` (optional) | string \| null | A measure of `table`. |
| `expression` (optional) | string \| null | A shared expression (M query, parameter or function), instead of `table`. |
| `newName` | string | The new name. |
| `dryRun` (optional) | boolean | Only report what the rename would rewrite; the document is unchanged. |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `objectId` | integer | The renamed object's id. |
| `kind` | string | `table`, `column`, `measure` or `expression`. |
| `table` | string | The renamed table's old name, or the table of the column or measure (empty for an expression). |
| `oldName` | string |  |
| `newName` | string |  |
| `dryRun` | boolean |  |
| `rewrites` | DaxRewriteOut[] | DAX expressions rewritten (or, with `dryRun`, to be rewritten). |
| `mRewrites`? | MRewriteOut[] | M expressions rewritten (or to be rewritten) when a query is renamed: a table with an M partition or a shared expression (absent when none). |
| `warnings` | string[] | References left as they are that may need a manual fix (DAX or M that does not parse, ambiguous unqualified names, refresh policies). |

Examples:

- Rename a column: `{"docId":"d1","table":"Orders","column":"Line Amount","newName":"Line Total"}`
- Preview a table rename: `{"docId":"d1","table":"Orders","newName":"Sales Orders","dryRun":true}`
- Rename a query parameter: `{"docId":"d1","expression":"StorageContainerUrl","newName":"Storage URL"}`

### `model.object.setDescription`

**Set an object's description.** Sets or clears the description of a table, column, measure or other model object as one undoable edit.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `objectId` (optional) | integer \| null | The object's id (instead of `table`): any model object with a description (tables, columns, measures, hierarchies, roles, …). |
| `table` (optional) | string \| null | The table, or the table of `column` / `measure`. |
| `column` (optional) | string \| null | A column of `table`. |
| `measure` (optional) | string \| null | A measure of `table`. |
| `text` (optional) | string \| null | The description; absent, `null` or empty clears it. |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Describe a measure: `{"docId":"d1","table":"Orders","measure":"Total Sales","text":"Sum of line amounts"}`
- Clear a description: `{"docId":"d1","objectId":42}`

### `model.measure.create`

**Create a measure.** Adds a DAX measure to a table as one undoable edit and returns its id.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `table` | string | The measure's home table. |
| `name` | string | The measure name: unique across the model and not a column of `table`. |
| `expression` | string | The DAX expression. |
| `formatString` (optional) | string \| null |  |
| `displayFolder` (optional) | string \| null |  |
| `description` (optional) | string \| null |  |
| `isHidden` (optional) | boolean |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `measureId` | integer |  |
| `table` | string | The measure's table. |
| `name` | string | The measure's name. |
| `dependents`? | DependentOut[] \| null | `model.measure.delete` only: what refers to the measure (and breaks once it is deleted). |
| `dryRun`? | boolean \| null | `model.measure.delete` only: whether this was a dry run. |
| `warnings` | string[] | Problems that do not stop the edit (DAX that does not parse, references that cannot be confirmed). |

Examples:

- Add a measure: `{"docId":"d1","table":"Orders","name":"Order Count","expression":"COUNTROWS(Orders)","formatString":"#,0"}`

### `model.measure.update`

**Update a measure.** Changes a measure's expression, format string, display folder, description or visibility as one undoable edit.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `measureId` (optional) | integer \| null | The measure's id (instead of `table` and `measure`). |
| `table` (optional) | string \| null | The measure's table. |
| `measure` (optional) | string \| null | The measure's name. |
| `expression` (optional) | string \| null | The new DAX expression. |
| `formatString` (optional) | string \| null | The static format string; empty clears it. |
| `displayFolder` (optional) | string \| null | The display folder; empty clears it. |
| `description` (optional) | string \| null | The description; empty clears it. |
| `isHidden` (optional) | boolean \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `measureId` | integer |  |
| `table` | string | The measure's table. |
| `name` | string | The measure's name. |
| `dependents`? | DependentOut[] \| null | `model.measure.delete` only: what refers to the measure (and breaks once it is deleted). |
| `dryRun`? | boolean \| null | `model.measure.delete` only: whether this was a dry run. |
| `warnings` | string[] | Problems that do not stop the edit (DAX that does not parse, references that cannot be confirmed). |

Examples:

- New expression and format: `{"docId":"d1","table":"Orders","measure":"Total Sales","expression":"SUM(Orders[Line Amount])","formatString":"$#,0"}`
- Hide a measure: `{"docId":"d1","measureId":42,"isHidden":true}`

### `model.measure.delete`

**Delete a measure.** Deletes a measure as one undoable edit and lists what referred to it (DAX, report fields); dryRun only lists them.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `measureId` (optional) | integer \| null | The measure's id (instead of `table` and `measure`). |
| `table` (optional) | string \| null | The measure's table. |
| `measure` (optional) | string \| null | The measure's name. |
| `dryRun` (optional) | boolean | Only list what refers to the measure; the document is unchanged. |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `measureId` | integer |  |
| `table` | string | The measure's table. |
| `name` | string | The measure's name. |
| `dependents`? | DependentOut[] \| null | `model.measure.delete` only: what refers to the measure (and breaks once it is deleted). |
| `dryRun`? | boolean \| null | `model.measure.delete` only: whether this was a dry run. |
| `warnings` | string[] | Problems that do not stop the edit (DAX that does not parse, references that cannot be confirmed). |

Examples:

- What uses a measure: `{"docId":"d1","table":"Orders","measure":"Total Sales","dryRun":true}`
- Delete by id: `{"docId":"d1","measureId":42}`

### `model.relationship.create`

**Create a relationship.** Adds a relationship between two columns as one undoable edit; filters follow it at once and warnings report what the engine finds in the loaded data.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `from` | ColumnParam | The from column (TOM `fromColumn`, usually the many side). |
| `to` | ColumnParam | The to column (TOM `toColumn`, usually the one side). |
| `fromCardinality` (optional) | `"one"` \| `"many"` \| null | Default `many`. |
| `toCardinality` (optional) | `"one"` \| `"many"` \| null | Default `one`. |
| `crossFilteringBehavior` (optional) | `"oneDirection"` \| `"bothDirections"` \| null | Default `oneDirection`. |
| `isActive` (optional) | boolean \| null | Default `true`. Two tables have at most one active relationship. |
| `name` (optional) | string \| null | Unique among relationships; a new GUID by default, as Power BI Desktop names them. |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `relationshipId` | integer |  |
| `name` | string | The relationship's name (a GUID unless one was given). |
| `from` | ColumnParam | The from column (usually the many side). |
| `to` | ColumnParam | The to column (usually the one side). |
| `fromCardinality` | string | `many` or `one` (after the edit; before it for a delete). |
| `toCardinality` | string | `many` or `one`. |
| `crossFilteringBehavior` | string | `oneDirection`, `bothDirections` or `automatic`. |
| `securityFilteringBehavior` | string | `oneDirection`, `bothDirections` or `none`. |
| `isActive` | boolean |  |
| `dependents`? | DependentOut[] \| null | `model.relationship.delete` only: the DAX whose `USERELATIONSHIP` or `CROSSFILTER` calls name the relationship. |
| `dryRun`? | boolean \| null | `model.relationship.delete` only: whether this was a dry run. |
| `warnings` | string[] | Problems that do not stop the edit: what the engine finds in the loaded data (duplicate keys on the one side, differing key types, ambiguous filter paths), references that cannot be confirmed. |

Examples:

- Many-to-one, single direction: `{"docId":"d1","from":{"table":"Orders","column":"Store ID"},"to":{"table":"Stores","column":"Store ID"}}`
- Inactive, both directions: `{"docId":"d1","from":{"table":"Orders","column":"Ship Date"},"to":{"table":"Date","column":"Date"},"crossFilteringBehavior":"bothDirections","isActive":false}`

### `model.relationship.update`

**Update a relationship.** Changes a relationship's cardinality, cross-filter direction, security filtering or active state as one undoable edit; filters follow it at once.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `relationshipId` (optional) | integer \| null | The relationship's id from `model.relationships` (instead of `name`). |
| `name` (optional) | string \| null | The relationship's name (case-insensitive). |
| `fromCardinality` (optional) | `"one"` \| `"many"` \| null |  |
| `toCardinality` (optional) | `"one"` \| `"many"` \| null |  |
| `crossFilteringBehavior` (optional) | `"oneDirection"` \| `"bothDirections"` \| null |  |
| `securityFilteringBehavior` (optional) | `"oneDirection"` \| `"none"` \| `"bothDirections"` \| null | How row-level security filters cross it; `bothDirections` needs `crossFilteringBehavior: bothDirections`. |
| `isActive` (optional) | boolean \| null | Two tables have at most one active relationship: deactivate the other one first (both in one `doc.applyEdits` for one undo step). |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `relationshipId` | integer |  |
| `name` | string | The relationship's name (a GUID unless one was given). |
| `from` | ColumnParam | The from column (usually the many side). |
| `to` | ColumnParam | The to column (usually the one side). |
| `fromCardinality` | string | `many` or `one` (after the edit; before it for a delete). |
| `toCardinality` | string | `many` or `one`. |
| `crossFilteringBehavior` | string | `oneDirection`, `bothDirections` or `automatic`. |
| `securityFilteringBehavior` | string | `oneDirection`, `bothDirections` or `none`. |
| `isActive` | boolean |  |
| `dependents`? | DependentOut[] \| null | `model.relationship.delete` only: the DAX whose `USERELATIONSHIP` or `CROSSFILTER` calls name the relationship. |
| `dryRun`? | boolean \| null | `model.relationship.delete` only: whether this was a dry run. |
| `warnings` | string[] | Problems that do not stop the edit: what the engine finds in the loaded data (duplicate keys on the one side, differing key types, ambiguous filter paths), references that cannot be confirmed. |

Examples:

- Filter both ways: `{"docId":"d1","relationshipId":7,"crossFilteringBehavior":"bothDirections"}`
- Deactivate: `{"docId":"d1","name":"d0c1e2f3-a4b5-4c6d-8e7f-000000000001","isActive":false}`

### `model.relationship.delete`

**Delete a relationship.** Deletes a relationship as one undoable edit and lists the DAX that names it (USERELATIONSHIP, CROSSFILTER); dryRun only lists it.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `relationshipId` (optional) | integer \| null | The relationship's id from `model.relationships` (instead of `name`). |
| `name` (optional) | string \| null | The relationship's name (case-insensitive). |
| `dryRun` (optional) | boolean | Only list what uses the relationship; the document is unchanged. |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `relationshipId` | integer |  |
| `name` | string | The relationship's name (a GUID unless one was given). |
| `from` | ColumnParam | The from column (usually the many side). |
| `to` | ColumnParam | The to column (usually the one side). |
| `fromCardinality` | string | `many` or `one` (after the edit; before it for a delete). |
| `toCardinality` | string | `many` or `one`. |
| `crossFilteringBehavior` | string | `oneDirection`, `bothDirections` or `automatic`. |
| `securityFilteringBehavior` | string | `oneDirection`, `bothDirections` or `none`. |
| `isActive` | boolean |  |
| `dependents`? | DependentOut[] \| null | `model.relationship.delete` only: the DAX whose `USERELATIONSHIP` or `CROSSFILTER` calls name the relationship. |
| `dryRun`? | boolean \| null | `model.relationship.delete` only: whether this was a dry run. |
| `warnings` | string[] | Problems that do not stop the edit: what the engine finds in the loaded data (duplicate keys on the one side, differing key types, ambiguous filter paths), references that cannot be confirmed. |

Examples:

- What uses a relationship: `{"docId":"d1","relationshipId":7,"dryRun":true}`
- Delete by name: `{"docId":"d1","name":"d0c1e2f3-a4b5-4c6d-8e7f-000000000001"}`

### `model.column.create`

**Create a calculated column.** Adds a DAX calculated column to a table as one undoable edit, computes it over the loaded data and infers its data type unless dataType is given.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `table` | string | The column's table. |
| `name` | string | The column name: not a column or measure of `table`. |
| `expression` | string | The DAX expression, evaluated per row of `table`. |
| `dataType` (optional) | `"string"` \| `"int64"` \| `"double"` \| `"decimal"` \| `"dateTime"` \| `"boolean"` \| null | The data type; inferred from the values when omitted (after the automatic first load; required when the table has no rows loaded or every value is blank). |
| `formatString` (optional) | string \| null |  |
| `displayFolder` (optional) | string \| null |  |
| `description` (optional) | string \| null |  |
| `isHidden` (optional) | boolean |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `columnId` | integer |  |
| `table` | string |  |
| `name` | string |  |
| `dataType` | string | `string`, `int64`, `double`, `decimal`, `dateTime` or `boolean`. |
| `dataTypeInferred` | boolean | Whether the data type was inferred from the values (no `dataType` given). |

Examples:

- Add a calculated column: `{"docId":"d1","table":"Orders","name":"Margin","expression":"Orders[Line Amount] - Orders[Line Cost]","formatString":"#,0.00"}`

### `model.column.update`

**Update a column.** Changes a calculated column's expression or data type, or a column's format, folder, description or visibility; what depends on it is recomputed over the loaded data.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `columnId` (optional) | integer \| null | The column's id (instead of `table` and `column`). |
| `table` (optional) | string \| null | The column's table. |
| `column` (optional) | string \| null | The column's name. |
| `expression` (optional) | string \| null | A calculated column's new DAX expression. Without `dataType` the data type is inferred again from its values (after the automatic first load; kept when the table has no rows loaded or every value is blank). |
| `dataType` (optional) | `"string"` \| `"int64"` \| `"double"` \| `"decimal"` \| `"dateTime"` \| `"boolean"` \| null | A calculated column's data type. |
| `formatString` (optional) | string \| null | The format string; empty clears it. |
| `displayFolder` (optional) | string \| null | The display folder; empty clears it. |
| `description` (optional) | string \| null | The description; empty clears it. |
| `isHidden` (optional) | boolean \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `columnId` | integer |  |
| `table` | string |  |
| `name` | string |  |
| `dataType` | string | The data type after the edit: `string`, `int64`, `double`, `decimal`, `dateTime` or `boolean`. |
| `dataTypeInferred` | boolean | Whether the data type was inferred from the values of the new expression (no `dataType` given). |
| `recalculated`? | RecalculatedOut[] | The column and what depends on it, recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |

Examples:

- New expression: `{"docId":"d1","table":"Orders","column":"Line Cost","expression":"Orders[Quantity] * RELATED(Products[Unit Cost]) * 1.1"}`
- Format a column: `{"docId":"d1","columnId":42,"formatString":"#,0.00"}`

### `model.column.delete`

**Delete a calculated column.** Deletes a calculated column as one undoable edit and lists what referred to it; refuses data columns and columns used by relationships, hierarchies or sort orders. dryRun only checks.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `columnId` (optional) | integer \| null | The column's id (instead of `table` and `column`). |
| `table` (optional) | string \| null | The column's table. |
| `column` (optional) | string \| null | The column's name. |
| `dryRun` (optional) | boolean | Only check the delete and list what refers to the column; the document is unchanged. |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `objectId` | integer |  |
| `kind` | string | `column`, `table` or `hierarchy`. |
| `table` | string | The table, or the column's or hierarchy's table. |
| `name` | string |  |
| `dryRun` | boolean |  |
| `dependents` | DependentOut[] | What refers to the object and breaks once it is deleted (DAX, report fields). A table's own measures, columns and expressions go with it and are not listed. |
| `removed` | string[] | `model.table.delete`: what is deleted with the table (relationships that join it, role row filters on it). |
| `warnings` | string[] | References that cannot be confirmed (DAX that does not parse, ambiguous unqualified names, M queries naming a table). |

Examples:

- What uses a calculated column: `{"docId":"d1","table":"Orders","column":"Line Cost","dryRun":true}`
- Delete by id: `{"docId":"d1","columnId":42}`

### `model.table.create`

**Create a calculated table.** Adds a DAX calculated table as one undoable edit: its columns and their data types come from the expression's result over the loaded data, and it is computed at once.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `name` | string | The table name: not used by another table. |
| `expression` | string | The DAX table expression; its result's columns become the table's. |
| `description` (optional) | string \| null |  |
| `isHidden` (optional) | boolean |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `tableId` | integer |  |
| `name` | string |  |
| `columns` | CreatedTableColumnOut[] | The columns, in order, with the data types inferred from the values. |

Examples:

- Add a calculated table: `{"docId":"d1","name":"Regions","expression":"VALUES(Stores[Region])"}`

### `model.table.update`

**Update a table.** Changes a calculated table's DAX expression, its columns following the result, or a table's description or visibility; the table and what depends on it are recomputed.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `tableId` (optional) | integer \| null | The table's id (instead of `table`). |
| `table` (optional) | string \| null | The table's name. |
| `expression` (optional) | string \| null | A calculated table's new DAX expression. A column its result still has (the same source column, else the same name) keeps its ID, name and properties; the result's other columns are added and the ones it no longer has are removed (refused while a relationship, hierarchy or sort order uses one). |
| `description` (optional) | string \| null | The description; empty clears it. |
| `isHidden` (optional) | boolean \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The table and what depends on it, recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `tableId` | integer |  |
| `name` | string |  |
| `columns` | CreatedTableColumnOut[] | The columns after the edit, in order. |
| `addedColumns`? | string[] | The columns the new expression added (absent when none). |
| `removedColumns`? | string[] | The columns the new expression no longer returns, removed (absent when none). |

Examples:

- New expression: `{"docId":"d1","table":"Regions","expression":"DISTINCT(Stores[Region])"}`
- Hide a table: `{"docId":"d1","tableId":42,"isHidden":true}`

### `model.table.delete`

**Delete a table.** Deletes a table with its columns, measures, relationships and role row filters as one undoable edit and lists what referred to it (DAX, report fields); dryRun only lists them.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `tableId` (optional) | integer \| null | The table's id (instead of `table`). |
| `table` (optional) | string \| null | The table's name. |
| `dryRun` (optional) | boolean | Only list what refers to the table and what goes with it; the document is unchanged. |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `objectId` | integer |  |
| `kind` | string | `column`, `table` or `hierarchy`. |
| `table` | string | The table, or the column's or hierarchy's table. |
| `name` | string |  |
| `dryRun` | boolean |  |
| `dependents` | DependentOut[] | What refers to the object and breaks once it is deleted (DAX, report fields). A table's own measures, columns and expressions go with it and are not listed. |
| `removed` | string[] | `model.table.delete`: what is deleted with the table (relationships that join it, role row filters on it). |
| `warnings` | string[] | References that cannot be confirmed (DAX that does not parse, ambiguous unqualified names, M queries naming a table). |

Examples:

- What a table delete breaks: `{"docId":"d1","table":"Stores","dryRun":true}`
- Delete by id: `{"docId":"d1","tableId":3}`

### `model.hierarchy.create`

**Create a hierarchy.** Adds a user hierarchy over columns of a table as one undoable edit; levels are listed top first and named after their columns unless named.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `table` | string | The hierarchy's table. |
| `name` | string | The hierarchy name: not a column, measure or hierarchy of `table`. |
| `levels` | LevelParam[] | The levels, top level first: different columns of `table`. |
| `displayFolder` (optional) | string \| null |  |
| `description` (optional) | string \| null |  |
| `isHidden` (optional) | boolean |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `hierarchyId` | integer |  |
| `table` | string |  |
| `name` | string |  |
| `levelIds` | integer[] | The levels' ids, top level first. |

Examples:

- Region over store: `{"docId":"d1","table":"Stores","name":"Places","levels":[{"column":"Region"},{"column":"Store Name","name":"Store"}]}`

### `model.hierarchy.delete`

**Delete a hierarchy.** Deletes a user hierarchy with its levels as one undoable edit and lists the report fields that used it; dryRun only lists them.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `hierarchyId` (optional) | integer \| null | The hierarchy's id (instead of `table` and `hierarchy`). |
| `table` (optional) | string \| null | The hierarchy's table. |
| `hierarchy` (optional) | string \| null | The hierarchy's name. |
| `dryRun` (optional) | boolean | Only list the report fields that use the hierarchy; the document is unchanged. |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `objectId` | integer |  |
| `kind` | string | `column`, `table` or `hierarchy`. |
| `table` | string | The table, or the column's or hierarchy's table. |
| `name` | string |  |
| `dryRun` | boolean |  |
| `dependents` | DependentOut[] | What refers to the object and breaks once it is deleted (DAX, report fields). A table's own measures, columns and expressions go with it and are not listed. |
| `removed` | string[] | `model.table.delete`: what is deleted with the table (relationships that join it, role row filters on it). |
| `warnings` | string[] | References that cannot be confirmed (DAX that does not parse, ambiguous unqualified names, M queries naming a table). |

Examples:

- What uses a hierarchy: `{"docId":"d1","table":"Stores","hierarchy":"Geography","dryRun":true}`
- Delete by id: `{"docId":"d1","hierarchyId":57}`

### `model.measure.move`

**Move measure.** Moves a measure to a different home table while preserving its ObjectId and lineageTag.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `measureId` (optional) | integer \| null |  |
| `table` (optional) | string \| null |  |
| `measure` (optional) | string \| null |  |
| `toTable` (optional) | string \| null | Destination home table name or `toTableId`. |
| `toTableId` (optional) | integer \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Move a measure to another table: `{"docId":"d1","table":"Orders","measure":"Total Sales","toTable":"Stores"}`

### `model.column.setDataType`

**Set column data type.** Changes a column's data type.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `columnId` (optional) | integer \| null |  |
| `table` (optional) | string \| null |  |
| `column` (optional) | string \| null |  |
| `dataType` | `"string"` \| `"int64"` \| `"double"` \| `"decimal"` \| `"dateTime"` \| `"boolean"` | A column data type. |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Change a column data type to decimal: `{"docId":"d1","table":"Orders","column":"Amount","dataType":"decimal"}`

### `model.column.setSortByColumn`

**Set sort-by column.** Sets or clears a column's sort-by column, validating against cycles.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `columnId` (optional) | integer \| null |  |
| `table` (optional) | string \| null |  |
| `column` (optional) | string \| null |  |
| `sortByColumn` (optional) | string \| null | Target column name in the same table, or `null` to clear. |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Sort Region by Region Rank: `{"docId":"d1","table":"Stores","column":"Region","sortByColumn":"Region Rank"}`

### `model.object.setFormat`

**Set object format.** Applies a structured format (currency, percentage, comma, decimal digits, or custom) to a column or measure.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `objectId` (optional) | integer \| null |  |
| `table` (optional) | string \| null |  |
| `column` (optional) | string \| null |  |
| `measure` (optional) | string \| null |  |
| `format` | StructuredFormatParam | Structured format specification (`model.object.setFormat`). |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Format a measure as percentage with 1 decimal: `{"docId":"d1","table":"Orders","measure":"Margin %","format":{"kind":"percentage","decimals":1}}`

### `model.object.setDataCategory`

**Set data category.** Sets or clears the data category of a column, measure, or table.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `objectId` (optional) | integer \| null |  |
| `table` (optional) | string \| null |  |
| `column` (optional) | string \| null |  |
| `measure` (optional) | string \| null |  |
| `dataCategory` (optional) | string \| null | Data category (e.g. `WebUrl`, `City`, `Country`, `Time`) or `null` to clear. |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Set a column's data category to Country: `{"docId":"d1","table":"Stores","column":"Country","dataCategory":"Country"}`

### `model.column.setSummarizeBy`

**Set column summarization.** Sets or clears a column's default summarization.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `columnId` (optional) | integer \| null |  |
| `table` (optional) | string \| null |  |
| `column` (optional) | string \| null |  |
| `summarizeBy` (optional) | `"default"` \| `"none"` \| `"sum"` \| `"min"` \| `"max"` \| `"count"` \| `"average"` \| `"distinctCount"` \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Set default summarization to None: `{"docId":"d1","table":"Orders","column":"Order ID","summarizeBy":"none"}`

### `model.table.markAsDateTable`

**Mark as date table.** Marks or unmarks a table as a date table with an optional date key column and calendar options.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `tableId` (optional) | integer \| null |  |
| `table` (optional) | string \| null |  |
| `dateColumn` (optional) | string \| null | DateTime column name to mark as the date key, or `null` to unmark. |
| `calendarOptions` (optional) | CalendarOptionsParam \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Mark Calendar as a date table on Date: `{"docId":"d1","table":"Calendar","dateColumn":"Date"}`

### `model.table.createDateTable`

**Create date table.** Creates a calculated date table marked with dataCategory = Time.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `name` (optional) | string \| null | Table name (default `Date`). |
| `startYear` (optional) | integer \| null | Inclusive start year (when omitted, uses `CALENDARAUTO`). |
| `endYear` (optional) | integer \| null | Inclusive end year (used with `startYear`). |
| `calendarOptions` (optional) | CalendarOptionsParam \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Create a Date table from 2020 to 2026: `{"docId":"d1","name":"Date","startYear":2020,"endYear":2026}`

### `model.table.updateDateTable`

**Update date table.** Updates a date table's date key column and calendar options.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `tableId` (optional) | integer \| null |  |
| `table` (optional) | string \| null |  |
| `dateColumn` (optional) | string \| null |  |
| `calendarOptions` (optional) | CalendarOptionsParam \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Update calendar options on Date: `{"docId":"d1","table":"Date","calendarOptions":{"calendarType":"Gregorian","startMonth":7}}`

### `model.dataGroup.create`

**Create data group.** Creates a new grouped or binned calculated column from a source column.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `columnId` (optional) | integer \| null |  |
| `table` (optional) | string \| null |  |
| `column` (optional) | string \| null |  |
| `name` (optional) | string \| null |  |
| `spec` | DataGroupSpecParam | Data group specification (`model.dataGroup.create`, `model.dataGroup.update`). |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Create numeric bins of size 50 on Amount: `{"docId":"d1","table":"Orders","column":"Amount","spec":{"kind":"bins","binSize":50.0}}`

### `model.dataGroup.update`

**Update data group.** Updates an existing data-group calculated column's bins or list buckets.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `columnId` (optional) | integer \| null |  |
| `table` (optional) | string \| null |  |
| `column` (optional) | string \| null |  |
| `name` (optional) | string \| null |  |
| `spec` | DataGroupSpecParam | Data group specification (`model.dataGroup.create`, `model.dataGroup.update`). |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Update bin size to 100: `{"docId":"d1","table":"Orders","column":"Amount (bins)","spec":{"kind":"bins","binSize":100.0}}`

### `model.relationship.autodetect`

**Autodetect relationships.** Scans model tables for matching key columns and optionally creates non-conflicting relationships.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `apply` (optional) | boolean | When `true` (default), creates the detected non-conflicting relationships. |

Result:

| Field | Type | Description |
|---|---|---|
| `candidates` | DetectedRelationshipOut[] |  |
| `createdCount` | integer |  |
| `edit`? | DocumentEditOut \| null |  |

Examples:

- Detect and create relationships: `{"docId":"d1","apply":true}`

### `model.parameter.createNumericRange`

**Create numeric range parameter.** Creates a What-if numeric range parameter table (GENERATESERIES), SELECTEDVALUE measure, and optional slicer.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `name` | string |  |
| `dataType` (optional) | `"int64"` \| `"double"` \| `"decimal"` \| null |  |
| `min` | number |  |
| `max` | number |  |
| `increment` | number |  |
| `defaultValue` (optional) | number \| null |  |
| `addSlicer` (optional) | boolean |  |
| `report` (optional) | string \| null |  |
| `page` (optional) | string \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Create a discount parameter 0..50 by 5: `{"docId":"d1","name":"Discount Pct","min":0,"max":50,"increment":5,"defaultValue":10}`

### `model.parameter.createFields`

**Create fields parameter.** Creates a Field Parameter calculated table using NAMEOF and ParameterMetadata.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `name` | string |  |
| `fields` | FieldParamItemIn[] |  |
| `addSlicer` (optional) | boolean |  |
| `report` (optional) | string \| null |  |
| `page` (optional) | string \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Create a field parameter over Region and Category: `{"docId":"d1","name":"Dimension Choice","fields":[{"table":"Stores","field":"Region"}]}`

### `model.calcGroup.create`

**Create calculation group.** Creates a calculation group table with calculation items.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `name` | string |  |
| `columnName` (optional) | string \| null |  |
| `precedence` (optional) | integer \| null |  |
| `items` (optional) | CalcItemIn[] |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Create a Time Intelligence calculation group: `{"docId":"d1","name":"Time Intelligence","items":[{"name":"Current","expression":"SELECTEDMEASURE()"}]}`

### `model.calcGroup.update`

**Update calculation group.** Updates calculation items, precedence, and selection expressions of a calculation group.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `table` | string |  |
| `precedence` (optional) | integer \| null |  |
| `noSelectionExpression` (optional) | string \| null |  |
| `multipleOrEmptySelectionExpression` (optional) | string \| null |  |
| `items` | CalcItemIn[] |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Update items: `{"docId":"d1","table":"Time Intelligence","items":[{"name":"Current","expression":"SELECTEDMEASURE()"}]}`

### `model.measure.createQuick`

**Create quick measure.** Generates a standardized DAX quick measure from a template and adds it to the model.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `templateId` | string |  |
| `table` | string |  |
| `name` | string |  |
| `base` | FieldRefIn |  |
| `category` (optional) | FieldRefIn \| null |  |
| `date` (optional) | FieldRefIn \| null |  |
| `second` (optional) | FieldRefIn \| null |  |
| `filterValue` (optional) | string \| null |  |
| `periods` (optional) | integer \| null |  |
| `displayFolder` (optional) | string \| null |  |
| `previewOnly` (optional) | boolean | When `true`, returns the generated DAX without creating the measure. |

Result:

| Field | Type | Description |
|---|---|---|
| `expression` | string |  |
| `formatString`? | string \| null |  |
| `edit`? | DocumentEditOut \| null |  |

Examples:

- Create YoY % change: `{"docId":"d1","templateId":"yoyPct","table":"Orders","name":"Sales YoY %","base":{"table":"Orders","field":"Total Sales"},"date":{"table":"Date","field":"Date"}}`

### `qna.schema.update`

**Update Q&A linguistic schema.** Updates Q&A synonyms and reviewed terms in the model's culture linguistic metadata.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `culture` (optional) | string \| null |  |
| `synonyms` (optional) | QnaSynonymEntry[] |  |
| `reviewedTerms` (optional) | QnaReviewedTerm[] |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Add synonyms: `{"docId":"d1","culture":"en-US","synonyms":[{"table":"Stores","terms":["Shop","Branch"]}]}`

### `qna.schema.importYaml`

**Import Q&A linguistic schema (YAML).** Parses a YAML linguistic schema (Entities & Words) and saves it to the model.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `culture` (optional) | string \| null |  |
| `yaml` | string |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Import YAML schema: `{"docId":"d1","yaml":"version: 2.0.0\nentities:\n  Stores:\n    words:\n      - Shop\n"}`

### `security.role.create`

**Create security role.** Creates a row-level / object-level security role in the model.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `name` | string |  |
| `description` (optional) | string \| null |  |
| `modelPermission` (optional) | string \| null |  |
| `tablePermissions` (optional) | RoleTablePermissionIn[] |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Create a role filtering Stores: `{"docId":"d1","name":"West","modelPermission":"read","tablePermissions":[{"table":"Stores","filterExpression":"[Region] = \"West\""}]}`

### `security.role.update`

**Update security role.** Updates a security role's name, permissions, and RLS/OLS filters.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `role` | string | Current role name. |
| `name` (optional) | string \| null |  |
| `description` (optional) | string \| null |  |
| `modelPermission` (optional) | string \| null |  |
| `tablePermissions` (optional) | RoleTablePermissionIn[] \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Update role filter: `{"docId":"d1","role":"West","tablePermissions":[{"table":"Stores","filterExpression":"[Region] = \"East\""}]}`

### `security.role.delete`

**Delete security role.** Removes a security role from the model.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `role` | string |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Delete a role: `{"docId":"d1","role":"West"}`

### `model.sensitivity.set`

**Set sensitivity label.** Assigns or clears the sensitivity label on the model as a reversible edit.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `labelId` (optional) | string \| null |  |
| `labelName` (optional) | string \| null |  |
| `description` (optional) | string \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `labelId`? | string \| null |  |
| `labelName`? | string \| null |  |
| `description`? | string \| null |  |
| `revision`? | integer \| null |  |

Examples:

- Set Confidential label: `{"docId":"d1","labelId":"confidential","labelName":"Confidential"}`

### `model.changeDetection.set`

**Set change detection.** Configures automatic change detection (DirectQuery/composite) as a reversible edit.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `enabled` | boolean |  |
| `measure` (optional) | string \| null |  |
| `refreshIntervalSeconds` (optional) | integer \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `enabled` | boolean |  |
| `measure`? | string \| null |  |
| `refreshIntervalSeconds`? | integer \| null |  |
| `revision`? | integer \| null |  |

Examples:

- Enable change detection: `{"docId":"d1","enabled":true,"refreshIntervalSeconds":60}`

### `model.enableLocalModeling`

**Make changes to this model.** Converts a live-connected (byConnection) report into a local editable composite model.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `modelName` (optional) | string \| null |  |
| `datasetPath` (optional) | string \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `hasLocalModel` | boolean |  |
| `convertedReports` | integer |  |
| `revision` | integer |  |

Examples:

- Enable local modeling: `{"docId":"d1"}`

### `report.visual.move`

**Move a visual.** Moves a visual or a visual group (with the visuals in it) on its page as one undoable edit.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `report` (optional) | string \| null | Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. |
| `page` (optional) | string \| null | Page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page. |
| `visual` | string | The visual's name (see `report.visuals`). |
| `x` (optional) | number \| null | New left edge (page units, as in `report.visuals`); unchanged when absent. |
| `y` (optional) | number \| null | New top edge; unchanged when absent. |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `visual` | string | The visual's name. |
| `position` | PositionOut | The visual's position after the edit (page units, as in `report.visuals`). |
| `members` | MemberPositionOut[] | For a visual group: the visuals in it whose position changed with it, with their new positions (as in `report.visuals`: stored relative to their group when the file does so). |

Examples:

- Move a visual: `{"docId":"d1","page":"1","visual":"f7a9c9413fef68532313","x":40,"y":120}`

### `report.visual.resize`

**Resize a visual.** Resizes a visual or a visual group (top-left corner fixed; the visuals in a group scale with it unless it scrolls) as one undoable edit.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `report` (optional) | string \| null | Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. |
| `page` (optional) | string \| null | Page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page. |
| `visual` | string | The visual's name (see `report.visuals`). |
| `width` (optional) | number \| null | New width (page units, > 0); unchanged when absent. |
| `height` (optional) | number \| null | New height (> 0); unchanged when absent. |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `visual` | string | The visual's name. |
| `position` | PositionOut | The visual's position after the edit (page units, as in `report.visuals`). |
| `members` | MemberPositionOut[] | For a visual group: the visuals in it whose position changed with it, with their new positions (as in `report.visuals`: stored relative to their group when the file does so). |

Examples:

- Resize a visual: `{"docId":"d1","page":"1","visual":"f7a9c9413fef68532313","width":320,"height":180}`

### `report.visual.delete`

**Delete visuals.** Deletes one or more visuals or visual groups (and their internal interactions) as one undoable edit.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `report` (optional) | string \| null | Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. |
| `page` (optional) | string \| null | Page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page. |
| `visuals` | string[] | Names of the visuals (or visual groups) to delete. |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `deleted` | string[] | Names of all deleted visuals (groups expand to include their members). |

Examples:

- Delete a visual: `{"docId":"d1","page":"1","visuals":["f7a9c9413fef68532313"]}`

### `report.clipboard.copy`

**Copy visuals.** Copies one or more visuals or visual groups to the workspace clipboard and returns the structured payload.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `report` (optional) | string \| null | Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. |
| `page` (optional) | string \| null | Page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page. |
| `visuals` | string[] | Names of the visuals (or visual groups) to copy. |

Result:

| Field | Type | Description |
|---|---|---|
| `visuals` | string[] | Names of all copied visuals (groups expand to include their members). |
| `payload` | ClipboardPayload | Structured clipboard payload (`dashcraft.visuals` v1). |

Examples:

- Copy a visual: `{"docId":"d1","page":"1","visuals":["f7a9c9413fef68532313"]}`

### `report.clipboard.cut`

**Cut visuals.** Copies one or more visuals or visual groups to the clipboard and deletes them as one undoable edit.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `report` (optional) | string \| null | Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. |
| `page` (optional) | string \| null | Page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page. |
| `visuals` | string[] | Names of the visuals (or visual groups) to copy. |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `visuals` | string[] | Names of all cut visuals (groups expand to include their members). |
| `payload` | ClipboardPayload | Structured clipboard payload (`dashcraft.visuals` v1). |

Examples:

- Cut a visual: `{"docId":"d1","page":"1","visuals":["f7a9c9413fef68532313"]}`

### `report.clipboard.paste`

**Paste visuals.** Pastes visuals from the workspace clipboard or a payload onto a report page as one undoable edit.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `report` (optional) | string \| null | Target report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. |
| `page` (optional) | string \| null | Target page: internal name, display name, 1-based index or a unique part of the display name. Default: the active page. |
| `payload` (optional) | ClipboardPayload \| null | Optional structured clipboard payload; defaults to the workspace clipboard. |
| `offset` (optional) | PasteOffset \| null | Explicit position delta (page units). Default: `+16, +16` cascade on the same source page, `0, 0` elsewhere. |
| `names` (optional) | string[] \| null | Explicit names to assign to the pasted visuals (must match `payload.visuals.len()`). |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `visuals` | string[] | Names assigned to the newly pasted visuals, in order. |
| `warnings`? | string[] | Field reference warnings against the target semantic model, if any. |

Examples:

- Paste from workspace clipboard: `{"docId":"d1","page":"1"}`

### `report.formatPainter.apply`

**Apply Format Painter.** Copies formatting from a source visual onto a target visual or visual group (cascading to group members) in one undoable edit.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `sourceReport` (optional) | string \| null | Source report: name or 1-based index. Default: the first report. |
| `sourcePage` (optional) | string \| null | Source page: internal name, display name or 1-based index. Default: the active page. |
| `sourceVisual` | string | Source visual name (must be a single visual, not a visual group). |
| `targetReport` (optional) | string \| null | Target report: name or 1-based index. Default: `sourceReport` (or the first report). |
| `targetPage` (optional) | string \| null | Target page: internal name, display name or 1-based index. Default: the active page. |
| `targetVisual` | string | Target visual or visual group name (a group formats all member visuals in one undo step). |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `appliedTo` | string[] | Names of the visuals whose formatting was updated. |

Examples:

- Copy formatting between visuals: `{"docId":"d1","sourcePage":"1","sourceVisual":"f7a9c9413fef68532313","targetPage":"1","targetVisual":"569b9ae1b4cfad5aa48d"}`

### `report.page.create`

**Create report page.** Adds a new blank page to a report as an undoable edit.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `displayName` (optional) | string \| null |  |
| `width` (optional) | number \| null |  |
| `height` (optional) | number \| null |  |
| `index` (optional) | integer \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |
| `pageId` | integer |  |
| `pageName` | string |  |
| `displayName` | string |  |

Examples:

- Create a blank page: `{"docId":"d1","displayName":"Summary"}`

### `report.page.duplicate`

**Duplicate report page.** Duplicates an existing report page and all its visuals.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `page` (optional) | string \| null |  |
| `pageId` (optional) | integer \| null |  |
| `displayName` (optional) | string \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |
| `pageId` | integer |  |
| `pageName` | string |  |
| `displayName` | string |  |

Examples:

- Duplicate the first page: `{"docId":"d1","page":"1"}`

### `report.page.rename`

**Rename report page.** Renames a report page's display name.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `page` (optional) | string \| null |  |
| `pageId` (optional) | integer \| null |  |
| `displayName` | string |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |
| `pageId` | integer |  |
| `pageName` | string |  |
| `displayName` | string |  |

Examples:

- Rename page 1: `{"docId":"d1","page":"1","displayName":"Overview"}`

### `report.page.delete`

**Delete report page.** Deletes a report page (refuses to delete the last remaining page).

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `page` (optional) | string \| null |  |
| `pageId` (optional) | integer \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Delete page 2: `{"docId":"d1","page":"2"}`

### `report.page.reorder`

**Reorder report pages.** Reorders pages in a report using a full permutation of page IDs.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `pageOrder` | integer[] |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Reorder pages: `{"docId":"d1","pageOrder":[2,1]}`

### `report.page.setVisibility`

**Set page visibility.** Shows or hides a report page in reading view.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `page` (optional) | string \| null |  |
| `pageId` (optional) | integer \| null |  |
| `hidden` | boolean |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |
| `pageId` | integer |  |
| `pageName` | string |  |
| `displayName` | string |  |

Examples:

- Hide page 2: `{"docId":"d1","page":"2","hidden":true}`

### `report.page.setBinding`

**Configure page binding (Normal / Tooltip / Drillthrough).** Sets a page's binding type, target fields, cross-report scope and keep-all-filters option using Power BI's exact PBIR omission rules.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `page` (optional) | string \| null |  |
| `pageId` (optional) | integer \| null |  |
| `bindingType` | `"normal"` \| `"tooltip"` \| `"drillthrough"` |  |
| `fields` (optional) | PageBindingFieldInput[] |  |
| `crossReport` (optional) | boolean \| null |  |
| `keepAllFilters` (optional) | boolean \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Configure drillthrough page: `{"docId":"d1","page":"Details","bindingType":"drillthrough","fields":[{"table":"Products","field":"Category"}],"crossReport":false,"keepAllFilters":true}`

### `report.visual.create`

**Create visual on page.** Adds a visual, button, navigator, shape, textbox, image, or custom visual metadata container to a page.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `page` (optional) | string \| null |  |
| `pageId` (optional) | integer \| null |  |
| `visualType` (optional) | string \| null |  |
| `x` (optional) | number \| null |  |
| `y` (optional) | number \| null |  |
| `width` (optional) | number \| null |  |
| `height` (optional) | number \| null |  |
| `displayName` (optional) | string \| null |  |
| `buttonType` (optional) | string \| null |  |
| `shapeType` (optional) | string \| null |  |
| `text` (optional) | string \| null |  |
| `resourceName` (optional) | string \| null |  |
| `pbivizPath` (optional) | string \| null |  |
| `objects` (optional) | any |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |
| `visualId` | integer |  |
| `visualName` | string |  |
| `visualType` | string |  |

Examples:

- Add a clustered bar chart: `{"docId":"d1","page":"1","visualType":"clusteredBarChart"}`

### `report.visual.autoBindField`

**Auto-bind field to visual or canvas.** Binds a field to the first compatible role of a selected visual, or creates the Power BI recommended visual on the canvas (using autoviz scoring and default aggregation).

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `page` (optional) | string \| null |  |
| `pageId` (optional) | integer \| null |  |
| `visual` (optional) | string \| null |  |
| `visualId` (optional) | integer \| null |  |
| `table` | string |  |
| `field` | string |  |
| `fieldKind` | string | `"column"` or `"measure"`. |
| `position` (optional) | DropPositionParam \| null | Optional drop coordinates when creating a new visual on the empty canvas. |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |
| `visualId` | integer |  |
| `visualName` | string |  |
| `visualType` | string |  |
| `role` | string |  |

Examples:

- Drop a measure on the empty canvas: `{"docId":"d1","table":"Sales","field":"Total Sales","fieldKind":"measure","position":{"x":120,"y":80}}`

### `report.visual.textbox.set`

**Set textbox paragraphs.** Updates rich-text paragraphs, runs, styles, links, lists and dynamic DAX value runs on a textbox visual as one undoable edit.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `page` (optional) | string \| null |  |
| `visual` (optional) | string \| null |  |
| `visualId` (optional) | integer \| null |  |
| `paragraphs` | TextParagraphInput[] |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Set rich textbox text: `{"docId":"d1","visual":"v1","paragraphs":[{"textRuns":[{"value":"Revenue: ","textStyle":{"fontWeight":"bold"}},{"value":"","daxExpression":"[Total Sales]"}]}]}`

### `report.visual.action.set`

**Set visual action.** Configures visualContainerObjects.visualLink on a button, shape or image as an undoable edit.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `page` (optional) | string \| null |  |
| `visual` (optional) | string \| null |  |
| `visualId` (optional) | integer \| null |  |
| `enabled` | boolean |  |
| `actionType` | string | Action type: `Back`, `Bookmark`, `Drillthrough`, `PageNavigation`, `Qna`, `WebUrl`, `ApplyAllSlicers`, or `ClearAllSlicers`. |
| `targetPage` (optional) | string \| null |  |
| `bookmarkId` (optional) | string \| null |  |
| `webUrl` (optional) | string \| null |  |
| `tooltip` (optional) | string \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Set PageNavigation action: `{"docId":"d1","visual":"btn1","enabled":true,"actionType":"PageNavigation","targetPage":"Details","tooltip":"Go to details"}`

### `report.visual.sort.set`

**Set persistent visual sort.** Persists query.sortDefinition on a visual as an undoable edit (omitted when clauses is empty).

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `page` (optional) | string \| null |  |
| `visual` (optional) | string \| null |  |
| `visualId` (optional) | integer \| null |  |
| `clauses` | SortClauseInput[] |  |
| `isDefaultSort` (optional) | boolean \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Sort visual by Sales[Total] descending: `{"docId":"d1","visual":"v1","clauses":[{"table":"Sales","field":"Total","fieldKind":"measure","direction":"descending"}]}`

### `report.visual.tooltip.set`

**Configure visual tooltip.** Configures visualContainerObjects.visualTooltip (default, reportPage with optional page section, or off).

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `page` (optional) | string \| null |  |
| `visual` (optional) | string \| null |  |
| `visualId` (optional) | integer \| null |  |
| `mode` | `"default"` \| `"reportPage"` \| `"off"` |  |
| `tooltipPage` (optional) | string \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Bind visual to a report tooltip page: `{"docId":"d1","visual":"v1","mode":"reportPage","tooltipPage":"Tooltip 1"}`

### `report.resource.addImage`

**Add image resource.** Adds an image asset to the report's RegisteredResources package.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `path` (optional) | string \| null |  |
| `dataBase64` (optional) | string \| null |  |
| `name` (optional) | string \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |
| `resourceName` | string |  |
| `resourcePath` | string |  |

Examples:

- Add an image from disk: `{"docId":"d1","path":"logo.png"}`

### `report.visual.setType`

**Switch visual type.** Changes a visual's type and migrates compatible field projections.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `page` (optional) | string \| null |  |
| `visual` (optional) | string \| null |  |
| `visualId` (optional) | integer \| null |  |
| `visualType` | string |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |
| `visualId` | integer |  |
| `visualType` | string |  |
| `projectionCount` | integer |  |
| `activeMapping`? | string \| null |  |

Examples:

- Switch visual to lineChart: `{"docId":"d1","visualId":10,"visualType":"lineChart"}`

### `report.visual.projection.add`

**Add field to visual bucket.** Validates dataRole constraints and adds a column or measure projection to a visual.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `page` (optional) | string \| null |  |
| `visual` (optional) | string \| null |  |
| `visualId` (optional) | integer \| null |  |
| `role` | string |  |
| `table` | string |  |
| `field` | string |  |
| `isMeasure` (optional) | boolean \| null |  |
| `aggregation` (optional) | `"sum"` \| `"avg"` \| `"distinctCount"` \| `"min"` \| `"max"` \| `"countNonNull"` \| `"median"` \| `"stdDev"` \| `"var"` \| null |  |
| `displayName` (optional) | string \| null |  |
| `index` (optional) | integer \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |
| `visualId` | integer |  |
| `visualType` | string |  |
| `projectionCount` | integer |  |
| `activeMapping`? | string \| null |  |

Examples:

- Add Sales[Amount] to Y: `{"docId":"d1","visualId":10,"role":"Y","table":"Sales","field":"Amount"}`

### `report.visual.projection.remove`

**Remove field from visual bucket.** Removes a projection from a visual's data role.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `page` (optional) | string \| null |  |
| `visual` (optional) | string \| null |  |
| `visualId` (optional) | integer \| null |  |
| `role` | string |  |
| `index` (optional) | integer \| null |  |
| `queryRef` (optional) | string \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |
| `visualId` | integer |  |
| `visualType` | string |  |
| `projectionCount` | integer |  |
| `activeMapping`? | string \| null |  |

Examples:

- Remove first field from Y: `{"docId":"d1","visualId":10,"role":"Y","index":0}`

### `report.visual.projection.move`

**Move projection between or within buckets.** Moves a field projection within a role or to another compatible role.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `page` (optional) | string \| null |  |
| `visual` (optional) | string \| null |  |
| `visualId` (optional) | integer \| null |  |
| `fromRole` | string |  |
| `fromIndex` | integer |  |
| `toRole` | string |  |
| `toIndex` (optional) | integer \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |
| `visualId` | integer |  |
| `visualType` | string |  |
| `projectionCount` | integer |  |
| `activeMapping`? | string \| null |  |

Examples:

- Move projection from Y to Tooltips: `{"docId":"d1","visualId":10,"fromRole":"Y","fromIndex":0,"toRole":"Tooltips"}`

### `report.visual.projection.setAggregation`

**Set projection aggregation.** Changes or clears the implicit aggregation of a column projection.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `page` (optional) | string \| null |  |
| `visual` (optional) | string \| null |  |
| `visualId` (optional) | integer \| null |  |
| `role` | string |  |
| `index` | integer |  |
| `aggregation` (optional) | `"sum"` \| `"avg"` \| `"distinctCount"` \| `"min"` \| `"max"` \| `"countNonNull"` \| `"median"` \| `"stdDev"` \| `"var"` \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |
| `visualId` | integer |  |
| `visualType` | string |  |
| `projectionCount` | integer |  |
| `activeMapping`? | string \| null |  |

Examples:

- Set aggregation to avg: `{"docId":"d1","visualId":10,"role":"Y","index":0,"aggregation":"avg"}`

### `report.visual.projection.rename`

**Rename visual projection.** Sets or clears the display name of a field projection on a visual.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `page` (optional) | string \| null |  |
| `visual` (optional) | string \| null |  |
| `visualId` (optional) | integer \| null |  |
| `role` | string |  |
| `index` | integer |  |
| `displayName` (optional) | string \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |
| `visualId` | integer |  |
| `visualType` | string |  |
| `projectionCount` | integer |  |
| `activeMapping`? | string \| null |  |

Examples:

- Rename projection: `{"docId":"d1","visualId":10,"role":"Y","index":0,"displayName":"Total Revenue"}`

### `report.theme.setBuiltIn`

**Apply built-in report theme.** Applies one of the 23 built-in report themes over the CY26SU08 base theme.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `themeId` | string |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |
| `themeName` | string |  |
| `themeJson` | any |  |

Examples:

- Apply Bloom theme: `{"docId":"d1","themeId":"Bloom"}`

### `report.theme.import`

**Import custom report theme.** Imports a Power BI theme JSON file or object into the report.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `path` (optional) | string \| null |  |
| `themeJson` (optional) | any |  |
| `name` (optional) | string \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |
| `themeName` | string |  |
| `themeJson` | any |  |

Examples:

- Import theme from JSON: `{"docId":"d1","themeJson":{"name":"Brand","dataColors":["#118DFF"]}}`

### `report.theme.customize`

**Customize current report theme.** Applies a JSON patch (colors, textClasses, visualStyles) to the active report theme.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `name` (optional) | string \| null |  |
| `patch` | any |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |
| `themeName` | string |  |
| `themeJson` | any |  |

Examples:

- Update dataColors: `{"docId":"d1","patch":{"dataColors":["#118DFF","#12239E"]}}`

### `report.settings.setOptimizationPreset`

**Set optimization preset.** Applies an Optimize tab preset (Interactivity, Query reduction, or Customize) to the report's slowDataSourceSettings.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `preset` | `"interactivity"` \| `"queryReduction"` \| `"customize"` | Optimization preset mode (`Optimize → Optimization presets`). |
| `crossHighlightingDisabled` (optional) | boolean \| null |  |
| `slicerApplyButton` (optional) | boolean \| null |  |
| `filterApplyButton` (optional) | boolean \| null |  |
| `filterPaneApplyAll` (optional) | boolean \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `edit` | DocumentEditOut | Result of a document edit or history operation. |
| `preset` | `"interactivity"` \| `"queryReduction"` \| `"customize"` | Optimization preset mode (`Optimize → Optimization presets`). |
| `crossHighlightingDisabled` | boolean |  |
| `slicerApplyButton` | boolean |  |
| `filterApplyButton` | boolean |  |
| `filterPaneApplyAll` | boolean |  |

Examples:

- Enable Query reduction preset: `{"docId":"d1","preset":"queryReduction"}`

### `report.visual.calc.set`

**Set visual calculations.** Sets the ordered list of visual calculations on a visual (newVisualCalc).

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `page` (optional) | string \| null |  |
| `visual` | string |  |
| `calculations` | VisualCalcItemParam[] | Full ordered list of visual calculations for this visual. |

Result:

| Field | Type | Description |
|---|---|---|
| `edit` | DocumentEditOut | Result of a document edit or history operation. |
| `visual` | string |  |
| `calculations` | VisualCalcItemOut[] |  |

Examples:

- Add a running sum visual calculation: `{"docId":"d1","visual":"v1","calculations":[{"name":"Running Sales","expression":"RUNNINGSUM([Sales])"}]}`

### `report.visual.sparkline.set`

**Set visual sparklines.** Configures sparkline columns on a table or matrix visual (insertSparklines).

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `page` (optional) | string \| null |  |
| `visual` | string |  |
| `sparklines` | SparklineParam[] | Full ordered list of sparklines on this table or matrix visual. |

Result:

| Field | Type | Description |
|---|---|---|
| `edit` | DocumentEditOut | Result of a document edit or history operation. |
| `visual` | string |  |
| `sparklines` | SparklineOut[] |  |

Examples:

- Add a line sparkline to a table: `{"docId":"d1","visual":"v1","sparklines":[{"name":"Sales Trend","yField":"Sales.Total","xField":"Date.Month","chartType":"line"}]}`

### `report.visual.format.set`

**Set Visual Format Property.** Sets or resets a formatting property on a visual's objects or containerObjects.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `page` (optional) | string \| null |  |
| `pageId` (optional) | integer \| null |  |
| `visual` (optional) | string \| null |  |
| `visualId` (optional) | integer \| null |  |
| `container` (optional) | boolean | True for `containerObjects` (General tab), false for `objects` (Visual tab). |
| `card` | string |  |
| `property` | string |  |
| `selectorMetadata` (optional) | string \| null |  |
| `value` (optional) | any | New property value (scalar, PBIR expr, or null to reset). |
| `isColor` (optional) | boolean | Hint that string values should be wrapped as PBIR solid colors. |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Set title color: `{"docId":"d1","visual":"v1","container":true,"card":"title","property":"fontColor","value":"#112233","isColor":true}`

### `report.visual.format.reset`

**Reset Visual Format Property.** Resets a formatting property on a visual back to its theme default.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `page` (optional) | string \| null |  |
| `pageId` (optional) | integer \| null |  |
| `visual` (optional) | string \| null |  |
| `visualId` (optional) | integer \| null |  |
| `container` (optional) | boolean |  |
| `card` | string |  |
| `property` | string |  |
| `selectorMetadata` (optional) | string \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Reset title fontColor: `{"docId":"d1","visual":"v1","container":true,"card":"title","property":"fontColor"}`

### `report.visual.format.setConditional`

**Set Conditional Formatting.** Applies Gradient, Rules, Field Value, Data Bars, Icons, Web URL, or Text Expression conditional formatting (`fx`) to a visual property.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `page` (optional) | string \| null |  |
| `pageId` (optional) | integer \| null |  |
| `visual` (optional) | string \| null |  |
| `visualId` (optional) | integer \| null |  |
| `container` (optional) | boolean |  |
| `card` | string |  |
| `property` | string |  |
| `selectorMetadata` (optional) | string \| null |  |
| `mode` | `"gradient"` \| `"rules"` \| `"fieldValue"` \| `"dataBars"` \| `"icons"` \| `"webUrl"` \| `"textExpression"` |  |
| `table` (optional) | string \| null | Table name for field/measure reference. |
| `field` (optional) | string \| null | Field or measure name. |
| `isMeasure` (optional) | boolean |  |
| `min` (optional) | GradientStopParam \| null |  |
| `mid` (optional) | GradientStopParam \| null |  |
| `max` (optional) | GradientStopParam \| null |  |
| `nullStrategy` (optional) | string \| null |  |
| `nullColor` (optional) | string \| null |  |
| `cases` (optional) | ConditionalRuleCaseParam[] |  |
| `defaultValue` (optional) | string \| null |  |
| `positiveColor` (optional) | string \| null |  |
| `negativeColor` (optional) | string \| null |  |
| `axisColor` (optional) | string \| null |  |
| `reverseDirection` (optional) | boolean |  |
| `hideText` (optional) | boolean |  |
| `minValue` (optional) | number \| null |  |
| `maxValue` (optional) | number \| null |  |
| `iconLayout` (optional) | string \| null |  |
| `iconAlignment` (optional) | string \| null |  |
| `iconRules` (optional) | ConditionalRuleCaseParam[] |  |
| `urlField` (optional) | string \| null |  |
| `textField` (optional) | string \| null |  |
| `seriesSelector` (optional) | string \| null |  |
| `scopeId` (optional) | any |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Apply gradient conditional formatting: `{"docId":"d1","visual":"v1","card":"values","property":"backColor","selectorMetadata":"Sum(Sales.Amount)","mode":"gradient","table":"Sales","field":"Amount","min":{"color":"#F8696B"},"max":{"color":"#63BE7B"}}`

### `report.visual.format.clearConditional`

**Clear Conditional Formatting.** Removes conditional formatting (`fx`) from a visual property.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `page` (optional) | string \| null |  |
| `pageId` (optional) | integer \| null |  |
| `visual` (optional) | string \| null |  |
| `visualId` (optional) | integer \| null |  |
| `container` (optional) | boolean |  |
| `card` | string |  |
| `property` | string |  |
| `selectorMetadata` (optional) | string \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Clear conditional formatting: `{"docId":"d1","visual":"v1","card":"values","property":"backColor"}`

### `report.page.format.set`

**Set Page Format Property.** Sets or resets a page formatting property (canvas size, background, wallpaper).

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `page` (optional) | string \| null |  |
| `pageId` (optional) | integer \| null |  |
| `card` | string |  |
| `property` | string |  |
| `value` (optional) | any |  |
| `isColor` (optional) | boolean |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Set page background color: `{"docId":"d1","card":"background","property":"color","value":"#FFFFFF","isColor":true}`

### `report.page.setCanvas`

**Set Page Canvas.** Configures a page's canvas size preset/dimensions, background, and wallpaper (`outspace`).

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `page` (optional) | string \| null |  |
| `pageId` (optional) | integer \| null |  |
| `preset` (optional) | `"16:9"` \| `"4:3"` \| `"letter"` \| `"tooltip"` \| `"custom"` \| null |  |
| `width` (optional) | number \| null |  |
| `height` (optional) | number \| null |  |
| `background` (optional) | PageCanvasLayerParam \| null |  |
| `wallpaper` (optional) | PageCanvasLayerParam \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Set page canvas to 16:9 with white background: `{"docId":"d1","preset":"16:9","background":{"color":"#FFFFFF","transparency":0}}`

### `report.visual.analytics.upsert`

**Upsert Visual Analytics.** Creates or updates an analytics reference line, error bars, forecast, or anomaly detection configuration on a visual.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `page` (optional) | string \| null |  |
| `pageId` (optional) | integer \| null |  |
| `visual` (optional) | string \| null |  |
| `visualId` (optional) | integer \| null |  |
| `kind` | `"constant"` \| `"min"` \| `"max"` \| `"average"` \| `"median"` \| `"percentile"` \| `"trend"` \| `"errorBars"` \| `"forecast"` \| `"anomalies"` |  |
| `id` (optional) | string \| null |  |
| `config` (optional) | object |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `itemId` | string |  |

Examples:

- Add a forecast to a line chart: `{"docId":"d1","visual":"v1","kind":"forecast","config":{"show":true,"forecastLength":10,"confidenceLevel":0.95}}`

### `report.visual.analytics.delete`

**Delete Visual Analytics.** Removes an analytics reference line, error bars, forecast, or anomaly detection entry from a visual.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `page` (optional) | string \| null |  |
| `pageId` (optional) | integer \| null |  |
| `visual` (optional) | string \| null |  |
| `visualId` (optional) | integer \| null |  |
| `kind` | `"constant"` \| `"min"` \| `"max"` \| `"average"` \| `"median"` \| `"percentile"` \| `"trend"` \| `"errorBars"` \| `"forecast"` \| `"anomalies"` |  |
| `id` (optional) | string \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Delete a constant reference line: `{"docId":"d1","visual":"v1","kind":"constant","id":"constant-1"}`

### `report.interactions.set`

**Set Visual Interaction.** Sets or clears the cross-filter interaction mode (filter, highlight, none, default) between two visuals.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `page` (optional) | string \| null |  |
| `pageId` (optional) | integer \| null |  |
| `sourceVisual` | string |  |
| `targetVisual` | string |  |
| `mode` | `"filter"` \| `"highlight"` \| `"none"` \| `"default"` |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Disable interaction from slicer to chart: `{"docId":"d1","sourceVisual":"s1","targetVisual":"c1","mode":"none"}`

### `report.visual.setDrillFilterOtherVisuals`

**Set Drill Filters Other Visuals.** Toggles whether drilling in a visual filters other visuals on the page.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `page` (optional) | string \| null |  |
| `pageId` (optional) | integer \| null |  |
| `visual` (optional) | string \| null |  |
| `visualId` (optional) | integer \| null |  |
| `enabled` | boolean |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Enable drill filtering other visuals: `{"docId":"d1","visual":"c1","enabled":true}`

### `report.visual.reorderZ`

**Reorder Visual Layer (Z-Order).** Brings forward, brings to front, sends backward, or sends to back selected visuals.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `page` (optional) | string \| null |  |
| `pageId` (optional) | integer \| null |  |
| `visuals` (optional) | string[] |  |
| `visualIds` (optional) | integer[] |  |
| `mode` | `"forward"` \| `"front"` \| `"backward"` \| `"back"` |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Bring visual to front: `{"docId":"d1","visuals":["v1"],"mode":"front"}`

### `report.visual.align`

**Align Visuals.** Aligns selected visuals to the page (when 1 visual) or selection bounds (when 2+ visuals).

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `page` (optional) | string \| null |  |
| `pageId` (optional) | integer \| null |  |
| `visuals` (optional) | string[] |  |
| `visualIds` (optional) | integer[] |  |
| `direction` | `"left"` \| `"center"` \| `"right"` \| `"top"` \| `"middle"` \| `"bottom"` |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Align visuals left: `{"docId":"d1","visuals":["v1","v2"],"direction":"left"}`

### `report.visual.distribute`

**Distribute Visuals.** Evenly distributes 3 or more selected visuals horizontally or vertically.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `page` (optional) | string \| null |  |
| `pageId` (optional) | integer \| null |  |
| `visuals` (optional) | string[] |  |
| `visualIds` (optional) | integer[] |  |
| `axis` | `"horizontal"` \| `"vertical"` |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Distribute horizontally: `{"docId":"d1","visuals":["v1","v2","v3"],"axis":"horizontal"}`

### `report.visual.group`

**Group Visuals.** Groups 2 or more visuals into a visual group.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `page` (optional) | string \| null |  |
| `pageId` (optional) | integer \| null |  |
| `visuals` (optional) | string[] |  |
| `visualIds` (optional) | integer[] |  |
| `groupName` (optional) | string \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Group two visuals: `{"docId":"d1","visuals":["v1","v2"]}`

### `report.visual.ungroup`

**Ungroup Visuals.** Dissolves a visual group, returning its direct children to the page.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `page` (optional) | string \| null |  |
| `pageId` (optional) | integer \| null |  |
| `group` (optional) | string \| null |  |
| `groupId` (optional) | integer \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Ungroup a group: `{"docId":"d1","group":"group_1"}`

### `report.visual.mergeGroups`

**Merge Visual Groups.** Merges 2 or more visual groups into the first group.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `page` (optional) | string \| null |  |
| `pageId` (optional) | integer \| null |  |
| `groups` (optional) | string[] |  |
| `groupIds` (optional) | integer[] |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Merge two groups: `{"docId":"d1","groups":["group_1","group_2"]}`

### `report.page.setMobileLayout`

**Set Page Mobile Layout.** Saves or clears the 9:16 mobile layout configuration for a report page.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `page` (optional) | string \| null |  |
| `pageId` (optional) | integer \| null |  |
| `layout` (optional) | any | Mobile layout JSON (`{ visuals: [{ name, x, y, width, height, hidden }] }`), or null to clear. |
| `placed` (optional) | MobileRectParam[] \| null | Placed mobile rectangles (alternative to `layout`). |
| `autoStack` (optional) | boolean | Automatically stack visible visuals in desktop reading order. |
| `stylableHeader` (optional) | boolean \| null | Account for stylable visual header height during `autoStack` (default `true`). |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Set mobile layout: `{"docId":"d1","layout":{"visuals":[{"name":"v1","x":0,"y":0,"width":324,"height":200}]}}`

### `report.bookmark.create`

**Create Bookmark.** Adds a new bookmark to the report, capturing current canvas state if explorationState is omitted.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `displayName` (optional) | string \| null |  |
| `page` (optional) | string \| null |  |
| `selectedVisuals` (optional) | string[] \| null |  |
| `options` (optional) | any |  |
| `explorationState` (optional) | any |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Create a bookmark: `{"docId":"d1","displayName":"Q1 Overview"}`

### `report.bookmark.update`

**Update Bookmark.** Updates an existing bookmark's options or recaptures its exploration state from the canvas.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `bookmark` | string |  |
| `page` (optional) | string \| null |  |
| `selectedVisuals` (optional) | string[] \| null |  |
| `options` (optional) | any |  |
| `explorationState` (optional) | any |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Update bookmark: `{"docId":"d1","bookmark":"Q1 Overview","options":{"suppressData":false}}`

### `report.bookmark.rename`

**Rename Bookmark.** Renames a bookmark or bookmark group.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `bookmark` | string |  |
| `newName` | string |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Rename bookmark: `{"docId":"d1","bookmark":"Bookmark 1","newName":"Executive Summary"}`

### `report.bookmark.delete`

**Delete Bookmark.** Deletes a bookmark or bookmark group from the report.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `bookmark` | string |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Delete bookmark: `{"docId":"d1","bookmark":"Bookmark 1"}`

### `report.bookmark.group`

**Group Bookmarks.** Groups one or more bookmarks into a bookmark group.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `groupName` | string |  |
| `bookmarks` | string[] |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Group bookmarks: `{"docId":"d1","groupName":"Views","bookmarks":["Overview","Details"]}`

### `report.bookmark.setOptions`

**Set Bookmark Options.** Updates Data, Display, Current page, and All/Selected visuals flags on a bookmark.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `bookmark` | string |  |
| `captureData` (optional) | boolean \| null |  |
| `captureDisplay` (optional) | boolean \| null |  |
| `captureCurrentPage` (optional) | boolean \| null |  |
| `targetVisuals` (optional) | BookmarkTargetVisualsParam \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Disable Display capture: `{"docId":"d1","bookmark":"Bookmark 1","captureDisplay":false}`

### `report.bookmark.reorder`

**Reorder Bookmarks.** Reorders bookmarks at the root level or inside a bookmark group.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `orderedIds` | string[] |  |
| `groupId` (optional) | string \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Reorder root bookmarks: `{"docId":"d1","orderedIds":["b2","b1"]}`

### `report.bookmark.ungroup`

**Ungroup Bookmarks.** Ungroups a bookmark group, promoting its children to the root list.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `groupId` | string |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Ungroup bookmarks: `{"docId":"d1","groupId":"group1"}`

### `report.slicer.setSyncGroup`

**Set Slicer Sync Group.** Assigns or clears a slicer's sync group across pages.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `page` (optional) | string \| null |  |
| `pageId` (optional) | integer \| null |  |
| `visual` (optional) | string \| null |  |
| `visualId` (optional) | integer \| null |  |
| `groupName` (optional) | string \| null | Sync group name, or null to unsync. |
| `fieldChanges` (optional) | boolean |  |
| `filterChanges` (optional) | boolean \| null |  |
| `syncFilter` (optional) | boolean | Legacy alias for `filterChanges`. |
| `syncVisible` (optional) | boolean | Legacy parameter (ignored in PBIR 2.7.0 `syncGroup` contract). |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Sync slicer: `{"docId":"d1","visual":"slicer1","groupName":"RegionSync","fieldChanges":true,"filterChanges":true}`

### `report.slicer.applySyncMatrix`

**Apply Slicer Sync Matrix.** Applies multi-page Sync Slicers matrix changes, cloning missing slicers and propagating selections.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `sourcePage` (optional) | string \| null |  |
| `sourcePageId` (optional) | integer \| null |  |
| `sourceVisual` (optional) | string \| null |  |
| `sourceVisualId` (optional) | integer \| null |  |
| `groupName` | string |  |
| `fieldChanges` (optional) | boolean |  |
| `filterChanges` (optional) | boolean |  |
| `pages` | SlicerSyncPageParam[] |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |
| `createdVisuals` | string[] |  |
| `updatedVisuals` | string[] |  |

Examples:

- Apply sync matrix: `{"docId":"d1","sourcePage":"1","sourceVisual":"slicer1","groupName":"RegionSync","pages":[{"page":"2","sync":true,"visible":true}]}`

### `report.filter.create`

**Create Filter.** Adds a new filter card on a report, page, or visual.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `scope` | `"report"` \| `"page"` \| `"visual"` | Filter container scope. |
| `page` (optional) | string \| null |  |
| `pageId` (optional) | integer \| null |  |
| `visual` (optional) | string \| null |  |
| `visualId` (optional) | integer \| null |  |
| `table` | string |  |
| `field` | string |  |
| `fieldKind` (optional) | `"column"` \| `"measure"` \| `"hierarchyLevel"` | Kind of model field targeted by a filter card. |
| `filterType` | `"categorical"` \| `"advanced"` \| `"topN"` \| `"relativeDate"` \| `"relativeTime"` \| `"tuple"` | Filter card type. |
| `config` (optional) | any |  |
| `displayName` (optional) | string \| null |  |
| `isLocked` (optional) | boolean |  |
| `isHidden` (optional) | boolean |  |
| `requireSingleSelection` (optional) | boolean |  |
| `isInvertedSelectionMode` (optional) | boolean |  |
| `howCreated` (optional) | string \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |
| `filterName` | string |  |

Examples:

- Add a page categorical filter: `{"docId":"d1","scope":"page","page":"1","table":"Store","field":"Region","filterType":"categorical","config":{"values":["East"]}}`

### `report.filter.update`

**Update Filter.** Updates an existing filter's type, condition, visibility, lock, or display name.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `scope` | `"report"` \| `"page"` \| `"visual"` | Filter container scope. |
| `page` (optional) | string \| null |  |
| `pageId` (optional) | integer \| null |  |
| `visual` (optional) | string \| null |  |
| `visualId` (optional) | integer \| null |  |
| `filterName` | string |  |
| `filterType` (optional) | `"categorical"` \| `"advanced"` \| `"topN"` \| `"relativeDate"` \| `"relativeTime"` \| `"tuple"` \| null |  |
| `config` (optional) | any |  |
| `clearCondition` (optional) | boolean |  |
| `displayName` (optional) | string \| null |  |
| `isLocked` (optional) | boolean \| null |  |
| `isHidden` (optional) | boolean \| null |  |
| `requireSingleSelection` (optional) | boolean \| null |  |
| `isInvertedSelectionMode` (optional) | boolean \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Lock and rename a filter: `{"docId":"d1","scope":"page","page":"1","filterName":"f1","isLocked":true,"displayName":"Region"}`

### `report.filter.delete`

**Delete Filter.** Removes a filter card from a report, page, or visual.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `scope` | `"report"` \| `"page"` \| `"visual"` | Filter container scope. |
| `page` (optional) | string \| null |  |
| `pageId` (optional) | integer \| null |  |
| `visual` (optional) | string \| null |  |
| `visualId` (optional) | integer \| null |  |
| `filterName` | string |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Delete a page filter: `{"docId":"d1","scope":"page","page":"1","filterName":"f1"}`

### `report.filter.reorder`

**Reorder Filters.** Reorders filter cards in a scope and switches its sort order to Custom.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `scope` | `"report"` \| `"page"` \| `"visual"` | Filter container scope. |
| `page` (optional) | string \| null |  |
| `pageId` (optional) | integer \| null |  |
| `visual` (optional) | string \| null |  |
| `visualId` (optional) | integer \| null |  |
| `orderedNames` | string[] |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Reorder page filters: `{"docId":"d1","scope":"page","page":"1","orderedNames":["f2","f1"]}`

### `report.filter.setSortOrder`

**Set Filter Sort Order.** Sets how filter cards in a scope are sorted (ascending, descending, or custom).

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `scope` | `"report"` \| `"page"` \| `"visual"` | Filter container scope. |
| `page` (optional) | string \| null |  |
| `pageId` (optional) | integer \| null |  |
| `visual` (optional) | string \| null |  |
| `visualId` (optional) | integer \| null |  |
| `sortOrder` | `"ascending"` \| `"descending"` \| `"custom"` | Filter pane sort order for a scope. |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Sort page filters ascending: `{"docId":"d1","scope":"page","page":"1","sortOrder":"ascending"}`

### `report.filter.clearAll`

**Clear All Filters.** Clears all filter conditions in a scope while keeping the filter cards.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `scope` | `"report"` \| `"page"` \| `"visual"` | Filter container scope. |
| `page` (optional) | string \| null |  |
| `pageId` (optional) | integer \| null |  |
| `visual` (optional) | string \| null |  |
| `visualId` (optional) | integer \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Clear all page filters: `{"docId":"d1","scope":"page","page":"1"}`

### `report.selection.setVisibility`

**Set Visual Visibility.** Shows or hides one or more visuals on a page and clears highlights when hiding.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `page` (optional) | string \| null |  |
| `pageId` (optional) | integer \| null |  |
| `visuals` (optional) | string[] |  |
| `visualIds` (optional) | integer[] |  |
| `hidden` | boolean |  |
| `keepSelection` (optional) | boolean |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Hide two visuals: `{"docId":"d1","page":"1","visuals":["v1","v2"],"hidden":true}`

### `report.selection.rename`

**Rename Visual or Group.** Renames a visual's title or a visual group's display name in the Selection Pane.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `page` (optional) | string \| null |  |
| `pageId` (optional) | integer \| null |  |
| `visual` (optional) | string \| null |  |
| `visualId` (optional) | integer \| null |  |
| `displayName` | string |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Rename a visual: `{"docId":"d1","page":"1","visual":"v1","displayName":"Sales by Region"}`

### `report.selection.setZOrder`

**Set Visual Z-Order.** Moves a visual relative to neighbors or applies an explicit layer order using midpoint spacing.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `page` (optional) | string \| null |  |
| `pageId` (optional) | integer \| null |  |
| `visual` (optional) | string \| null |  |
| `visualId` (optional) | integer \| null |  |
| `beforeVisual` (optional) | string \| null |  |
| `beforeVisualId` (optional) | integer \| null |  |
| `afterVisual` (optional) | string \| null |  |
| `afterVisualId` (optional) | integer \| null |  |
| `orderedVisuals` (optional) | string[] \| null |  |
| `orderedVisualIds` (optional) | integer[] \| null |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Reorder layers: `{"docId":"d1","page":"1","orderedVisuals":["v2","v1"]}`

### `report.selection.setTabOrder`

**Set Visual Tab Order.** Sets explicit tab order values, hides visuals from tab order (<0), or resets by position.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `page` (optional) | string \| null |  |
| `pageId` (optional) | integer \| null |  |
| `orderedVisuals` (optional) | string[] \| null |  |
| `orderedVisualIds` (optional) | integer[] \| null |  |
| `entries` (optional) | TabOrderEntryParam[] |  |
| `resetByPosition` (optional) | boolean |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Reset tab order by position: `{"docId":"d1","page":"1","resetByPosition":true}`

### `report.selection.moveInTree`

**Move Visuals in Selection Tree.** Moves visuals into a group, out to the page root, or merges them into an existing group.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string |  |
| `report` (optional) | string \| null |  |
| `page` (optional) | string \| null |  |
| `pageId` (optional) | integer \| null |  |
| `visuals` (optional) | string[] |  |
| `visualIds` (optional) | integer[] |  |
| `targetGroup` (optional) | string \| null |  |
| `targetGroupId` (optional) | integer \| null |  |
| `merge` (optional) | boolean |  |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Move visual to page root: `{"docId":"d1","page":"1","visuals":["v1"]}`

### `report.state.persist`

**Save reading state.** Writes the applied slicer selections and changed filters into the report as one undoable edit, so a save keeps them; refused when persistent filters are off.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `report` (optional) | string \| null | Report: name (exact, case-insensitive, or a unique part) or 1-based index. Default: the first report. |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `visuals` | string[] | The slicers (visual names) whose applied selection is now saved. |
| `filters` | string[] | The filter cards (filter names) whose condition is now saved. |
| `skipped` | string[] | Selections and filters that cannot be saved, with the reason. |

Examples:

- Keep the slicer selections: `{"docId":"d1"}`

### `doc.applyEdits`

**Apply document edits.** Applies a group of document edits atomically as one undoable history step.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `edits` | EditOperation[] | Edits applied atomically and undone as one history step. Names are resolved against the document before the first edit. |
| `label` (optional) | string \| null | The history step's label (`doc.history` `undoLabel` and `redoLabel`, at most 200 characters); default `Apply document edits`. |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Update a measure and its description: `{"docId":"d1","edits":[{"type":"setMeasureExpression","measureId":42,"expression":"SUM(Orders[Amount])"},{"type":"setDescription","objectId":42,"text":"Total amount"}]}`
- Rename and edit a measure as one labelled step: `{"docId":"d1","label":"Edit measure 'Sales'","edits":[{"type":"renameObject","objectId":42,"newName":"Sales"},{"type":"updateMeasure","measureId":42,"expression":"SUM(Orders[Amount])"}]}`

### `doc.undo`

**Undo document edit.** Undoes the latest document edit.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Undo the latest edit: `{"docId":"d1"}`

### `doc.redo`

**Redo document edit.** Reapplies the latest undone document edit.

_mutates the document, agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |

Result:

| Field | Type | Description |
|---|---|---|
| `changed` | boolean |  |
| `revision` | integer |  |
| `dirty` | boolean |  |
| `changedObjectIds` | integer[] |  |
| `recalculated`? | RecalculatedOut[] | The calculated tables and columns the edit recomputed over the loaded data, in order (absent when none); a failed one has no values until an edit or a refresh computes it again. |
| `warnings`? | string[] | `doc.applyEdits`: problems that did not stop the edits (a measure's DAX that does not parse); absent when none. |

Examples:

- Redo the latest undone edit: `{"docId":"d1"}`

### `doc.history`

**Document edit history.** Returns the document revision, dirty state and undo/redo availability.

_agent-safe; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |

Result:

| Field | Type | Description |
|---|---|---|
| `revision` | integer |  |
| `dirty` | boolean |  |
| `canUndo` | boolean |  |
| `canRedo` | boolean |  |
| `undoLabel`? | string \| null |  |
| `redoLabel`? | string \| null |  |

Examples:

- Current edit history: `{"docId":"d1"}`

### `doc.save`

**Save.** Saves the edits into the opened PBIP project, writing only changed files; files changed on disk since the open are a conflict unless overwrite.

_mutates the document, agent-safe, writes files; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `overwrite` (optional) | boolean | Save even if project files changed on disk since the open or last save: files DashCraft writes get the document's version, other files are kept. Without it such a save fails with `conflict`. |

Result:

| Field | Type | Description |
|---|---|---|
| `projectDir` | string | The project folder. |
| `written` | string[] | Files written, relative to the project folder. |
| `deleted` | string[] | Files deleted (e.g. the `.tmdl` file of a renamed table). |
| `overwritten` | FileChangeOut[] | Files changed on disk since the open or last save (only with `overwrite`). |
| `revision` | integer | The revision saved. |
| `dirty` | boolean | Whether the document has edits after the save (always `false`). |

Examples:

- Save the edits: `{"docId":"d1"}`
- Save over external changes: `{"docId":"d1","overwrite":true}`

### `doc.saveAs`

**Save As.** Saves the document, edits included, as a new PBIP project from any format and continues editing there: later doc.save writes to it; imported data is not carried over.

_mutates the document, long-running, agent-safe, writes files; since 0.3.0._

Parameters:

| Field | Type | Description |
|---|---|---|
| `docId` | string | The document id from `doc.open` (`d1`, …). |
| `outDir` | string | The new project folder (created if missing; must be empty unless `overwrite`). |
| `overwrite` (optional) | boolean | Write into a non-empty folder (files with the same paths are replaced, others kept). |

Result:

| Field | Type | Description |
|---|---|---|
| `projectDir` | string | The new project folder. |
| `pbipFile` | string | The project's `.pbip` file, relative to `projectDir`. |
| `files` | string[] | Files written, relative to `projectDir`. |
| `bytes` | integer |  |
| `previousFormat` | string | The format the document had before (`pbix`, `pbit`, `pbip`, …). |
| `revision` | integer | The revision saved. |
| `dirty` | boolean | Whether the document has edits after the save (always `false`). |
| `warnings` | string[] | What the new project does not carry over (imported data, a local data cache). |

Examples:

- Save as a new project: `{"docId":"d1","outDir":"target/tmp/acme-copy"}`
- Into an existing folder: `{"docId":"d1","outDir":"target/tmp/acme-copy","overwrite":true}`
