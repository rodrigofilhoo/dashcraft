# Spec 12 — Formatos, Gravação de `.pbix`, Migração Legada e Interoperabilidade

## 1. Objetivo e Escopo

Fechar todas as lacunas de leitura, escrita e interoperabilidade de arquivos do ecossistema Power BI: implementar **gravação completa de `.pbix`** (encoders XPress9, ABF, `metadata.sqlitedb` e VertiPaq), **round-trip de `DataMashup`** em `.pbit` e `.pbix`, **migração automática de relatórios legados (`Report/Layout` / `report.json`) para PBIR** habilitando edição in-place, suporte **multi-modelo no app (`extraModels` em PBIP)** e upgrade/validação bidirecional de schemas com o Power BI Desktop.

---

## 2. Estado Atual e Gaps no Código

| Formato / Recurso | Situação Atual no Código | Gap Exato |
|---|---|---|
| Gravação de `.pbix` | Não existe (`pbi-vertipaq` tem apenas decoders XPress9, ABF, `metadata.sqlitedb` e VertiPaq IDF/Dictionary/HIDX). | Implementar encoders completos (XPress9 compressor, ABF writer, `metadata.sqlitedb` SQLite schema builder, VertiPaq IDF bit-pack/RLE + Dictionary + HIDX writer) e empacotador `.pbix` (`export_pbix` / `save_as_pbix`), com suporte opcional via feature flag se desejado. |
| `DataMashup` round-trip (`crates/pbi-core/src/reader/data_mashup.rs`, `save.rs`) | Leitura recém-adicionada extrai `.m` para `model.expressions`; `export_pbit` (`save.rs`) não escreve nem preserva `DataMashup`. | Implementar encoder MS-QDEFF (`crates/pbi-core/src/writer/data_mashup.rs`) gerando o pacote binário válido (`Version=0`, OPC ZIP com `Config/Package.xml`, `[Content_Types].xml`, `Formulas/Section1.m`, mais blocos `Permissions`, `Metadata`, `PermissionBindings`) e integrá-lo em `export_pbit` e `export_pbix`. |
| Relatórios legados (`Report/Layout` / PBIR-Legacy `report.json`) | `crates/pbi-pbir/src/legacy.rs` lê e converte para AST de leitura; `save_in_place.rs` recusa salvar edições em relatórios legados. | Implementar conversor lossless/guiado **PBIR-Legacy → PBIR moderno** (`pbi_pbir::convert::upgrade_legacy_to_pbir`) e writer completo de `Report/Layout` (para exportação `.pbix`/`.pbit`), habilitando edição completa e `doc.save` em projetos legados (com opção de upgrade para PBIR). |
| PBIP multi-modelo no app (`extraModels`) | `pbi-core::reader::project` lê múltiplos modelos/relatórios de um PBIP, mas `app/` só exibe o primeiro modelo (`extraModels` ignorados na UI). | Expor seletor de modelo/relatório ativo no `app/` e comandos `doc.switchModel` / `doc.switchReport` em `pbi-ops`. |
| `diagramLayout.json`, `.pbi/cache.abf`, `.vpax`, Power Pivot `.xlsx` | `diagramLayout.json` só lido; `pbi-core/src/save.rs` não escreve `.pbi/cache.abf` após refresh; fixtures reais pendentes para Power Pivot / VPAX / cache. | Persistir `diagramLayout.json` no save (coordenado com Spec 10), opcionalmente atualizar `.pbi/cache.abf` após refresh para reabertura instantânea de PBIP e validar interoperabilidade completa com Power BI Desktop em PBIT, PBIP e PBIX. |

---

## 3. Arquitetura por Camadas

- **L1 (`pbi-vertipaq`)**:
  - `crates/pbi-vertipaq/src/xpress9/encode.rs`: compressor LZ77 + Huffman compatível com o decoder XPress9 existente (round-trip `decode(encode(x)) == x` verificado por property tests e fuzzing).
  - `crates/pbi-vertipaq/src/vertipaq/encode.rs`: codificador de colunas Arrow / `ColumnSegment` em arquivos virtuais VertiPaq:
    - `.dictionary` (dicionários de string/int/double/date ordenados + índices)
    - `.idf` + `.idfmeta` (segmentos RLE / bit-packing de largura mínima `bit_width`)
    - `.hidx` (índices hash para lookups rápidos de relacionamento)
  - `crates/pbi-vertipaq/src/metadata/write.rs`: gerador de `metadata.sqlitedb` (tabelas `Model`, `Table`, `Column`, `Partition`, `Relationship`, `Measure`, `Hierarchy`, `Role`, `CalculationGroup`, `Annotation`, `ColumnStorage`, `DictionaryStorage`, `SegmentMap`) compatível com Analysis Services / VertiPaq.
  - `crates/pbi-vertipaq/src/abf/write.rs`: empacotador ABF (cabeçalho UTF-16LE, backup log XML, diretório virtual de arquivos `metadata.sqlitedb` + `*.idf`/`*.idfmeta`/`*.dictionary`/`*.hidx`, compressão XPress9 em stream).
- **L1 (`pbi-pbir`)**:
  - `crates/pbi-pbir/src/convert.rs`: upgrade completo `LegacyReport → PbirReport` (páginas, containers, `queryState`, `objects`, filtros, bookmarks, temas, `RegisteredResources`, `reportExtensions.json` a partir de `modelExtensions`) e emissão reversa `PbirReport → LegacyLayout` para `.pbix`/`.pbit`.
- **L2 (`pbi-core`)**:
  - `crates/pbi-core/src/writer/data_mashup.rs`: encoder MS-QDEFF gerando `DataMashup` binário a partir de `model.expressions` + queries M de partições (preservando blocos de permissão quando presentes).
  - `crates/pbi-core/src/save_pbix.rs`: empacotador ZIP `.pbix` (`Version`, `DataModel`, `DataMashup`, `Report/Layout`, `Report/StaticResources/`, `DiagramLayout`, `Settings`, `Metadata`, `[Content_Types].xml`, `Connections` quando aplicável), usando escritas atômicas e validação de limites.
  - Atualização de `export_pbit` (`save.rs`) para incluir `DataMashup`, `DiagramLayout` e `modelExtensions` completos.
- **L5 (`pbi-ops`)**:
  - `convert.pbix` (e extensão de `doc.saveAs` aceitando `format: "pbip" | "pbit" | "pbix"`).
  - `report.upgradeToPbir` (migra relatório legado em PBIP para pasta `definition/` PBIR com diff/backup).
  - `doc.selectArtifact` (selecionar modelo/relatório ativo quando PBIP contém múltiplos modelos/relatórios).
- **L6 (`dashcraft-cli`, `app`)**:
  - `dashcraft convert <in> --pbix <out.pbix>` e `dashcraft convert --upgrade-pbir`.
  - Opção *Save As → Power BI Desktop File (.pbix)* em `Backstage.svelte`, banner *"Upgrade legacy report to PBIR"* ao editar relatório legado e seletor de modelo/relatório no cabeçalho para PBIP multi-artefato.

---

## 4. Contratos de Domínio (`pbi-ops`)

| Comando | Parâmetros (`camelCase`, `deny_unknown_fields`) | Retorno |
|---|---|---|
| `convert.pbix` | `{ docId, outputPath, includeData?: boolean, overwrite?: boolean }` | `{ outputPath, bytesWritten, tableCount, totalRows, warnings }` |
| `report.upgradeToPbir` | `{ docId, report?, backupLegacy?: boolean }` | `{ revision, migratedPages, migratedVisuals, warnings }` |
| `doc.selectArtifact` | `{ docId, modelIndex?: number, reportName?: string }` | `{ activeModel, activeReport, availableModels[], availableReports[] }` |
| `doc.cache.writeAbf` | `{ docId }` | `{ cachePath, bytesWritten }` |

---

## 5. Garantias de Integridade e Segurança

- **Zero `unsafe` e aritmética checada** em todos os encoders binários (XPress9, ABF, VertiPaq, `DataMashup`).
- **Round-trip fechado obrigatório:** qualquer arquivo `.pbix`, `.pbit` ou `DataMashup` escrito pelo DashCraft deve ser relido pelo próprio DashCraft produzindo tabelas bit-a-bit/valor-a-valor idênticas (mesmas linhas, tipos, relacionamentos, medidas, expressões M e páginas).
- **Preservação de unknown fields:** `extra` em PBIR, TMDL, TMSL e `diagramLayout.json` nunca é descartado silenciosamente durante conversões ou saves.
- **Escrita atômica:** grava em arquivo temporário no mesmo diretório e faz rename atômico, evitando corrupção em queda de energia/cancelamento.

---

## 6. Critérios de Aceite

- [ ] `convert.pbix` / `Save As .pbix` gera um `.pbix` válido com `DataModel` (XPress9 + ABF + `metadata.sqlitedb` + VertiPaq), `DataMashup`, `Report/Layout` e `DiagramLayout`, abrindo corretamente tanto no DashCraft quanto no Power BI Desktop com os mesmos valores de medidas e tabelas.
- [ ] `export_pbit` inclui `DataMashup` válido preservando todas as queries/parâmetros M ao reabrir.
- [ ] `report.upgradeToPbir` converte relatórios legados (`Report/Layout` / `report.json`) em PBIR moderno editável e salvável in-place sem perda de visuais, temas, filtros, bookmarks ou medidas de relatório (`modelExtensions` → `reportExtensions.json`).
- [ ] Projetos PBIP com vários modelos e relatórios permitem alternar o artefato ativo na UI e na CLI sem perder edições.

---

## 7. Plano de Testes Automatizados

- **Property & Round-trip (`pbi-vertipaq`, `pbi-core`, `pbi-pbir`):**
  - `xpress9_roundtrip`: buffers aleatórios, repetitivos, vazios, grandes e reais (`decode(encode(b)) == b`).
  - `vertipaq_abf_roundtrip`: tabelas com todos os tipos (Int64, Double, Decimal, String com Unicode/NULLs, DateTime, Boolean), relacionamentos e medidas → encode ABF → decode ABF → igualdade exata por hash de coluna.
  - `data_mashup_roundtrip`: encode → decode preservando todas as seções `.m`, `Package.xml` e `Permissions`.
  - `legacy_to_pbir_roundtrip`: conversão dos samples Microsoft legados → PBIR → renderização com os mesmos valores de cards/tabelas.
- **Fuzzing (`fuzz/fuzz_targets/`):** alvos para `xpress9_roundtrip`, `abf_writer_reader`, `data_mashup_roundtrip` e `legacy_upgrade`.
- **Interoperabilidade (`crates/pbi-ops/tests/interop_pbix.rs`):** abrir `AcmeOutfitters.pbip` → refresh → `convert.pbix` → reabrir o `.pbix` gerado → validar 100% dos 39 valores esperados em `expected.json`.
