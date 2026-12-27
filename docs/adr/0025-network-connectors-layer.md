# ADR-0025: Opt-in network & cloud connectors layer (`pbi-net`)

- Status: Accepted
- Date: 2026-12-04
- Deciders: DashCraft maintainers
- Related: [ADR-0007](0007-command-registry.md) (command registry), [ADR-0008](0008-ai-layer.md) (opt-in AI layer)

## Context

DashCraft is offline-first by construction (`cargo xtask layers` enforces that no crate except `pbi-ai` and its front-end dependents links an HTTP/TLS client or OS keychain crate). However, Power BI Desktop authors also connect to cloud and enterprise data sources (`Web`, `OData`, `SQL Server`, `Dataverse`, `Analysis Services`, `OneLake catalog`, `Dataflows`) and publish reports to Power BI / Fabric workspaces.

Putting network or keychain dependencies into `pbi-core`, `pbi-m`, `pbi-session`, or `pbi-ops` would break the offline-by-construction guarantee for all default builds and MCP/agent environments.

## Decision

1. **New Layer 5 plugin crate `pbi-net`**: Positioned alongside `pbi-ops` and `pbi-ai` with allowed intra-layer edge `pbi-net → pbi-ops`. `Registry::default_catalog()` remains 100% offline. Front ends opt in via `pbi_net::register(&mut registry)` (or `pbi_net::net_catalog()`).
2. **Enabled by default + explicit per-host consent**: `NetSettings::enabled` defaults to `true` (and can still be disabled via `net.settings.set` with `{"enabled": false}`). Every network connector call or publish action requires `enabled == true` and a matching recorded `NetConsent { connector, endpointHost, grantedAt, grantedBy }`.
3. **Keychain-only credentials**: Secrets (bearer tokens, SAS keys, basic/SQL passwords) are stored exclusively in the OS keychain (`keyring`, service `dashcraft`, account `net:<connector-id>`) or `MemorySecretStore` in tests. Secrets are wrapped in `NetSecret` (redacted `Debug`, no `Serialize`) and never appear in settings, logs, previews, or error messages.
4. **Supported connectors**: `web` (`Web.Contents`), `odata` (`OData.Feed`), `sql_server` (`Sql.Database`), `dataverse` (`CommonDataService.Database`), `analysis_services` (`AnalysisServices.Database`), `onelake` (`OneLake.Contents` / `OneLake.SqlAnalytics` across `Datasets`, `Datamarts`, `Lakehouses`, `Warehouses`, `KQL`, `SQL DB`, `Warehouse snapshots`), and `dataflows` (`PowerBI.Dataflows`).
5. **Preview before connect**: `net.connector.preview` works even when disabled and returns the exact endpoint, redacted headers, and generated M expression without opening a socket.
6. **Supply chain**: `xtask/src/layers.rs` adds `pbi-net` to `LAYERS[5]`, `INTRA_LAYER` (`pbi-net → pbi-ops`), and `NETWORK_CRATES`.

## Alternatives considered

- Adding HTTP/TLS directly to `pbi-m`: would make `pbi-m` (an `ISOLATED` crate) depend on `ureq`/`rustls` and break offline guarantees for all callers.
- Sharing `pbi-ai` for data connectors: mixes LLM prompt/provider contracts with tabular data-source connectors and OneLake/Publish flows.

## Consequences

- `cargo xtask layers` continues to enforce that `pbi-model`, `pbi-m`, `pbi-core`, `pbi-session`, `pbi-render`, and `pbi-ops` remain network-free.
- All `net.*` capabilities are exposed uniformly through `pbi-ops` for CLI, RPC, MCP, and the desktop app.
