# Spec 08 — Paridade do Motor DAX e Recursos Corporativos de Modelagem

## 1. Objetivo e Escopo

Fechar todas as lacunas semânticas e de biblioteca do motor **DAX (`pbi-dax`)** e ativar em tempo de execução os recursos corporativos de modelagem do **motor semântico (`pbi-engine`, `pbi-session`, `pbi-ops`)**: **Auto-exist** exato, `DEFINE COLUMN`, parâmetros `EXPR` em UDFs, `NONVISUAL`, `SUMMARIZE(..., ROLLUP(...))`, `AXIS`/`RESET` em Visual Calculations, ~100+ funções DAX restantes (incluindo `INFO.*` DMVs, financeiras avançadas e calendários), **Object-Level Security (OLS)** aplicado em runtime (tabela e coluna), **Perspectives**, **Translations/Cultures**, relacionamentos autorreferenciados e RLS encadeado entre tabelas seguras.

---

## 2. Estado Atual e Gaps no Código

| Área | Situação Atual no Código | Gap Exato |
|---|---|---|
| Funções DAX parciais (`crates/pbi-dax/FUNCTIONS.md`) | 310 registradas (287 completas, **23 parciais**). | Corrigir todas as 23 parciais: `FORMAT`/`DATEVALUE` multi-cultura, `DATEADD` estrito para datas não contíguas, `FIRSTNONBLANK`/`LASTNONBLANK`/`*VALUE` com expressões arbitrárias, `ALLEXCEPT` fora de `CALCULATE`, `RELATED` respeitando `USERELATIONSHIP`/`CROSSFILTER`, `LOOKUPVALUE` multi-tabela, `SUMMARIZE` com `ROLLUP`/`ROLLUPGROUP`/`ROLLUPISSUBTOTAL`, `SUMMARIZECOLUMNS` com `NONVISUAL` e filtros por grupo, `NATURALINNERJOIN`/`NATURALLEFTOUTERJOIN` via relacionamentos, parâmetro `blanks` em `INDEX`/`OFFSET`/`WINDOW`/`RANK`/`ROWNUMBER`, `NAMEOF` com referências de calendário. |
| Semântica de contexto (`crates/pbi-dax/src/eval/`) | Auto-exist aproximado por produto cartesiano + remoção de linhas vazias; context transition em linhas duplicadas sem chave conta uma vez; filtros de tupla multi-tabela são divididos por tabela perdendo correlação; UDFs `DEFINE FUNCTION` só suportam passagem por valor (`VAL`); `DEFINE COLUMN` retorna `DaxError::Unsupported`. | Implementar Auto-exist real por tabela física; preservar multiplicidade de linhas em context transition; filtros de tupla correlacionados (`TupleFilter` no `FilterContext`); parâmetros `EXPR` (lazy) em `DEFINE FUNCTION`; execução de `DEFINE COLUMN` em queries `EVALUATE`. |
| Visual Calculations (`crates/pbi-dax/src/eval/functions/visual_calc.rs`) | 11 funções existem, mas `AXIS` e `RESET` são aceitos no arity check (`is_keyword_arg`) e ignorados na execução (`RUNNINGSUM` sempre soma `0..=cur`). | Implementar travessia matricial real de 2 eixos (`ROWS`, `COLUMNS`, `ROWS_COLUMNS`, `COLUMNS_ROWS`) e particionamento de reinício (`NONE`, `HIGHESTPARENT`, `LOWESTPARENT`, nível numérico `1..N`) integrado ao `MatrixDataView`. |
| Funções DAX faltantes | ~100+ funções do Power BI Desktop ausentes. | Implementar famílias faltantes: **DMVs `INFO.*` e `INFO.VIEW.*`** (`INFO.TABLES`, `INFO.COLUMNS`, `INFO.MEASURES`, `INFO.RELATIONSHIPS`, `INFO.PARTITIONS`, `INFO.ROLES`, `INFO.CALCULATIONITEMS`, `INFO.FORMATSTRINGDEFINITIONS`, etc.), **Financeiras** (`XIRR`, `XNPV`, `IRR`, `NPV`, `MIRR`, `EFFECT`, `NOMINAL`, `DB`, `DDB`, `SLN`, `SYD`, `PRICE`, `YIELD`, `DISC`, `INTRATE`, `ACCRINT`, `CUMIPMT`, `CUMPRINC`, `IPMT`, `PPMT`, `RATE`), **Estatística/Regressão** (`LINEST`, `LINESTX`, `CHISQ.*`, `F.*`), **Calendários fiscais/4-4-5** (Time Intelligence baseada em `Calendar` objects) e funções restantes de texto/bitwise. |
| OLS (`crates/pbi-engine/src/lib.rs`) | `ManageRolesDialog.svelte` edita `metadataPermission` de tabela, mas `pbi-engine` não aplica OLS e não há OLS por coluna. | Aplicar OLS (tabela e coluna) em `Engine::with_security` e `QueryEnv`: objetos `None` ficam invisíveis no esquema, geram erro *object not found* (fail-closed) em DAX/SQL/visuais e propagam restrição a medidas dependentes. |
| Perspectives & Translations | Lidos e preservados em TMDL/TMSL (`pbi-tmdl`, `pbi-tmsl`), diffados em `pbi-core/src/diff.rs`, mas nunca aplicados em queries ou metadados. | Criar CRUD completo em `pbi-model`/`pbi-ops` e suporte em `pbi-session` (`set_perspective`, `set_culture`) filtrando objetos visíveis e resolvendo `translatedCaption`/`translatedDescription`/`translatedDisplayFolder` em `Model`, visuais e exports. |
| Relacionamentos autorreferenciados & RLS encadeado | `pbi-engine` ignora autorreferências com `ENG007`; filtros RLS que consultam outra tabela segura hoje leem dados não restritos. | Suportar avaliação topológica/fixpoint de filtros RLS entre tabelas seguras (detectando ciclos e falhando fechado) e relacionamentos autorreferenciados controlados. |

---

## 3. Arquitetura por Camadas

- **L0 (`pbi-model`)**:
  - `ColumnPermission` (`metadataPermission: Default | None | Read`) dentro de `TablePermission` em `Role`.
  - `Command`s CRUD para `Perspective` (`Create/Update/DeletePerspective`, `SetPerspectiveObjects`) e `Culture` / `ObjectTranslation` (`Create/DeleteCulture`, `SetObjectTranslation`).
  - Suporte a `Calendar` definitions na tabela para Calendar-based Time Intelligence.
- **L1 (`pbi-engine`)**:
  - `crates/pbi-engine/src/security.rs`: `ObjectSecurityMask` (tabelas e colunas ocultas por OLS + validação fail-closed antes de qualquer acesso a coluna/relacionamento).
  - `crates/pbi-engine/src/filter.rs`: suporte a `TupleFilter` (conjunto de tuplas multi-coluna/multi-tabela preservando correlação exata) e algoritmo **Auto-exist** sobre combinações fisicamente existentes na mesma tabela.
  - `crates/pbi-engine/src/relationships.rs`: suporte a relacionamentos autorreferenciados e `USERELATIONSHIP`/`CROSSFILTER` propagados para `RELATED` e `SUMMARIZE`.
- **L2 (`pbi-dax`)**:
  - `crates/pbi-dax/src/eval/functions/info.rs`: provedor de tabelas virtuais `INFO.*` e `INFO.VIEW.*` lendo metadados do `Model` (filtrados por OLS quando ativo).
  - `crates/pbi-dax/src/eval/functions/financial.rs` e `stats.rs`: implementação completa das funções financeiras (Newton-Raphson com fallback Brent para `XIRR`/`IRR`/`YIELD`/`RATE`) e `LINEST`/`LINESTX`.
  - `crates/pbi-dax/src/eval/functions/visual_calc.rs`: reescrita com estrutura `VisualGridContext { rows, cols, row_hierarchy, col_hierarchy }` para `AXIS` e `RESET` reais.
  - `crates/pbi-dax/src/eval/udf.rs`: suporte a parâmetros `EXPR` (AST capturada no escopo léxico e avaliada no contexto dinâmico do ponto de uso dentro da UDF) e `DEFINE COLUMN` (coluna temporária anexada ao contexto da query `EVALUATE`).
  - `crates/pbi-dax/src/format/`: suporte a culturas (separador decimal/milhar, símbolo monetário, nomes localizados de meses/dias).
- **L3 (`pbi-session`)**:
  - `Session::set_effective_security(roles, user, perspective, culture)`: aplica RLS (com resolução topológica inter-tabelas), OLS (tabela+coluna), Perspective e Culture em todas as queries DAX, DataGrid e renders.
- **L5 (`pbi-ops`)**: comandos `model.perspective.*`, `model.translation.*`, extensão de `security.role.*` (OLS por coluna) e `security.viewAs` (incluindo `perspective` e `culture`).

---

## 4. Contratos de Domínio (`pbi-ops`)

| Comando | Parâmetros (`camelCase`, `deny_unknown_fields`) | Retorno |
|---|---|---|
| `security.role.setColumnOls` | `{ docId, roleName, table, column, permission: "default" \| "none" \| "read" }` | `{ revision }` |
| `security.viewAs` (extensão) | Adicionar `perspective?: string \| null`, `culture?: string \| null` | `{ activeRoles[], user?, perspective?, culture? }` |
| `model.perspective.list` | `{ docId }` | `{ perspectives: PerspectiveInfo[] }` |
| `model.perspective.create` / `update` / `delete` | `{ docId, name, newName?, description?, tables: PerspectiveTableSpec[] }` | `{ revision }` |
| `model.translation.listCultures` | `{ docId }` | `{ cultures: string[] }` |
| `model.translation.createCulture` / `deleteCulture` | `{ docId, culture: string }` | `{ revision }` |
| `model.translation.set` | `{ docId, culture, target: ObjectRef, caption?, description?, displayFolder? }` | `{ revision }` |

---

## 5. Detalhes Semânticos Críticos

1. **Auto-exist exato (`SUMMARIZECOLUMNS`):**
   - Colunas pertencentes à mesma tabela física são primeiro combinadas contra as combinações realmente existentes nessa tabela (sob os filtros de tabela aplicáveis), e só depois cruzadas com colunas de outras tabelas — evitando combinações fantasmas impossíveis e batendo com o comportamento do Analysis Services.
2. **OLS Fail-Closed:**
   - Se o papel efetivo define `TablePermission.metadataPermission = None` ou `ColumnPermission.metadataPermission = None`:
     - A tabela/coluna desaparece da árvore de esquema sob `View as`, de `INFO.TABLES`/`INFO.COLUMNS` e de `SELECT *`.
     - Qualquer medida ou visual que referencie direta ou indiretamente (via cadeia de medidas ou relacionamento) um objeto bloqueado por OLS retorna erro explícito `SecurityError::ObjectHiddenByOls` (nunca vaza dados nem retorna zero silenciosamente).
3. **RLS encadeado entre tabelas seguras:**
   - Ordenar topologicamente as tabelas pelas referências DAX de seus filtros de papel; avaliar cada filtro RLS sobre o snapshot já filtrado de suas dependências; se houver ciclo entre filtros RLS, falhar fechado com diagnóstico claro.
4. **Cálculo de `VisualCalc` com `AXIS` e `RESET`:**
   - `ROWS` percorre a fatia vertical mantendo a coluna fixa; `COLUMNS` percorre a fatia horizontal mantendo a linha fixa; `ROWS_COLUMNS` percorre por linha e depois coluna; `RESET = HIGHESTPARENT` / `LOWESTPARENT` / nível inteiro `k` reinicia acumuladores (`RUNNINGSUM`, `MOVINGAVERAGE`, `PREVIOUS`, `NEXT`, `FIRST`, `LAST`) sempre que o ancestral de nível `k` muda.

---

## 6. Critérios de Aceite

- [ ] Todas as 23 funções DAX parciais passam para status completo em `crates/pbi-dax/FUNCTIONS.md`, e as ~100+ funções adicionais (`INFO.*`, financeiras, `LINEST`, calendários) possuem testes unitários individuais (`every_supported_function_is_tested` verde).
- [ ] Auto-exist, `DEFINE COLUMN`, UDF `EXPR`, `NONVISUAL`, `ROLLUP`, `TupleFilter` e Visual Calculations com `AXIS`/`RESET` passam em testes diferenciais contra os casos gravados de ground truth sem regressões no ledger.
- [ ] OLS (tabela e coluna) bloqueia acesso em DAX, SQL, `INFO.*`, DataGrid e visuais em modo fail-closed.
- [ ] Perspectives e Translations podem ser criados/editados, salvos em TMDL/TMSL lossless e ativados em tempo real via `View as`.
- [ ] Nenhuma regressão nos cenários de performance `P02` e `P04` em `cargo xtask perf`.

---

## 7. Plano de Testes Automatizados

- **Unitários (`pbi-dax`, `pbi-engine`):** um teste mínimo por função adicionada em `crates/pbi-dax/tests/functions.rs`; suites dedicadas para `auto_exist.rs`, `visual_calc_axes.rs`, `udf_expr_and_define_column.rs`, `info_dmv.rs`, `financial_convergence.rs` e `ols_and_chained_rls.rs`.
- **Ground truth (`crates/pbi-session/tests/groundtruth.rs`):** expansão do corpus diferencial cobrindo Auto-exist, `ROLLUP`, `NONVISUAL`, `XIRR`/`XNPV`, `INFO.*`, OLS e Visual Calculations.
- **Round-trip (`pbi-tmdl`, `pbi-tmsl`):** serialização lossless de `ColumnPermission`, `Perspective` e `Culture`/`Translation`.
