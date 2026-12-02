# Inventário de telas e estados (`S01`–`S21`)

Gabarito congelado para comparação visual **antes** e **depois** da migração de design (Lotes 0.2, 0.3 e Fase 6).

## Regras de captura

- **Fixture obrigatória:** apenas o exemplo sintético `reference/examples/acme-outfitters/AcmeOutfitters.pbip` (com `blob-map.json` em `reference/examples/acme-outfitters/blob-map.json`). Nenhum relatório real ou privado.
- **Janela fixa:** `1440×900`, escala `100%`.
- **Antes (`before`):** estado atual (tema único claro).
- **Depois (`after`):** capturar em `light` (Compact), `dark` (Compact) e `high` contrast (`light` e `dark`, Compact).

## Tabela de telas e passos de navegação

| ID | Tela / Estado | Como chegar (passos a partir do app aberto em Acme Outfitters) | O que observar |
| --- | --- | --- | --- |
| `S01` | Boas-vindas | Abrir o app sem documento (ou fechar o documento atual via `File → Close`). | Cartão de boas-vindas, botões de ação, histórico recente, fundo de canvas. |
| `S02` | Report view (Acme, página 1) | Abrir `AcmeOutfitters.pbip` com `--blob-map` / `DASHCRAFT_BLOB_MAP`. | Shell completo (TitleBar, Ribbon, ViewRail, canvas, panes, PageTabs, StatusBar) e fidelidade da página do relatório. |
| `S03` | Report com visual selecionado | Na página 1 de `S02`, clicar em um visual do relatório no `ReportCanvas`. | Contorno de seleção, 8 handles de redimensionamento, foco, atualização dos painéis laterais. |
| `S04` | Ribbon Home | Em `S02`, garantir aba `Home` ativa na Ribbon (expandida). | Grupos, botões grandes (`32px` → `lg`), botões pequenos/stack, divisores e rótulos. |
| `S05` | Ribbon Insert / Modeling / View / Design | Em `S02`, alternar entre as abas `Insert`, `Modeling`, `View` e `Design` (e aba contextual ao selecionar medida/coluna/tabela). | Abas normais vs contextuais, galeria de temas em `Design → Themes`, estados disabled. |
| `S06` | Backstage (Home, Open, Options) | Clicar na aba `File` (ou `Alt+F`) e navegar entre `Home`, `Open` e `Options` (e `About`). | Navegação lateral do Backstage, superfície, itens ativos, botões de ação. |
| `S07` | Table view + DataGrid + ColumnStats | Clicar no ícone `Table view` no `ViewRail` esquerdo; selecionar uma coluna em `Orders`. | Grade virtualizada (`ROW_HEIGHT`), cabeçalho selecionado, zebra, barra de estatísticas (`ColumnStatsPanel`). |
| `S08` | Model view | Clicar no ícone `Model view` no `ViewRail` esquerdo. | Grid pontilhado de fundo, cartões de tabela, linhas de relacionamento SVG e seleção. |
| `S09` | DAX query view | Clicar no ícone `DAX query view` no `ViewRail` esquerdo e executar uma consulta simples (ex.: `EVALUATE TOPN(10, Orders)`). | Editor de código DAX, divisor (`Splitter`), grade de resultados. |
| `S10` | TMDL view | Clicar no ícone `TMDL view` no `ViewRail` esquerdo e selecionar uma tabela no explorador. | Árvore de objetos TMDL e superfície de código somente leitura (`CodeSurface`). |
| `S11` | Queries view (Power Query) | Na aba `Home`, clicar em `Transform data` para abrir o diálogo `PowerQueryDialog` contendo `QueriesView`. | Lista de queries M à esquerda, painel de código M e etapas aplicadas. |
| `S12` | Panes expandidos e recolhidos | Em `S02`, alternar estados expandidos e recolhidos dos painéis `Filters`, `Visualizations` e `Data`. | `PaneHeader`, `PaneStrip` recolhido, árvore do `DataPane`, grade de ícones de visuais e wells. |
| `S13` | Bookmarks / Selection panes | Na aba `View`, ativar os painéis `Bookmarks` e `Selection`. | Listas, estados ativos de bookmark, controles de visibilidade e ordem no `SelectionPane`. |
| `S14` | Properties pane | Na aba `View`, ativar `Properties` e selecionar a medida `Orders[Total Sales]`. | `PropertyField`, inputs, labels, validação e agrupamentos de propriedades. |
| `S15` | Formula bar com IntelliSense | Selecionar `Orders[Total Sales]` no `DataPane`, focar a barra de fórmulas (`DaxEditor`) e digitar `SUM(` para abrir o popup de IntelliSense. | Contêiner da `FormulaBar`, sintaxe colorida, popup de autocomplete e item selecionado. |
| `S16` | Diálogos do app | Abrir cada diálogo: `Compare` (comparação de documentos), `CSV` (carregar CSV ausente/reconfigurar), `Power Query` (`Home → Transform data`), `Recovery` (simulado com journal), `Relationships` (`Home/Modeling → Manage relationships`), `View as` (`Modeling → View as`), `People` (a partir do `TableView`), `Options` (`File → Options`), `AI Options` (aba AI em Options), `Consent` e `Suggest measure` (via menu AI). | Scrim, elevação `floating`, título, espaçamento, rodapé de botões, inputs e listas. |
| `S17` | Menus de contexto | Abrir menu de contexto com clique direito em um item no `DataPane`, em um visual no `ReportCanvas` e em um dropdown da `Ribbon`. | `Popover`/`Menu`, ícones, atalhos `Kbd`, separadores, item em hover/ativo e sombra. |
| `S18` | Toasts e barra de notificação | Disparar um toast (ex.: erro de DAX / ação concluída) e simular alteração externa em arquivo `.tmdl` do projeto aberto para exibir a barra de notificação amarela (`NotificationBar`). | `ToastStack` (cores `good`/`warn`/`bad`/`info`) e barra de aviso persistente no topo do workspace. |
| `S19` | Diagnostics / Refresh | Abrir `DiagnosticsPanel` (barra de status / menu) e `RefreshPanel` (`Home → Refresh`). | Lista de diagnósticos com severidade, indicadores de progresso e estados de refresh por tabela. |
| `S20` | Slideshow | Abrir o painel `Bookmarks` e clicar em `View` para iniciar o modo `Slideshow`. | Barra flutuante de navegação (`Previous`, `Next`, `Exit`) e área de canvas ampliada. |
| `S21` | Busy overlay | Disparar operação bloqueante (ex.: abertura de arquivo ou `Refresh` completo) e capturar o estado intermediário `.busy`. | Scrim de bloqueio, `.busy-card`, `Spinner` e texto de status. |
