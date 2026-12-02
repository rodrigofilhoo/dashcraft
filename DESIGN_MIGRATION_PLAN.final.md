# DESIGN_MIGRATION_PLAN — DashCraft → sistema de design Craft

> Plano de migração da interface do **DashCraft** (Tauri 2 + Svelte 5 + TypeScript + backend Rust)
> para os tokens, primitivos e regras de engenharia visual do framework Craft (`./craft-libs`,
> `storytold/craft-libs`). O branding continua sendo do DashCraft. A stack, a lógica e o layout
> estilo Power BI Desktop não mudam.
>
> Gerado em 2026-12-02 a partir do inventário real do repositório (seções A e B). Este documento é o
> único entregável desta etapa: nenhum arquivo de código foi alterado.

---

## ⚠️ PROTOCOLO DE EXECUÇÃO (leia antes de qualquer lote)

1. **Execute um lote por vez**, na ordem deste documento (`0.1` → `0.2` → … → `6.x`). Nunca migre
   vários lotes na mesma passada. Comece o lote seguinte só depois de marcar o atual.
2. **Não rode build, typecheck, lint nem testes ao fim de cada lote.** Toda a validação executável
   (build, `svelte-check`/`tsc`, testes `node --test`, Stylelint, design-lint, `cargo clippy`/`cargo test`
   do app, build do Tauri e comparação visual) fica concentrada na **Fase 6 — Validação Final
   Consolidada**, rodada uma vez, depois que todos os lotes das Fases 0–5 estiverem marcados.
   - Durante os lotes, o agente confere cada mudança só por **revisão estática do próprio diff**:
     ler os arquivos alterados, resolver imports e tipos à mão e conferir os critérios "Pronto
     quando" do lote. Nenhum comando de build/teste/lint é executado.
   - Exceção: os scripts geradores (`gen-tokens`, `gen-icons`) **precisam** rodar no lote que os cria
     para produzir os arquivos gerados. Isso é geração de artefato, não validação.
3. **Ao concluir um lote**, marque `[x]` no checkbox dele **neste arquivo** e anote, logo abaixo da
   linha do lote, uma linha `> Concluído em AAAA-MM-DD — <resumo de 1 linha>` com os arquivos tocados.
   Se ficar algo pendente, escreva `> Pendência: …`. A Fase 6 lê essas pendências.
4. **Checkpoint por lote:** para que a Fase 6 consiga isolar regressões, cada lote deve terminar num
   estado coerente (sem import quebrado, sem componente meio migrado). Se o orquestrador autorizar
   commits, faça **um commit por lote** (`design: lote 4.6 — Ribbon`). Pelo AGENTS.md, agentes só
   commitam quando pedido: veja a pergunta Q10.
5. **Nunca edite nada dentro de `./craft-libs/`.** Ele é só leitura: os scripts leem de lá e gravam
   em `app/`.
6. **Não altere a lógica.** Handlers, stores, chamadas a `lib/backend.ts`, IPC e `ops.gen.ts` ficam
   como estão. Um lote mexe em markup, classes, CSS, primitivos e imports. Se uma mudança visual
   exigir mexer em lógica, registre `> Pendência` e não faça.
7. **Branding:** nenhum nome, logo, wordmark, nome de tema ("ArtCraft") ou texto de marca da ArtCraft
   entra no app. Tokens usam o prefixo `--dc-` e os temas se chamam `dashcraft-light`, `dashcraft-dark`
   e as variantes de alto contraste.

---

## A. Inventário real do DashCraft (feito em 2026-12-02)

### A.1 Estrutura do frontend

| Caminho | Conteúdo |
| --- | --- |
| `app/` | Projeto Vite 8 + Svelte 5.59 + TS 6. `npm run check` = `svelte-check` + `tsc -p tsconfig.node.json` + `npm run test` (7 testes `node --test`). Sem ESLint e sem Stylelint. |
| `app/src/main.ts`, `app/src/App.svelte` (2 553 linhas) | Shell raiz: barra de notificação, workspace, navegação de páginas/slideshow, tela de boas-vindas, overlay "busy" |
| `app/src/app.css` (202 linhas) | `@font-face` (Selawik, Carlito), variáveis globais `--color-*` (≈30), medidas de layout (`--titlebar-height: 36px`, `--ribbon-body-height: 92px`, `--rail-width: 48px`, `--statusbar-height: 26px`, `--pane-width: 252px` …), utilitários `.pane-title`, `.muted`, `.empty-hint`, scrollbar, `:focus-visible` |
| `app/src/components/` (19 arquivos) | `Modal`, `Icon`, `Toasts`, `DropOverlay`, `CodeView`, `DaxEditor` (939), `PropertiesPane`, `PropertyField`, `DiagnosticsPanel`, `RefreshPanel`, diálogos (`Compare`, `Csv`, `PowerQuery`, `Recovery`, `Relationships`, `ViewAs`), `AutoRecoveryOptionsPage` |
| `app/src/components/shell/` (9) | `TitleBar`, `Ribbon` (611), `Backstage` (535), `FormulaBar`, `Menu`, `PageTabs`, `Pane`, `StatusBar`, `ViewRail` |
| `app/src/components/panes/` (5) | `BookmarksPane`, `DataPane`, `FiltersPane`, `SelectionPane`, `VisualizationsPane` |
| `app/src/components/views/` (11) | `ReportView`, `ReportCanvas` (1 564), `DataGrid` (484, **virtualizado**, `ROW_HEIGHT = 24`), `TableView`, `ColumnStatsPanel`, `ModelView` (604, diagrama SVG), `DaxQueryView`, `MeasuresPanel`, `QueriesView`, `TmdlView`, `PeopleDialog` |
| `app/src/components/ai/` (6) | `AiOptionsPage` (799), `ConsentDialog`, `ExplainPane`, `Markdown`, `OptionsDialog`, `SuggestMeasureDialog` |
| `app/src/lib/` (21 .ts) | Lógica: `backend.ts`, `bindings.ts`/`ops.gen.ts` (gerados), `ribbon.ts`, `shell.ts`, `icons.ts` (catálogo semântico → Fluent), `daxEditor.ts` (cores de sintaxe em hex), `modal.ts`, `focus.ts`, `canvas.ts`, `visuals.ts` … |
| `app/src/assets/icons/` | ≈270 SVGs **Fluent UI System Icons** (MIT), `_20_regular`/`_24_regular`, pintados com `currentColor` via `Icon.svelte` |
| `app/src/assets/fonts/` | Selawik (UI) e Carlito (métrica do Calibri, usada pelo renderer de relatórios). AGENTS.md regra 13 exige essas fontes. |
| `app/tests/` | 7 testes TS; `daxEditor.test.ts` checa o contraste de cada cor de sintaxe contra `CODE_BACKGROUND` |
| `scripts/app-checks/` | Automação via CDP/WebView2 (**só Windows**): `a11y.mjs`, `editing-smoke.mjs`, `screen-reader.mjs`, etc., sobre o exemplo Acme Outfitters |
| `.github/workflows/ci.yml` | Job `app`: `npm ci && npm run check && npm run build` + `cargo clippy/test -p dashcraft-app` (macOS, Windows, Ubuntu). `.github/scripts/ci_scope.py` decide o escopo pelos caminhos alterados |

### A.2 Sistema de estilização atual

- CSS com escopo por componente (`<style>` do Svelte) + variáveis globais em `app.css`. Não usa
  Tailwind nem CSS-in-JS.
- Paleta "Fluent 2 light" escrita à mão. Só tema claro (`color-scheme: light`), sem modo escuro, sem
  alto contraste e sem densidade configurável. `prefers-reduced-motion` aparece em 4 arquivos.
- Muitas medidas em `px` direto no CSS e em `style:` inline (geometria de virtualização, do canvas e
  do diagrama).

### A.3 Contagem de valores hardcoded (`app/src`, `.svelte`)

| Métrica | Total | Maiores focos |
| --- | --- | --- |
| Literais `NNpx` | **≈1 649** | VisualizationsPane 94, Ribbon 90, AiOptionsPage 79, ReportCanvas 73, TableView 65, App 62, DaxQueryView 60, Backstage 56, RefreshPanel 54, SuggestMeasureDialog 51 |
| Cores hex `#…` | **62** | ReportCanvas 35, Ribbon 8, ModelView 5, DataGrid 3 |
| `rgb()/rgba()` | **32** | ReportCanvas 7, App 5, ModelView 4 |
| Usos de `var(--…)` | 759 | já existe uma camada de variáveis, então a troca de nomes é viável |
| `style=`/`style:` inline | ≈92 | ReportCanvas 49, DataGrid 10, DaxEditor 8, ModelView 7, Ribbon 5 |
| Hex em `.ts` | 13 em `lib/daxEditor.ts` (cores de sintaxe), 2 em comentários | |

### A.4 Pontos de risco identificados

1. **ReportCanvas**: mistura duas camadas. (a) O *conteúdo do relatório* (SVG sanitizado vindo do
   `pbi-render`, página branca, slicers, botões e tooltips do relatório) precisa continuar idêntico ao
   Power BI, por causa da regra 13 e do SSIM dourado. (b) O *chrome de edição* (handles, contorno de
   seleção, drill header, wires) é UI do app e deve migrar. As 35 cores hex estão quase todas em (a).
2. **DataGrid virtualizado**: `ROW_HEIGHT = 24` e `HEADER_HEIGHT` são constantes JS usadas na
   matemática de scroll. Se a altura visual vier de um token CSS e a constante JS não acompanhar, o
   scroll desalinha.
3. **ModelView**: diagrama SVG com `stroke`/`fill` literais, grid pontilhado por `radial-gradient`,
   posições inline calculadas.
4. **DaxEditor + `lib/daxEditor.ts`**: cores de sintaxe em TS e um teste de contraste que importa
   `CODE_BACKGROUND`. O modo escuro exige um segundo conjunto de cores, e o teste precisa cobrir os
   dois modos.
5. **Ribbon**: a galeria de temas mostra **as cores do tema do relatório** (dado, não UI), com
   fallbacks hex (`#c8c8c8`…). Isso é exceção legítima e precisa de marcador.
6. **Fontes**: a regra 13 do AGENTS.md (render determinístico com Selawik e Carlito) conflita com a
   fonte da UI Craft (Inter, em `craft-libs/crates/ui-contract/fonts/inter`). Ver Q4.
7. **Política do AGENTS.md §10**: hoje diz *"Don't style the project like ArtCraft"* e só permite os
   ícones Fluent. A migração contradiz as duas coisas, então a regra precisa ser atualizada (Fase 2) e
   confirmada por você (Q1).
8. **Checks visuais automatizados** existem só em Windows (CDP/WebView2). Em macOS a comparação de telas
   completas é manual. Ver Q8.
9. **Sem mock de backend**: o app depende do IPC do Tauri (`@tauri-apps/api`), então uma galeria de
   primitivos que rode no navegador precisa ser independente de `lib/backend.ts`.

---

## B. Inventário do `./craft-libs` e mapeamento técnico egui → CSS/TS/Svelte 5

### B.1 O que existe na referência

| Item pedido | Onde está de fato | Observação |
| --- | --- | --- |
| `craft-ui-contract` | `craft-libs/crates/ui-contract/` (`src/{contract,primitives,runtime,style,layout,testing}`, `icons/`, `fonts/inter/`) | Primitivos e o "theme bridge" para egui |
| Tokens semânticos (cor, superfície, borda, texto, acento, raio, espaço, tipografia, temas) | Modelo em `craft-libs/crates/theme/` (`src/tokens/{color,size,type_motion}.rs`, `themes/*.json`, `sizes/{compact,comfortable}.json`). **Valores resolvidos** em `craft-libs/crates/theme/tests/dumps/tokens/<tema>-<modo>-<contraste>-<densidade>.txt` (85 arquivos, formato `chave = valor`, ≈280 linhas cada) | Os dumps são a fonte ideal para um script reproduzível: já trazem rampas, contraste, pins e densidade resolvidos |
| `docs/craft-framework.md` | `craft-libs/docs/craft-framework.md` (1 828 linhas) | Princípios (§1.3 "Apps ask for meaning"), camadas (§4.1), foundations (§5), regras de dimensão (§5.4), contraste (§5.7.3), design lint (§8.3), Apêndice A (tokens, raios, tamanhos) |
| `design-lint.toml` | `craft-libs/design-lint.toml` + crate `craft-libs/crates/design-lint/` | Regras: `literal-size/*`, `raw-colour/const`, `style-mutation`, `tooltip/stock`, `clippy/inner-allow`. Marcador `// design: allow(reason)`, baseline de contagens por arquivo/regra, `--deny-unused`, exit 0/1/2 |
| Primitivos de UI | `crates/ui-widgets`, `ui-panels`, `ui-patterns`, `ui-shell`, `menu` (`ribbon/`, `backstage/`) | Índice gerado: `craft-libs/docs/components-index.md` (≈230 tipos) |
| Ícones SVG | `craft-libs/crates/ui-contract/icons/{lucide,phosphor,tabler,carbon}` + `icons.toml` (nomes por significado) + `ATTRIBUTION.md` | Lucide (ISC) é o conjunto padrão, com fallback para Phosphor (MIT) |
| `craft-ui-gallery` | `craft-libs/crates/ui-gallery/` (`cargo run --release -p craft-ui-gallery`; `cl render` grava PNGs dos stories) | Exige o toolchain de `craft-libs/rust-toolchain.toml` (Rust 1.99.1) |
| `LICENSE-brand.txt` | **Não existe** em `craft-libs` (procurado em toda a árvore) | A licença do código é `MIT OR Apache-2.0` (workspace). O tema se chama "ArtCraft" e é marca: o nome não entra no DashCraft. Ver Q2 |

### B.2 Tradução idiomática

| Conceito Craft (egui/Rust) | Tradução no DashCraft (CSS + TS + Svelte 5) |
| --- | --- |
| Seeds → rampas OKLCH → tokens semânticos → pins → passe de contraste → `Tokens` resolvidos | Não reimplementar. O script `app/scripts/gen-tokens.mjs` lê os **dumps resolvidos** e gera `app/src/lib/craft/tokens/tokens.css` com variáveis CSS |
| Grupos de cor `surface.* text.* line.* accent.* status.<s>.* state.* overlay.* data.*` | `--dc-surface-panel`, `--dc-text-muted`, `--dc-line-focus`, `--dc-accent-strong`, `--dc-status-bad-bg`, `--dc-state-hover`, `--dc-overlay-handle-fill`, `--dc-data-series-0` … (o ponto vira hífen; `_` vira `-`) |
| Modo light/dark, contraste standard/high | Blocos `:root[data-theme="light"]`, `[data-theme="dark"]`, `[data-theme="light"][data-contrast="high"]`, `[data-theme="dark"][data-contrast="high"]` |
| Size preset Compact/Comfortable (`space.*`, `size.*`, `shape.radius.*`, `stroke.*`, `typography.*`) | `:root[data-density="compact"]` / `[data-density="comfortable"]`, com **1 pt egui = 1 px CSS** (o egui trabalha em pixels lógicos) |
| `shape.radius.button/pill = 999` (full) | `--dc-radius-button: 999px` (com clamp de meia altura natural no CSS) |
| `typography.<role>.{size,line_height,font}` | `--dc-type-body-size`, `--dc-type-body-line`, `--dc-type-body-weight` + classes utilitárias geradas `.dc-type-body`, `.dc-type-title` … `font: ui` → `--dc-font-ui`, `ui_semibold` → peso 600, `mono` → `--dc-font-mono` |
| `elevation.<n>.{offset,blur,spread,alpha}` | `--dc-shadow-popup: 0 6px 20px 0 rgb(from var(--dc-surface-shadow) r g b / 0.196)`; se a sintaxe relativa não for suportada no alvo `safari16`, o script calcula o valor final |
| `motion.<n>.{millis,easing}`, `motion.reduced` | `--dc-motion-hover: 80ms`, `--dc-ease-standard: cubic-bezier(…)` (curvas copiadas de `craft-ui-contract`/`craft-theme` para uma tabela no script, com referência ao arquivo de origem) + `@media (prefers-reduced-motion: reduce)` e `[data-motion="reduced"]` zeram as durações |
| `runtime::{focus, keys}`, `craft-behavior` (press, nav, focus, dismiss) | `app/src/lib/craft/behavior/*.ts`: funções puras e *actions* Svelte (`use:rovingFocus`, `use:dismissable`, `use:focusTrap`, `use:menuKeys`), sem CSS. É a separação entre lógica e visual |
| Componentes `Type::new(req).option(..).show(ui)` com props semânticas | Componentes Svelte 5 com `$props()` só semânticos (`variant`, `size`, `tone`, `density`), **sem** props de cor/px. Estado com `$state`/`$derived`, snippets para slots (`{@render children()}`) |
| Estados (hover, pressed, selected, disabled, focus) | Classes/atributos (`data-state`, `aria-pressed`, `:disabled`) mapeados para `--dc-state-*`, `--dc-line-focus` com `--dc-stroke-focus` |
| `Component::DISABLED` / `DisabledLook::Faded` | Prop `disabled`; controles usam `--dc-text-disabled` + `--dc-state-disabled-fill`; conteúdo de dados usa `opacity: var(--dc-opacity-disabled)` |
| Shell "Office-style" (ribbon, backstage, task panes) | Mantém o layout do Power BI do DashCraft, com primitivos Craft nos slots: `Ribbon*`, `Backstage*`, `Pane*`, `StatusBar*`, `TitleBar*`, `ToolRail` |
| Icon set + `icon_pack` | `app/scripts/gen-icons.mjs` copia de `craft-libs/.../icons/{lucide,phosphor}` só os SVGs mapeados em `app/scripts/icon-map.json`; o `Icon.svelte` passa a suportar `kind: stroke | fill` |
| `craft-design-lint` + `design-lint.toml` + baseline | Stylelint (CSS) + `app/scripts/design-lint.mjs` (markup Svelte, `style:`, TS, bypass de primitivos) + `app/design-lint.config.json` + `app/design-lint.baseline.json` |
| `craft-ui-gallery` | `app/src/lib/craft/gallery/DesignGallery.svelte`, uma página só de dev (`app/gallery.html`, entrada extra do Vite) que mostra cada primitivo em todos os estados × temas × densidades, sem backend |

---

## Fase 0 — Auditoria e Baseline

### [ ] Lote 0.1 — Isolar `./craft-libs` das ferramentas do DashCraft
- **Objetivo:** garantir que `craft-libs` nunca seja versionado, compilado, lintado nem escaneado pelo DashCraft.
- **Arquivos a alterar:**
  - `.gitignore`: adicionar `/craft-libs/` (hoje aparece como `?? craft-libs/` no `git status`).
  - `Cargo.toml` (raiz): `exclude = ["craft-libs"]` em `[workspace]`. É explícito e não toca
    `[workspace.dependencies]` (regra 10).
  - `.github/scripts/ci_scope.py`: tratar `craft-libs/` como caminho ignorado.
  - `scripts/license-inventory.py`: excluir `craft-libs/` da varredura, se ela percorrer a árvore.
  - `app/vite.config.ts`: `server.watch.ignored` += `'**/craft-libs/**'` (defensivo).
  - Nos lotes da Fase 2: `.stylelintignore` e `design-lint.config.json` também ignoram `craft-libs/`.
- **Dependências:** nenhuma.
- **Pronto quando:** os seis pontos acima estão no diff e nenhum arquivo dentro de `craft-libs/` foi modificado.
- **Validado na Fase 6 por:** `git status --porcelain | grep craft-libs` vazio; `cargo metadata --no-deps` sem membros de `craft-libs`.
- **Riscos:** `craft-libs` tem `.git` próprio (é um repositório aninhado). Não transformar em submódulo sem decisão explícita.

### [ ] Lote 0.2 — Inventário de telas e estados (gabarito de comparação)
- **Objetivo:** congelar a lista de telas/estados que serão fotografadas antes e depois.
- **Arquivo a criar:** `docs/design/screens.md` com a tabela de telas, cada uma com um ID estável:
  `S01` Boas-vindas · `S02` Report view (Acme, página 1) · `S03` Report com visual selecionado (handles) ·
  `S04` Ribbon Home · `S05` Ribbon Insert/Modeling/View/Design · `S06` Backstage (Home, Open, Options) ·
  `S07` Table view + DataGrid + ColumnStats · `S08` Model view · `S09` DAX query view · `S10` TMDL view ·
  `S11` Queries view · `S12` Filters / Visualizations / Data panes expandidos e recolhidos ·
  `S13` Bookmarks / Selection · `S14` Properties pane · `S15` Formula bar com IntelliSense aberto ·
  `S16` cada diálogo (Compare, CSV, Power Query, Recovery, Relationships, View as, People, AI Options,
  Consent, Suggest measure) · `S17` Menus de contexto · `S18` Toasts e barra de notificação ·
  `S19` Diagnostics / Refresh · `S20` Slideshow · `S21` Busy overlay.
  Para cada uma: como chegar (passos), tamanho da janela fixo **1440×900** e escala 100 %.
- **Dependências:** 0.1.
- **Pronto quando:** as 21 entradas estão documentadas com os passos de navegação.
- **Riscos:** usar só o exemplo sintético Acme Outfitters (`reference/examples/acme-outfitters`). Pela regra 2 do AGENTS.md, nenhum relatório real.

### [ ] Lote 0.3 — Roteiro de captura visual (antes/depois)
- **Objetivo:** ter um jeito reproduzível de tirar screenshots das telas da `docs/design/screens.md`.
- **Arquivos a criar:**
  - `scripts/app-checks/visual.mjs`: reaproveita `launch()` de `cdp.mjs` (Windows/WebView2), navega até
    cada `Sxx` e chama `Page.captureScreenshot`, gravando em `target/tmp/design/<fase>/<Sxx>.png`
    (`before` | `after`). Usa só `target/` (gitignored, regra 3).
  - `docs/design/visual-check.md`: procedimento manual equivalente para macOS (`npx tauri dev`, janela
    1440×900, captura nativa) e os critérios de comparação.
- **Dependências:** 0.2.
- **Pronto quando:** o script e o procedimento estão escritos **e** as capturas `target/tmp/design/before/*.png` foram geradas (pelo agente no Windows, ou por você no macOS). As capturas `before` precisam ser feitas agora, antes de qualquer mudança visual. É a única execução do app antes da Fase 6, e serve como fotografia, não como teste.
- **Riscos:** se as capturas `before` não forem tiradas aqui, a comparação da Fase 6 fica sem referência. O `git stash` do estado atual não substitui as capturas.

### [ ] Lote 0.4 — Gabarito da gallery Craft
- **Objetivo:** ter imagens de referência dos componentes Craft em todos os estados.
- **Ações (fora do repositório do DashCraft, sem editar `craft-libs`):** dentro de `craft-libs/`, com o toolchain dele,
  `cargo run --release -p craft-ui-gallery` (inspeção interativa) e/ou `cl render <componente>` para gerar PNGs.
  Salvar em `target/tmp/design/craft-gallery/` (no repositório do DashCraft, fora de `craft-libs`).
  Componentes mínimos: Button, IconButton, ToggleButton, SplitButton, TextField, NumberField, Select, ComboBox,
  Checkbox, Radio, Switch, Tab/TabStrip, Menu/MenuItem/MenuBar, List/ListRow, Tooltip (TipCell), Dialog,
  Notice, ToastStack, Panel/PaneFrame, StatusMessage/StatusReadout, TitleBar, ToolRail, Badge, Progress, Spinner;
  tema "ArtCraft" claro e escuro, alto contraste, Compact.
- **Arquivo a criar:** `docs/design/gallery-reference.md`, com a lista de PNGs e o que observar (raio, altura,
  estados hover/pressed/focus/disabled, densidade).
- **Dependências:** 0.1.
- **Pronto quando:** a pasta de PNGs existe e o `.md` lista cada imagem.
- **Riscos:** Rust 1.99.1 exigido pelo `craft-libs` (o DashCraft usa o toolchain da raiz). A compilação da gallery é pesada. Se falhar, documentar em `> Pendência` e usar `docs/components-index.md` + leitura dos stories.

---

## Fase 1 — Pipeline de Tokens, Temas e Ícones

### [ ] Lote 1.1 — Gerador de tokens reproduzível
- **Objetivo:** extrair os tokens resolvidos do Craft para CSS/TS com um script determinístico.
- **Arquivos a criar:**
  - `app/scripts/gen-tokens.mjs`. Lê `../craft-libs/crates/theme/tests/dumps/tokens/artcraft-{light,dark}-{standard,high}-{compact,comfortable}.txt`
    (8 arquivos) e gera:
    - `app/src/lib/craft/tokens/tokens.css`: cabeçalho `/* GERADO por scripts/gen-tokens.mjs — não editar */`,
      atribuição MIT/Apache-2.0 do craft-libs **sem** o nome do tema. Contém os blocos de cor por
      `data-theme` × `data-contrast`, os blocos de dimensão/tipografia/raio/stroke/motion por `data-density`,
      as sombras compostas e o `@media (prefers-reduced-motion)`.
    - `app/src/lib/craft/tokens/tokens.ts`: tipo `TokenName` (união literal de todas as chaves), `cssVar(name)`,
      e objetos numéricos `SIZES.compact/comfortable` para quem precisa do valor em JS (virtualização, Lote 4.14).
    - `app/src/lib/craft/tokens/tokens.manifest.json`: SHA-256 de cada dump lido + versão do script.
  - `app/package.json`: scripts `"gen:tokens": "node scripts/gen-tokens.mjs --write"` e
    `"check:tokens": "node scripts/gen-tokens.mjs"` (modo verificação: falha se a saída mudar, mesmo
    padrão de `gen:ops`/`check:ops`).
- **Regras do script:** a chave `a.b_c.d` vira `--dc-a-b-c-d`; `#rrggbbaa` vira `#rrggbb` quando `aa=ff`, senão
  mantém 8 dígitos (suportado em chrome111/safari16); números de tamanho viram `px`; `999` vira `999px`;
  `typography.*.font` vira família/peso; `motion.*.easing` passa por uma tabela de curvas com comentário
  apontando o arquivo de origem no `craft-libs`; chaves desconhecidas fazem o script falhar (não são
  ignoradas em silêncio).
- **Execução neste lote:** rodar `node app/scripts/gen-tokens.mjs --write` **uma vez** para gerar os arquivos. É geração, não validação.
- **Dependências:** 0.1.
- **Pronto quando:** os 3 arquivos gerados existem e cobrem todos os grupos de B.2; nenhum valor foi digitado à mão.
- **Validado na Fase 6 por:** `npm run check:tokens`.
- **Riscos:** os dumps são artefatos de teste do `craft-libs` e podem mudar de formato. O manifesto com hashes detecta a mudança. Não ler `themes/artcraft.json` diretamente: os seeds ainda passam por rampas e contraste.

### [ ] Lote 1.2 — Camada semântica do app e aliases de transição
- **Objetivo:** ligar o app aos tokens novos de uma vez só, sem quebrar os componentes ainda não migrados.
- **Arquivos a criar:**
  - `app/src/lib/craft/tokens/app.css` (escrito à mão; é a **única** camada, junto com `tokens.css`, onde
    valores literais são permitidos):
    1. **Tokens de layout do Power BI**, derivados dos papéis Craft sempre que houver um equivalente:
       `--dc-layout-titlebar: var(--dc-size-bar-title)`, `--dc-layout-statusbar: var(--dc-size-bar-status)`,
       `--dc-layout-ribbon-tabs: var(--dc-size-bar-tab)`, `--dc-layout-rail: var(--dc-size-rail-width)`,
       `--dc-layout-pagetabs: var(--dc-size-bar-tab)`, `--dc-layout-pane-strip: var(--dc-size-rail-button)`.
       Medidas sem papel Craft ficam como constantes nomeadas com comentário (regra §5.4):
       `--dc-layout-ribbon-body: 92px; /* const: altura do corpo da ribbon estilo Desktop (ícone 32 + 2 linhas de rótulo) */`,
       `--dc-layout-pane-width: 252px; /* const: largura padrão do painel lateral do Desktop */`.
    2. **Overrides do app** (degrau 4 da *customization ladder*), só se você confirmar na Q6: por exemplo
       `--dc-accent-*` com o teal do DashCraft. Ficam num bloco separado e comentado, e precisam passar no
       contraste da Fase 6.
    3. **Aliases legados** (temporários, removidos no Lote 5.1): `--color-text: var(--dc-text-normal)`,
       `--color-text-muted: var(--dc-text-muted)`, `--color-brand: var(--dc-accent-strong)`,
       `--color-chrome: var(--dc-surface-chrome)`, `--color-pane: var(--dc-surface-panel)`,
       `--color-canvas: var(--dc-surface-canvas)`, `--color-hover: var(--dc-state-hover)`,
       `--color-selected: var(--dc-state-selected)`, `--color-danger: var(--dc-status-bad-solid)`,
       `--color-border: var(--dc-line-border)`, `--color-border-accessible: var(--dc-line-control-edge)`,
       `--color-code-bg: var(--dc-surface-sunken)` … (os ≈30 nomes de `app.css`) e
       `--titlebar-height: var(--dc-layout-titlebar)` etc. Cada alias com um comentário `/* legado: remover no Lote 5.1 */`.
  - `app/src/lib/craft/tokens/report.css`: tokens do **conteúdo do relatório** (página branca, slicers,
    controles de drill dentro da página). Não seguem o tema e continuam fixos, com a aparência do Power
    BI, nas variáveis `--dc-report-*`. Os literais deste arquivo são a exceção documentada para o risco A.4-1.
- **Arquivos a alterar:** `app/src/app.css`: remover o bloco `:root { --color-* … }` (substituído pelos
  aliases), importar `tokens.css`, `app.css` (novo) e `report.css`; trocar `font-size: 13px` /
  `line-height` por `var(--dc-type-body-size)` / `var(--dc-type-body-line)`; trocar `color-scheme: light`
  por `color-scheme: light dark` + `[data-theme]`; trocar a cor da scrollbar e o `:focus-visible` por tokens
  (`--dc-line-grip`, `--dc-line-focus`, `--dc-stroke-focus`). Os `@font-face` ficam como estão.
- **Dependências:** 1.1.
- **Pronto quando:** `app.css` não tem mais nenhuma cor nem `px` literal fora dos `@font-face`, e todo nome `--color-*`/`--*-height` usado em `app/src` tem um alias.
- **Riscos:** a troca de paleta afeta **todas** as telas ao mesmo tempo. É esperado. A Fase 6 compara o resultado com a gallery, não com o "before" pixel a pixel. Conferir com `grep -o 'var(--[a-z-]*' -r app/src | sort -u` (leitura, não build) que nenhum nome antigo ficou sem alias.

### [ ] Lote 1.3 — Runtime de tema (light/dark/system, contraste, densidade, movimento)
- **Objetivo:** aplicar e persistir as preferências de aparência com runes.
- **Arquivos a criar:** `app/src/lib/craft/theme.svelte.ts`, com:
  - `appearance = $state({ mode: 'system' | 'light' | 'dark', contrast: 'system' | 'standard' | 'high', density: 'compact' | 'comfortable', motion: 'system' | 'full' | 'reduced' })`;
  - `resolved = $derived(...)` usando `matchMedia('(prefers-color-scheme: dark)')`, `(prefers-contrast: more)`,
    `(forced-colors: active)` e `(prefers-reduced-motion: reduce)`;
  - `$effect` que escreve `data-theme`, `data-contrast`, `data-density` e `data-motion` em `document.documentElement`;
  - persistência em `localStorage` (chave `dashcraft.appearance`), com troca para o mecanismo de configuração do app se a Q7 decidir assim;
  - `getCurrentWindow().setTheme()` do Tauri para alinhar o tema nativo da janela (opcional; não mexe em lógica de negócio).
- **Arquivos a alterar:** `app/src/main.ts`: importar e inicializar antes de montar `App` (evita flash).
  `app/index.html`: atributos iniciais `data-theme="light" data-density="compact"` no `<html>`.
- **Dependências:** 1.2.
- **Pronto quando:** o módulo exporta `appearance`, `resolved` e `setAppearance()`, e `main.ts` o inicializa.
- **Riscos:** o padrão de fábrica é **light + Compact** (apps office-style, §4.5 do framework). O controle na UI (Options → Aparência) entra no Lote 4.3. Não depender de `prefers-contrast` em WebKit antigo: o fallback é `standard`.

### [ ] Lote 1.4 — Pipeline de ícones
- **Objetivo:** usar os ícones do conjunto Craft (Lucide padrão, Phosphor como base), mantendo o catálogo semântico do DashCraft.
- **Arquivos a criar:**
  - `app/scripts/icon-map.json`: para cada chave de `ICONS` em `app/src/lib/icons.ts` (≈130 nomes semânticos),
    o nome Craft por significado (de `craft-libs/crates/ui-contract/icons/icons.toml`) e o conjunto
    (`lucide` | `phosphor`). Ícones sem equivalente (visuais do Power BI: waterfall, treemap, funnel, gauge,
    scatter, ribbon chart…) ficam com `"set": "fluent"` e mantêm o SVG atual.
  - `app/scripts/gen-icons.mjs`: copia os SVGs mapeados de `../craft-libs/.../icons/<set>/` para
    `app/src/assets/icons/craft/<set>/` junto com o `LICENSE` de cada conjunto, e gera
    `app/src/lib/craft/icons.gen.ts` (nome → `{ set, kind: 'stroke' | 'fill', viewBox, body }`).
    Tem modo `--write` e modo de verificação.
  - `app/package.json`: `"gen:icons"` e `"check:icons"`.
- **Arquivos a alterar:**
  - `app/src/lib/icons.ts`: `glyph()` passa a consultar `icons.gen.ts` primeiro e cai para Fluent só para os nomes `"fluent"`.
  - `app/src/components/Icon.svelte`: suporta `kind: 'stroke'` (`fill="none" stroke="currentColor"
    stroke-width` = `--dc-stroke-icon` × lado, com `vector-effect` quando aplicável) e tamanhos por papel
    (`size: 'sm' | 'md' | 'lg' | 'glyph-sm' | 'glyph-md'` → `--dc-size-icon-*`). A prop numérica `size` fica
    temporariamente aceita e é removida no Lote 5.1. O arquivo será movido para `lib/craft/primitives/` no Lote 3.1.
  - `NOTICE` (raiz) e o documento de terceiros que existir (ver Q2): atribuição Lucide (ISC) e Phosphor (MIT).
- **Execução neste lote:** rodar `node app/scripts/gen-icons.mjs --write` uma vez.
- **Dependências:** 1.1.
- **Pronto quando:** cada chave de `ICONS` aparece no `icon-map.json` e os SVGs copiados são byte a byte iguais aos de `craft-libs`.
- **Riscos:** Lucide é traço (stroke) e Fluent é preenchimento. Misturar os dois na mesma barra fica desigual, então preferir Phosphor (fill) nas barras em que sobram ícones Fluent. Os SVGs passam pelo CSP estrito (`{@html}` de assets estáticos), o que não muda nada. Pela política atual do AGENTS.md §10 só Fluent é permitido; isso é atualizado no Lote 2.4 e depende da Q5.

---

## Fase 2 — Governança e Design-Lint

### [ ] Lote 2.1 — Stylelint (CSS e blocos `<style>` do Svelte)
- **Objetivo:** bloquear valores literais de cor, tamanho, raio e tempo fora da camada de tokens.
- **Arquivos a criar/alterar:**
  - `app/package.json` devDependencies: `stylelint`, `postcss-html`, `stylelint-declaration-strict-value`.
    Script: `"lint:css": "stylelint \"src/**/*.{css,svelte}\""`.
  - `app/.stylelintrc.json`:
    ```json
    {
      "customSyntax": "postcss-html",
      "plugins": ["stylelint-declaration-strict-value"],
      "rules": {
        "color-no-hex": true,
        "color-named": "never",
        "function-disallowed-list": ["rgb", "rgba", "hsl", "hsla", "hwb", "lab", "lch", "oklab", "oklch", "color"],
        "unit-disallowed-list": [["px", "pt", "rem", "em", "ms", "s"], {
          "ignoreProperties": { "px": ["/^--dc-const-/"] },
          "ignoreFunctions": ["calc"]
        }],
        "scale-unlimited/declaration-strict-value": [
          ["/color$/", "background", "background-color", "background-image", "border", "/^border-/", "outline", "outline-color",
           "fill", "stroke", "box-shadow", "text-shadow", "/radius$/", "gap", "row-gap", "column-gap",
           "/^padding/", "/^margin/", "font-size", "line-height", "font-weight", "font-family",
           "transition-duration", "animation-duration", "transition-timing-function", "z-index"],
          { "ignoreValues": ["0", "none", "inherit", "initial", "unset", "transparent", "currentColor", "auto", "100%", "50%"],
            "disableFix": true }
        ],
        "declaration-no-important": true
      },
      "overrides": [
        { "files": ["src/lib/craft/tokens/**"], "rules": {
            "color-no-hex": null, "function-disallowed-list": null, "unit-disallowed-list": null,
            "scale-unlimited/declaration-strict-value": null } },
        { "files": ["src/app.css"], "rules": { "unit-disallowed-list": null } }
      ]
    }
    ```
    `calc()` continua permitido, mas o design-lint (2.2) proíbe `calc(` com `px` literal fora dos tokens.
    O override de `src/app.css` existe por causa dos `@font-face`/`unicode-range`; o design-lint cobre o resto desse arquivo.
  - `app/.stylelintignore`: `dist/`, `node_modules/`, `src-tauri/`, `../craft-libs/`, `src/assets/`.
- **Dependências:** 1.2.
- **Pronto quando:** a configuração está escrita e o `package.json` foi atualizado (`npm install` fica para a Fase 6, que roda `npm ci`; o `package-lock.json` é atualizado nesse momento — ver o risco).
- **Riscos:** sem rodar `npm install` agora, o `package-lock.json` fica desatualizado até a Fase 6. Por isso a Fase 6 começa com `npm install` (não `npm ci`) e só depois roda `npm ci` para provar a reprodutibilidade. Componentes `z-index` precisam de tokens `--dc-layer-*` (popup, dialog, toast, tooltip), que devem ser adicionados em `app.css` (camada app) neste lote.

### [ ] Lote 2.2 — `design-lint` do DashCraft (equivalente ao `craft-design-lint`)
- **Objetivo:** cobrir o que o Stylelint não vê (markup Svelte, `style:`, TypeScript, uso de primitivos) com as mesmas regras e o mesmo fluxo de exceções do Craft.
- **Arquivos a criar:**
  - `app/scripts/design-lint.mjs` (Node puro, sem dependência nova). Regras, com IDs no padrão Craft:

    | Regra | O que pega | Onde |
    | --- | --- | --- |
    | `raw-colour/literal` | `#hex`, `rgb(`/`hsl(`/`oklch(`, nomes de cor em atributos `style=`, `style:`, `fill=`, `stroke=` e em strings TS | `src/**/*.{svelte,ts}` fora de `lib/craft/tokens/` |
    | `raw-colour/const` | `const X = '#…'` / objetos de cores em TS (ex.: `lib/daxEditor.ts`) | `src/**/*.ts` |
    | `literal-size/markup` | `style:width="12px"`, `style="padding: 4px"`, `width="16"` em `<svg>` de UI | `.svelte` |
    | `literal-size/calc` | `calc(` com `px` literal fora dos tokens | CSS/`style:` |
    | `literal-size/radius` | `border-radius`/`rx` literal | idem |
    | `style-mutation` | `element.style.setProperty`/`.style.x =` com literal (valores calculados a partir de variáveis passam) | `.svelte`, `.ts` |
    | `primitive/bypass` | `<button>`, `<input>`, `<select>`, `<textarea>`, `<dialog>`, `role="menu"`, `title=` usado como tooltip, `<svg>` de ícone escrito à mão, fora de `src/lib/craft/` | `src/components/**`, `src/App.svelte` |
    | `tooltip/stock` | atributo `title=` em controles interativos (o Craft proíbe o tooltip nativo; usar `Tooltip`) | `.svelte` |
    | `token/unknown` | `var(--dc-…)` que não existe em `tokens.ts`/`app.css` | todos |
    | `token/legacy` | `var(--color-…)` e outras variáveis antigas (vira erro depois do Lote 5.1) | todos |
    | `marker/empty`, `marker/unused`, `marker/invalid` | marcadores sem motivo ou que não suprimem nada | todos |

    - **Marcadores:** `/* design: allow(<regra>, <motivo ≥ 3 caracteres>) */` em CSS/TS e
      `<!-- design: allow(<regra>, <motivo>) -->` em markup, valendo para a linha seguinte. Também há um
      bloco `design: allow-start(...)` / `design: allow-end`, usado só em `report.css` e no conteúdo do relatório.
    - **Constantes de componente** (§5.4 do Craft): `const ROW_HEIGHT_RATIO = 1 /** design: const — linhas da grade = size.control.md */`
      e variáveis CSS locais `--dc-const-*` declaradas na raiz do componente com comentário. São permitidas sem marcador.
    - **Baseline:** `--write-baseline` grava `app/design-lint.baseline.json` (contagem por arquivo × regra);
      `--baseline` falha só se alguma contagem subir; `--deny-unused` torna marcadores inúteis erro; exit 0 limpo, 1 achados, 2 erro de configuração.
  - `app/design-lint.config.json`: `paths`, `ignore` (`../craft-libs/**`, `src/assets/**`, `src/lib/ops.gen.ts`,
    `src/lib/bindings.ts`), `exempt` com `reason` obrigatório (mesmo esquema do `design-lint.toml`). Exemplos:
    `{ "path": "src/lib/craft/tokens", "rules": ["*"], "reason": "camada de tokens" }`,
    `{ "path": "src/lib/craft/gallery", "rules": ["primitive/bypass"], "reason": "galeria mostra primitivos crus" }`.
  - `app/package.json`: `"lint:design": "node scripts/design-lint.mjs --baseline --deny-unused"`,
    `"lint": "npm run lint:css && npm run lint:design"`.
- **Dependências:** 1.1 (lê `tokens.ts` para `token/unknown`).
- **Pronto quando:** o script implementa todas as regras da tabela e o arquivo de configuração existe. A baseline inicial é gerada na Fase 6 (primeira execução) só para medir. O objetivo final é baseline **vazia** (Fase 5).
- **Riscos:** parser de `.svelte` por regex dá falso positivo. Usar o `svelte/compiler` (`parse`), que já é dependência do projeto, para percorrer o AST do markup e do `<style>`.

### [ ] Lote 2.3 — Integração no CI
- **Objetivo:** fazer o CI rodar a governança.
- **Arquivos a alterar:**
  - `.github/workflows/ci.yml`, job `app`: depois de `npm run check`, adicionar `npm run check:tokens`,
    `npm run check:icons` e `npm run lint`.
  - `.github/scripts/ci_scope.py`: incluir `app/.stylelintrc.json`, `app/design-lint.*`, `app/scripts/**` como gatilhos do job `app`.
  - `.github/scripts/test_ci_scope.py`: casos para os novos caminhos e para `craft-libs/` ignorado.
- **Dependências:** 2.1, 2.2.
- **Pronto quando:** o YAML foi atualizado e os casos de teste foram escritos.
- **Riscos:** o job valida o YAML com `actionlint`, que roda na Fase 6 (`actionlint .github/workflows/ci.yml`).

### [ ] Lote 2.4 — Regras no `AGENTS.md` (e espelhos)
- **Objetivo:** documentar as regras para impedir regressões.
- **Arquivos a alterar:**
  - `AGENTS.md` §10: trocar *"Don't style the project like ArtCraft"* por uma regra que permita adotar o
    **sistema de design Craft (MIT/Apache)** sem nome, logo ou tema "ArtCraft". Trocar *"except the
    MIT-licensed Fluent UI System Icons"* por: Lucide (ISC), Phosphor (MIT) copiados de `craft-libs`, e os
    Fluent restantes listados em `app/scripts/icon-map.json`. Depende da Q1 e da Q5.
  - `AGENTS.md` §7, bloco App: acrescentar `npm run check:tokens`, `npm run check:icons`, `npm run lint`.
  - `AGENTS.md`, nova §12 (rascunho abaixo).
  - `.github/copilot-instructions.md`: replicar a §12 em resumo, se o arquivo espelhar o AGENTS.md.
- **Rascunho da §12:**

  ```markdown
  ## 12. Design system (UI)

  O app segue o sistema de design Craft (craft-libs, MIT OR Apache-2.0), portado para CSS + Svelte 5.
  O branding é do DashCraft; nada de nome, logo ou tema "ArtCraft".

  1. **Peça significado, nunca valor.** Telas e features (`app/src/components/**`, `App.svelte`) não
     escrevem cor (hex, rgb, hsl, nome), `px`, raio, sombra, duração nem z-index. Usam tokens
     `var(--dc-…)` e primitivos de `app/src/lib/craft/`.
  2. **Camadas.** tokens (`lib/craft/tokens/`) → behavior (`lib/craft/behavior/`, TS puro, sem CSS) →
     primitives → controls → composites → patterns → telas. Cada camada usa só as de baixo.
  3. **Tokens são gerados.** `tokens.css`/`tokens.ts` saem de `npm run gen:tokens` a partir de
     `craft-libs`; nunca edite à mão. Ajustes do app vão em `lib/craft/tokens/app.css`.
  4. **Medida própria de componente** = constante nomeada (`--dc-const-*` ou `const` com comentário
     `design: const`) derivada de um papel quando precisar seguir a densidade.
  5. **Primitivos obrigatórios.** Nada de `<button>`, `<input>`, `<select>`, `<dialog>`, menu ou tooltip
     cru fora de `lib/craft/`. Falta um primitivo? Crie em `lib/craft/`, com story na galeria.
  6. **Conteúdo do relatório não é UI.** O SVG do `pbi-render` e os controles desenhados dentro da página
     usam `--dc-report-*` (fixos, aparência do Power BI) e não seguem o tema.
  7. **Exceções** só com `design: allow(regra, motivo)`. Marcador vazio ou inútil é erro.
  8. **Portões:** `npm run check:tokens`, `npm run check:icons`, `npm run lint` (Stylelint + design-lint
     com baseline vazia e `--deny-unused`) passam no CI.
  9. **Acessibilidade:** contraste conforme o Craft §5.7.3 (texto 4.5:1, cue não textual 3:1; alto
     contraste 7:1 / 4.5:1), foco visível com `--dc-line-focus` e `--dc-stroke-focus`, e movimento zero
     quando reduzido.
  10. **Light, dark e alto contraste** precisam funcionar em toda tela nova; a galeria (`npm run gallery`)
      mostra os três.
  ```
- **Dependências:** 2.1–2.3.
- **Pronto quando:** as seções foram escritas e §10 e §12 estão consistentes entre si.
- **Riscos:** o `AGENTS.md` tem alterações locais não commitadas (regras 1 e 17 removidas). Edite em cima do estado atual sem reverter nada.

---

## Fase 3 — Biblioteca de Primitivos (`app/src/lib/craft/`)

Estrutura final:

```
app/src/lib/craft/
  tokens/        tokens.css* tokens.ts* tokens.manifest.json* app.css report.css   (* gerados)
  theme.svelte.ts
  icons.gen.ts*
  behavior/      focus-trap.ts roving.ts dismiss.ts menu-keys.ts typeahead.ts popover-position.ts tooltip-timing.ts ids.ts
  primitives/    Surface Text Icon Divider Stack Row Spacer VisuallyHidden FocusRing(css) StateLayer(css)
  controls/      Button IconButton ToggleButton SplitButton Link TextField TextArea NumberField SearchField
                 Select ComboBox Checkbox Radio RadioGroup Switch Slider Badge Kbd Progress Spinner
  composites/    Tooltip Menu MenuItem MenuSeparator MenuBar TabStrip Tab List ListRow TreeRow Disclosure
                 Section FieldRow PropertyRow Notice Toast ToastStack EmptyState
  patterns/      Dialog DialogFooter Popover PaneFrame PaneHeader PaneStrip TitleBar CaptionButton
                 Ribbon RibbonTabs RibbonGroup RibbonButton RibbonGallery Backstage BackstageNav
                 StatusBar StatusItem ViewRail DocumentTabs NotificationBar Splitter Toolbar CodeSurface
                 DataTableHeader DataTableCell
  gallery/       DesignGallery.svelte stories/*.svelte
  index.ts       (barrel)
```

**Contrato comum a todo componente** (equivale ao Craft §6.1 e §7.1):
- props só semânticas: `variant` (`primary | secondary | subtle | danger`), `size` (`sm | md`), `tone`
  (`neutral | good | warn | bad | info`), `disabled`, `selected`/`pressed`, `label`/`aria-*`, e snippets para conteúdo;
- nunca aceitar `class`/`style` arbitrários (exceção: `class` de layout nos patterns, com marcador);
- estados visuais (rest, hover, pressed, selected, selected+hover, focus-visible, disabled; e
  error/warn onde fizer sentido) só por tokens `--dc-state-*`, `--dc-line-focus`, `--dc-text-disabled`;
- teclado e ARIA completos (Tab, Esc cancela, setas em grupos), lógica em `behavior/`, nenhum CSS em `behavior/`;
- uma story por estado em `gallery/stories/`.

### [ ] Lote 3.1 — Fundação: behavior + primitivos base
- **Objetivo:** criar a base de que todo o resto depende.
- **Criar:** `behavior/*.ts` (portando a lógica de `app/src/lib/focus.ts` e `app/src/lib/modal.ts` sem
  alterar o comportamento desses módulos, que continuam exportados até o Lote 5.1); `primitives/Surface.svelte`
  (`level: background | panel | chrome | raised | sunken | canvas`, `elevation: none | popup | floating`,
  `radius: none | control | surface | window | panel`), `Text.svelte` (`role: caption | label | body | body-strong | title | heading | body-large | mono`,
  `shade: normal | muted | faint | disabled`, `tone`), `Icon.svelte` (movido de `components/Icon.svelte`; o caminho
  antigo vira re-export), `Divider`, `Stack`/`Row` (`gap: tight | inline | row | stack | item | section`, `pad: control | regular | dialog | roomy`),
  `VisuallyHidden`, `index.ts`; CSS utilitário `primitives/focus-ring.css` e `primitives/state-layer.css` importados em `app.css`.
- **Alterar:** `app/src/components/Icon.svelte` → `export { default } from '../lib/craft/primitives/Icon.svelte'`.
- **Dependências:** Fase 1, Fase 2.
- **Pronto quando:** todos os arquivos existem, só usam tokens e cada um tem story.
- **Riscos:** o `Icon` é usado em quase todo arquivo. O re-export evita tocar todos agora.

### [ ] Lote 3.2 — Botões (P0)
- **Criar:** `controls/Button.svelte` (`variant`, `size`, `icon?`, `iconEnd?`, `loading`, `type`; altura `--dc-size-button`,
  raio `--dc-radius-button`, primário com `--dc-accent-strong`/`--dc-text-on-strong`), `IconButton` (`icon`, `label` obrigatório → tooltip + aria-label,
  glyph `--dc-size-icon-glyph-*`), `ToggleButton` (`pressed`), `SplitButton` (ação + menu), `Link`.
- **Estados:** rest/hover/pressed/focus/disabled/loading; primary/secondary/subtle/danger.
- **Dependências:** 3.1.
- **Riscos:** o Power BI usa botões retangulares na ribbon. `RibbonButton` (3.8) é outro componente e não herda `--dc-radius-button: full`.

### [ ] Lote 3.3 — Campos (P0)
- **Criar:** `TextField` (`value` com `$bindable`, `placeholder`, `invalid`, `message`, `size`, `leading?` snippet),
  `TextArea`, `NumberField` (`min`, `max`, `step`, `unit?`; sem mudar parsing, só visual + teclado ↑/↓), `SearchField`,
  `FieldRow`/`PropertyRow` (label + controle + ajuda, base para `PropertyField`).
- **Detalhes:** borda inferior `--dc-line-control-edge` (contraste 3:1, que substitui `--color-border-accessible`), fundo `--dc-surface-sunken`, foco `--dc-line-focus`.
- **Dependências:** 3.1.
- **Riscos:** `PropertyField.svelte` e `FiltersPane` têm validação própria. O primitivo só expõe `invalid` e `message`, e a validação continua no chamador.

### [ ] Lote 3.4 — Seleção (P0/P1)
- **Criar:** `Select` (popup list com largura da âncora, typeahead), `ComboBox`, `Checkbox` (inclui indeterminate),
  `Radio`/`RadioGroup` (roving), `Switch`, `Slider` (para o slicer de intervalo da UI, não do relatório), `Badge`, `Kbd`, `Progress`, `Spinner`.
- **Dependências:** 3.1, 3.5 (o popup do `Select` usa `Popover`). Se fizer na ordem numérica, deixe o `Select` com uma `> Pendência` e conclua depois do 3.5, ou faça o 3.5 antes; anote a decisão.
- **Riscos:** `<select>` nativo hoje no `App.svelte` (`.report-pick select`) e em diálogos. A troca muda a interação do teclado: manter as setas e o typeahead.

### [ ] Lote 3.5 — Popups: Popover, Menu, Tooltip (P0)
- **Criar:** `patterns/Popover.svelte` (posicionamento em `behavior/popover-position.ts`, flip/shift, `dismiss` por Esc e clique fora),
  `composites/Menu.svelte` + `MenuItem` (ícone, atalho `Kbd`, submenu, check, disabled; altura `--dc-size-row-menu`,
  item ativo com `--dc-accent-strong`, largura mínima `--dc-size-popup-min`), `MenuSeparator`, `MenuBar`,
  `Tooltip` (atraso de `behavior/tooltip-timing.ts`, superfície `raised`, `--dc-shadow-popup`).
- **Fonte da lógica:** a lógica de teclado de `app/src/components/shell/Menu.svelte` (161 linhas) é portada para `behavior/menu-keys.ts`, sem mudar o comportamento.
- **Dependências:** 3.1.
- **Riscos:** os menus de contexto de `ReportCanvas` e `DataPane` usam coordenadas `x`/`y`. A API nova precisa aceitar `anchor: { x, y } | HTMLElement`.

### [ ] Lote 3.6 — Abas, listas e árvore (P1)
- **Criar:** `TabStrip`/`Tab` (abas da ribbon, de páginas e de diálogos; seleção com `--dc-accent-border`), `List`/`ListRow`
  (seleção simples/múltipla, roving, `--dc-size-row-text` para leitura e `--dc-size-control-md` para listas de escolha),
  `TreeRow` (indentação por `--dc-space-gap-item`, chevron, ícone, ações em hover; base do Data pane), `Disclosure`, `Section`, `EmptyState` (substitui `.empty-hint`).
- **Dependências:** 3.1, 3.2.
- **Riscos:** o DataPane tem drag-and-drop de campos para visuais. `TreeRow` precisa repassar `draggable` e os eventos sem interceptá-los.

### [ ] Lote 3.7 — Diálogo, notificações e feedback (P0)
- **Criar:** `patterns/Dialog.svelte` (scrim `--dc-surface-scrim`, superfície `raised`, `--dc-radius-window`,
  `--dc-shadow-floating`, larguras `--dc-size-dialog-least` / `--dc-size-dialog-wrap`, título arrastável opcional,
  focus trap, Esc, `DialogFooter` com botões `--dc-size-dialog-button`), `Notice` (inline, `tone`), `Toast` + `ToastStack`,
  `NotificationBar` (a barra amarela do Desktop vira `tone="warn"` com `--dc-status-warn-*`).
- **Fonte:** API e comportamento de `app/src/components/Modal.svelte` + `app/src/lib/modal.ts`; `Toasts.svelte`.
- **Dependências:** 3.1, 3.2, 3.5.
- **Riscos:** `Modal.svelte` é usado por 9 diálogos. Manter `Modal.svelte` como wrapper fino sobre `Dialog` até o Lote 4.2 terminar.

### [ ] Lote 3.8 — Patterns do shell estilo Power BI (P0)
- **Criar:**
  - `TitleBar` + `CaptionButton` (altura `--dc-layout-titlebar`; fechar com `--dc-caption-close-hover`; região de arrasto do Tauri preservada via `data-tauri-drag-region`);
  - `Ribbon`, `RibbonTabs`, `RibbonGroup` (rótulo do grupo em `caption`, divisor), `RibbonButton` (`layout: large | small | icon`; large = ícone `lg` sobre 2 linhas; small = ícone `md` + rótulo; dropdown/split), `RibbonGallery`;
  - `Backstage` + `BackstageNav`;
  - `ViewRail` (= ToolRail Craft: `--dc-size-rail-width`, botão `--dc-size-rail-button`, indicador de seleção);
  - `PaneFrame`, `PaneHeader` (`--dc-size-panel-header`), `PaneStrip` (recolhido);
  - `StatusBar` + `StatusItem` (`--dc-layout-statusbar`, `caption`/`label`);
  - `DocumentTabs` (abas de página), `Splitter`, `Toolbar`.
- **Separação:** os modelos de dados continuam em `app/src/lib/ribbon.ts` e `app/src/lib/shell.ts`. Os patterns só recebem `items` e callbacks.
- **Dependências:** 3.2, 3.5, 3.6.
- **Riscos:** `lib/shell.ts` documenta "Large: 32px icon over a two-line label" e tem constantes. O tamanho passa a ser papel (`lg`); verifique quem lê essas constantes em JS antes de removê-las (só leitura, sem build).

### [ ] Lote 3.9 — Superfícies de dados e código (P1)
- **Criar:** `CodeSurface` (fundo `--dc-surface-sunken`, fonte `--dc-font-mono`/`--dc-type-mono-*`, gutter,
  seleção `--dc-state-text-selection`, match `--dc-state-match`), `DataTableHeader`/`DataTableCell` (só visual:
  cabeçalho, zebra `--dc-state-stripe`, seleção, número alinhado; altura exposta como token **e** em `SIZES` do `tokens.ts`).
- **Tokens de sintaxe:** acrescentar em `app.css` o grupo `--dc-code-keyword`, `-function`, `-string`, `-number`,
  `-comment`, `-variable`, `-measure` …, com valores **light** e **dark** derivados das rampas de `data.*`/`status.*`
  ou como constantes documentadas que atendam 4.5:1 sobre `--dc-surface-sunken` em cada modo.
- **Dependências:** 3.1.
- **Riscos:** o teste de contraste de `daxEditor.test.ts` precisa ser adaptado (Lote 4.12).

### [ ] Lote 3.10 — Galeria do DashCraft
- **Objetivo:** gabarito local equivalente ao `craft-ui-gallery`.
- **Criar:** `app/gallery.html` + `app/src/gallery.ts` (entrada extra do Vite, só dev), `lib/craft/gallery/DesignGallery.svelte`
  (seletores de tema, contraste, densidade e movimento; grade de stories), `lib/craft/gallery/stories/*.svelte` (um por componente, todos os estados).
- **Alterar:** `app/vite.config.ts`: `build.rolldownOptions.input` mantém só `index.html` no build de produção;
  a galeria é servida em `vite dev` (`/gallery.html`). `app/package.json`: `"gallery": "vite --open /gallery.html"`.
- **Dependências:** 3.1–3.9.
- **Pronto quando:** toda a árvore de `lib/craft/` aparece na galeria e nenhuma story importa `lib/backend.ts`.
- **Riscos:** a galeria não pode entrar no bundle do Tauri (CSP e tamanho). Confirmar no Lote 6.2 que o `dist/` não contém `gallery`.

---

## Fase 4 — Migração em Lotes (tela a tela)

**Regra de cada lote:** trocar elementos crus por primitivos, trocar cada literal por token ou constante
nomeada, trocar `--color-*` por `--dc-*`, remover CSS morto do componente e manter props, eventos e lógica
idênticos. O critério "Pronto quando" de todos os lotes inclui: **zero** `#hex`, `rgb(`, `px` literal e `var(--color-`
nos arquivos do lote, salvo trechos com `design: allow` justificado. Essa verificação é feita por leitura
do diff, não por comando.

### [ ] Lote 4.1 — Diálogos simples
- **Arquivos:** `components/Modal.svelte` (vira wrapper de `Dialog`), `components/RecoveryDialog.svelte`, `components/RelationshipsDialog.svelte`, `views/PeopleDialog.svelte`, `components/CsvDialog.svelte`, `components/PowerQueryDialog.svelte`.
- **Dependências:** 3.7, 3.2, 3.3.
- **Riscos:** `RelationshipsDialog` tem `color: #fff` em botões de destaque, que passam a ser `Button variant="primary"`. A `RecoveryDialog` aparece na inicialização, então o tema já precisa estar aplicado (Lote 1.3).

### [ ] Lote 4.2 — Diálogos complexos
- **Arquivos:** `components/CompareDialog.svelte`, `components/ViewAsDialog.svelte`, `ai/ConsentDialog.svelte`, `ai/OptionsDialog.svelte`, `ai/SuggestMeasureDialog.svelte`.
- **Dependências:** 4.1, 3.4, 3.6, 3.9.
- **Riscos:** `CompareDialog` mostra diffs (`lib/lineDiff.ts`); as cores de inserção e remoção vão para `--dc-status-good-bg` e `--dc-status-bad-bg`. `ConsentDialog` é regra de privacidade (regra 5): não mexer em texto nem fluxo.

### [ ] Lote 4.3 — Páginas de opções (+ controle de aparência)
- **Arquivos:** `components/AutoRecoveryOptionsPage.svelte`, `ai/AiOptionsPage.svelte` (799 linhas), e a nova página
  `components/AppearanceOptionsPage.svelte` (modo, contraste, densidade, movimento, ligada a `theme.svelte.ts`), registrada no `OptionsDialog`.
- **Dependências:** 4.2, 1.3.
- **Riscos:** a nova página é a única adição funcional do plano, e é puramente de apresentação. Confirmar na Q7 onde a preferência é guardada.

### [ ] Lote 4.4 — Overlays e feedback
- **Arquivos:** `components/Toasts.svelte` (→ `ToastStack`), `components/DropOverlay.svelte`, `components/shell/Menu.svelte` (vira re-export de `lib/craft/composites/Menu`; só os imports dos chamadores `shell/Ribbon.svelte`, `panes/DataPane.svelte` e `views/ReportCanvas.svelte` mudam, se a API mudar).
- **Dependências:** 3.5, 3.7.
- **Riscos:** foco do menu de contexto ao fechar: devolver o foco à origem (testado pelo `editing-a11y.mjs` na Fase 6).

### [ ] Lote 4.5 — Barra de título, status bar e view rail
- **Arquivos:** `components/shell/TitleBar.svelte`, `components/shell/StatusBar.svelte`, `components/shell/ViewRail.svelte`.
- **Dependências:** 3.8.
- **Riscos:** `TitleBar` controla a janela do Tauri (arrastar, maximizar, fechar). Preservar `data-tauri-drag-region` e os handlers.

### [ ] Lote 4.6 — Ribbon
- **Arquivos:** `components/shell/Ribbon.svelte` (611 linhas, 90 px, 8 hex), `lib/ribbon.ts` (só se houver tamanhos/cores; a lógica não muda), `lib/shell.ts` (constantes de tamanho → papéis).
- **Dependências:** 3.8, 4.4.
- **Riscos:** a galeria de temas mostra cores **do relatório** (`c.theme?.background`, `colors`). São dados: usar `<!-- design: allow(raw-colour/literal, cores do tema do relatório) -->` e trocar os fallbacks cinza por `--dc-report-*`. A sombra do dropdown (`rgb(0 0 0 / 0.14)`) vira `--dc-shadow-popup`.

### [ ] Lote 4.7 — Backstage, barra de fórmulas e abas de página
- **Arquivos:** `components/shell/Backstage.svelte`, `components/shell/FormulaBar.svelte`, `components/shell/PageTabs.svelte`.
- **Dependências:** 3.8, 3.3.
- **Riscos:** `FormulaBar` embute o `DaxEditor`. Só o contêiner migra aqui; o editor fica para o 4.12.

### [ ] Lote 4.8 — Painéis: moldura + Filtros, Bookmarks, Seleção
- **Arquivos:** `components/shell/Pane.svelte` (→ `PaneFrame`/`PaneHeader`/`PaneStrip`), `panes/FiltersPane.svelte`, `panes/BookmarksPane.svelte`, `panes/SelectionPane.svelte`.
- **Dependências:** 3.6, 3.8, 3.3, 3.4.
- **Riscos:** os painéis recolhidos usam `--pane-strip-width`; o alias leva a `--dc-layout-pane-strip`. Larguras redimensionáveis, se houver, continuam calculadas em JS (`style:width` com variável é permitido).

### [ ] Lote 4.9 — Painéis Data e Visualizations
- **Arquivos:** `panes/DataPane.svelte` (464 linhas, 2 hex), `panes/VisualizationsPane.svelte` (484 linhas, 94 px, maior foco de px), `lib/visuals.ts` (só se tiver tamanhos).
- **Dependências:** 4.8, 3.6.
- **Riscos:** drag-and-drop de campos para os *wells*. A cor de borda de drop (`#9fd4c7`) vira `--dc-accent-border` ou `--dc-overlay-line`. A grade de ícones de visuais usa ícones Fluent específicos do Power BI (mapeados como `fluent` no 1.4).

### [ ] Lote 4.10 — Propriedades, diagnósticos e refresh
- **Arquivos:** `components/PropertiesPane.svelte`, `components/PropertyField.svelte`, `components/DiagnosticsPanel.svelte`, `components/RefreshPanel.svelte`.
- **Dependências:** 3.3, 3.6, 3.7.
- **Riscos:** `RefreshPanel` tem animação com `prefers-reduced-motion`. Usar `--dc-motion-*` e respeitar `data-motion`.

### [ ] Lote 4.11 — AI e Markdown
- **Arquivos:** `ai/ExplainPane.svelte`, `ai/Markdown.svelte`, `components/CodeView.svelte`.
- **Dependências:** 3.9, 3.7.
- **Riscos:** `Markdown.svelte` renderiza HTML sanitizado (`lib/markdown.ts`). Estilizar por `:global` dentro do componente, só com tokens, sem tocar no sanitizador.

### [ ] Lote 4.12 — Editor DAX
- **Arquivos:** `components/DaxEditor.svelte` (939 linhas; IntelliSense, squiggles, seleção), `lib/daxEditor.ts` (as cores de sintaxe deixam de ser hex: o objeto passa a guardar **nomes de token** `--dc-code-*`, e `CODE_BACKGROUND` passa a ser o nome do token), `tests/daxEditor.test.ts` (o teste de contraste lê os valores light e dark de `tokens.ts`/`app.css` e verifica 4.5:1 nos dois modos e 7:1 no alto contraste).
- **Dependências:** 3.9, 3.5.
- **Riscos:** é o lote mais sensível de lógica. Só a origem das cores muda; tokenização, posições e popups ficam como estão. O `text-decoration: underline wavy #8a5a00` vira `--dc-status-warn-solid`. A seleção `rgba(17,120,101,.25)` vira `--dc-state-text-selection`.

### [ ] Lote 4.13 — Views de consulta e código
- **Arquivos:** `views/DaxQueryView.svelte`, `views/MeasuresPanel.svelte`, `views/QueriesView.svelte`, `views/TmdlView.svelte`.
- **Dependências:** 4.12, 3.6, 3.9.
- **Riscos:** `DaxQueryView` tem grade de resultados (`#fafafa`) e reaproveita o visual do 3.9/4.14. Se depender do `DataGrid`, faça este lote depois do 4.14 e anote isso.

### [ ] Lote 4.14 — Grade virtualizada e Table view
- **Arquivos:** `views/DataGrid.svelte`, `views/TableView.svelte`, `views/ColumnStatsPanel.svelte`.
- **Dependências:** 3.9.
- **Como tratar a virtualização:** `ROW_HEIGHT` e `HEADER_HEIGHT` deixam de ser literais e passam a vir de
  `SIZES[densidade]` (`tokens.ts`, gerado), lidos de `appearance.density` via `$derived`. O CSS usa a mesma
  fonte (`--dc-size-control-md`). Os `style:height={\`${ROW_HEIGHT}px\`}`/`translateY` continuam (são valores
  calculados, permitidos pelo lint).
- **Riscos:** se a altura JS e a CSS divergirem, a rolagem "salta". Ao trocar a densidade, `scrollTop` precisa ser
  recalculado (verificado na Fase 6, roteiro `S07`). O `color: #fff` do cabeçalho selecionado vira `--dc-text-on-strong`.
  A zebra `rgb(0 0 0 / 0.025)` vira `--dc-state-stripe`.

### [ ] Lote 4.15 — Model view (diagrama)
- **Arquivos:** `views/ModelView.svelte`.
- **Dependências:** 3.1, 3.8.
- **Riscos:** o grid pontilhado `radial-gradient(#d6d6d6 1px, …)` vira `--dc-overlay-grid` + `--dc-const-grid-dot` (constante documentada). Os `stroke`/`fill` do SVG passam para `currentColor` e tokens via CSS (`--dc-line-mark`, `--dc-surface-raised`). As sombras de cartão viram `--dc-shadow-popup`. O realce de relação `rgb(17 120 101 / .25)` vira `--dc-accent-soft`. As posições inline (x/y de tabelas) continuam calculadas.

### [ ] Lote 4.16 — Report view e chrome do canvas
- **Arquivos:** `views/ReportView.svelte`, `views/ReportCanvas.svelte` (1 564 linhas, 35 hex, 49 `style:`).
- **Divisão obrigatória dentro do `ReportCanvas`:**
  - **Chrome de edição (migra):** `.selected-outline`, `.handle`/`.tl/.tr/.bl/.br` (`--dc-overlay-handle-fill`, `--dc-overlay-handle-stroke`), `.focus-target`, `.drill-header`/`.drill-button`, `.back-to-report`, `.progress`, `.shimmer`, `.failure`, `.wire`, `.tooltip` de diagnóstico, menu de contexto.
  - **Conteúdo do relatório (não migra visualmente):** `.page` (fundo branco), slicer search/range/relative boxes, `.apply-slicer`, `.eraser` e tooltips de dados do visual. Trocar os literais por `--dc-report-*` (Lote 1.2) dentro de um bloco `design: allow-start(raw-colour, conteúdo do relatório — aparência do Power BI)`.
- **Dependências:** 4.4, 1.2 (`report.css`).
- **Riscos:** o SSIM dourado do `pbi-render` não é afetado (o SVG vem do Rust), mas os controles HTML sobre a página precisam continuar idênticos. Comparar `S02`/`S03` com o `before` **nessas regiões**. O `sanitizeSvg` de `lib/canvas.ts` não é tocado.

### [ ] Lote 4.17 — Shell raiz (`App.svelte`) e CSS global
- **Arquivos:** `app/src/App.svelte` (barra de notificação → `NotificationBar`; `.bar-action`/`.bar-close` → `Button`/`IconButton`;
  `.slideshow` → `Toolbar`; `.report-pick select` → `Select`; `.welcome-card` → `Surface` + `Button`; `.busy-card`/`.spinner` → `Surface` + `Spinner`;
  `background: var(--color-surface, #fff)` → `--dc-surface-raised`), `app/src/app.css` (remover `.pane-title`, `.muted`, `.empty-hint` quando não houver mais usos, porque foram substituídos por `Text`/`EmptyState`).
- **Dependências:** todos os lotes 4.x anteriores.
- **Riscos:** `App.svelte` concentra o estado global. Mexa só nos trechos de markup e `<style>` listados, nunca no `<script>`, exceto imports.

---

## Fase 5 — Limpeza Final (sem build; a validação é a Fase 6)

### [ ] Lote 5.1 — Remover legado
- **Objetivo:** não deixar dívida de transição.
- **Ações:**
  - Apagar o bloco de aliases legados de `lib/craft/tokens/app.css` e trocar qualquer `var(--color-…)` restante (busca por leitura em `app/src`).
  - Remover `components/Icon.svelte`, `components/Modal.svelte`, `components/shell/Menu.svelte` e `components/shell/Pane.svelte` se forem só re-exports, ajustando os imports.
  - `lib/modal.ts` e `lib/focus.ts`: remover se tudo usar `lib/craft/behavior/`. Os testes `tests/focus.test.ts` passam a importar de `behavior/` (atualizar o `package.json` `test`, se o caminho mudar).
  - `Icon`: remover a prop numérica `size`.
  - `app/src/assets/icons/`: apagar os SVGs Fluent que não aparecem mais no `icon-map.json` como `fluent` (a remoção de arquivos no computador do usuário pede permissão de exclusão).
  - Promover `token/legacy` a erro no `design-lint.config.json`.
- **Dependências:** Fase 4 completa.

### [ ] Lote 5.2 — Baseline zerada e documentação
- **Ações:** apagar `app/design-lint.baseline.json` (ou deixá-lo `{}`) e remover a flag `--baseline` do script `lint:design`;
  atualizar `app/docs/desktop-ui-reference.md` (nota sobre aparência e temas), `README.md`/`app/README.md`
  (seção "Aparência" e `npm run gallery`), `CHANGELOG.md` (entrada "UI: sistema de design Craft — light/dark/alto contraste, densidade"),
  `NOTICE` (atribuições finais) e conferir de novo o `AGENTS.md` §10/§12.
- **Dependências:** 5.1.

---

## Fase 6 — Validação Final Consolidada (única etapa com build e testes)

> Rode só depois que **todos** os lotes 0.1–5.2 estiverem `[x]`. Siga os passos em ordem. Para cada
> falha, identifique o lote de origem pelo arquivo (e pelo commit do lote, se houver), corrija, marque
> `> Correção (Fase 6): …` sob o lote e **recomece o passo que falhou**. Repita até tudo passar.

### [ ] Lote 6.1 — Dependências e geradores
```bash
cd app
npm install                     # atualiza o package-lock.json com stylelint e cia (Lote 2.1)
npm ci                          # prova que o lockfile é reprodutível
npm run check:tokens            # tokens.css/ts em dia com ../craft-libs
npm run check:icons             # ícones copiados = craft-libs, byte a byte
npm run check:ops               # sem regressão no gerador existente
```

### [ ] Lote 6.2 — Typecheck, testes, lint e build do frontend
```bash
cd app
npm run check                   # svelte-check + tsc -p tsconfig.node.json + node --test (7 testes, daxEditor com light/dark/HC)
npm run lint:css                # Stylelint: 0 erros
node scripts/design-lint.mjs --deny-unused     # 0 achados, sem baseline
npm run build                   # app/dist; depois conferir: ls dist | grep -i gallery  → vazio
```

### [ ] Lote 6.3 — App Tauri e CI
```bash
cargo clippy -p dashcraft-app --all-targets -- -D warnings
cargo test -p dashcraft-app
(cd app && npx tauri build --debug --no-bundle)
cargo metadata --no-deps --format-version 1 | grep -c craft-libs   # → 0
git status --porcelain | grep craft-libs                             # → vazio
actionlint .github/workflows/ci.yml .github/workflows/screen-reader.yml
python3 -B -m unittest discover -s .github/scripts -p 'test_*.py'
```

### [ ] Lote 6.4 — Verificação visual e acessibilidade
- **Capturas "after":** `node scripts/app-checks/visual.mjs after` (Windows) ou o procedimento manual de `docs/design/visual-check.md` (macOS), para `S01`–`S21`, em **light, dark e alto contraste**, Compact.
- **Comparações:**
  1. `before` × `after`: o layout é o mesmo (posição de ribbon, rail, painéis, barra de fórmulas, canvas e status bar). Mudam só cor, raio, tipografia e ícones. **O conteúdo do relatório (`S02`/`S03`) é visualmente idêntico.**
  2. `after` × `target/tmp/design/craft-gallery/*.png`: altura de controles, raios, estados hover/pressed/focus/disabled e densidade batem com o gabarito Craft.
  3. Galeria local (`npm run gallery`): cada story em light/dark/HC/Compact/Comfortable, com reduced motion ligado e desligado.
- **Acessibilidade (Windows):** `node scripts/app-checks/a11y.mjs`, `node scripts/app-checks/editing-a11y.mjs`, `node scripts/app-checks/editing-smoke.mjs` (com o binário do 6.3). Contraste conforme o Craft §5.7.3 nos três temas.
- **Comportamento:** roteiro `S07` com troca de densidade durante a rolagem da grade; `S15` com IntelliSense; menus de contexto devolvendo foco; Esc fecha diálogos e popovers.

### [ ] Lote 6.5 — Checklist final de aceite
- [ ] Zero `#hex`/`rgb(`/`px` literal fora de `lib/craft/tokens/` e de trechos `design: allow` justificados (design-lint limpo).
- [ ] Nenhum `var(--color-…)` no código.
- [ ] Nenhuma ocorrência de "ArtCraft" no app ou no bundle: `grep -ri artcraft app/src app/dist` vazio (aceito só em comentários de atribuição que citam o repositório `storytold/craft-libs`, sem o nome do tema).
- [ ] Light, dark, alto contraste e as duas densidades funcionando em todas as telas.
- [ ] Layout do Power BI preservado (comparação 6.4-1).
- [ ] Todos os gates do CI (`ci.yml`, job `app`) verdes nas três plataformas.
- [ ] `AGENTS.md` §10/§12 e `NOTICE` atualizados.

---

## Perguntas abertas (ambiguidades críticas)

1. **Q1 — Política do AGENTS.md.** O §10 diz "Don't style the project like ArtCraft", e o diff local não commitado removeu a regra 1 (clean-room / ArtCraft só leitura). Confirma que a política mudou e que o §10 pode ser reescrito como no Lote 2.4?
2. **Q2 — Licença e atribuição.** `LICENSE-brand.txt` não existe em `craft-libs` (a licença é MIT OR Apache-2.0). No working tree, `LICENSE-MIT`, `LICENSE-APACHE` e `THIRD_PARTY_NOTICES.md` aparecem como **deletados**. Isso é intencional? Onde entram as atribuições (só `NOTICE`)?
3. **Q3 — Densidade padrão.** Compact (recomendado: chrome denso como o Desktop, corpo 12 px) ou Comfortable (corpo 13 px, igual ao atual)?
4. **Q4 — Fonte da UI.** Manter Segoe UI/Selawik (regra 13, recomendado) ou adotar Inter do Craft só no chrome? Carlito continua no canvas em qualquer caso.
5. **Q5 — Ícones.** Trocar para Lucide/Phosphor (padrão Craft) mantendo Fluent só nos visuais do Power BI, ou manter Fluent em tudo e migrar só tokens e primitivos?
6. **Q6 — Cor de acento.** Usar o azul de acento do tema Craft ou manter o teal do DashCraft (`#117865`) como override do app (degrau 4 da customization ladder)? E o amarelo de produto (`#f2c811`) continua?
7. **Q7 — Persistência da aparência.** `localStorage` do webview basta, ou a preferência deve ir para a configuração do app (backend/IPC)? A segunda opção exige um comando novo no registry (regra 8).
8. **Q8 — Verificação visual em macOS.** A automação CDP é só Windows. A comparação de telas em macOS fica manual, ou você roda a Fase 6 numa máquina Windows?
9. **Q9 — Conteúdo do relatório.** Confirma que a página do relatório e os controles desenhados sobre ela (slicers, apply, eraser) mantêm a aparência do Power BI e ficam fora do tema?
10. **Q10 — Commits por lote.** O agente pode fazer um commit por lote (facilita isolar falhas na Fase 6), ou tudo fica no working tree até o fim?
