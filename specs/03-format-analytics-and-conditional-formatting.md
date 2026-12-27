# Spec 03 — Format Pane Completo, Analytics Pane, Small Multiples e Formatação Condicional Total

## 1. Objetivo e Escopo

Elevar a experiência de formatação e análise visual do DashCraft ao padrão do Power BI Desktop: substituir os inputs crus do **Format Pane** por controles ricos (color picker com tema, dropdowns, sliders, seletor de imagem), habilitar e implementar o **Analytics Pane** completo (linhas de referência, tendência, barras de erro, previsão e anomalias com posicionamento exato nos eixos), completar **Small Multiples** e fechar 100% das lacunas de **Formatação Condicional** (`fx` texto dinâmico, Ícones, Web URL, séries/legenda, `scopeId`, subtítulos, botões/formas/slicers).

---

## 2. Estado Atual e Gaps no Código

| Área | Situação Atual no Código | Gap Exato |
|---|---|---|
| Format Pane (`VisualizationsPane.svelte`) | Lê `format_catalog` (`crates/pbi-pbir/src/format_catalog.rs`) e renderiza checkboxes, inputs numéricos e inputs de texto hex para cores; `ribbon.ts:881` desabilita `Page size`, `Page background` e `Wallpaper`. | Sem color picker visual com paleta do tema atual + *More colors*, sem dropdowns de enum/família tipográfica, sem sliders, sem seletor/upload de imagem, sem busca de propriedades com destaque; botões de Design → Customize page ainda `off()`. |
| Analytics Pane | Aba Analytics em `VisualizationsPane.svelte` desabilitada (`NOT_AVAILABLE`); `ribbon.ts:1604-1605` desabilita `Find anomalies` e `Forecast`. `crates/pbi-render/src/visuals/charts/analytics.rs` desenha overlays usando margens fixas aproximadas (`left: 28, right: 28, top: 14, bottom: 14`) e avalia apenas `series.first()`. | Faltam comandos `report.visual.analytics.*`, UI da aba Analytics, algoritmos reais de regressão linear/tendência, Holt-Winters (*Forecast*) e detecção de anomalias (*SR-CNN / ESD sazonal*), e acoplamento de `analytics.rs` às escalas reais (`PlotArea` / `AxisScale`) dos gráficos. |
| Small Multiples | `crates/pbi-render/src/visuals/charts/analytics.rs` limita a 12 facetas, sem sincronização de eixo Y compartilhado e ignorando objetos de formatação `smallMultiples`. | Remover teto fixo de 12 (paginação/scroll de grade), sincronizar eixo Y compartilhado (`sharedYAxis`), aplicar objetos de formatação (`rows`, `columns`, `padding`, `border`, `header`, `background`). |
| Formatação Condicional (`pbi-render/src/conditional/`, `pbi-ops/src/commands/format.rs`, `ConditionalFormattingDialog.svelte`) | Recentes alterações adicionaram `ExtendedCfSpec` cobrindo headers, totais, cards, KPI, gauge e containers (`layout/frames.rs`). | Faltam: (1) autoria de **Ícones** e **Web URL** em `report.visual.format.setConditional`; (2) renderização clicável de **Web URL** em tabela/matriz; (3) expressões **`fx` de texto dinâmico** (títulos, subtítulos, rótulos de cartão, texto de botão); (4) consumo de `subTitle` CF em `layout/frames.rs`; (5) `dataPoint.fill` por série/legenda em gráficos; (6) seletores `scopeId` per-point; (7) CF em botões, formas e slicers; (8) ícones SVG customizados. |

---

## 3. Arquitetura por Camadas

- **L0 (`pbi-model`)**: `SetVisualAnalytics`, `SetSmallMultiplesLayout` e extensão de `SetVisualFormat` para propriedades de imagem/ícones/Web URL/texto `fx`.
- **L1 (`pbi-pbir`)**: enriquecimento de `format_catalog_data.rs` com metadados de controle UI (`controlKind`: `color`, `enum(options)`, `font`, `slider(min,max,step)`, `image`, `toggle`, `number`, `text`, `fxColor`, `fxText`, `fxIcon`, `fxUrl`).
- **L4 (`pbi-render`)**:
  - Refatoração de `visuals/charts/{bar,line,scatter,mod}.rs` para expor `PlotGeometry { rect, x_scale, y_scale, secondary_y_scale }` diretamente para `charts/analytics.rs`.
  - Módulo `crates/pbi-render/src/analytics_math.rs`: regressão linear OLS, média/mediana/percentil, Holt-Winters exponencial (previsão com intervalo de confiança 95%) e decomposição sazonal + detecção de anomalias com faixas esperadas.
  - Extensão de `crates/pbi-render/src/conditional/` com `CfValue::Text(String)` e `CfValue::Url(String)` além de `Color`/`Icon`/`DataBar`.
- **L5 (`pbi-ops`)**: comandos `report.visual.analytics.*`, extensão de `report.visual.format.setConditional` (modos `icons`, `webUrl`, `fieldText`) e `report.page.setSize` / `setBackground` / `setWallpaper`.
- **L6 (`app`)**: biblioteca de controles de formato em `app/src/components/format/` (`ColorPicker.svelte`, `FontPicker.svelte`, `SliderField.svelte`, `EnumSelect.svelte`, `ImagePicker.svelte`), aba Analytics em `VisualizationsPane.svelte` e extensão de `ConditionalFormattingDialog.svelte`.

---

## 4. Contratos de Domínio (`pbi-ops`)

| Comando | Parâmetros (`camelCase`, `deny_unknown_fields`) | Retorno |
|---|---|---|
| `report.visual.analytics.list` | `{ docId, report?, page, visual }` | `{ supportedKinds[], lines[], errorBars?, forecast?, anomalies? }` |
| `report.visual.analytics.upsert` | `{ docId, report?, page, visual, kind: "constant" \| "min" \| "max" \| "average" \| "median" \| "percentile" \| "trend" \| "errorBars" \| "forecast" \| "anomalies", id?, config }` | `{ revision, itemId }` |
| `report.visual.analytics.delete` | `{ docId, report?, page, visual, kind, id }` | `{ revision }` |
| `report.visual.format.setConditional` (extensão) | Adicionar `mode: "icons" \| "webUrl" \| "textExpression"`, `iconLayout`, `iconAlignment`, `iconRules[]`, `urlField`, `textField`, `seriesSelector?`, `scopeId?` | `{ revision }` |
| `report.page.setCanvas` | `{ docId, report?, page, preset?: "16:9" \| "4:3" \| "letter" \| "tooltip" \| "custom", width?, height?, background?, wallpaper? }` | `{ revision }` |

---

## 5. Renderização e Precisão (`pbi-render`)

1. **Analytics sobre `PlotGeometry` real:**
   - Linhas constantes/estatísticas projetadas na coordenada exata `y_scale.map(value)` (ou `x_scale.map(value)` para barras horizontais e scatter), com opção por série ou agregada, estilo de linha (solid/dashed/dotted), transparência e rótulo de dados.
   - **Trend line:** regressão linear sobre todos os pontos válidos de cada série ou combinada.
   - **Error bars:** barras verticais/horizontais com marcadores (cap/banda sombreada) vinculadas a campos Upper/Lower bound ou percentual/desvio padrão.
   - **Forecast:** projeção de `N` períodos futuros estendendo o eixo X, desenhando linha tracejada + polígono semitransparente de intervalo de confiança (e tooltips com *Forecast*, *Upper bound*, *Lower bound*).
   - **Find anomalies:** banda sombreada de valores esperados + marcadores destacados nos pontos fora do limite de sensibilidade (0–100%), com tooltip explicando desvio esperado vs. observado.
2. **Small Multiples completo:**
   - Paginação/scroll vertical quando `total_facets > rows * columns` (sem corte artificial em 12).
   - Eixo Y compartilhado opcional (`sharedYAxis: true` por padrão) calculado sobre o min/max global de todas as facetas.
   - Cabeçalhos de faceta, linhas de grade internas/externas, bordas e fundo lidos de `objects.smallMultiples`.
3. **Formatação Condicional total (`crates/pbi-render/src/conditional/`):**
   - `evaluate_text_expr`: resolve `fx` de texto dinâmico para `title.text`, `subTitle.text`, `cardVisual` callout/label e `actionButton` text.
   - `layout/frames.rs`: aplicar `subTitle` CF (`fontColor`, `background`, `text`) e `actionButton`/`shape`/`slicer` CF (`fill`, `border`, `text`, `actionUrl`).
   - Gráficos com legenda (`bar`, `column`, `line`, `area`, `combo`, `waterfall`, `gauge`): avaliar `dataPoint.fill` por `(category, series)` e por `scopeId` individual.
   - Tabelas e matrizes: `webUrl` CF renderiza célula sublinhada/ícone de link com hit-target (copiar link / abrir conforme política de segurança); ícones suportam catálogo embutido + SVG sanitizado de `RegisteredResources` / data-URI.

---

## 6. Interface Desktop (`app/`)

- **Format Pane (`VisualizationsPane.svelte`):**
  - Substituir inputs genéricos usando `controlKind` do catálogo:
    - `ColorPicker`: 10 cores do tema + 5 variações de luminosidade + cores recentes + seletor HSV/Hex + botão `fx`.
    - `FontPicker`: lista de fontes suportadas/mapeadas (Segoe UI/Selawik, Calibri/Carlito, Arial, DIN, Consolas, Georgia, etc.).
    - `SliderField`: slider sincronizado com input numérico (transparência, raio de borda, espaçamento, largura de traço).
    - `ImagePicker`: escolhe recurso já em `RegisteredResources` ou importa novo arquivo via `report.resource.add`.
  - Habilitar `Page size`, `Page background` e `Wallpaper` em `app/src/lib/ribbon.ts` (abrindo diretamente o card correspondente no Format Page).
- **Aba Analytics (`VisualizationsPane.svelte`):**
  - Habilitar o 3º ícone (lupa) em `VisualizationsPane.svelte`, exibindo apenas os cartões aplicáveis ao tipo de visual selecionado (ex.: Forecast e Anomalies em `lineChart` com eixo contínuo; Trend/Error bars em colunas/barras/linhas/scatter).
  - Habilitar `Find anomalies` e `Forecast` no ribbon contextual `Data / Drill` (`ribbon.ts:1604-1605`).
- **`ConditionalFormattingDialog.svelte`:**
  - Adicionar suporte a **Icons** (layout, alinhamento, estilo de ícone, regras com preview visual) e **Web URL** (campo de origem + sumarização), além de modo **Field value (Text)** quando invocado a partir de propriedade de texto (`title.text`, `subTitle.text`, botão).

---

## 7. Critérios de Aceite

- [ ] Todas as propriedades de cor, fonte, enum, slider e imagem no Format Pane usam controles dedicados com preview ao vivo e botão `fx` onde aplicável.
- [ ] Aba Analytics funciona para linhas constante/min/max/média/mediana/percentil, tendência, barras de erro, previsão e anomalias, posicionadas com precisão matemática nos eixos do gráfico.
- [ ] Small Multiples renderiza > 12 facetas com scroll/paginação e eixo Y compartilhado sincronizado.
- [ ] Formatação condicional cobre 100% dos tipos (Gradient, Rules, Field Value, Data Bars, Icons, Web URL, `fx` texto dinâmico) em tabelas, matrizes, cards, KPIs, gauges, containers, subtítulos, botões/formas/slicers e gráficos com legenda.
- [ ] Nenhum botão de Design → Customize page ou Data/Drill → Analyze permanece desabilitado em `ribbon.ts`.

---

## 8. Plano de Testes Automatizados

- **Unitários (`pbi-render`):** testes matemáticos de `analytics_math.rs` (OLS, Holt-Winters, anomalias determinísticas); testes de posicionamento exato de overlays sobre `PlotGeometry`; `crates/pbi-render/tests/conditional_format.rs` expandido para `fx` texto, `subTitle`, `webUrl`, ícones, `scopeId` e séries/legenda.
- **Snapshots (`pbi-render`):** snapshots SVG para Forecast, Anomalies, Small Multiples (> 12 facetas) e botões com CF.
- **Integração (`pbi-ops`):** `report.visual.analytics.*`, `report.visual.format.setConditional` (todos os modos) e `report.page.setCanvas` com Undo/Redo e round-trip PBIR.
- **Front-end (`app/tests/`):** `conditionalFormatting.test.ts` expandido para Icons, Web URL e `fx` texto; testes de `ColorPicker` e mapeamento `controlKind`.
