# ADR-0026: Opt-in Publish, Composite Model Conversion, Sensitivity Labels & Change Detection

- Status: Accepted
- Date: 2026-12-04
- Deciders: DashCraft maintainers
- Related: [ADR-0004](0004-desktop-ready-architecture.md), [ADR-0014](0014-serialization-contract.md), [ADR-0025](0025-network-connectors-layer.md)

## Context

Power BI Desktop supports:
- Publishing a `.pbip`/`.pbix` report and semantic model to a workspace (`Share → Publish`, Backstage `Publish`).
- Converting a live-connected (`byConnection`) report into a local composite model (`Make changes to this model` / `enableModeling`).
- Attaching and preserving Microsoft Purview Information Protection `Sensitivity` labels and `changeDetection` metadata on compatible models.

## Decision

1. **Opt-in Publish (`net.publish.preview` / `net.publish.execute`)**:
   - Lives in `pbi-net`. `net.publish.preview` packages metadata and reports payload size, target workspace, sensitivity label, and tables/reports without any network call.
   - `net.publish.execute` requires `NetSettings::enabled == true` and explicit consent for the target publish endpoint.
2. **Composite Model Conversion (`model.enableLocalModeling`)**:
   - Lives in `pbi-ops` / `pbi-model` as a reversible `Document` command (`EnableLocalModeling`).
   - Converts a report's `DatasetReference::ByConnection` metadata into a local `ByPath` reference and ensures the document has a local `Model` with `DirectQuery` / proxy metadata preserved in annotations so subsequent local modeling commands (measures, relationships, tables) work offline.
3. **Sensitivity Labels & Change Detection**:
   - `model.sensitivity.get` / `model.sensitivity.set` store and read the sensitivity label (`labelId`, `labelName`, `assignedAt`) via `model.annotations` (`dashcraft:sensitivityLabel` / `PBI_SensitivityLabel`), preserving round-trip fidelity (ADR-0014).
   - `model.changeDetection.get` / `model.changeDetection.set` store and read `changeDetection` configuration (`enabled`, `measure`, `refreshIntervalSeconds`) on compatible models via `model.annotations` (`dashcraft:changeDetection`).

## Alternatives considered

- Adding dedicated top-level TMDL keywords for custom sensitivity/change-detection state before TOM ground-truth verification: storing in `model.annotations` guarantees lossless TMDL/TMSL round-tripping under ADR-0014 and ADR-0029.

## Consequences

- Existing PBIP/TMDL/TMSL files round-trip unchanged when sensitivity or change detection is not modified.
- `Make changes to this model` works offline on any `byConnection` report and is undoable via `History`.
