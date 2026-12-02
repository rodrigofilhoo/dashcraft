# Gabarito de referência da gallery Craft

Referência dos componentes mínimos do sistema de design Craft (`craft-libs`), baseada em `craft-libs/docs/components-index.md` e nos dumps de tokens resolvidos em `craft-libs/crates/theme/tests/dumps/tokens/`.

## Status dos PNGs de referência (`target/tmp/design/craft-gallery/`)

- **Tentativa executada (2026-12-02):** `cargo run --manifest-path craft-libs/Cargo.toml --locked -p story-render -- --only ... --out target/tmp/design/craft-gallery/light-compact`
- **Resultado:** falhou na resolução de dependência Git (`https://github.com/storytold/egui.git`), pois o ambiente é offline e o repositório Git não está em cache local.
- **Fallback adotado:** especificação extraída de `craft-libs/docs/components-index.md`, dos módulos fonte em `craft-libs/crates/ui-*` e dos dumps de tokens resolvidos (`artcraft-{light,dark}-{standard,high}-{compact,comfortable}.txt`).
- **Comando para gerar os PNGs quando houver rede / cache:**
  ```sh
  PATH="$HOME/.rustup/toolchains/1.99.1-aarch64-apple-darwin/bin:$PATH" \
  CARGO_TARGET_DIR="$PWD/target/tmp/craft-gallery-build" \
  cargo run --manifest-path craft-libs/Cargo.toml --locked -p story-render -- \
    --only Button,IconButton,ToggleButton,SplitButton,TextField,NumberField,Select,ComboBox,Checkbox,Radio,Switch,Tab,TabStrip,Menu,MenuItem,MenuBar,List,ListRow,TipCell,Dialog,Notice,ToastStack,PaneFrame,StatusMessage,StatusReadout,TitleBar,ToolRail,Badge,Progress,Spinner \
    --mode light --density compact --contrast standard \
    --out target/tmp/design/craft-gallery/light-compact
  ```
  *(Repetir com `--mode dark`, `--contrast high` e `--density comfortable` conforme necessário.)*

## Escala de referência (Compact vs Comfortable)

| Papel | Compact (padrão Craft) | Comfortable |
| --- | --- | --- |
| `size.button` / `size.control.md` | `24px` | `30px` |
| `size.control.sm` | `20px` | `24px` |
| `shape.radius.control` | `3px` | `6px` |
| `shape.radius.surface` | `4px` | `8px` |
| `shape.radius.window` | `6px` | `12px` |
| `shape.radius.button` / `pill` | `999px` | `999px` |
| `size.icon.sm` / `md` / `lg` | `12px` / `16px` / `20px` | `14px` / `18px` / `22px` |
| `size.icon.glyph_sm` / `glyph_md` | `10px` / `12px` | `12px` / `14px` |
| `size.bar.title` | `32px` | `38px` |
| `size.bar.tab` / `size.bar.status` | `26px` / `24px` | `30px` / `30px` |
| `size.panel_header` | `28px` | `34px` |
| `size.rail.width` / `button` | `40px` / `30px` | `50px` / `36px` |
| `size.row.text` / `size.row.menu` | `18px` / `24px` | `21px` / `30px` |
| `typography.body` | `12px` / `16px` | `13px` / `18px` |
| `typography.label` | `11.5px` / `16px` | `12.5px` / `18px` |
| `typography.caption` | `10.5px` / `14px` | `11.5px` / `16px` |

## Componentes mínimos e o que observar

| Componente | Módulo de referência (`craft-libs`) | Raio / Altura (Compact) | Estados e observações |
| --- | --- | --- | --- |
| `Button` | `craft_ui_widgets::buttons::button` | Raio `shape.radius.button` (`999px` pill); altura `size.button` (`24px`) / `sm` (`20px`) | Variantes primary (`accent.strong` + `text.on_strong`), secondary (`surface.control` + `line.control_edge`), subtle, danger (`status.bad.solid`); rest, hover (`state.hover` / `accent.strong_hover`), pressed, focus (`line.focus` `2px`), disabled (`state.disabled_fill` + `text.disabled`). |
| `IconButton` | `craft_ui_widgets::buttons::icon_button` | Botão quadrado; glyph `size.icon.glyph_sm` (`10px`) ou `glyph_md` (`12px`) | `aria-label` obrigatório + `Tooltip` Craft (sem `title=` nativo). |
| `ToggleButton` | `craft_ui_widgets::buttons::toggle_button` | Mesmas medidas de `Button` | Aparência secondary quando desligado; quando ativo (`aria-pressed="true"`), assume preenchimento/borda de acento e estado pressionado. |
| `SplitButton` | `craft_ui_widgets::buttons::split_button` | Altura `size.button` (`24px`), raio `shape.radius.button` | Ação principal separada da seta de menu por divisor sutil; seta abre `Menu`. |
| `TextField` | `craft_ui_widgets::text::text_field` | Altura `size.control.md` (`24px`), raio `shape.radius.control` (`3px`) | Fundo `surface.sunken`, borda `line.control_edge` (3:1), foco `line.focus`, erro `status.bad.border`/`fg`, seleção `state.text_selection`. |
| `NumberField` | `craft_ui_widgets::text::number` | Altura `size.control.md` (`24px`), raio `shape.radius.control` (`3px`) | Números tabulares; setas ↑/↓ incrementam por `step`; borda e estados idênticos ao `TextField`. |
| `Select` | `craft_ui_widgets::pickers::select` | Altura `size.control.md` (`24px`), raio `shape.radius.control` | Caixa fechada com texto elidido + chevron; abre `Popover`/`PopupList` com largura mínima da âncora e navegação por setas/typeahead. |
| `ComboBox` | `craft_ui_widgets::pickers::combo_box` | Altura `size.control.md` (`24px`), raio `shape.radius.control` | Campo editável + gatilho de lista popup; foco unificado no wrapper. |
| `Checkbox` | `craft_ui_widgets::choice::check` | Raio `shape.radius.sm` (`2px`), gap `space.gap.inline` (`4px`) | Estados unchecked, checked, mixed/indeterminate, hover, focus-visible, disabled. |
| `Radio` / `RadioGroup` | `craft_ui_widgets::choice::radio` | Knob redondo (`shape.knob = round`) | Um único Tab stop no grupo; setas movem seleção e foco (roving focus). |
| `Switch` | `craft_ui_widgets::choice::switch` | Pill (`shape.radius.pill`) com knob redondo | Estados off, on (`accent.strong`), mixed, disabled; transição respeita `motion.hover` e `reduced`. |
| `Tab` / `TabStrip` | `craft_ui_widgets::tabs::{tab,strip}` | Altura `size.bar.tab` (`26px`) | Um Tab stop na faixa; indicador ativo em `accent.border`; setas movem entre abas. |
| `Menu` / `MenuItem` / `MenuBar` | `craft_ui_widgets::menu::{popup,item,bar}` | Linha `size.row.menu` (`24px`), popup `size.popup_min` (`192px`), raio `shape.radius.surface` (`4px`), `elevation.popup` | Item ativo destacado com `accent.strong` / `state.hover`; ícone + rótulo + `Kbd` opcional; separador `line.divider`; setas e `Esc`. |
| `List` / `ListRow` | `craft_ui_widgets::list::{view,row}` | Linha `size.row.text` (`18px`) para leitura ou `size.control.md` (`24px`) para seleção | Seleção simples/múltipla (`state.selected`, `state.selected_hover`), roving focus, typeahead. |
| `Tooltip` (`TipText`) | `craft_ui_contract::contract::tooltip` | Superfície `surface.raised`, raio `shape.radius.surface`, sombra `elevation.popup` | Substitui todo `title=` nativo em controles interativos; delay em `behavior/tooltip-timing.ts`. |
| `Dialog` | `craft_ui_panels::dialog::modal` | Raio `shape.radius.window` (`6px`), largura min `size.dialog.least` (`380px`) / `wrap` (`440px`), `elevation.floating`, scrim `surface.scrim` | Focus trap, `Esc` fecha, botões de rodapé com `size.dialog.button` (`84px`) e `size.dialog.button_height` (`24px`). |
| `Notice` | `craft_ui_widgets::notices::notice` | Raio `shape.radius.surface` (`4px`), pad `space.pad.regular` (`8px`) | Tons `good`, `warn`, `bad`, `info` usando `status.<tone>.{bg,border,fg}`. |
| `ToastStack` | `craft_ui_widgets::notices::toasts` | Superfície `surface.raised`, raio `shape.radius.surface`, `elevation.popup` | Pilha posicionada sobre `z-index` de toast, respeitando `motion.open` e `reduced`. |
| `PaneFrame` | `craft_ui_patterns::patterns::dock::panes` | Cabeçalho `size.panel_header` (`28px`), raio `shape.radius.panel` (`0px`) | Superfície `surface.panel`, borda `line.border`, corpo rolável com scrollbar discreta (`line.grip`). |
| `StatusMessage` / `StatusReadout` | `craft_ui_widgets::bars::{status,status_readout}` | Barra `size.bar.status` (`24px`) | Tipografia `caption` (`10.5px`) / `label` (`11.5px`) em `surface.chrome`. |
| `TitleBar` | `craft_ui_shell::shell::title_bar::bar` | Altura `size.bar.title` (`32px`) | Superfície `surface.chrome`, botões de janela com `caption.close_hover` (`#c42b1c`), `data-tauri-drag-region` preservado. |
| `ToolRail` | `craft_ui_panels::rails::tool` | Largura `size.rail.width` (`40px`), botão `size.rail.button` (`30px`) | Indicador de vista ativa, roving vertical por setas ↑/↓. |
| `Badge` | `craft_ui_widgets::display::badge` | Raio `shape.radius.pill` (`999px`), pad `space.pad.chip` (`4px`) | Tons `neutral`, `good`, `warn`, `bad`, `info`; variantes soft, solid e outline. |
| `Progress` | `craft_ui_widgets::display::progress` | Trilho `size.groove` (`3px`), raio `shape.radius.pill` | Preenchimento `accent.strong` sobre `surface.control`; modo determinado e indeterminado (respeita `reduced`). |
| `Spinner` | `craft_ui_widgets::display::spinner` | Tamanhos alinhados a `size.icon.*` | Animação pausada/estática quando `prefers-reduced-motion: reduce` ou `data-motion="reduced"`. |
