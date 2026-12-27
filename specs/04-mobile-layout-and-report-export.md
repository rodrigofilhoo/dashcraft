# Spec 04 — Layout Mobile 9:16, Exportação PDF/PowerPoint e Impressão

## 1. Objetivo e Escopo

Substituir o scaffold estático de Layout Mobile por um editor interativo 9:16 com renderização mobile nativa em `pbi-render`, e implementar exportação completa de relatórios para **PDF**, **PowerPoint (`.pptx`)** e **Impressão nativa**, fechando o ciclo de entrega e compartilhamento offline de relatórios.

---

## 2. Estado Atual e Gaps no Código

| Capacidade | Situação Atual no Código | Gap Exato |
|---|---|---|
| Editor de Layout Mobile | `app/src/components/views/ReportView.svelte:158-193` mostra uma lista vertical estática de cards de nome/tipo e um botão "Save mobile layout" que empilha todos os visuais uniformemente. `app/src/components/shell/PageTabs.svelte:135-137` mantém o botão de Mobile layout `disabled`. | Falta o canvas interativo em moldura de telefone 9:16 com grade de posicionamento, drag-and-drop de visuais da bandeja de não-posicionados, redimensionamento, remoção do layout mobile, preview renderizado real dos visuais e habilitação do toggle em `PageTabs.svelte`. |
| Renderização Mobile (`pbi-render`) | `report.page.setMobileLayout` salva o layout mobile no PBIR, mas `crates/pbi-render` não tem nenhum código de layout/renderização mobile. | `pbi-render` precisa ler `mobileObjects` / `mobileLayout` da página e dos visuais, compor a cena na largura mobile (320px/360px × altura rolável) e expor `layout: "desktop" \| "mobile"` em `render.page` e CLI `dashcraft render --mobile`. |
| Exportar para PDF | `app/src/components/shell/Backstage.svelte:294` mantém *Export to PDF* desabilitado; `pbi-ops` não tem `export.pdf`. | Implementar geração de PDF multipágina determinística (vetor/alta DPI a partir da cena `pbi-render`) respeitando páginas ocultas, estado atual de filtros/slicers e tamanho de página. |
| Exportar para PowerPoint (`.pptx`) | Não existe em `pbi-ops`, `dashcraft-cli` ou `app/`. | Implementar gerador `.pptx` (OOXML ZIP válido) criando 1 slide por página visível com imagem PNG/SVG de alta resolução, título da página e metadados do relatório. |
| Impressão nativa | Não existe no app. | Implementar fluxo de impressão (`File → Print` / `Ctrl+P`) enviando páginas renderizadas ao diálogo de impressão do SO. |

---

## 3. Arquitetura por Camadas

- **L0 (`pbi-model`)**: garantir representação completa de `MobileLayout` na página (lista ordenada de entradas `{ visual_id, x, y, width, height, z }` + flag de sobreposição) em `SetMobileLayout` (undoable).
- **L1 (`pbi-pbir`)**: round-trip lossless de `visualContainers[].mobileLayout` / `page.mobileLayout` (tanto PBIR moderno quanto compatibilidade com campos extras).
- **L4 (`pbi-render`)**:
  - `crates/pbi-render/src/layout/mobile.rs`: resolução de coordenadas mobile, altura dinâmica rolável do canvas e adaptação de tipografia/paddings quando `RenderMode::Mobile`.
  - `crates/pbi-render/src/export/pdf.rs`: backend de emissão de PDF a partir do scene graph (`Scene`) ou via rasterização em 300 DPI / vetor SVG→PDF (`svg2pdf` / `printpdf` ou gerador determinístico).
  - `crates/pbi-render/src/export/pptx.rs`: gerador OOXML `.pptx` minimalista e determinístico (ZIP seguro via `zip`, `presentation.xml`, `slideN.xml`, imagens PNG em `ppt/media/`).
- **L5 (`pbi-ops`)**: `export.pdf`, `export.pptx`, extensão de `render.page` com `layout?: "desktop" | "mobile"` e `report.page.getMobileLayout`.
- **L6 (`dashcraft-cli`, `app`)**: flags `--mobile` em `dashcraft render`, subcomandos `dashcraft export --pdf` / `--pptx`, componente `MobileLayoutEditor.svelte` e habilitação em `PageTabs.svelte` e `Backstage.svelte`.

---

## 4. Contratos de Domínio (`pbi-ops`)

| Comando | Parâmetros (`camelCase`, `deny_unknown_fields`) | Retorno |
|---|---|---|
| `render.page` (extensão) | Adicionar `layout?: "desktop" \| "mobile"` | `{ svg, width, height, hitTargets, warnings }` |
| `report.page.getMobileLayout` | `{ docId, report?, page }` | `{ placed: MobileRect[], unplacedVisualIds: string[], canvasWidth: number, canvasHeight: number }` |
| `report.page.setMobileLayout` (extensão) | `{ docId, report?, page, placed: MobileRect[], autoStack?: boolean }` | `{ revision }` |
| `export.pdf` | `{ docId, report?, outputPath, pages?: string[], includeHidden?: boolean, useCurrentState?: boolean, dpi?: number, layout?: "desktop" \| "mobile" }` | `{ outputPath, pageCount, bytesWritten, warnings }` |
| `export.pptx` | `{ docId, report?, outputPath, pages?: string[], includeHidden?: boolean, useCurrentState?: boolean, dpi?: number }` | `{ outputPath, slideCount, bytesWritten, warnings }` |

---

## 5. Detalhes Técnicos

1. **Editor de Layout Mobile (`app/src/components/views/MobileLayoutEditor.svelte`):**
   - Moldura visual de smartphone (largura fixa de grade 320px em 12 colunas, altura expansível com scroll vertical).
   - Painel lateral **Page visuals** listando os visuais ainda não colocados no layout mobile (com thumbnail/ícone do tipo e botão/drag para adicionar).
   - No canvas mobile: renderização real de cada visual via `render.page({ layout: "mobile" })`, drag com snap em grade, 8 alças de resize, botão `×` para devolver visual à bandeja, botão **Clear mobile layout** e botão **Auto-create mobile layout** (empilhamento inteligente respeitando ordem de leitura desktop).
   - Alternância fluida entre Desktop e Mobile tanto pelo ribbon (`View → Mobile layout`) quanto pelo ícone em `PageTabs.svelte` (desbloqueado).
2. **Exportação PDF determinística:**
   - Suporta renderização com `--now` fixo (determinístico, mesmas fontes Selawik/Carlito embutidas, sem timestamps aleatórios no trailer PDF quando em modo determinístico).
   - Respeita `PathPolicy` (confina saída aos diretórios permitidos), cancelamento (`CancellationToken`) e emite eventos de progresso por página (`progress: current / total`).
   - `includeHidden: false` por padrão (pula páginas ocultas, Tooltip e Drillthrough).
3. **Exportação PowerPoint (`.pptx`):**
   - Gera slides em proporção 16:9 (ou proporcional ao tamanho da página do relatório) contendo a imagem de alta resolução renderizada + slide de capa opcional com nome do relatório e data de exportação.
   - Compatível com Microsoft PowerPoint, LibreOffice Impress e Google Slides.
4. **Impressão nativa (`app/`):**
   - `Backstage.svelte` adiciona **Print current page** / **Print report** (renderiza páginas via `render.page` em container `@media print` com `@page { size: landscape; margin: 0; }` e aciona `window.print()`).

---

## 6. Critérios de Aceite

- [ ] O botão de Layout Mobile funciona tanto no ribbon quanto na barra de abas (`PageTabs.svelte`), abrindo um canvas 9:16 interativo com preview real dos visuais e bandeja de visuais não posicionados.
- [ ] `render.page({ layout: "mobile" })` e `dashcraft render --mobile` produzem SVG/PNG refletindo exatamente o posicionamento mobile salvo no PBIR.
- [ ] `File → Export → Export to PDF` e `export.pdf` geram PDF válido, multipágina, legível em leitores padrão, refletindo slicers/filtros atuais e cancelável em relatórios grandes.
- [ ] `File → Export → Export to PowerPoint` e `export.pptx` geram arquivo `.pptx` válido abrindo sem alertas de reparo no PowerPoint/LibreOffice.
- [ ] `File → Print` / `Ctrl+P` imprime a página atual sem artefatos de chrome da interface.

---

## 7. Plano de Testes Automatizados

- **Unitários (`pbi-render`):** layout mobile (colisão, altura dinâmica, visuais não colocados ignorados), estrutura binária do PDF (header `%PDF-`, contagem de páginas `/Type /Page`, determinismo byte-a-byte com `--now`), estrutura ZIP/OOXML do `.pptx` (validação de `[Content_Types].xml`, `_rels/.rels`, `ppt/slides/slide*.xml` e `ppt/media/*.png`).
- **Integração (`pbi-ops`, `dashcraft-cli`):** `export.pdf` e `export.pptx` sobre `AcmeOutfitters.pbip` (validando `PathPolicy`, `includeHidden`, páginas específicas e saída em `target/tmp/`).
- **UI (`app/tests/`):** testes do grid 9:16 (drag, resize, snap, auto-stack, mover visual entre bandeja e canvas).
