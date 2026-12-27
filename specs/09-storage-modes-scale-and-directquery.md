# Spec 09 — DirectQuery, Direct Lake, Composite/Live Models e Motor em Escala (10M+ Linhas)

## 1. Objetivo e Escopo

Eliminar as limitações de modo "somente Import em memória descomprimida" do DashCraft: habilitar **DirectQuery**, **Direct Lake**, modelos **Composite / Dual** e **Live Connection (`byConnection` / XMLA)**, implementar **Incremental Refresh (`refreshPolicy`)** e **Aggregations (`alternateOf`)**, e evoluir o `pbi-engine` para armazenar e consultar **10M+ linhas** com compressão em memória, paralelismo por segmentos e uso controlado de RAM.

---

## 2. Estado Atual e Gaps no Código

| Capacidade | Situação Atual no Código | Gap Exato |
|---|---|---|
| Modos de armazenamento (`Import`, `DirectQuery`, `Dual`, `DirectLake`, `Push/Entity`) | `crates/pbi-session/src/refresh/plan.rs` pula explicitamente todas as partições não-Import com `Source::Skip("DirectQuery, Direct Lake and entity partitions are not available offline")`. | Implementar execução real por modo de partição: pushdown SQL para DirectQuery, leitura direta de tabelas Delta/Parquet no OneLake para Direct Lake, roteamento inteligente Dual e gerenciamento de Storage Mode por tabela. |
| Live Connection (`byConnection` / XMLA) | `pbi-core` detecta `ModelStatus::Remote`, mas não há execução de queries nem renderização de visuais contra o modelo remoto. | Conectar `QueryEnv` / `pbi-session` ao cliente XMLA/DAX de `pbi-net` (Spec 07/11) para descobrir esquema remoto (`DISCOVER_CSDL` / `MDSCHEMA_*`) e executar queries DAX (`EVALUATE ...`) remotamente, permitindo visualização e autoria de relatórios thin-report sobre modelos remotos. |
| Composite Models & Aggregations (`alternateOf`) | Inexistente no `pbi-engine` e `pbi-dax`. | Implementar planejador híbrido (partes da query resolvidas no VertiPaq/Arrow local + subqueries SQL/XMLA remotas + join limitado na camada de fórmula) e roteamento automático de agregações quando a granularidade da query é satisfeita por tabela marcada com `alternateOf`. |
| Incremental Refresh (`refreshPolicy`) e Hybrid Tables | Lido como partição desconhecida; ignorado no refresh. | Interpretar `refreshPolicy` (`rollingWindowGranularity`, `rollingWindowPeriods`, `incrementalGranularity`, `incrementalPeriods`, `pollingExpression`, `sourceExpression`) para gerar/atualizar apenas partições dentro da janela incremental, preservando partições históricas em cache local e mantendo partição mais recente em DirectQuery quando Hybrid Table. |
| Escala 10M+ linhas (`crates/pbi-engine`) | Tabelas ficam em `RecordBatch`es Arrow descomprimidos com dicionários construídos sob demanda; scan single-thread na maior parte dos caminhos; sem spill-to-disk. | Introduzir armazenamento segmentado comprimido (segmentos de 1M–8M linhas com Dictionary + Bit-Pack + RLE em memória + estatísticas min/max/null-count por segmento para pruning), execução paralela por segmento (work-stealing), cache de disco (`.pbi/cache.abf` / Arrow IPC mmap) e orçamento de memória. |

---

## 3. Arquitetura por Camadas

- **L0 (`pbi-model`)**:
  - Tipagem completa de `PartitionMode` (`Import`, `DirectQuery`, `Dual`, `DirectLake`, `Push`), `RefreshPolicy`, `AlternateOf` em colunas (para Aggregations) e `Command`s (`SetTableStorageMode`, `SetRefreshPolicy`, `SetColumnAlternateOf`, `ManagePartitions`).
- **L1 (`pbi-engine`)**:
  - `crates/pbi-engine/src/storage/`:
    - `segment.rs`: `ColumnSegment` (codificação Dictionary+BitPack, RLE ou Value-Encoded, inspirado em layout colunar comprimido, convertível zero-copy ou por lote para Arrow quando DataFusion precisar).
    - `zone_map.rs`: metadados `min`, `max`, `has_nulls`, `row_count`, `distinct_count` por segmento (1M linhas) para saltar segmentos inteiros em filtros.
    - `parallel.rs`: pool dedicado de execução paralela por segmento com suporte a `CancellationToken` e limites de concorrência.
    - `spill.rs`: cache/mmap em `target/` ou diretório de cache do usuário para modelos maiores que a RAM configurada.
  - `crates/pbi-engine/src/remote.rs`: trait `RemoteQueryExecutor` (sem dependência de rede em L1!) para DirectQuery SQL e Live/DirectQuery DAX (XMLA).
- **L2 (`pbi-dax`)**:
  - `crates/pbi-dax/src/eval/planner.rs`: roteador de armazenamento:
    1. Tenta casar **User-Defined / Automatic Aggregation** (`alternateOf`) em modo Import primeiro.
    2. Se todas as tabelas da query forem Import/Dual em memória → executa no `pbi-engine` comprimido local.
    3. Se todas forem DirectQuery na mesma fonte → gera SQL nativo único (reutilizando `SqlDialect` da Spec 07) e executa via `RemoteQueryExecutor` com cache LRU configurável.
    4. Se for Composite (Import + DirectQuery ou 2 fontes distintas) → executa subplanos em paralelo, aplica *Limited Relationship* join na camada de fórmula com limite de linhas intermediárias configurável (padrão 1M, como Power BI Desktop).
    5. Se for Live Connection → envia a query `EVALUATE` diretamente ao endpoint XMLA.
- **L3 (`pbi-session`)**:
  - `crates/pbi-session/src/refresh/incremental.rs`: motor de janelas móveis (`RangeStart` / `RangeEnd`), polling expression (pula partições não modificadas) e persistência de partições históricas no cache local.
  - `crates/pbi-session/src/direct_lake.rs`: leitura de tabelas Delta Lake (`_delta_log` + Parquet) via `DataSourceHost` (Spec 07) carregando colunas sob demanda (*transcoding* lazy coluna-a-coluna para `ColumnSegment` comprimido).
- **L5 (`pbi-ops`)**: comandos `model.table.setStorageMode`, `model.table.setRefreshPolicy`, `model.table.setAggregations`, `model.partitions.{list,create,update,delete,refresh}`, `data.directQuery.clearCache`.
- **L6 (`app`)**: configuração de Storage Mode no `PropertiesPane.svelte` (Model View), diálogo **Incremental refresh**, diálogo **Manage aggregations**, diálogo **DirectQuery / Live Connection** ao abrir `byConnection` e barra de aviso ao converter Live → Composite (*Make changes to this model* / `model.enableLocalModeling`).

---

## 4. Contratos de Domínio (`pbi-ops`)

| Comando | Parâmetros (`camelCase`, `deny_unknown_fields`) | Retorno |
|---|---|---|
| `model.table.setStorageMode` | `{ docId, table, mode: "import" \| "directQuery" \| "dual" \| "directLake" }` | `{ revision, affectedRelatedTables[] }` |
| `model.table.setRefreshPolicy` | `{ docId, table, enabled, archivePeriods, archiveGranularity, incrementalPeriods, incrementalGranularity, detectChangesColumn?, hybridDirectQueryLatest?: boolean }` | `{ revision, generatedPartitions[] }` |
| `model.table.setAggregations` | `{ docId, aggTable, mappings: { aggColumn, detailTable, detailColumn, summarization: "groupBy" \| "sum" \| "count" \| "min" \| "max" \| "countTableRows" }[] }` | `{ revision }` |
| `model.partitions.refresh` | `{ docId, table, partitionNames?: string[], incrementalOnly?: boolean }` | `{ refreshedPartitions[], skippedPartitions[], rowCounts }` |
| `data.queryPlan.explain` | `{ docId, dax }` | `{ storageEnginesUsed[], aggregationHit?: string, generatedSql?: string, segmentPruningStats }` |

---

## 5. Metas de Desempenho em Escala (10M+ Linhas)

Novos cenários obrigatórios em `perf/budgets.toml` (`cargo xtask perf`):
- **`P20` — Ingestão e compressão de 10M linhas (tabela fato com 12 colunas):** uso de RAM comprimida ≤ 40% do equivalente Arrow descomprimido; carga ≤ 8 s.
- **`P21` — `SUMMARIZECOLUMNS` (5 medidas + filtro seletivo) sobre 10M linhas:** ≤ 250 ms (com segment pruning + group-by paralelo).
- **`P22` — Roteamento de Aggregation (`alternateOf`) sobre tabela fato de 10M linhas:** ≤ 15 ms (hit na tabela agregada sem tocar nos segmentos de detalhe).
- **`P23` — Scroll e ordenação de tabela/matriz sobre 10M linhas:** ≤ 5 ms por página.

---

## 6. Critérios de Aceite

- [ ] Modelos DirectQuery executam SQL pushdown real em bancos conectados (Spec 07), exibem dados em visuais e respeitam cache/query reduction sem importar a tabela inteira.
- [ ] Relatórios `byConnection` (Live Connection) conectam via XMLA (opt-in), carregam metadados e renderizam páginas interativas completas; *"Make changes to this model"* converte para modelo Composite local.
- [ ] Tabelas Direct Lake leem `_delta_log` + Parquet carregando apenas as colunas referenciadas sob demanda.
- [ ] `refreshPolicy` gera partições por janela temporal, atualiza apenas partições incrementais/alteradas e suporta Hybrid Tables.
- [ ] `alternateOf` redireciona automaticamente consultas compatíveis para tabelas agregadas (verificável via `data.queryPlan.explain`).
- [ ] Motor comprimido multithread carrega e consulta 10M+ linhas dentro dos budgets `P20`–`P23`.

---

## 7. Plano de Testes Automatizados

- **Unitários (`pbi-engine`, `pbi-dax`):** compressão/descompressão round-trip de `ColumnSegment` (Dictionary, RLE, BitPack, NULLs); segment pruning com zone maps; roteamento de `alternateOf` (hits e misses com fallback para detalhe); geração SQL de DirectQuery e joins Composite com `RemoteQueryExecutor` mock.
- **Integração (`pbi-session`, `pbi-ops`):** `incremental_refresh.rs` (simulação de avanço de relógio com `Clock` injetado verificando rotação de partições), `direct_lake_delta.rs` (fixture Delta Lake local em `target/tmp/`), `live_connection_mock.rs`.
- **Benchmarks (`perf/`):** cenários `P20`–`P23` em `cargo xtask perf`.
