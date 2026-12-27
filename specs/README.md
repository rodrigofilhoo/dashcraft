# Plano de Especificações — Paridade Completa DashCraft ↔ Power BI Desktop

Este diretório contém o plano técnico completo, consolidado por domínio, de tudo o que ainda falta implementar no **DashCraft** para atingir paridade funcional e arquitetural com o **Power BI Desktop**.

Cada especificação é autônoma, parte do estado real do código atual no repositório e detalha:
1. **Objetivo e escopo** do domínio.
2. **Estado atual e gaps exatos no código** (caminhos de arquivos, módulos e limitações verificadas).
3. **Arquitetura por camadas** (respeitando a hierarquia L0 → L6 verificada por `cargo xtask layers`).
4. **Contratos de domínio**: alterações em `pbi-model` (AST e `Command` reversível com undo/redo) e comandos tipados em `pbi-ops` / `pbi-net` / `pbi-ai` (parâmetros `camelCase`, `deny_unknown_fields`, retornos e eventos).
5. **Motor / Renderizador / Conectividade**: algoritmos, estruturas de dados e regras de segurança/desempenho.
6. **Interface Desktop (`app/`)**: componentes Svelte 5, IPC `tauri-specta`, interações e atalhos.
7. **Critérios de aceite** mensuráveis.
8. **Plano de testes automatizados** (unitários, integração, snapshot/golden, fuzzing e UI/acessibilidade).

---

## Mapa das Especificações

| # | Spec | Domínio | Camadas / Crates Principais | Dependências |
|---|---|---|---|---|
| 01 | [01-report-authoring-core.md](./01-report-authoring-core.md) | Criação de relatório (`File → New`), drag-and-drop de campos, guias inteligentes, textbox rico, ações de botão/forma, sort persistido, tooltips/drillthrough authoring, multi-ponto Ctrl+click | `pbi-model`, `pbi-pbir`, `pbi-ops`, `pbi-render`, `app` | — |
| 02 | [02-filters-selection-bookmarks-slicers.md](./02-filters-selection-bookmarks-slicers.md) | Painel de Filtros (CRUD + avançados/TopN/relativos), Painel de Seleção editável, Bookmarks completos, Sync Slicers multi-página | `pbi-model`, `pbi-session`, `pbi-ops`, `pbi-render`, `app` | 01 |
| 03 | [03-format-analytics-and-conditional-formatting.md](./03-format-analytics-and-conditional-formatting.md) | Format Pane com controles nativos, Analytics Pane (linhas, forecast, anomalias), Small Multiples completo, Formatação Condicional total (`fx` texto, ícones, Web URL, séries) | `pbi-model`, `pbi-pbir`, `pbi-ops`, `pbi-render`, `app` | 01, 02 |
| 04 | [04-mobile-layout-and-report-export.md](./04-mobile-layout-and-report-export.md) | Editor e renderização de Layout Mobile 9:16, Exportação PDF e PowerPoint (`.pptx`), Impressão | `pbi-model`, `pbi-ops`, `pbi-render`, `dashcraft-cli`, `app` | 01, 03 |
| 05 | [05-visuals-maps-ai-and-fidelity.md](./05-visuals-maps-ai-and-fidelity.md) | Ribbon/Gantt/HeatMap completos, Play Axis, Mapas geográficos reais (GeoJSON/TopoJSON/tiles), Visuais Analíticos e IA reais, Golden SSIM e tipografia DIN | `pbi-render`, `pbi-dax`, `pbi-ops`, `pbi-net`, `app` | 03 |
| 06 | [06-power-query-editor-and-m-engine.md](./06-power-query-editor-and-m-engine.md) | Power Query Editor completo (Merge/Append, Pivot/Unpivot, Column from Examples, Dependencies), ~540 funções M restantes, Decimal, culturas, streaming, Formula Firewall, Excel/PDF/`DataMashup` | `pbi-m`, `pbi-core`, `pbi-session`, `pbi-ops`, `app` | — |
| 07 | [07-data-connectors-and-query-folding.md](./07-data-connectors-and-query-folding.md) | Conectores nativos de bancos e SaaS (SQL Server, Postgres, MySQL, Oracle, Snowflake, Databricks, BigQuery, SharePoint, Dataverse, AS/XMLA, OData/Web completos, Azure Storage), Query Folding e Gateway | `pbi-m`, `pbi-net`, `pbi-session`, `pbi-ops`, `app` | 06, 11 |
| 08 | [08-dax-engine-and-semantic-modeling.md](./08-dax-engine-and-semantic-modeling.md) | Auto-exist exato, `DEFINE COLUMN`, UDF `EXPR`, `NONVISUAL`, `ROLLUP`, Visual Calc `AXIS`/`RESET`, ~100+ funções DAX (`INFO.*`, financeiras, calendários), OLS em runtime, Perspectives, Translations, relacionamentos autorreferenciados | `pbi-model`, `pbi-dax`, `pbi-engine`, `pbi-session`, `pbi-ops` | — |
| 09 | [09-storage-modes-scale-and-directquery.md](./09-storage-modes-scale-and-directquery.md) | DirectQuery, Direct Lake, Composite/Dual, Live Connection (`byConnection`/XMLA), Incremental Refresh (`refreshPolicy`), Aggregations (`alternateOf`), motor comprimido multithread para 10M+ linhas | `pbi-model`, `pbi-engine`, `pbi-dax`, `pbi-session`, `pbi-net`, `pbi-ops` | 07, 08 |
| 10 | [10-model-dax-tmdl-and-table-views.md](./10-model-dax-tmdl-and-table-views.md) | Model View editável (`diagramLayout.json`, edição em lote, Perspectives/Translations/OLS), DAX Query View com IntelliSense + Update Model, TMDL View com IntelliSense + script-to-tab, Table View com filtros Excel e edição Enter Data | `pbi-model`, `pbi-core`, `pbi-ops`, `app` | 08 |
| 11 | [11-cloud-auth-fabric-and-publish.md](./11-cloud-auth-fabric-and-publish.md) | OAuth2/Entra ID (MSAL/PKCE/Device Code), Publicação real no Power BI Service e Fabric (Item Definition / PBIX multipart), Download de workspaces, OneLake Data Hub completo, Purview MIP e capacidades restantes do `pbi-ai` | `pbi-net`, `pbi-ai`, `pbi-core`, `pbi-ops`, `app` | 07, 12 |
| 12 | [12-file-formats-pbix-write-and-interop.md](./12-file-formats-pbix-write-and-interop.md) | Gravação completa de `.pbix` (encoders XPress9, ABF, SQLite, VertiPaq), `DataMashup` writer/round-trip, migração Report/Layout legado → PBIR, multi-modelo PBIP no app (`extraModels`), interoperabilidade bidirecional | `pbi-vertipaq`, `pbi-pbir`, `pbi-tmdl`, `pbi-tmsl`, `pbi-core`, `pbi-ops`, `app` | 06 |
| 13 | [13-extensibility-sandbox-custom-visuals-and-scripts.md](./13-extensibility-sandbox-custom-visuals-and-scripts.md) | Host sandboxed para Custom Visuals (`.pbiviz`), runtime opt-in isolado para visuais R e Python, renderizador `.rdl` (Paginated Report), Power Apps/Automate embed e conectores customizados `.mez`/`.pqx` | `pbi-core`, `pbi-render`, `pbi-ops`, `pbi-net`, `app` | 01, 03, 05 |
| 14 | [14-desktop-polish-accessibility-packaging-and-distribution.md](./14-desktop-polish-accessibility-packaging-and-distribution.md) | Menus nativos do SO, múltiplas janelas (Power Query + múltiplos documentos), auto-updater (`tauri-plugin-updater`), i18n completo, acessibilidade WCAG 2.2 AA, assinatura/notarização, ARM64 Win/Linux, CI/fuzz/perf 1.0 | `app`, `xtask`, `fuzz`, `perf`, `.github` | 01–13 |

---

## Grafo de Dependências e Ondas de Execução

```mermaid
flowchart TD
    S01["01 Report Authoring Core"] --> S02["02 Filters, Selection, Bookmarks, Slicers"]
    S01 --> S03["03 Format, Analytics & CF"]
    S02 --> S03
    S01 --> S04["04 Mobile Layout & Export"]
    S03 --> S04
    S03 --> S05["05 Visuals, Maps & AI Visuals"]

    S06["06 Power Query & M Engine"] --> S07["07 Connectors & Query Folding"]
    S06 --> S12["12 Formats, PBIX Write & Interop"]

    S08["08 DAX Engine & Enterprise Modeling"] --> S09["09 DirectQuery & Scale 10M+"]
    S07 --> S09
    S08 --> S10["10 Model, DAX, TMDL & Table Views"]

    S07 --> S11["11 Cloud Auth, Fabric & Publish"]
    S12 --> S11

    S01 --> S13["13 Sandbox: .pbiviz, R/Python & Extensibility"]
    S03 --> S13
    S05 --> S13

    S04 --> S14["14 Desktop Polish, i18n, A11y & Packaging 1.0"]
    S09 --> S14
    S10 --> S14
    S11 --> S14
    S13 --> S14
```

### Ondas recomendadas

1. **Onda 1 — Paridade de Autoria Offline (PBIP):** Specs `01`, `02`, `03`, `04` (relatório) em paralelo com `06` (Power Query/M) e `08` (DAX/Modelagem).
2. **Onda 2 — Editores Avançados, Visuais e Formatos:** Specs `05` (visuais/mapas/IA), `10` (Model/DAX/TMDL/Table views) e `12` (gravação `.pbix`, `DataMashup` round-trip, migração legada).
3. **Onda 3 — Dados Corporativos, Escala e Nuvem:** Specs `07` (conectores/folding), `09` (DirectQuery/Direct Lake/10M+ linhas) e `11` (Entra ID, Fabric/Service Publish/Download).
4. **Onda 4 — Extensibilidade e Release 1.0:** Specs `13` (sandbox `.pbiviz`/R/Python) e `14` (menus nativos, multi-janela, i18n, WCAG 2.2 AA, assinatura e empacotamento).

---

## Regras Arquiteturais Comuns a Todas as Specs

- **Registry-first:** toda nova capacidade deve existir primeiro como comando tipado em `pbi-ops` (ou `pbi-net` / `pbi-ai` quando opt-in de rede/IA), com `#[serde(rename_all = "camelCase", deny_unknown_fields)]`, esquema JSON gerado e atualização de `docs/COMMANDS.md` e `app/src/lib/ops.gen.ts`.
- **Respeito às camadas (`cargo xtask layers`):** dependências apontam somente para baixo (`L6 → L5 → L4 → L3 → L2 → L1 → L0`). HTTP/TLS/keychain permanecem restritos a `pbi-net`, `pbi-ai` e front-ends; crates de UI permanecem restritos a `dashcraft-app`.
- **Edições reversíveis:** toda mutação de documento passa por `pbi_model::Command` com inverso exato para Undo/Redo e incremento atômico de revisão no `Workspace`.
- **Segurança de entrada:** zero `unsafe`, zero `unwrap`/`expect`/`panic!` fora de testes; todo novo parser/decodificador ou encoder ganha alvo em `fuzz/fuzz_targets/`.
- **Validação obrigatória por spec:** `cargo fmt --all --check`, `cargo xtask layers`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test`, `(cd app && npm run check && npm run lint && npm run build)` e `cargo xtask perf` sem regressões.
