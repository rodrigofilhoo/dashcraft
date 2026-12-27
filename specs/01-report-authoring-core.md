# Spec 01 — Criação de Relatórios, Canvas, Drag-and-Drop e Autoria de Visuais

## 1. Objetivo e Escopo

Fechar os bloqueadores fundamentais do fluxo diário de criação e edição de relatórios no **Report View**, permitindo que o usuário comece um projeto do zero (`File → New`), arraste campos diretamente do painel de Dados para o canvas/poços, edite caixas de texto inline, configure ações de botões/formas, defina ordenação padrão persistida, crie páginas de Tooltip e Drill-through, alinhe visuais com guias inteligentes e interaja com seleção multi-ponto (`Ctrl+Click`) e cabeçalhos de visual no hover.

---

## 2. Estado Atual e Gaps no Código

| Item | Situação Atual no Código | Gap Exato |
|---|---|---|
| Novo relatório em branco (`File → New`) | `app/src/components/shell/Backstage.svelte` desabilita *New / Blank report* (botões com `disabled`); `pbi-ops/src/commands/workspace.rs` só tem `doc.open`. | Falta comando `doc.new` criando `Document` PBIP em memória (modelo semântico vazio + relatório PBIR com `Page 1` + tema padrão CY26SU08) e habilitação em `Backstage.svelte` e atalho `Ctrl+N`. |
| Drag-and-drop de campos (`DataPane`) | `app/src/components/panes/DataPane.svelte` exibe árvore de tabelas/colunas/medidas com checkboxes somente leitura e sem `draggable` / pointer drag. | Falta arrastar campo do `DataPane` para poços de `VisualizationsPane.svelte` ou diretamente para área vazia do `ReportCanvas.svelte` (criando visual padrão adequado ao tipo de campo) + clique no checkbox para vincular/desvincular automaticamente. |
| Guias inteligentes (*smart guides*) | `app/src/lib/canvasLayout.ts` e `app/src/components/views/ReportCanvas.svelte` implementam snap em grade fixa de 8px (`snapRect`), marquee e 8 alças de resize. | Não há cálculo nem renderização das linhas guias vermelhas pontilhadas de alinhamento (bordas esquerda/direita/topo/base, centros X/Y e espaçamento igual entre visuais vizinhos). |
| Edição rica inline de `textbox` | `crates/pbi-render/src/visuals/textbox.rs` renderiza parágrafos, runs, listas e fontes; inserção cria textbox estático. | Não há comandos `report.visual.textbox.set` em `pbi-ops` nem editor rico inline (negrito, itálico, sublinhado, fonte, tamanho, cor, alinhamento, lista, link, valor dinâmico DAX) sobre o canvas. |
| Ações de botão, forma e imagem | `crates/pbi-render/src/visuals/button.rs` e `crates/pbi-ops/src/canvas.rs` já executam ações (`PageNavigation`, `Bookmark`, `Back`, `Drillthrough`, `WebUrl`, `ApplyAllSlicers`, `ClearAllSlicers`, `Qna`). | Não há comando de autoria `report.visual.action.set` em `pbi-ops` nem controles de edição de Action no `VisualizationsPane.svelte`. |
| Ordenação padrão persistida | `canvas.sort` altera ordenação apenas no estado de interação (`InteractionState`). | Falta `report.visual.sort.set` para gravar `query.sortDefinition` no visual PBIR de forma undoable. |
| Páginas de Tooltip e Drill-through | `crates/pbi-render/src/query/tooltip.rs` e `canvas.drillthrough` funcionam em modo leitura. | `VisualizationsPane.svelte` tem a seção Drill-through desabilitada; faltam comandos `report.page.setType` (Normal / Tooltip / Drillthrough), `report.page.drillthrough.set` (campos-alvo, `crossReport`, `keepAllFilters`) e `report.visual.tooltip.set`. |
| Multi-ponto `Ctrl+Click` e Visual Headers no hover | `crates/pbi-ops/src/canvas.rs` suporta seleção simples por ponto; `crates/pbi-render/src/layout/frames.rs` não desenha barra flutuante de cabeçalho de visual no hover. | Falta acumular múltiplos pontos (`ctrlKey`) em `canvas.click` / `InteractionState` e exibir barra de cabeçalho do visual (ícones de filtro ativo, foco, drill, mais opções) no hover do `ReportCanvas.svelte`. |

---

## 3. Arquitetura por Camadas

- **L0 (`pbi-model`)**: novos `Command`s reversíveis em `crates/pbi-model/src/command/report.rs` e `format.rs`.
- **L1 (`pbi-pbir`)**: helpers tipados para `paragraphs`/`textRuns` (textbox), `visualLink` (actions), `sortDefinition`, `pageBinding` (Tooltip/Drillthrough) e `visualTooltip` mantendo preservação de `extra`.
- **L4 (`pbi-render`)**: avaliação de valores dinâmicos em `textbox.rs`, multi-point `InteractionState`, hit-targets de visual header e renderização de tooltip/drillthrough configurados.
- **L5 (`pbi-ops`)**: novos comandos em `commands/workspace.rs`, `commands/report.rs` e extensão de `commands/canvas.rs`.
- **L6 (`app`)**: atualização de `Backstage.svelte`, `DataPane.svelte`, `ReportCanvas.svelte`, `VisualizationsPane.svelte`, `canvasLayout.ts` e regeneração de `ops.gen.ts` e `bindings.ts`.

---

## 4. Contratos de Domínio (`pbi-model` & `pbi-ops`)

### 4.1 Novos `Command`s em `pbi-model`

- `SetVisualTextRuns { report_id, page_id, visual_id, old_paragraphs, new_paragraphs }`
- `SetVisualAction { report_id, page_id, visual_id, old_action, new_action }`
- `SetVisualSortDefinition { report_id, page_id, visual_id, old_sort, new_sort }`
- `SetPageBinding { report_id, page_id, old_binding, new_binding }` (Normal, Tooltip, Drillthrough com `parameters`, `cross_report`, `keep_all_filters`)
- `SetVisualTooltipConfig { report_id, page_id, visual_id, old_config, new_config }`

### 4.2 Novos Comandos no Registro (`pbi-ops`)

| Comando | Parâmetros (`camelCase`, `deny_unknown_fields`) | Retorno | `mutates_document` |
|---|---|---|---|
| `doc.new` | `{ name?: string, themeId?: string, pageWidth?: number, pageHeight?: number }` | `{ docId, revision, reportName, pageId }` | `false` (cria doc no workspace) |
| `report.visual.textbox.set` | `{ docId, report?, page, visual, paragraphs: TextParagraphInput[] }` | `{ revision }` | `true` |
| `report.visual.action.set` | `{ docId, report?, page, visual, enabled: boolean, actionType, targetPage?, bookmarkId?, webUrl?, tooltip? }` | `{ revision }` | `true` |
| `report.visual.sort.set` | `{ docId, report?, page, visual, clauses: SortClauseInput[] }` | `{ revision }` | `true` |
| `report.page.setBinding` | `{ docId, report?, page, bindingType: "normal" \| "tooltip" \| "drillthrough", fields?: FieldRef[], crossReport?: boolean, keepAllFilters?: boolean }` | `{ revision }` | `true` |
| `report.visual.tooltip.set` | `{ docId, report?, page, visual, mode: "default" \| "reportPage" \| "off", tooltipPage?: string }` | `{ revision }` | `true` |
| `report.visual.autoBindField` | `{ docId, report?, page, visual?, table, field, fieldKind: "column" \| "measure", position?: { x, y } }` | `{ revision, visualId, role }` | `true` |
| `canvas.click` (extensão) | Adicionar `additive?: boolean` (`Ctrl+Click` / `Cmd+Click`) | Existente + `selectedPoints[]` | `false` |

---

## 5. Detalhes Técnicos e UI/UX (`app/`)

1. **`doc.new` e fluxo `File → New`:**
   - Cria em `Workspace` um `Document` sem caminho em disco (`dirty = true`), contendo um modelo semântico compatibilidade `1600` (cultura `en-US`, zero tabelas) e um relatório PBIR com `Page 1` (1280×720) e tema base `CY26SU08`.
   - `doc.save` em documento sem caminho redireciona automaticamente para o diálogo **Save As PBIP** (`doc.saveAs`).
2. **Drag-and-drop e auto-bind (`DataPane.svelte` ↔ `ReportCanvas.svelte` ↔ `VisualizationsPane.svelte`):**
   - Payload de drag tipado (`application/x-dashcraft-field`: `{ table, name, kind, dataType }`).
   - Soltar em poço específico chama `report.visual.projections.add`.
   - Soltar no canvas vazio ou clicar no checkbox sem visual selecionado chama `report.visual.autoBindField`: medida/numérico cria `clusteredColumnChart`; texto/data cria `tableEx`; geográfico cria `map`.
   - Clicar no checkbox com visual selecionado adiciona/remove o campo no primeiro poço compatível via `report.visual.capabilities`.
3. **Guias inteligentes (`canvasLayout.ts`):**
   - Função pura `computeSmartGuides(movingRect, siblingRects, pageBounds, thresholdPx = 5)` retornando `{ snappedRect, guides: GuideLine[] }` (bordas, centros e distâncias iguais entre 3+ visuais).
   - `Alt` durante drag suspende temporariamente snap de grade e guias.
4. **Editor inline de `textbox` (`ReportCanvas.svelte`):**
   - Duplo clique em `textbox` monta overlay contenteditable sincronizado com a posição/zoom do visual + barra flutuante de formatação (família, tamanho, B/I/U, cor, alinhamento, bullets, link, botão `+ Value` para valor dinâmico DAX).
   - Commit via `report.visual.textbox.set` ao sair de foco ou pressionar `Ctrl+Enter`.
5. **Visual Headers no hover:**
   - `ReportCanvas.svelte` posiciona overlay discreto no topo direito do visual sob o ponteiro (respeitando `visualHeader.show` do PBIR): ícone de filtros ativos (tooltip com resumo), drill up/down, Focus mode, More options (`...` com Sort by / Export data / Show as a table / Spotlight / Remove).

---

## 6. Critérios de Aceite

- [ ] `File → New` e `Ctrl+N` criam um relatório em branco editável que pode receber tabelas (Enter Data / Get Data), visuais e ser salvo via `Save As` em PBIP válido.
- [ ] Arrastar campos do `DataPane` para o canvas cria visuais automaticamente; arrastar para qualquer poço do `VisualizationsPane` vincula o campo; checkboxes alternam a vinculação.
- [ ] Arrastar/redimensionar visuais exibe guias inteligentes de alinhamento e espaçamento em tempo real (< 1 ms por frame).
- [ ] Duplo clique em `textbox` permite edição rica e valores dinâmicos com persistência lossless no PBIR e Undo/Redo íntegro.
- [ ] Ações de botão/forma, ordenação persistida, páginas de Tooltip e páginas de Drill-through (com campos-alvo e cross-report) são configuráveis via UI e `pbi-ops`, e funcionam imediatamente no canvas.
- [ ] `Ctrl+Click` em múltiplos pontos de barras/colunas/linhas/tabelas combina as seleções como filtro `IN` nos demais visuais.

---

## 7. Plano de Testes Automatizados

- **Unitários (`pbi-model`, `pbi-pbir`, `pbi-render`):** round-trip de `paragraphs` com runs/valores dinâmicos, `visualLink`, `sortDefinition` e `pageBinding`; apply/undo/redo de todos os novos `Command`s; avaliação de multi-point `InteractionState`.
- **Integração (`crates/pbi-ops/tests/canvas.rs`, `save.rs`):** fluxo completo `doc.new` → `query.enterData` → `report.visual.autoBindField` → `report.visual.sort.set` → `report.page.setBinding` → `doc.saveAs` → reabertura e comparação de estado.
- **Front-end (`app/tests/`):** `canvasLayout.test.ts` expandido para `computeSmartGuides` (alinhamento de bordas, centros, espaçamento igual, `Alt` bypass); testes de drag-and-drop e checkbox binding.
- **Regressão de catálogo:** `cargo test -p pbi-ops commands_md_is_up_to_date` e `npm run check && npm run lint`.
