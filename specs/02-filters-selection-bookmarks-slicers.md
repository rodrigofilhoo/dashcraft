# Spec 02 — Painel de Filtros, Painel de Seleção, Bookmarks e Sync Slicers

## 1. Objetivo e Escopo

Tornar totalmente editáveis os quatro painéis centrais de estado e organização de relatório que hoje são somente leitura ou parciais: **Filtros** (visual, página e relatório com todos os tipos de filtro), **Seleção** (visibilidade, renomeação, Z-order e Tab order), **Bookmarks** (opções granulares e restauração completa de estado) e **Sync Slicers** (matriz multi-página real).

---

## 2. Estado Atual e Gaps no Código

| Painel / Módulo | Situação Atual no Código | Gap Exato |
|---|---|---|
| Painel de Filtros | `pbi-model/src/command/edit.rs` já possui `SetFilterDefinition`, mas `pbi-ops` só expõe `report.filters` (leitura) e `report.state.persist`. `app/src/components/panes/FiltersPane.svelte` tem *"Add data fields here"* desabilitado. `crates/pbi-session/src/filters.rs` traduz apenas filtros categóricos `IN`/`NOT IN` (avançados, Top N, data relativa e tupla caem em `FilterSpec::unsupported`). | Falta CRUD completo de filtros em `pbi-ops`, suporte completo de avaliação de filtros avançados/TopN/relativos/tupla em `pbi-session/src/filters.rs` e UI editável (incluindo drag-and-drop de campos, cadeado Lock, olho Hide e reorder) em `FiltersPane.svelte`. |
| Painel de Seleção | `app/src/components/panes/SelectionPane.svelte` lista visuais/grupos em Layer order e Tab order e permite clique para selecionar. | Não permite alternar visibilidade (`isHidden`), renomear título/nome de grupo, reordenar Z-order ou Tab order por drag/setas, nem agrupar/desagrupar pelo painel. |
| Bookmarks | `pbi-ops/src/commands/format.rs` já tem CRUD básico (`create/update/rename/delete/group`), e `app/src/components/panes/BookmarksPane.svelte` exibe lista e slideshow. Porém `crates/pbi-render/src/query/bookmark.rs` não aplica diffs de filtro Top N, filtros transientes/`byType`, `expansionStates` de matriz, `drillFilterOtherVisuals`, mudanças de projeção (field parameters), cross-highlights nem diffs de formatação de visuais não-slicer. | Faltam checkboxes de escopo por bookmark (*Data*, *Display*, *Current page*, *All visuals* / *Selected visuals*), drag-reorder em `BookmarksPane.svelte`, captura completa no `update` e restauração integral em `bookmark.rs`. |
| Sync Slicers | `app/src/components/panes/SyncSlicersPane.svelte` mostra apenas um campo de texto para `syncGroup` e dois checkboxes para o slicer na página atual, sem hidratar o `syncGroup` existente em `drafts`. | Falta a matriz multi-página do Power BI Desktop (todas as páginas do relatório com colunas **Sync** e **Visible** + criação/remoção automática do slicer sincronizado em outras páginas) e hidratação do estado atual. |

---

## 3. Arquitetura por Camadas

- **L0 (`pbi-model`)**: `SetVisualHidden`, `SetVisualName`, `ReorderTabOrder`, `SetBookmarkOptions`, `ReorderBookmarks`, `SyncSlicerToPages` (todos reversíveis).
- **L1 (`pbi-pbir`)**: construtores e serialização fiel de `FilterConfig` (Categorical, Advanced, TopN, RelativeDate, RelativeTime, Tuple) e `BookmarkState` (`expansionStates`, `projections`, `highlights`, `objects`).
- **L3 (`pbi-session`)**: tradução completa de `FilterSpec` em `crates/pbi-session/src/filters.rs` (sem `unsupported` para filtros padrão do Power BI).
- **L4 (`pbi-render`)**: extensão de `crates/pbi-render/src/query/bookmark.rs` e `crates/pbi-render/src/query/filters.rs` para aplicar 100% do estado capturado.
- **L5 (`pbi-ops`)**: novos comandos `report.filter.*`, `report.selection.*`, extensão de `report.bookmark.*` e `report.slicer.syncMatrix`.
- **L6 (`app`)**: reescrita/expansão de `FiltersPane.svelte`, `SelectionPane.svelte`, `BookmarksPane.svelte` e `SyncSlicersPane.svelte`.

---

## 4. Contratos de Domínio (`pbi-model` & `pbi-ops`)

### 4.1 Comandos de Filtros (`pbi-ops/src/commands/report.rs` ou `filters.rs`)

| Comando | Parâmetros (`camelCase`, `deny_unknown_fields`) | Retorno |
|---|---|---|
| `report.filter.create` | `{ docId, report?, scope: "report" \| "page" \| "visual", page?, visual?, table, field, fieldKind, filterType: "categorical" \| "advanced" \| "topN" \| "relativeDate" \| "relativeTime", config }` | `{ revision, filterName }` |
| `report.filter.update` | `{ docId, report?, scope, page?, visual?, filterName, filterType?, config?, displayName?, isLocked?, isHidden?, requireSingleSelection? }` | `{ revision }` |
| `report.filter.delete` | `{ docId, report?, scope, page?, visual?, filterName }` | `{ revision }` |
| `report.filter.reorder` | `{ docId, report?, scope, page?, visual?, orderedNames: string[] }` | `{ revision }` |
| `report.filter.clearAll` | `{ docId, report?, scope, page?, visual? }` | `{ revision }` |

### 4.2 Comandos de Seleção, Bookmarks e Sync Slicers

| Comando | Parâmetros | Retorno |
|---|---|---|
| `report.selection.setVisibility` | `{ docId, report?, page, visualIds: string[], hidden: boolean }` | `{ revision }` |
| `report.selection.rename` | `{ docId, report?, page, visualId, displayName: string }` | `{ revision }` |
| `report.selection.setTabOrder` | `{ docId, report?, page, orderedVisualIds: string[] }` | `{ revision }` |
| `report.bookmark.setOptions` | `{ docId, report?, bookmarkId, captureData?, captureDisplay?, captureCurrentPage?, targetVisuals?: "all" \| { selected: string[] } }` | `{ revision }` |
| `report.bookmark.reorder` | `{ docId, report?, orderedIds: string[], groupId? }` | `{ revision }` |
| `report.slicer.getSyncMatrix` | `{ docId, report?, page, visual }` | `{ groupName?, rows: SyncMatrixRow[] }` |
| `report.slicer.applySyncMatrix` | `{ docId, report?, sourcePage, sourceVisual, groupName: string, pages: { pageId, sync: boolean, visible: boolean }[] }` | `{ revision, createdVisuals[], updatedVisuals[] }` |

---

## 5. Motor de Filtros e Bookmarks (`pbi-session`, `pbi-render`)

1. **Filtros completos (`crates/pbi-session/src/filters.rs` e `pbi-render/src/query/filters.rs`):**
   - **Categorical:** `IN`, `NOT IN`, `IS BLANK`, `IS NOT BLANK`, `Require single selection`.
   - **Advanced:** até 2 condições com operador lógico `AND`/`OR` para texto (`contains`, `does not contain`, `starts with`, `does not start with`, `is`, `is not`, `is blank`, `is empty`), numérico (`<`, `<=`, `>`, `>=`, `=`, `!=`) e data/hora (`is`, `is not`, `is after`, `is on or after`, `is before`, `is on or before`).
   - **Top N:** `Top`/`Bottom N` ordenado por medida/agregação arbitrária (avaliado em fase de pré-filtro antes da query principal do visual).
   - **Relative Date / Relative Time:** `in the last` / `in this` / `in the next` N dias/semanas/meses/anos/horas/minutos (usando `--now` determinístico nos testes/CLI).
   - **Tuple filters:** preservação de correlação de tuplas multi-coluna na avaliação (integrado à Spec 08).
2. **Captura e restauração total de Bookmarks (`pbi-render/src/query/bookmark.rs`):**
   - Captura ao criar/atualizar (`report.bookmark.create`/`update`): estado atual de `InteractionState` (slicers, filtros alterados incluindo Top N/avançados, cross-highlights, níveis de drill, `expansionStates` de matrizes, `drillFilterOtherVisuals`, visibilidade de todos os visuais/grupos, projeções ativas de field parameters e página ativa).
   - Restauração: aplica seletivamente conforme flags `captureData`, `captureDisplay`, `captureCurrentPage` e `targetVisuals` (todos ou apenas os IDs selecionados).
3. **Sync Slicers multi-página:**
   - Quando o usuário marca **Sync** ou **Visible** em uma página onde o slicer ainda não existe, `report.slicer.applySyncMatrix` clona o visual do slicer (mesma posição, campo e estilo) para a página destino, atribui `syncGroup` com `syncFilter` e `syncVisible`, e define `isHidden = !visible`.

---

## 6. Interface Desktop (`app/src/components/panes/`)

- **`FiltersPane.svelte`:**
  - Três seções colapsáveis: *Filters on this visual*, *Filters on this page*, *Filters on all pages*.
  - Drop zone ativa *"Add data fields here"* (aceita drag do `DataPane` + botão `+` de picker).
  - Cartão expansível por filtro com seletor de tipo (*Basic filtering*, *Advanced filtering*, *Top N*, *Relative date*, *Relative time*), lista paginada de valores com busca e contagem, botões de **Lock** (cadeado), **Hide** (olho), **Clear** (borracha) e **Remove** (`×`), mais botão *Apply filter*.
- **`SelectionPane.svelte`:**
  - Abas **Layer order** (Z-order) e **Tab order**.
  - Árvore hierárquica de grupos e visuais; ícone de olho clicável (com propagação visual em grupos); duplo clique ou `F2` para renomear; drag-and-drop para reordenar camadas/tab order; menu de contexto com *Group*, *Ungroup*, *Hide*, *Show*, *Delete*.
- **`BookmarksPane.svelte`:**
  - Menu `...` em cada bookmark com: *Update*, *Rename*, *Delete*, *Group*, *Ungroup* e checkboxes interativos (*Data*, *Display*, *Current page*, *All visuals* / *Selected visuals*). Drag-and-drop para reordenar e mover para dentro/fora de grupos.
- **`SyncSlicersPane.svelte`:**
  - Ao selecionar um slicer, chama `report.slicer.getSyncMatrix` e exibe tabela com colunas **Page name**, **Sync** (checkbox) e **Visible** (checkbox), mais seção expansível *Advanced options* (nome do grupo, sync field changes, sync filter changes).

---

## 7. Critérios de Aceite

- [ ] Criar, editar, travar, ocultar, reordenar e excluir filtros em todos os 3 níveis (visual, página, relatório) atualiza o render imediatamente e persiste no PBIR com Undo/Redo.
- [ ] Filtros Avançados (AND/OR), Top N e Data Relativa produzem os resultados corretos em tabelas, matrizes, cartões e gráficos.
- [ ] Ocultar/exibir visuais no `SelectionPane` atualiza o canvas e é capturado/restaurado fielmente por Bookmarks.
- [ ] Bookmarks restauram Top N, expansão de matriz, cross-highlight, projeções e respeitam `Selected visuals only` e as flags `Data`/`Display`/`Current page`.
- [ ] `SyncSlicersPane` exibe todas as páginas do relatório hidratadas, propaga cópias de slicers para novas páginas e sincroniza seleções entre páginas.

---

## 8. Plano de Testes Automatizados

- **Unitários (`pbi-session`, `pbi-render`):** matriz completa de avaliação de filtros (Categorical, Advanced texto/número/data, Top N com medida, Relative Date com `--now` fixo); testes de `bookmark.rs` cobrindo `expansionStates`, Top N, cross-highlight e `selected visuals`.
- **Integração (`crates/pbi-ops/tests/`):** `filters_crud.rs`, `selection_and_bookmarks.rs`, `sync_slicers_matrix.rs` verificando apply/undo/redo e `doc.save` → reload.
- **UI (`app/tests/`):** testes de estado e acessibilidade (teclado/ARIA) para `FiltersPane`, `SelectionPane`, `BookmarksPane` e `SyncSlicersPane`.
