# Plano de Implementação — Spec 04 (`Open BI/spec 4` → DashCraft)

Este plano consolida os requisitos de [04-mobile-layout-and-report-export.md](./04-mobile-layout-and-report-export.md) com o código e as mecânicas reais extraídas do Power BI Desktop 2.157.1354.0 em [`Open BI/spec 4/app/MECHANICS.md`](../Open%20BI/spec%204/app/MECHANICS.md), [`mobile.rs`](../Open%20BI/spec%204/app/src/mobile.rs), [`export.rs`](../Open%20BI/spec%204/app/src/export.rs), [`model.rs`](../Open%20BI/spec%204/app/src/model.rs) e [`app.rs`](../Open%20BI/spec%204/app/src/app.rs), sem modificar o código existente nesta etapa.

---

## Decisões Consolidadas

1. **Padrão de incorporação (mesmo padrão das Specs 1–3):**
   - Incorporar os módulos Rust de domínio de `Open BI/spec 4/app/src/` (`mobile.rs`, `export.rs` e a persistência `mobile.json` de `model.rs`) nas crates `pbi-*` (ajustando apenas `.unwrap()` para conformidade com `#![deny(clippy::unwrap_used)]`), e portar toda a experiência interativa de `app.rs` para Svelte 5 + Craft design system (`--dc-*`), sem adicionar `eframe`/`egui` ao workspace.
2. **Persistência idêntica ao Power BI Desktop:**
   - **PBIR moderno:** gravar e ler `definition/pages/<page>/visuals/<visual>/mobile.json` com schema `visualContainerMobileState/2.7.0` (`$schema`, `position { x, y, z, height, width, tabOrder, angle? }`, `objects`, `visualContainerObjects` e preservação lossless de campos extras). Remover um visual do layout mobile apaga apenas `mobile.json`, mantendo `visual.json` intacto.
   - **Formato legado (`Report/Layout` / `report.json`):** ler e atualizar a entrada `id: 1` (`PhonePortrait = 1`) em `visualContainers[].config.layouts[]` + `singleVisual.mobileObjects` e `singleVisual.mobileVcObjects`, mantendo `id: 0` (`Master`) intacto.
   - Remover o uso do campo não-oficial `page.extra["mobileLayout"]`.
3. **PDF (alta fidelidade via `resvg` + regras exatas da Spec 4 + `build_pdf` vetorial preservado):**
   - Manter a renderização de alta fidelidade via `resvg` (fontes Selawik/Carlito embutidas, paths SVG e UTF-8 completo) aplicando todas as regras de `export.rs` da Spec 4: página `(w/96 + 0.5) in × (h/96 + 0.5) in`, margem `0.25 in` (`18 pt`) nos 4 lados, ordem `currentPageFirst` (`GetSectionIndexes`), `/CreationDate` opcional via `now` e trailer determinístico `/ID [<fnv_hex> <fnv_hex>]`.
   - Preservar `build_pdf` / `pdf_content` vetorial de `Open BI/spec 4` no módulo `crates/pbi-render/src/export/mechanics.rs`.
4. **PowerPoint (`.pptx`):**
   - Usar toda a estrutura de `build_pptx` da Spec 4: slides widescreen 16:9 fixos (`12_192_000 × 6_858_000` EMU), `text_shape` real e editável com o título da página no topo + imagem PNG centralizada mantendo proporção (`fit_center`), `coverSlide` opcional, `docProps/app.xml`, DPI padrão `192` e `zip_stored` determinístico (CRC32 + timestamp DOS `1980-01-01 00:00`), usando o nome `"DashCraft"` nos metadados conforme `AGENTS.md` §10.
5. **Impressão dupla:**
   - Oferecer **"Print report (PDF)"** seguindo a mecânica real de `PrintCommands.PrintReport` descoberta na Spec 4 (gera PDF multipágina em pasta temporária `print-job-…` e abre no visualizador do sistema após 500 ms) **e** **"Print current page"** via `window.print()` no webview.
6. **UI Svelte 5, `pbi-ops` e CLI completos:**
   - Atualizar `MobileLayoutEditor.svelte`, `mobileLayout.ts`, `pbi-ops` e `dashcraft-cli` com todas as mecânicas e parâmetros da Spec 4: grade `18 × 180` (`18 × 20 px`) em canvas `324 × 3600 px`, linha de dobra em `558 px`, drag-and-drop `6×6` células da bandeja, inspetor `X/Y/W/H/Z` + camada, diálogos de confirmação, `currentPageFirst`, `coverSlide` e `--now`.

---

## 1. Comparativo Técnico (`DashCraft Atual` × `Open BI/spec 4`)

| Domínio | Scaffold Atual no DashCraft | Código em `Open BI/spec 4/app/src/` |
|---|---|---|
| **Canvas e Grade Mobile** | `324 × 576+ px`, `12` colunas de `27 px`, snap simples `round(v/27)*27`, `snap = true` por padrão. | Canvas lógico `324 × 3600 px`, viewport visível `558 px` (com linha de dobra), grade `18 × 180` células de `18 × 20 px`, drop `6×6` células (`108 × 120 px`) via `drop_rect`, `round_origin`, `round_length`, `snap_move`, `snap_resize`, `MIN_SIZE = 15`, `DRAG_TOLERANCE = 5 px`, `show_grid = true` e `snap = false` por padrão, `rendered_height = max(558, ceil(bottom + 8)).min(3600)`. |
| **Auto-layout Mobile** | `auto_stack_mobile_layout`: pilha vertical simples de largura fixa `308 px` e altura `72..280 px`. | Port completo do `MobileAutoLayoutService` (~410 linhas em `mobile.rs`): `effective_type` por modo de slicer, filtro de decorações grandes (`>= 60%` da área `960×720` ou banner de topo), leitura por linhas com tolerância `20 px`, continência / `overlap_pct > 0.8`, `non_overlapping_rects` com `GAP = 8 px`, alturas mínimas por tipo (`370/270/180/100/80/60/50/40`), `CARD_MAX_W = 158 px`, teto `0.8 * 558` e `revisit`/`stretch` recursivo (profundidade máx. 10). |
| **Persistência PBIR / Legado** | `page.extra["mobileLayout"]` dentro de `page.json`; `mobile.json` ignorado (`PbirFileKind::Other`). | Arquivo oficial `definition/pages/<page>/visuals/<visual>/mobile.json` (`visualContainerMobileState/2.7.0`) por visual posicionado + `layouts[{id: 1}]` no legado. |
| **Ordem e Filtro de Páginas** | Sempre em ordem sequencial; exclui páginas `Tooltip` e `Drillthrough` mesmo quando não ocultas. | Regra `GetSectionIndexes` (`select_pages`): página atual primeiro se visível (`current_page_first = true`), depois as demais não ocultas; `Tooltip`/`Drillthrough` visíveis são exportadas emitindo `warning`. |
| **Exportação PDF** | JPEG via `resvg` sem margem (`w*72/96 × h*72/96`), DPI 150, sem `/ID` no trailer. | Página `(w/96 + 0.5) in × (h/96 + 0.5) in` com margem `0.25 in` (`18 pt`) nos 4 lados, `/CreationDate` opcional via `now`, trailer `/ID [<fnv_hex> <fnv_hex>]` determinístico, progresso por página e cancelamento. |
| **Exportação PPTX** | Tamanho do slide copiado da página 1; imagem esticada sem título; sem capa; sem `docProps/app.xml`; ZIP `Deflated`. | Slide 16:9 fixo (`12_192_000 × 6_858_000` EMU), `text_shape` editável com título da página + PNG centralizado (`fit_center`), `cover_slide` opcional, `docProps/app.xml`, timestamps determinísticos, DPI 192 e `zip_stored` determinístico. |
| **Impressão** | Apenas `window.print()` da página atual. | `print_report` (`PrintCommands.PrintReport` PDF multipágina + abertura no SO) somado ao `Print current page` (`window.print()`). |

---

## 2. Arquitetura e Fluxo entre Camadas (`cargo xtask layers`)

```mermaid
flowchart TD
    L6_APP["L6 dashcraft-app (Svelte 5: MobileLayoutEditor, Backstage, Export/Print)"] --> L5_OPS["L5 pbi-ops (report.page.get/setMobileLayout, render.page, export.pdf/pptx/print)"]
    L6_CLI["L6 dashcraft-cli (dashcraft render --mobile, dashcraft export --pdf/--pptx)"] --> L5_OPS
    L6_CLI --> L4_RENDER["L4 pbi-render (layout/mobile.rs + export/mechanics.rs + pdf.rs + pptx.rs)"]
    L5_OPS --> L4_RENDER
    L5_OPS --> L3_SESSION["L3 pbi-session (Document command execution & revision snapshot)"]
    L5_OPS --> L2_CORE["L2 pbi-core (save.rs & save_in_place.rs: write/delete mobile.json & legacy layouts)"]
    L2_CORE --> L1_PBIR["L1 pbi-pbir (PbirFileKind::Mobile, VisualContainerMobileStateJson, legacy layouts id=1)"]
    L4_RENDER --> L0_MODEL["L0 pbi-model (Visual.mobile: Option<VisualMobileState>, SetPageMobileLayout Command)"]
    L1_PBIR --> L0_MODEL
```

---

## 3. Passo a Passo de Implementação por Camada

### Fase 1 — L0 (`pbi-model`): Estado Mobile no Visual e Comando Reversível

**Arquivos:**
- `crates/pbi-model/src/report.rs`
- `crates/pbi-model/src/command/format.rs`
- `crates/pbi-model/src/command/mod.rs`

**Tarefas:**
1. Criar `VisualMobileState` em `crates/pbi-model/src/report.rs`:
   - `pub schema: Option<String>`
   - `pub position: Position` (`x`, `y`, `z`, `width`, `height`, `tab_order`, `angle`)
   - `pub objects: serde_json::Value` (`objects` de `mobile.json` / `singleVisual.mobileObjects` no legado)
   - `pub container_objects: serde_json::Value` (`visualContainerObjects` de `mobile.json` / `singleVisual.mobileVcObjects` no legado)
   - `pub extra: PropertyBag` (preservação lossless de propriedades adicionais em `mobile.json`, espelhando `mobile_extra` de `Open BI/spec 4/app/src/model.rs`).
2. Adicionar `#[serde(default, skip_serializing_if = "Option::is_none")] pub mobile: Option<VisualMobileState>` em `Visual`.
3. Implementar o comando reversível `SetPageMobileLayout` em `crates/pbi-model/src/command/format.rs`:
   - Atualiza `visual.mobile` de todos os visuais da página alvo em **um único passo atômico de Undo/Redo** (regra `removeAndCreateAutoMobileLayout` de `MECHANICS.md` §5.12), preservando `schema`, `objects`, `container_objects` e `extra` dos visuais que já estavam no celular e definindo `mobile = None` nos visuais removidos.

---

### Fase 2 — L1 (`pbi-pbir`) & L2 (`pbi-core`): Persistência `mobile.json` e Legado `layouts[id=1]`

**Arquivos:**
- `crates/pbi-pbir/src/pbir.rs`
- `crates/pbi-pbir/src/reader.rs`
- `crates/pbi-pbir/src/convert.rs`
- `crates/pbi-pbir/src/writer.rs`
- `crates/pbi-pbir/src/legacy.rs`
- `crates/pbi-pbir/src/lib.rs`
- `crates/pbi-core/src/save_in_place.rs`

**Tarefas:**
1. **`crates/pbi-pbir/src/pbir.rs`:**
   - Definir `MOBILE_STATE_SCHEMA = "https://developer.microsoft.com/json-schemas/fabric/item/report/definition/visualContainerMobileState/2.7.0/schema.json"`.
   - Definir `VisualContainerMobileStateJson` com `json_object!` (`$schema`, `position`, `objects`, `visualContainerObjects`), preservando `key_order`, grafia numérica e `extra` (ADR-0014).
2. **`crates/pbi-pbir/src/reader.rs` & `writer.rs`:**
   - Adicionar variante `PbirFileKind::Mobile { page: String, visual: String }` para `definition/pages/<page>/visuals/<visual>/mobile.json`.
   - Adicionar `pub mobile: Option<VisualContainerMobileStateJson>` em `PbirVisual` e `PbirPage::visual_mobile_path(&self, visual: &PbirVisual) -> String`.
   - Fazer parse de `mobile.json` em `read_pages` (marcando `file.parsed = true`).
   - Em `write_pbir`: serializar `visual.mobile` com `styled(report, &mobile_path, mobile)`. Se não houve edição, mantém bytes idênticos; se `visual.mobile` virou `None`, omite `mobile.json` (apagando-o sem alterar `visual.json`).
3. **`crates/pbi-pbir/src/convert.rs` & `crates/pbi-core/src/save_in_place.rs`:**
   - Converter `PbirVisual.mobile` ↔ `Visual.mobile` (`mobile_to_pbir` e leitura em `to_report_ast`).
   - Em `save_in_place.rs`: detectar diferenças `bv.mobile != av.mobile`, atualizar `pbir_visual.mobile` e remover `mobile_path` de `report.files` (e do disco no save in-place) quando `av.mobile.is_none()` ou quando o visual é excluído.
4. **`crates/pbi-pbir/src/legacy.rs`:**
   - Adicionar `"mobileObjects"` e `"mobileVcObjects"` em `LegacySingleVisualJson`.
   - Ler `config.layouts` onde `id == 1` (`PhonePortrait`) para popular `Visual.mobile`, e sincronizar a entrada `id: 1` ao gravar/atualizar relatórios legados (preservando `id: 0` desktop e eventuais `id: 2` tablet).

---

### Fase 3 — L4 (`pbi-render`): Incorporação de `mobile.rs` e `export.rs` da `Open BI/spec 4`

#### 3.1 Layout Mobile e `MobileAutoLayoutService`
**Arquivos:**
- `crates/pbi-render/src/layout/mobile.rs`
- `crates/pbi-render/src/layout/mod.rs`

**Tarefas:**
1. Incorporar integralmente `Open BI/spec 4/app/src/mobile.rs`:
   - Constantes: `PHONE_WIDTH = 324.0`, `PHONE_HEIGHT = 3600.0`, `PHONE_VIEWPORT_HEIGHT = 558.0`, `GRID_COLS = 18`, `GRID_ROWS = 180`, `NEW_VISUAL_CELLS = (6, 6)`, `MIN_SIZE = 15.0`, `MAX_SIZE = 10000.0`, `DRAG_TOLERANCE = 5.0`, `DESK_W = 960.0`, `DESK_H = 720.0`, `TOP_BAND = 36.0`, `GAP = 8.0`, `CARD_MAX_W = 158.0`.
   - Funções geométricas: `cell_size`, `round_origin`, `round_length`, `clamp_rect`, `snap_move`, `snap_resize`, `drop_rect`, `rendered_height`, `next_z`, `min_height`, `non_overlapping_rects`.
   - Motor completo `Auto` / `auto_layout(page: &Page, opts: &AutoOptions) -> Vec<(String, Position)>`, conectado a `pbi_model::Page` e `Visual` (resolvendo coordenadas de grupo via `page.page_rect(v)`, ignorando grupos e visuais efetivamente ocultos via `page.effectively_hidden`, detectando modo de slicer a partir de `visual.objects` e `data_fields` via `visual.projections.len()`), substituindo `.partial_cmp(...).unwrap()` por `f64::total_cmp`.
2. Atualizar `compute_mobile_layout`:
   - Ler `visual.mobile` de cada visual da página, ordenar por `mobile.position.z`, mesclar overrides de `mobile.objects` / `mobile.container_objects` sobre a formatação do visual ao montar o `VisualFrame` / query de renderização mobile, e definir altura da página com `rendered_height(page)` (`558.0..=3600.0`).
3. Incorporar os testes unitários originais de `mobile.rs` (`grid_vectors` e `auto_layout_places_everything_in_canvas`).

#### 3.2 Exportação PDF, PowerPoint e Mecânicas da Spec 4
**Arquivos:**
- `crates/pbi-render/src/export/mechanics.rs` (novo)
- `crates/pbi-render/src/export/mod.rs`
- `crates/pbi-render/src/export/pdf.rs`
- `crates/pbi-render/src/export/pptx.rs`

**Tarefas:**
1. **`crates/pbi-render/src/export/mechanics.rs`:**
   - Incorporar o código de `Open BI/spec 4/app/src/export.rs`:
     - Seleção e ordenação de páginas (`select_pages` com `current_page_first`, `include_hidden`, filtro por nomes/display names e geração de warning quando uma página `Tooltip` ou `Drillthrough` não oculta é exportada).
     - Utilitários PDF: `fnv_hex`, `pdf_str`, cálculo de geometria `GetPrintSettingsForSection` (`(w/96 + 0.5) * 72` pt com margem `0.25 * 72 = 18` pt) e o construtor vetorial `Prim` / `VectorScene` / `pdf_content` / `build_pdf` preservado da Spec 4.
     - Utilitários ZIP/PPTX: `crc32`, `zip_stored` (stored ZIP determinístico com data DOS `1980-01-01 00:00`), `SLIDE_W = 12_192_000`, `SLIDE_H = 6_858_000`, `EMU_PER_PX = 9525`, `fit_center`, `text_shape`, `slide_xml` e `theme_xml` (`name="DashCraft"`).
2. **`crates/pbi-render/src/export/pdf.rs`:**
   - Renderizar cada `pbi_render::Scene` via `resvg` (fontes Selawik/Carlito, DPI padrão `192`, clamp `48..=600`), posicionando a página dentro de `MediaBox [0 0 (w*72/96 + 36) (h*72/96 + 36)]` com margem `18 pt` (`0.25 in`) nos 4 lados.
   - Suportar `now: Option<String>` para `/CreationDate`, `/Producer (DashCraft)`, trailer determinístico `/ID [<{fnv}> <{fnv}>]`, verificação de cancelamento antes de cada página e callback `on_page(current, total)`.
3. **`crates/pbi-render/src/export/pptx.rs`:**
   - Construir o `.pptx` com a estrutura OOXML completa de `build_pptx` da Spec 4:
     - Slides fixos 16:9 (`12_192_000 × 6_858_000` EMU), DPI padrão `192` (`48..=600`).
     - Slide de capa opcional (`cover_slide: bool`) com título do relatório (`40 pt` bold) e subtítulo `"Exported {now}"` / `"Exported report"` (`20 pt`).
     - Em cada slide de página: `text_shape` editável de título (`24 pt` bold) no topo + PNG renderizado pelo `resvg` posicionado com `fit_center` mantendo proporção.
     - Metadados completos (`[Content_Types].xml`, `_rels/.rels`, `docProps/core.xml` com `DashCraft` e timestamps determinísticos, `docProps/app.xml` com `<Application>DashCraft</Application><Slides>{count}</Slides>`, `presentation.xml`, `slideMaster1.xml`, `slideLayout1.xml`, `theme1.xml`) empacotados com `zip_stored` determinístico, progresso por página e cancelamento.

---

### Fase 4 — L5 (`pbi-ops`): Comandos do Registry e Catálogo

**Arquivos:**
- `crates/pbi-ops/src/commands/format.rs`
- `crates/pbi-ops/src/commands/export.rs`
- `crates/pbi-ops/src/commands/mod.rs`
- `docs/COMMANDS.md`

**Tarefas:**
1. **`report.page.getMobileLayout`:** retornar `placed` (`{ name, x, y, width, height, z, tabOrder }`), `unplacedVisualIds`, `canvasWidth` (`324.0`), `canvasHeight` (`rendered_height`), `viewportHeight` (`558.0`) e `maxCanvasHeight` (`3600.0`).
2. **`report.page.setMobileLayout`:** aceitar `placed` (com `z` e `tabOrder`), `autoStack: bool` (usando `auto_layout` do `MobileAutoLayoutService`) e `stylableHeader?: bool`, executando `SetPageMobileLayout` na sessão.
3. **`export.pdf` e `export.pptx`:** adicionar `currentPageFirst?: bool` (default `true`), `activePage?: String`, `now?: String`, `layout?: "desktop" | "mobile"` (em ambos) e `coverSlide?: bool` (em `export.pptx`), respeitando `PathPolicy` e `CancellationToken`.
4. **`export.print`:** novo comando fiel a `PrintCommands.PrintReport` (`docId`, `report?`, `outputDir?`, `pages?`, `includeHidden?`, `useCurrentState?`, `currentPageFirst?`, `activePage?`, `dpi?`, `layout?`, `openAfterExport?`), gerando `"{safe_name}.pdf"` em pasta `print-job-<id>` validada e abrindo no visualizador padrão do SO após 500 ms quando solicitado pelo app desktop.
5. Regenerar `docs/COMMANDS.md` com `cargo run -q -p dashcraft-cli --bin dashcraft -- commands --markdown > docs/COMMANDS.md`.

---

### Fase 5 — L6 (`dashcraft-cli` e `app/` Svelte 5 + Craft)

#### 5.1 CLI (`dashcraft-cli`)
**Arquivos:**
- `crates/dashcraft-cli/src/cmd/export.rs`
- `crates/dashcraft-cli/src/cmd/render.rs`

**Tarefas:**
- Adicionar em `dashcraft export`: `--pages <P1,P2,...>`, `--report-order` (desativa `current_page_first`), `--cover` (slide de capa no `--pptx`), `--now <RFC3339>` e suporte a `--mobile` tanto em `--pdf` quanto em `--pptx`.

#### 5.2 Interface Desktop (`app/` — Svelte 5 + Craft Design System)
**Arquivos:**
- `app/src/lib/mobileLayout.ts`
- `app/src/components/views/MobileLayoutEditor.svelte`
- `app/src/components/views/ReportView.svelte`
- `app/src/components/shell/Backstage.svelte`
- `app/src/App.svelte`
- `app/src/lib/ops.gen.ts`

**Tarefas (seguindo `AGENTS.md` §12 — exclusivamente tokens `var(--dc-*)` e primitivas `app/src/lib/craft/`):**
1. **`app/src/lib/mobileLayout.ts`:**
   - Portar todas as constantes e funções de `Open BI/spec 4/app/src/mobile.rs`: `PHONE_WIDTH = 324`, `PHONE_HEIGHT = 3600`, `PHONE_VIEWPORT_HEIGHT = 558`, `GRID_COLS = 18`, `GRID_ROWS = 180`, `CELL_W = 18`, `CELL_H = 20`, `NEW_VISUAL_CELLS = [6, 6]`, `MIN_SIZE = 15`, `MAX_SIZE = 10000`, `DRAG_TOLERANCE = 5`, `roundOrigin`, `roundLength`, `clampMobileRect`, `snapMove`, `snapResize`, `dropRect`, `firstFreeSlot`, `renderedPhoneHeight`, `nextZ`.
2. **`MobileLayoutEditor.svelte` (espelhando `Open BI/spec 4/app/src/app.rs`):**
   - **Bandeja `Page visuals`:** drag-and-drop real para o canvas (`dropRect(x, y, snap)`) + clique `Add` (`firstFreeSlot()`), botão `Auto-create` com diálogo de confirmação (`Dialog` Craft) caso a página já tenha visuais posicionados.
   - **Moldura do telefone:** viewport rolável com indicador visual da linha de dobra em `558 px`, grade `18 × 180` (`18 × 20 px`), preview SVG real (`render.page({ layout: 'mobile' })`), tolerância de `5 px` para iniciar drag, 8 alças de resize, `Escape` para cancelar drag em curso, `Delete` e botão remover para devolver à bandeja.
   - **Painel lateral `Phone layout`:** toggles `Show gridlines` (default `true`) e `Snap to grid` (default `false`), controle de `Zoom` (`60%–160%`), botão `Clear phone layout` com diálogo de confirmação, contadores `Placed / Not placed` e `Rendered phone height`, e inspetor numérico do visual selecionado (`X`, `Y`, `Width`, `Height`, `Layer (z)`, `Bring to front`, `Send to back`, `Remove from phone`).
3. **`Backstage.svelte` e `App.svelte`:**
   - Diálogo/opções de exportação PDF e PowerPoint (`pages`, `includeHidden`, `currentPageFirst` / `reportOrder`, `useCurrentState`, `mobile`, `dpi`, `coverSlide`) com progresso e botão de cancelamento.
   - Dois modos de impressão em `File → Export / Print`:
     - **Print report (PDF)** → executa `export.print` (gera o PDF multipágina como o Power BI Desktop e abre no visualizador do SO).
     - **Print current page** → renderiza SVG da página atual em container `@media print` sem chrome da interface e aciona `window.print()`.

---

## 4. Plano de Testes e Validação Final

- **Unitários (`pbi-render`):** vetores `grid_vectors` e `auto_layout_places_everything_in_canvas` (de `Open BI/spec 4/app/src/mobile.rs`) + `page_order_and_hidden`, `pdf_page_size_rule` e `deterministic_outputs` (de `Open BI/spec 4/app/src/export.rs`).
- **Round-trip (`pbi-pbir`, `pbi-core`):** leitura, escrita byte-idêntica e exclusão limpa de `visuals/<v>/mobile.json` (`visualContainerMobileState/2.7.0`) e `config.layouts` `{ id: 1 }` no formato legado, mais save in-place em projetos PBIP.
- **Integração (`pbi-ops`, `dashcraft-cli`):** `crates/pbi-ops/tests/spec04_mobile_and_export.rs` cobrindo `getMobileLayout`, `setMobileLayout` (`autoStack` + Undo/Redo), `render.page({ layout: "mobile" })`, `export.pdf`, `export.pptx` (`coverSlide`) e `export.print` em `target/tmp/`.
- **UI (`app/tests/mobileLayout.test.ts`):** validação completa das fórmulas `18×180`, `roundOrigin`, `roundLength`, `snapMove`, `snapResize`, `dropRect` e `firstFreeSlot`.
- **Gates obrigatórios:**
  ```sh
  cargo fmt --all --check
  cargo xtask layers
  cargo clippy --all-targets --locked -- -D warnings
  cargo test -p pbi-model -p pbi-pbir -p pbi-core -p pbi-render -p pbi-ops -p dashcraft-cli
  (cd app && npm run check && npm run check:tokens && npm run check:icons && npm run lint && npm test && npm run build)
  ```
