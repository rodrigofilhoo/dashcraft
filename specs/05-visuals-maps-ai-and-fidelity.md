# Spec 05 — Visuais Avançados, Mapas Geográficos, Visuais Analíticos/IA e Fidelidade Visual

## 1. Objetivo e Escopo

Substituir todas as aproximações simplificadas de `pbi-render` por implementações de paridade com o Power BI Desktop: finalizar gráficos extras (`ribbonChart`, `ganttChart`, `heatMap`, `100% stacked area`, `realTimeLineChart`), animar o Play Axis do `scatterChart`, adicionar separadores de fatias em pie/donut e modos avançados de slicers, implementar **Mapas geográficos reais** (`map`, `filledMap`, `shapeMap`, `azureMap` com projeção cartográfica, GeoJSON/TopoJSON e tiles), tornar **reais e interativos** os visuais analíticos/IA (`decompositionTreeVisual`, `keyDriversVisual`, `aiNarratives`, `qnaVisual`, `scorecard`), e fechar a validação de fidelidade visual (Golden SSIM ≥ 0.85 e tipografia métrica DIN).

---

## 2. Estado Atual e Gaps no Código

| Visual / Área | Situação Atual no Código | Gap Exato |
|---|---|---|
| Gráficos extras (`crates/pbi-render/src/visuals/charts/extra_charts.rs`) | `ribbonChart`, `ganttChart`, `heatMap`, `hundredPercentStackedAreaChart`, `realTimeLineChart` fazem desenho básico de plot. | Falta paridade de eixos, legendas, rótulos de dados, hit-testing, cross-filter/highlight, tooltips de transição de ranking (no `ribbonChart`) e barras de progresso/dependência (no `ganttChart`). |
| Refinos em gráficos padrão (`pie.rs`, `scatter.rs`, `slicer.rs`) | `pieChart`/`donutChart` fundem fatias adjacentes da mesma cor; `scatterChart` só renderiza o 1º frame do `PlayAxis`; `advancedSlicerVisual`/`listSlicer`/`textSlicer` têm suporte básico. | Adicionar separadores finos entre fatias de pie/donut; barra de controle e animação temporal do Play Axis (com trilha de movimento ao clicar em um ponto); modos avançados de layout/imagem/botões/callout nos novos slicers. |
| Mapas (`crates/pbi-render/src/visuals/map.rs`) | `map`, `filledMap`, `shapeMap` e `azureMap` usam 6 polígonos hardcoded de continentes e ~40 coordenadas fixas em projeção equiretangular; `filledMap`/`shapeMap` desenham círculos translúcidos em vez de coropléticos. | Falta projeção Web Mercator (`EPSG:3857`), binding real de `Latitude`/`Longitude`, base vetorial offline de fronteiras (Natural Earth países/estados em GeoJSON/TopoJSON embutido + suporte a TopoJSON customizado em `shapeMap`), renderização coroplética real de polígonos, bolhas proporcionais/pie-bubbles, clusters, camada de tiles (offline vector + opt-in tile server via `pbi-net`), pan/zoom e hit-test por feição geográfica. |
| Visuais analíticos e IA (`crates/pbi-render/src/visuals/analytics_visuals.rs`) | `decompositionTreeVisual`: estático 1 nível top-6; `keyDriversVisual`: desvio simples da média; `aiNarratives`: 3 bullets fixos; `qnaVisual`: caixa estática + 1ª linha; `scorecard`: barra hardcoded em `72% "On track"`; `animatedNumber`: texto estático. | Substituir cada um por motor analítico/interativo real (detalhado na §5). |
| Fidelidade visual & tipografia | `crates/pbi-render/tests/golden.rs` exige SSIM ≥ 0.85 mas não existem imagens golden exportadas de referência; fontes DIN mapeiam para Selawik. | Incorporar fonte livre métrica-compatível com DIN (ex.: `D-DIN` / `Barlow` calibrada com tabela de métricas) e pipeline automatizado de validação Golden SSIM por visual e por página. |

---

## 3. Arquitetura por Camadas

- **L0 (`pbi-model`)**: persistência de estado padrão de `decompositionTree` (nós expandidos/travados), `aiNarratives` (template rico com blocos dinâmicos `ValueRun`) e `shapeMap` (chave de recurso TopoJSON em `RegisteredResources`).
- **L4 (`pbi-render`)**:
  - `crates/pbi-render/src/geo/`: projeção Web Mercator, parser compacto de GeoJSON/TopoJSON (com limites de vértices/memória e fuzz target), índice espacial simplificado (R-tree / bounding box) para hit-testing e base Natural Earth simplificada embutida (`countries`, `admin1`).
  - `crates/pbi-render/src/visuals/charts/ribbon.rs`, `gantt.rs`, `heatmap.rs`: separação com paridade total de eixos, legendas, hit-targets e tooltips.
  - `crates/pbi-render/src/visuals/analytics/`:
    - `decomposition_tree.rs`: árvore multinível interativa com estado de expansão por nó em `InteractionState`, splits manuais e automáticos (*High value* / *Low value*).
    - `key_influencers.rs`: análise estatística real sobre o `DataView` (regressão logística para alvo categórico, regressão linear / árvore de decisão rasa para alvo contínuo e descoberta de *Top segments* com cálculo de lift/média).
    - `smart_narrative.rs`: parser/renderer de rich-text com tokens `{value_id}` avaliados via DAX/Q&A no contexto de filtro atual + gerador automático de sumário (tendência, máximo/mínimo, contribuição percentual, variação).
    - `qna_engine.rs`: parser de linguagem natural em Rust usando `Model::linguistic_metadata` (sinônimos, tabelas, colunas, medidas, agregações `sum/avg/count/top N`, filtros temporais e categóricos) → gera plano de query semântica + seleciona tipo de visual adequado automaticamente.
    - `scorecard.rs`: consulta real de `Value`, `Target`, `Status` e `Trend` vinculados aos campos do visual (eliminando o hardcoded 72%).
- **L5 (`pbi-ops`)**: comandos de interação `canvas.decompTree.{expand,collapse,lock}`, `canvas.playAxis.{step,play,pause}`, `canvas.qna.ask`, `canvas.map.{pan,zoom}`, `report.visual.narrative.set`, `report.visual.shapeMap.setTopoJson`.
- **L6 (`app`)**: controles interativos no `ReportCanvas.svelte` para expansão de árvore de decomposição, barra Play Axis, input interativo no Q&A visual, editor de texto + valores dinâmicos do Smart Narrative e zoom/pan de mapas.

---

## 4. Contratos de Domínio (`pbi-ops`)

| Comando | Parâmetros (`camelCase`, `deny_unknown_fields`) | Retorno |
|---|---|---|
| `canvas.decompTree.expand` | `{ docId, report?, page, visual, nodePath: string[], splitBy: { mode: "field", table, field } \| { mode: "highValue" } \| { mode: "lowValue" } }` | `{ svg, hitTargets, treeState }` |
| `canvas.decompTree.collapse` | `{ docId, report?, page, visual, nodePath: string[] }` | `{ svg, hitTargets, treeState }` |
| `canvas.qna.ask` | `{ docId, report?, page, visual, question: string }` | `{ interpretedTokens[], chosenVisualType, daxPreview, svg, warnings }` |
| `canvas.playAxis.setFrame` | `{ docId, report?, page, visual, frameIndex: number, trailPointId?: string }` | `{ frameIndex, frameCount, frameLabel, svg }` |
| `canvas.map.setViewport` | `{ docId, report?, page, visual, centerLat: number, centerLon: number, zoom: number }` | `{ svg, hitTargets }` |
| `report.visual.shapeMap.setTopoJson` | `{ docId, report?, page, visual, resourceName: string, topoJsonBase64: string, keyProperty: string }` | `{ revision, featureCount }` |

---

## 5. Detalhes dos Motores de Mapas e IA Visual

1. **Mapas (`map`, `filledMap`, `shapeMap`, `azureMap`):**
   - **Geocodificação offline:** tabela embutida de ~250 países (ISO-2, ISO-3, nomes em EN/PT/ES) + principais estados/regiões + ~5.000 cidades principais, com prioridade total para colunas `Latitude` e `Longitude` quando vinculadas.
   - **Coroplético (`filledMap` / `shapeMap`):** projeta polígonos GeoJSON/TopoJSON, aplica escala de cor (contínua/divergente/categórica/CF), desenha contorno e gera `HitTarget` por polígono para cross-filter e tooltip.
   - **`azureMap`:** suporte a camadas empilháveis (Bubble layer, Reference layer GeoJSON, Heat map layer, Bar chart 2.5D simplificado, Tile background opcional via `pbi-net` quando autorizado pelo usuário).
   - **Segurança:** parser GeoJSON/TopoJSON com limites rígidos (`max_bytes = 16 MiB`, `max_vertices = 500_000`, verificação de NaN/Inf).
2. **Ribbon Chart (`ribbonChart`):**
   - Calcula ranking de séries por categoria; desenha colunas empilhadas em ordem de rank por bucket X e fitas Bézier cúbicas conectando o mesmo item entre categorias adjacentes; tooltip da fita mostra mudança de posição (`Rank: 3 → 1`, delta absoluto e %).
3. **Key Influencers (`keyDriversVisual`):**
   - Abas *Key influencers* e *Top segments*; dropdown *"What influences [Target] to [Increase/Decrease/Be X]"*; exibe bolhas de fatores com multiplicador (`2.4x more likely` ou `+R$ 120 on average`) e gráfico auxiliar à direita comparando a categoria selecionada vs. média dos demais.
4. **Q&A Visual (`qnaVisual`):**
   - Tokenizador com fuzzy match sobre nomes e sinônimos (`linguisticMetadata`) + gramática determinística de intenções (`total sales by region last year as bar chart`), exibindo sublinhado azul para termos reconhecidos e vermelho para ambíguos, mais botão *"Turn this Q&A result into a standard visual"*.

---

## 6. Critérios de Aceite

- [ ] `ribbonChart`, `ganttChart` e `heatMap` possuem eixos, legendas, rótulos, tooltips e cross-filtering funcionais.
- [ ] `pieChart`/`donutChart` exibem separadores entre fatias; `scatterChart` anima todos os frames do Play Axis com rastro de ponto selecionado.
- [ ] `map`, `filledMap`, `shapeMap` e `azureMap` renderizam polígonos reais em Web Mercator com coroplético, bolhas proporcionais, binding de lat/lon, TopoJSON customizado e zoom/pan/hit-test.
- [ ] `decompositionTreeVisual` expande/colapsa múltiplos níveis (incluindo splits High/Low Value); `keyDriversVisual` calcula influenciadores e segmentos reais a partir dos dados; `scorecard` lê dados reais (sem 72% hardcoded); `qnaVisual` interpreta perguntas em linguagem natural e renderiza o visual resultante; `aiNarratives` avalia valores dinâmicos sob filtros ativos.
- [ ] Suite Golden SSIM ≥ 0.85 verde em todas as páginas de referência com fontes determinísticas embutidas.

---

## 7. Plano de Testes Automatizados

- **Unitários (`pbi-render`):** projeção Web Mercator, parser GeoJSON/TopoJSON (incluindo polígonos com furos e inputs malformados), algoritmo de regressão/segmentos de `key_influencers`, gramática NL de `qna_engine`, cálculo de ranking de `ribbonChart`.
- **Fuzzing (`fuzz/fuzz_targets/`):** novo alvo `geojson_topojson.rs` para validar zero panics/OOM em arquivos geográficos arbitrários.
- **Snapshots & Golden (`crates/pbi-render/tests/`):** snapshots de cada visual novo/refinado + suite `golden.rs` verificando SSIM ≥ 0.85 sem regressões.
- **Integração (`pbi-ops`):** testes de interação `canvas.decompTree.*`, `canvas.qna.ask`, `canvas.playAxis.setFrame`, `canvas.map.setViewport`.
