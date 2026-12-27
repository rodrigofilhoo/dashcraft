# Spec 10 — Editores Avançados: Model View, DAX Query View, TMDL View e Table View

## 1. Objetivo e Escopo

Levar as quatro visões técnicas de modelagem e dados do app (`ModelView`, `DaxQueryView`, `TmdlView`, `TableView`) à mesma maturidade de edição do Power BI Desktop: diagrama de modelo interativo com persistência em `diagramLayout.json` e edição em lote; **DAX Query View** e **TMDL View** com editores ricos (IntelliSense, syntax highlighting, squiggles, *Update model* e *script to new tab*); e **Table View** com filtros estilo Excel nos cabeçalhos e edição inline de tabelas *Enter Data*.

---

## 2. Estado Atual e Gaps no Código

| Visão | Situação Atual no Código | Gap Exato |
|---|---|---|
| **Model View** (`app/src/components/views/ModelView.svelte`) | Renderiza cartões de tabela e linhas de relacionamento a partir de `diagramLayout.json` ou auto-layout; permite criar relacionamentos arrastando coluna→coluna (`startColDrag`). | Não permite arrastar/reposicionar/redimensionar cartões de tabelas, não salva `diagramLayout.json`, não cria/renomeia/exclui abas de diagrama, não permite definir cor do cabeçalho da tabela, não suporta seleção múltipla com edição em lote no `PropertiesPane.svelte` e não possui UI para **Perspectives**, **Translations** ou **OLS por coluna** (`ManageRolesDialog.svelte` só tem OLS por tabela). |
| **DAX Query View** (`app/src/components/views/DaxQueryView.svelte`) | Editor multi-aba funcional (Run `F5`, Cancel, Format, Find/Replace, copiar TSV), porém usa `<textarea>` puro (sem `DaxEditor.svelte`). | Substituir `<textarea>` por editor rico integrado a `dax.{diagnostics,complete,hover,signatureHelp,tokens,references,format}`, adicionar CodeLens / fluxo **"Define and evaluate"** (para medidas/colunas/tabelas/UDFs) e **"Update model with changes"** (escrever alterações de `DEFINE MEASURE`/`DEFINE FUNCTION` de volta no modelo com confirmação/diff), além de botões **"Copy query"** e **"Run in DAX query view"** no `PerformanceAnalyzerPane.svelte`. |
| **TMDL View** (`app/src/components/views/TmdlView.svelte`) | Lista scripts `.tmdl`, permite editar em `<textarea>` puro e aplicar via `tmdl.apply`; tooltip em `ViewRail.svelte:13` ainda diz "(read-only)". | Remover texto "(read-only)" de `ViewRail.svelte`; substituir `<textarea>` por editor rico ligado a `tmdl.{diagnostics,complete,hover,format}` (syntax highlighting, squiggles, autocomplete de palavras-chave TOM e referências); adicionar fluxo **"Script object to new tab"** (arrastar/clicar objeto da árvore → gera script `createOrReplace` em aba scratchpad) e **Preview diff** antes de aplicar (`tmdl.previewApply`). |
| **Table View** (`app/src/components/views/TableView.svelte`, `DataGrid.svelte`) | Grid virtualizado com ordenação, barra de filtro SQL em texto, Schema mode e estatísticas de coluna. | Adicionar **popup de filtro estilo Excel no cabeçalho de cada coluna** (lista virtualizada de valores distintos com checkboxes, busca, *Select all*, filtros de texto/número/data, ordenação A-Z/Z-A e indicador visual de filtro ativo) + **edição inline** de células/linhas/colunas para tabelas criadas com *Enter Data* (`query.enterData.update`). |

---

## 3. Arquitetura por Camadas

- **L0 (`pbi-model`)**:
  - `DiagramLayout` tipado no `Document` (abas/layouts, posição `x/y`, tamanho `width/height`, colapsado, cor de cabeçalho, `hideKeyFieldsWhenCollapsed`, `showOnlyRelated`) + `Command` `SetDiagramLayout` (reversível).
  - `CommandGroup` em lote para edição multi-objeto (`BulkSetProperties`).
- **L2 (`pbi-core`)**:
  - Salvar `diagramLayout.json` atomicamente em `save_in_place.rs` e `save.rs` (preservando campos desconhecidos em `extra`).
- **L5 (`pbi-ops`)**:
  - `model.diagram.{get,updateLayout,createTab,renameTab,deleteTab,autoLayout}`
  - `model.bulkUpdateProperties` (displayFolder, isHidden, formatString, summarizeBy, dataCategory, description)
  - `dax.query.scriptObject` (gera `DEFINE MEASURE ... EVALUATE ...` para medida, tabela ou modelo inteiro)
  - `dax.query.extractModelUpdates` e `dax.query.applyModelUpdates` (parseia `DEFINE MEASURE`/`DEFINE FUNCTION` do script DAX e gera diff + aplica no modelo em 1 edição undoable)
  - `tmdl.scriptObject` (gera script `createOrReplace` para qualquer tabela/medida/coluna/papel/perspectiva/grupo de cálculo) e `tmdl.previewApply` (retorna `SemanticDiff` antes de efetivar `tmdl.apply`)
  - `data.columnDistinctValues` (paginado + filtrado para o popup estilo Excel do `DataGrid`) e `query.enterData.update`
  - Extensão de `PerformanceAnalyzer` (`canvas.lastQueries` / captura de query DAX por visual para *Copy query* e *Run in DAX query view*).
- **L6 (`app`)**:
  - Componente reutilizável `app/src/components/editor/CodeEditor.svelte` (baseado no núcleo de `DaxEditor.svelte`, parametrizado por provedor de linguagem `dax` | `tmdl` | `m`, com linhas numeradas, tokens semânticos, squiggles inline, hover card, popup de completion, signature help, CodeLens inline e atalhos do editor Desktop).
  - Atualizações em `ModelView.svelte`, `PropertiesPane.svelte`, `ManageRolesDialog.svelte`, `DaxQueryView.svelte`, `TmdlView.svelte`, `PerformanceAnalyzerPane.svelte`, `TableView.svelte`, `DataGrid.svelte` e `ViewRail.svelte`.

---

## 4. Contratos de Domínio (`pbi-ops`)

| Comando | Parâmetros (`camelCase`, `deny_unknown_fields`) | Retorno |
|---|---|---|
| `model.diagram.updateLayout` | `{ docId, tabId, nodes: { table, x, y, width, height, collapsed?, color? }[], zoom?, scroll? }` | `{ revision }` |
| `model.diagram.manageTab` | `{ docId, action: "create" \| "rename" \| "delete", tabId?, name?, tables?: string[] }` | `{ revision, tabId }` |
| `model.bulkUpdateProperties` | `{ docId, targets: ObjectRef[], patch: { displayFolder?, isHidden?, formatString?, summarizeBy?, dataCategory?, description? } }` | `{ revision, updatedCount }` |
| `dax.query.scriptObject` | `{ docId, target: ObjectRef, mode: "defineAndEvaluate" \| "defineWithDependencies" \| "top100" \| "columnStats" }` | `{ dax: string }` |
| `dax.query.applyModelUpdates` | `{ docId, dax: string, dryRun?: boolean }` | `{ changes: ModelUpdateChange[], applied: boolean, revision? }` |
| `tmdl.scriptObject` | `{ docId, targets: ObjectRef[], includeDependencies?: boolean }` | `{ tmdl: string }` |
| `tmdl.previewApply` | `{ docId, script: string }` | `{ diagnostics[], diff: SemanticDiffSummary }` |
| `data.columnDistinctValues` | `{ docId, table, column, search?, activeFilters?, offset, limit }` | `{ values: { value, count }[], totalDistinct, hasMore }` |
| `query.enterData.update` | `{ docId, table, columns: string[], rows: unknown[][] }` | `{ revision, rowCount }` |

---

## 5. Detalhes de UI/UX (`app/`)

1. **`ModelView.svelte` + `PropertiesPane.svelte`:**
   - Drag de cartões de tabela (com snap opcional e suporte a arrastar múltiplas tabelas selecionadas), resize pelas bordas, botão *Pin related tables to layout*, criação de abas temáticas (ex.: *Sales Star*, *Finance*) e salvamento automático em `diagramLayout.json`.
   - `Ctrl+Click` / `Shift+Click` em múltiplas colunas/medidas (no diagrama ou no `DataPane`) habilita edição em lote no `PropertiesPane.svelte` (ex.: mover 10 medidas para `Display folder = "KPIs"` ou marcar `Is hidden = true` em uma única ação undoable).
   - Novas seções/diálogos na Model View: **Perspectives manager**, **Translations editor** (grade de idiomas × objetos) e **OLS por coluna** dentro de `ManageRolesDialog.svelte`.
2. **`DaxQueryView.svelte` + `PerformanceAnalyzerPane.svelte`:**
   - Usa `CodeEditor.svelte` com `lang="dax"`: syntax highlighting completo, squiggles em tempo real (`dax.diagnostics`), autocomplete contextual (`dax.complete`), signature help (`dax.signatureHelp`) e hover (`dax.hover`).
   - CodeLens clicável acima de cada `DEFINE MEASURE` modificada: *"Update model: Overwrite measure"* ou *"Update model: Add new measure"*, além do botão global *"Update model with changes (N)"*.
   - Menu de contexto no `DataPane` com *"Quick queries → Define and evaluate / Define with references / Show top 100 rows"*.
   - No `PerformanceAnalyzerPane.svelte`: expandir cada visual mostra histórico por ação do usuário + botões **Copy query** e **Run in DAX query view** (abrindo nova aba preenchida com a query real executada pelo visual).
3. **`TmdlView.svelte`:**
   - Usa `CodeEditor.svelte` com `lang="tmdl"` com tokens/diagnostics/hover/complete do catálogo TOM.
   - Suporte a múltiplas abas scratchpad (`Script 1`, `Script 2`, ...), arrastar objeto do `DataPane` para o editor gera `createOrReplace` automaticamente, botão **Preview** abre diff semântico lado a lado antes de **Apply**.
4. **`TableView.svelte` (`DataGrid.svelte`):**
   - Ícone de seta/funil no cabeçalho de cada coluna abre popover estilo Excel: *Sort Ascending / Descending*, *Clear filter*, busca de valores, lista virtualizada de valores distintos (`data.columnDistinctValues`) com checkboxes e sub-menu *Text/Number/Date Filters*.
   - Tabelas originadas por *Enter Data* exibem botão **Edit table** / duplo clique em célula para edição inline com `query.enterData.update`.

---

## 6. Critérios de Aceite

- [ ] No `ModelView`, cartões de tabela podem ser movidos, redimensionados, coloridos e organizados em múltiplas abas, persistindo em `diagramLayout.json` após `doc.save` e recarregando identicamente.
- [ ] Seleção múltipla edita `displayFolder`, `isHidden`, `formatString`, `summarizeBy` e `dataCategory` em lote com Undo/Redo único; Perspectives, Translations e OLS por coluna são totalmente editáveis pela UI.
- [ ] `DaxQueryView` e `TmdlView` oferecem syntax highlighting, IntelliSense, hover e squiggles em tempo real; `DaxQueryView` aplica `DEFINE MEASURE`/`DEFINE FUNCTION` de volta ao modelo; `TmdlView` faz script de objetos em abas scratchpad com preview de diff.
- [ ] `PerformanceAnalyzerPane` mantém histórico de interações e oferece *Copy query* e *Run in DAX query view*.
- [ ] `DataGrid` oferece popup de filtro estilo Excel por coluna e edição inline de tabelas *Enter Data*.

---

## 7. Plano de Testes Automatizados

- **Unitários (`pbi-model`, `pbi-core`, `pbi-ops`):** round-trip de `diagramLayout.json` (preservando `extra`); `dax.query.applyModelUpdates` (nova medida, alteração, conflito, Undo/Redo); `tmdl.scriptObject` + `tmdl.previewApply` + `tmdl.apply`; `model.bulkUpdateProperties`; `data.columnDistinctValues`.
- **UI & Acessibilidade (`app/tests/`):** testes de `CodeEditor.svelte` (teclado, completion, squiggles, ARIA), `ModelView` drag/tabs, `DataGrid` Excel filter popover e verificação de ausência do label "(read-only)" em `ViewRail.svelte`.
