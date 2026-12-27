# Spec 07 — Conectores de Produção (Bancos, SaaS, Arquivos) e Query Folding

## 1. Objetivo e Escopo

Substituir os conectores stub de `pbi-net` por conectores de dados reais capazes de consultar bancos relacionais, data warehouses, serviços analíticos, APIs OData/Web e armazenamento em nuvem diretamente pelo motor M (`pbi-m`), com **Query Folding** automático para SQL/OData, gerenciamento completo de credenciais no OS Keychain e suporte a **On-Premises Data Gateway**.

---

## 2. Estado Atual e Gaps no Código

| Área | Situação Atual no Código | Gap Exato |
|---|---|---|
| Conectores em `crates/pbi-net/src/connectors.rs` e `commands.rs` | Apenas `Web` e `Odata` fazem HTTP GET real (somente JSON array ou `{ "value": [...] }` embutido como literal estático em `Table.FromRecords(Json.Document(...))`). `SqlServer`, `Dataverse`, `AnalysisServices`, `Onelake` e `Dataflows` **não abrem nenhuma conexão** — só geram template M e uma tabela stub com 1 coluna `Value: String`. | Implementar drivers/protocolos reais para bancos relacionais, warehouses, OData/Web completos, SharePoint/OneDrive, Azure Storage/ADLS Gen2, Dataverse e Analysis Services/XMLA. |
| Integração `pbi-m` ↔ `pbi-net` | `pbi-m` tem apenas `BlobResolver` (offline) e `LocalFileResolver`; funções `Sql.Database`, `PostgreSQL.Database`, `Web.Contents`, `OData.Feed`, `SharePoint.Files`, etc. retornam erro `unsupported` durante `refresh`. | Criar trait `DataSourceHost` em `pbi-m` (mantendo `pbi-m` 100% sem dependências de rede/workspace!) injetado em runtime por `pbi-net` / `pbi-session` apenas quando o usuário concede consentimento opt-in. |
| Query Folding | Inexistente em `pbi-m` e `PowerQueryEditor.svelte`. | Implementar AST de plano dobrável (`FoldableQuery`) traduzindo etapas M em SQL por dialeto (T-SQL, PostgreSQL, MySQL, ANSI, Snowflake, BigQuery) ou query OData (`$filter`, `$select`, `$orderby`, `$top`), com indicadores visuais de folding por etapa no Power Query Editor. |
| Autenticação por fonte | `pbi-net/src/secrets.rs` só suporta um `Bearer` token por `connectorId`. | Suportar `Anonymous`, `Basic`, `Database (SQL)`, `Windows/Kerberos`, `OAuth2/Entra ID` (Spec 11), `SAS Token`, `AccountKey` e `ApiKey` por URI de fonte (`DataSourceKey`) no OS Keychain. |
| On-Premises Data Gateway | Inexistente. | Suportar configuração de relay/gateway para fontes corporativas em redes privadas (via `pbi-net` opt-in). |

---

## 3. Arquitetura por Camadas (Respeitando `cargo xtask layers`)

- **L1 (`pbi-m`)** — *continua com zero dependências de workspace e zero crates de rede*:
  - `crates/pbi-m/src/connectors/host.rs`: traits `DataSourceHost`, `NavigationTable`, `NativeQueryResult` e `FoldableSource`.
  - `crates/pbi-m/src/folding/`: `FoldPlan` (`Scan`, `Filter`, `Project`, `Aggregate`, `Sort`, `Limit`, `Join`, `Distinct`), regras de preservação/quebra de folding e geradores de dialeto SQL/OData (`SqlDialect`).
  - Intrínsecos M delegando ao `DataSourceHost`: `Sql.Database`, `Sql.Databases`, `PostgreSQL.Database`, `MySQL.Database`, `Oracle.Database`, `Snowflake.Databases`, `Databricks.Catalogs`, `GoogleBigQuery.Database`, `Odbc.DataSource`, `OleDb.DataSource`, `AnalysisServices.Database`, `OData.Feed`, `Web.Contents`, `Web.Page`, `SharePoint.Files`, `SharePoint.Tables`, `AzureStorage.Blobs`, `AzureStorage.DataLake`, `CommonDataService.Database`, `PowerBI.Dataflows`, `Lakehouse.Contents`.
- **L3 (`pbi-session`)**: aceita `Option<Arc<dyn DataSourceHost>>` em `RefreshOptions` (default `None` → 100% offline).
- **L5 (`pbi-net`)** — *única camada com clientes TCP/TLS/HTTP/DB + Keychain*:
  - `crates/pbi-net/src/drivers/`:
    - `tds.rs` (SQL Server / Azure SQL / Synapse / Fabric SQL Endpoint via TDS nativo Rust, ex.: `tiberius` ou protocolo TLS/TDS).
    - `postgres.rs` (PostgreSQL via `postgres`/`tokio-postgres` + rustls).
    - `mysql.rs` (MySQL/MariaDB via driver Rust puro).
    - `sqlite_duckdb.rs` (SQLite/DuckDB local/ODBC).
    - `cloud_sql.rs` (Snowflake REST SQL API, Databricks SQL Statement API, BigQuery REST API, Dataverse TDS/Web API).
    - `xmla.rs` (Analysis Services / Power BI Semantic Model via XMLA/SOAP sobre HTTPS).
    - `http_odata.rs` (`Web.Contents` com headers, query params, POST, HTML table scraper para `Web.Page`, CSV/JSON/XML; `OData.Feed` com paginação `@odata.nextLink`, `$metadata` EDM e folding OData v4).
    - `azure_storage.rs` (Azure Blob Storage e ADLS Gen2 com SAS, SharedKey e Entra ID).
    - `sharepoint.rs` (SharePoint Online / OneDrive via REST/Graph API).
    - `odbc_bridge.rs` (ODBC opcional para Oracle, SAP, Teradata e drivers legados do SO).
  - `crates/pbi-net/src/credentials.rs`: modelo multi-esquema por `DataSourceKey` persistido no OS Keychain (`service = "dashcraft"`).
  - `crates/pbi-net/src/gateway.rs`: cliente opt-in para mapeamento de fontes via On-Premises Data Gateway / Fabric VNet Gateway.
- **L6 (`app`)**: unificação de `GetDataDialog.svelte` (categorias: *All*, *File*, *Database*, *Microsoft Fabric*, *Power Platform*, *Azure*, *Online Services*, *Other*), diálogo de **Navigator** hierárquico (bancos → schemas → tabelas com preview ao vivo), editor de **Data Source Settings** e indicadores de Query Folding no `PowerQueryEditor.svelte`.

---

## 4. Contratos de Domínio (`pbi-net` / `pbi-ops`)

| Comando | Parâmetros (`camelCase`, `deny_unknown_fields`) | Retorno |
|---|---|---|
| `net.connector.catalog` | `{}` | `{ connectors: ConnectorDescriptor[] }` (id, categoria, authModes, supportsFolding, supportsDirectQuery) |
| `net.connector.test` | `{ connectorId, connectionParams, credentialRef }` | `{ ok, latencyMs, serverVersion?, error? }` |
| `net.connector.navigate` | `{ connectorId, connectionParams, path?: string[], credentialRef }` | `{ nodes: NavNode[] }` (databases, schemas, tables, views, functions) |
| `net.connector.preview` (extensão) | `{ connectorId, connectionParams, itemPath: string[], nativeQuery?, maxRows?: number }` | `{ columns[], rows[], foldable: boolean, nativeSqlPreview? }` |
| `net.connector.import` (extensão) | `{ docId, connectorId, connectionParams, items: string[], storageMode: "import" \| "directQuery", nativeQuery? }` | `{ revision, createdTables[], mExpressions[] }` |
| `net.credential.set` (extensão) | `{ sourceKey, scheme: "anonymous" \| "basic" \| "database" \| "windows" \| "oauth2" \| "sas" \| "apiKey", payload }` | `{ saved: true }` (segredo só no keychain) |
| `query.folding.inspect` | `{ docId, query, stepName? }` | `{ status: "folded" \| "partial" \| "notFolded" \| "unknown", nativeQuery?, breakReason? }` |

---

## 5. Motor de Query Folding (`crates/pbi-m/src/folding/`)

1. **Propagação de valor dobrável:** uma tabela retornada por `DataSourceHost` carrega internamente `FoldHandle { source_id, dialect, plan: FoldPlan }`.
2. **Operadores dobráveis:**
   - `Table.SelectRows` → `WHERE` (comparações, `and`/`or`/`not`, `null`, `Text.StartsWith`/`EndsWith`/`Contains` → `LIKE`, `List.Contains` → `IN`).
   - `Table.SelectColumns` / `Table.RemoveColumns` / `Table.RenameColumns` → `SELECT col AS alias`.
   - `Table.Sort` → `ORDER BY`.
   - `Table.FirstN` / `Table.Range` → `TOP N` / `LIMIT` / `OFFSET`.
   - `Table.Distinct` → `SELECT DISTINCT`.
   - `Table.Group` → `GROUP BY` + `SUM`/`MIN`/`MAX`/`AVG`/`COUNT`/`COUNT(DISTINCT ...)`.
   - `Table.NestedJoin` / `Table.Join` (mesma fonte) → `INNER`/`LEFT`/`RIGHT`/`FULL JOIN`.
   - `Table.AddColumn` (expressões aritméticas/condicionais simples) → colunas computadas no `SELECT`.
3. **Fallback seguro:** qualquer operação não suportada pelo dialeto (ex.: função M customizada) materializa o `FoldPlan` acumulado via SQL nativo na fronteira da etapa anterior e continua localmente em `pbi-m`, registrando `breakReason` para o Power Query Editor exibir o ícone *"Step breaks query folding"* e *"View Native Query"*.
4. **Segurança e Offline-first:**
   - Nenhuma consulta de rede roda em testes unitários (drivers testados com servidores mock/wire-protocol locais em `tests/`).
   - Toda conexão externa exige consentimento registrado em `net.json` + política de host permitido e respeita `CancellationToken` e timeouts configuráveis.

---

## 6. Critérios de Aceite

- [ ] Todos os conectores de `pbi-net` executam conexões reais (zero tabelas stub `Value: String`), com Navigator hierárquico, preview ao vivo e refresh real no `pbi-session`.
- [ ] `SQL Server`, `PostgreSQL`, `MySQL`, `Snowflake`, `Databricks`, `BigQuery`, `OData`, `Web`, `SharePoint`, `Dataverse`, `Azure Storage` e `Analysis Services` funcionam fim-a-fim com seus respectivos esquemas de credenciais no OS Keychain.
- [ ] Query Folding traduz filtros, projeções, agrupamentos, ordenações, limites e joins para SQL nativo e OData v4, com *"View Native Query"* e indicadores por etapa no `PowerQueryEditor.svelte`.
- [ ] `cargo xtask layers` permanece verde: `pbi-m` continua livre de dependências de rede ou workspace.

---

## 7. Plano de Testes Automatizados

- **Unitários (`pbi-m/src/folding/`):** snapshots de geração SQL para cada dialeto (`tsql`, `postgres`, `mysql`, `snowflake`, `bigquery`, `odata`) cobrindo filtros compostos, `GROUP BY`, `JOIN`, `TOP/LIMIT` e detecção exata de quebra de folding (proteção contra SQL injection via parametrização/quoting estrito).
- **Integração com mocks (`crates/pbi-net/tests/`):** testes wire-protocol/HTTP mock para `OData.Feed` (com `@odata.nextLink` e folding), `Web.Contents` / `Web.Page` (HTML tables), `AzureStorage.Blobs`, `Databricks`/`Snowflake`/`BigQuery` REST mocks, `XMLA` SOAP mock e ciclo de vida de credenciais multi-esquema.
- **Testes opcionais com bancos locais:** gated por env vars (`DASHCRAFT_TEST_PG_URL`, `DASHCRAFT_TEST_MSSQL_URL`, etc.), imprimindo `SKIP:` quando ausentes para manter CI offline verde.
- **Fuzzing (`fuzz/`):** alvos para parser HTML de `Web.Page`, parser EDM `$metadata` de OData e parser de resposta XMLA.
