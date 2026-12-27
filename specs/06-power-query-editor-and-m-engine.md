# Spec 06 — Power Query Editor Completo e Runtime M

## 1. Objetivo e Escopo

Levar o **Power Query Editor** e o motor de linguagem **M (`pbi-m`)** à paridade completa com o Power BI Desktop para transformações de dados, biblioteca padrão, fidelidade numérica/cultural, tratamento de erros por célula, streaming, Privacy Levels / Formula Firewall, leitores completos de Excel/PDF e decodificação completa de `DataMashup`.

---

## 2. Estado Atual e Gaps no Código

| Componente | Situação Atual no Código | Gap Exato |
|---|---|---|
| UI do Power Query Editor (`app/src/components/views/PowerQueryEditor.svelte`) | Modal funcional com lista de consultas, Applied Steps, formula bar, preview de 200 linhas, perfis de coluna, Advanced Editor (`m.format`/`m.diagnostics`) e ~10 transformações básicas (`query.applyTransform`). | Faltam UI e comandos para: **Merge Queries** (todos os 6 tipos de join + fuzzy), **Append Queries** (2 ou 3+ tabelas), **Pivot / Unpivot Columns**, **Column from Examples**, **Conditional Column**, **Index Column**, **Duplicate/Reference Query**, **Query Groups**, galerias completas de Text/Number/Date/Time/Duration/Structured Column (Expand/Aggregate), **Query Dependencies** (grafo visual), **Data Source Settings** e **Privacy Levels**. |
| Biblioteca Padrão M (`crates/pbi-m/src/stdlib/`) | **401 funções registradas** de ~941 do Power BI Desktop (~43%). | Faltam ~540 funções: fuzzy matching (`Table.FuzzyNestedJoin`, `Table.FuzzyGroup`, `Table.FuzzyJoin`), `Table.Profile`, `Table.View` e helpers, funções restantes de `Text.*`, `List.*`, `Number.*`, `Date.*`, `DateTime.*`, `DateTimeZone.*`, `Time.*`, `Duration.*`, `Binary.*`, `Record.*`, `Combiner.*`, `Splitter.*`, `Comparer.*`, `Replacer.*`, `Lines.*`, `Uri.*`, `Xml.*`, `Json.*`, `Diagnostics.*`. |
| Runtime M (`crates/pbi-m/src/eval/`) | Números são `f64`; listas/tabelas materializadas até `Limits::max_rows`; culturas ignoradas (`en-US`/invariant); células de erro falham conversão inteira para Arrow; sem Formula Firewall. | Implementar tipo numérico `Decimal` (128-bit fixo/precisão exata para literais e `Currency`), suporte real a **Culturas** (`pt-BR`, `de-DE`, `fr-FR`, etc. em parsing e `*.ToText`), **células com erro** convertidas para `NULL` no Arrow + tabela de relatório de erros por linha/coluna (como Desktop), **streaming lazy** em pipelines tabulares sem estourar `max_rows` no meio do pipeline, e **Formula Firewall / Privacy Levels** (`None`, `Public`, `Organizational`, `Private`). |
| Leitores locais (`crates/pbi-m/src/connectors/local.rs`, `crates/pbi-core/src/reader/data_mashup.rs`) | `Excel.Workbook` só lê planilhas `.xlsx`; `DataMashup` extrai `.m` mas só mede o tamanho em bytes de `Permissions`, `Metadata` e `PermissionBindings`. | Expandir `Excel.Workbook` para `.xls` (BIFF), `.xlsb`, Named Ranges e Tabelas Estruturadas (`ListObject`); implementar `Pdf.Tables` (extração tabular de PDF); parsear completamente `Permissions`, `Metadata` (`Config/Package.xml`) e `PermissionBindings` em `data_mashup.rs`. |

---

## 3. Arquitetura por Camadas

- **L0 (`pbi-model`)**: metadados de `QueryGroup`, `PrivacyLevel` por fonte de dados e flags `EnableLoad` / `IncludeInReportRefresh` em expressões/partições.
- **L1 (`pbi-m`)**:
  - `crates/pbi-m/src/value/decimal.rs`: `Decimal` de precisão exata (integrado em literais e `Currency.Type`/`Decimal.Type`).
  - `crates/pbi-m/src/culture/`: tabelas ICU/CLDR compactas de separadores decimais/milhar, formatos de data/hora, nomes de meses/dias e regras de parsing localizado.
  - `crates/pbi-m/src/eval/stream.rs`: iterador `TableStream` lazy em lotes (`RecordBatch` de 4.096–16.384 linhas) para `Table.SelectRows`, `Table.TransformColumns`, `Table.FirstN`, `Table.Skip`, `Table.Combine`, etc.
  - `crates/pbi-m/src/firewall.rs`: grafo de dependência de fontes + validação de combinação de Privacy Levels.
  - `crates/pbi-m/src/stdlib/`: módulos adicionais levando a cobertura de 401 → 900+ funções verificadas contra o catálogo M.
  - `crates/pbi-m/src/connectors/{excel_legacy.rs, pdf.rs}`: `.xls`/`.xlsb`/named ranges/tables e `Pdf.Tables`.
- **L2 (`pbi-core`)**: parser completo de `Config/Package.xml`, `Permissions` e `PermissionBindings` em `crates/pbi-core/src/reader/data_mashup.rs`.
- **L3 (`pbi-session`)**:
  - `crates/pbi-session/src/pq.rs`: motor completo de geração de etapas M (Merge, Append, Pivot, Unpivot, Conditional Column, Index Column, Column from Examples via síntese de programa por exemplos, Expand/Aggregate, Date/Time/Text/Number transforms), rastreamento de erros por célula (`LoadErrorReport`), e grafo de dependências de consultas.
- **L5 (`pbi-ops`)**: novos comandos `query.*` em `crates/pbi-ops/src/commands/pq.rs`.
- **L6 (`app`)**: reestruturação de `PowerQueryEditor.svelte` com ribbon próprio (Home, Transform, Add Column, View, Tools), barra de status de perfil/erros, diálogos dedicados (Merge, Append, Conditional Column, Column from Examples, Pivot, Query Dependencies, Data Source Settings) e Close & Apply transacional.

---

## 4. Contratos de Domínio (`pbi-ops/src/commands/pq.rs`)

| Comando | Parâmetros (`camelCase`, `deny_unknown_fields`) | Retorno |
|---|---|---|
| `query.merge` | `{ docId, leftQuery, rightQuery, leftKeys: string[], rightKeys: string[], joinKind: "leftOuter" \| "rightOuter" \| "fullOuter" \| "inner" \| "leftAnti" \| "rightAnti", fuzzy?: FuzzyOptions, asNewQuery?: string }` | `{ revision, queryName, stepName }` |
| `query.append` | `{ docId, queries: string[], asNewQuery?: string }` | `{ revision, queryName, stepName }` |
| `query.pivot` | `{ docId, query, namesColumn, valuesColumn, aggregation: "sum" \| "count" \| "min" \| "max" \| "avg" \| "median" \| "dontAggregate" }` | `{ revision, stepName }` |
| `query.unpivot` | `{ docId, query, mode: "selected" \| "other" \| "onlySelected", columns: string[], attributeName?, valueName? }` | `{ revision, stepName }` |
| `query.addConditionalColumn` | `{ docId, query, newColumnName, clauses: ConditionalClause[], elseValue }` | `{ revision, stepName }` |
| `query.addIndexColumn` | `{ docId, query, newColumnName, start: number, increment: number }` | `{ revision, stepName }` |
| `query.columnFromExamples.infer` | `{ docId, query, sourceColumns: string[], examples: { rowIndex: number, expected: string }[] }` | `{ inferredMExpression, previewValues[], confidence }` |
| `query.duplicate` / `query.reference` | `{ docId, sourceQuery, newName }` | `{ revision, queryName }` |
| `query.dependencies` | `{ docId }` | `{ nodes: QueryDepNode[], edges: QueryDepEdge[] }` |
| `query.privacy.set` | `{ docId, sourceKey: string, level: "none" \| "public" \| "organizational" \| "private" }` | `{ revision }` |
| `query.errors.list` | `{ docId, query? }` | `{ tables: { table, errorRowCount, sampleErrors[] }[] }` |
| `query.closeAndApply` | `{ docId, applyChanges: boolean }` | `{ revision, refreshedTables[], errors[] }` |

---

## 5. Detalhes Técnicos Críticos

1. **Column from Examples (`query.columnFromExamples.infer`):**
   - Motor determinístico de síntese por exemplos (estilo FlashFill) gerando expressões M legíveis e idiomáticas (`Text.Combine`, `Text.BeforeDelimiter`, `Text.AfterDelimiter`, `Text.Middle`, `Text.Upper`/`Lower`/`Proper`, `Date.Year`/`MonthName`, aritmética simples e condicionais), com preview imediato nas 200 linhas visíveis antes de confirmar.
2. **Tolerância a células com erro na conversão para Arrow:**
   - Durante a carga (`pbi-session/src/refresh/`), cada célula avaliada dentro de `try`: se retornar `MError`, grava `NULL` no array Arrow correspondente e registra `{ table, row_index, column, reason, message }` no `LoadErrorReport` (exibido no diálogo de Refresh com opção *"View errors"* criando consulta de auditoria).
3. **Fuzzy Matching (`Table.FuzzyNestedJoin` / `Table.FuzzyGroup`):**
   - Implementação de distância Jaccard/Jaro-Winkler/Levenshtein normalizada com parâmetros oficiais de M (`Threshold`, `IgnoreCase`, `IgnoreSpace`, `NumberOfMatches`, `TransformationTable`).
4. **Streaming & memória:**
   - Pipelines puros de linha/filtro processam em chunks de 8.192 linhas; apenas operadores bloqueantes (`Table.Sort`, `Table.Group`, `Table.Pivot`) materializam ou fazem spill controlado.

---

## 6. Critérios de Aceite

- [ ] Power Query Editor oferece ribbon completo (Home, Transform, Add Column, View) com Merge, Append, Pivot/Unpivot, Conditional Column, Index Column, Column from Examples, Query Groups, Enable Load, Query Dependencies e Close & Apply.
- [ ] Biblioteca M ultrapassa 900 funções com cobertura completa de `Table.*` (incluindo fuzzy matching, `Table.Profile`, `Table.View`), `Text.*`, `List.*`, `Number.*`, `Date.*`, `Binary.*`, `Combiner.*`, `Splitter.*`.
- [ ] Literais `Decimal` mantêm precisão exata (`9007199254740993` preservado), culturas (`pt-BR`, `en-US`, `de-DE`, etc.) parseiam/formatam datas e números corretamente, e células com erro carregam como `NULL` reportando contagem de erros sem abortar o refresh.
- [ ] `Excel.Workbook` lê `.xlsx`, `.xls`, `.xlsb`, tabelas e named ranges; `Pdf.Tables` extrai tabelas de PDFs; `data_mashup.rs` decodifica `Permissions`, `Metadata` e `PermissionBindings`.

---

## 7. Plano de Testes Automatizados

- **Unitários (`pbi-m`):** suites para `Decimal`, culturas multi-idioma, fuzzy matching, streaming de 500k linhas com teto de memória, Formula Firewall (combinação Private + Public bloqueada) e testes individuais para cada nova função M adicionada.
- **Parsers e Fuzz (`pbi-m`, `pbi-core`, `fuzz/`):** fuzz targets para `excel_legacy`, `pdf_tables` e `data_mashup` (expandido para `Permissions`/`Metadata`).
- **Integração (`crates/pbi-ops/tests/pq_phase6.rs` expandido):** Merge (6 join kinds + fuzzy), Append, Pivot/Unpivot, Column from Examples, Conditional/Index Column, Query Dependencies e carga com células de erro.
- **Performance (`perf/`):** manter `P05` (pipeline CSV 100k linhas) ≤ 250 ms e adicionar cenário de streaming 1M linhas.
