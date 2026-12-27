# Spec 13 — Extensibilidade Segura: Visuais Customizados (`.pbiviz`), Scripts R/Python e Conectores Customizados

## 1. Objetivo e Escopo

Fornecer suporte completo, opt-in e estritamente isolado (*sandboxed*) para os recursos de extensibilidade do Power BI Desktop que hoje são apenas metadados ou placeholders: **Custom Visuals (`.pbiviz` / AppSource)** executando em sandbox web isolada com a Power BI Visuals API, **Visuais R e Python** (`scriptVisual`, `pythonVisual`) executando em subprocesso isolado opt-in, **Paginated Report visual (`.rdl`)**, **Power Apps / Power Automate embed** e **Conectores customizados (`.mez` / `.pqx`)**.

---

## 2. Estado Atual e Gaps no Código

| Extensão | Situação Atual no Código | Gap Exato |
|---|---|---|
| Custom Visuals (`.pbiviz`) | `crates/pbi-core/src/reader/extension.rs` lê apenas metadados/manifesto; `pbi-render` exibe placeholder tracejado; nunca executados. | Criar host sandboxed em iframe/webview isolado (`sandbox="allow-scripts"`, CSP sem `connect-src`/`unsafe-eval` fora do bundle), implementar ponte de mensagens `postMessage` compatível com a Power BI Visuals API (`IVisual`, `VisualUpdateOptions`, `DataView` serializado, `ISelectionManager`, `ITooltipService`, `IColorPalette`, `IVisualHost`) e gerenciador de importação `.pbiviz` / catálogo no `VisualizationsPane.svelte`. |
| Visuais R e Python (`scriptVisual`, `pythonVisual`) | Exibem placeholder em `pbi-render`; não executam scripts. | Implementar executor opt-in em subprocesso isolado (ativado explicitamente pelo usuário em *Options → R scripting / Python scripting*, com consentimento por documento), serialização do `dataset` (CSV/Arrow), captura de figura gerada (PNG/SVG) em `target/tmp/scripts/` ou sandbox temp com timeout/limite de RAM, e painel **Script editor** na parte inferior do `ReportView.svelte`. |
| Paginated Report visual (`.rdl`) | `crates/pbi-core/src/reader/rdl.rs` extrai apenas outline estrutural; nenhum renderizador RDL. | Implementar renderizador RDL básico/intermediário (Tablix, Textbox, Chart, Parameters, Page Header/Footer → SVG/PDF) e suporte ao visual `paginatedReport` no canvas. |
| Power Apps & Power Automate visuals | Placeholder em `pbi-render`. | Suporte opt-in via iframe sandboxed autenticado (usando sessão Entra ID da Spec 11) passando o contexto de dados filtrado do visual (`PowerBIIntegration.Data`). |
| Conectores Customizados (`.mez` / `.pqx`) | `crates/pbi-core/src/reader/extension.rs` lista entradas ZIP; `pbi-m` não carrega seções de `.mez`/`.pqx`. | Permitir carregamento opt-in (com verificação de assinatura/diretório confiável configurado em Options) dos módulos `.pq` embutidos no `.mez`/`.pqx` dentro do ambiente `pbi-m`, sujeitos ao Formula Firewall e política de rede de `pbi-net`. |

---

## 3. Arquitetura por Camadas e Modelo de Segurança

- **Política de segurança estrita (opt-in por documento e por capacidade):**
  - Por padrão em documentos não confiáveis, **nenhum código embutido executa** (comportamento fail-safe mantido).
  - Ao abrir um documento com `.pbiviz`, R/Python ou `.mez`, o app exibe barra de confiança explícita (*"Enable custom visuals / Enable script visuals for this file"*), registrando aprovação por hash/caminho no perfil do usuário.
- **L2 (`pbi-core`)**:
  - Extração validada de recursos `.pbiviz` (`resources/*.js`, `*.css`, `capabilities.json`, `pbiviz.json` com limites de tamanho e zero path traversal) e carregamento de módulos `.pq` de `.mez`/`.pqx`.
  - Expansão de `crates/pbi-core/src/reader/rdl.rs` para AST renderizável (DataSets, Tablix, Textbox, Parameters, Page layout).
- **L4 (`pbi-render`)**:
  - `crates/pbi-render/src/dataview_pbi_js.rs`: serializador do `DataView` interno para o formato JSON da Power BI Visuals API (`metadata`, `categorical`, `table`, `matrix`, `single`, `tree` + `selectionIds`).
  - `crates/pbi-render/src/visuals/rdl_render.rs`: motor de renderização de relatórios paginados RDL para `Scene` (SVG/PNG/PDF).
  - Suporte em `visuals/mod.rs` para `scriptVisual` / `pythonVisual` incorporando a imagem PNG/SVG produzida pelo executor (quando habilitado) ou placeholder informativo (quando bloqueado).
- **L5 (`pbi-ops`)**:
  - `ext.pbiviz.{import,list,remove,trust,getDataView}`
  - `ext.script.{configure,trust,run}` (subprocesso Rscript / python3 com timeout, `RLIMIT_AS` / job object, cwd isolado, sem herdar variáveis de ambiente sensíveis como `DASHCRAFT_AI_API_KEY`).
  - `ext.connector.{listCustom,trustCustom}`
- **L6 (`app`)**:
  - `app/src/components/views/CustomVisualSandbox.svelte`: iframe com `sandbox="allow-scripts"` (sem `allow-same-origin` nem acesso a `window.__TAURI__`), CSP estrita (`default-src 'none'; script-src 'unsafe-inline' blob:; style-src 'unsafe-inline'; img-src data: blob:;`), canal `MessageChannel` estruturado para `update(options)`, `selectionManager.select(ids)` → `canvas.click`, `tooltipService.show/hide` → tooltip do canvas, e `launchUrl` → diálogo de confirmação de URL.
  - `app/src/components/views/ScriptEditorDrawer.svelte`: editor de código R/Python acoplado à parte inferior do `ReportView.svelte` quando um `scriptVisual`/`pythonVisual` está selecionado, com cabeçalho gerado automaticamente (`# dataset = pandas.DataFrame(...)`), botão **Run**, log de stdout/stderr e seletor de ambiente.
  - Aba *Security / Scripting* em `OptionsDialog.svelte` (detecção automática de `python3`/`Rscript`, timeouts, política de confiança de `.pbiviz` e `.mez`).

---

## 4. Contratos de Domínio (`pbi-ops`)

| Comando | Parâmetros (`camelCase`, `deny_unknown_fields`) | Retorno |
|---|---|---|
| `ext.pbiviz.import` | `{ docId, filePath }` | `{ revision, guid, name, version, capabilities }` |
| `ext.pbiviz.getUpdatePayload` | `{ docId, report?, page, visual, width, height }` | `{ visualGuid, bundleJs, bundleCss, updateOptionsJson }` |
| `ext.script.configure` | `{ rHome?, pythonHome?, timeoutSeconds?, maxMemoryMb? }` | `{ rVersion?, pythonVersion?, valid }` |
| `ext.script.setCode` | `{ docId, report?, page, visual, language: "r" \| "python", script: string }` | `{ revision }` |
| `ext.script.execute` | `{ docId, report?, page, visual, approvedHash: string }` | `{ imageBase64?, mimeType?, stdout, stderr, durationMs, error? }` |
| `ext.rdl.renderPage` | `{ docId, rdlPath?, parameters?, pageIndex: number }` | `{ svg, pageCount, warnings }` |

---

## 5. Isolamento e Proteções Obrigatórias

1. **Custom Visuals (`.pbiviz`):**
   - Nenhuma permissão de rede por padrão (`connect-src 'none'`), nenhum acesso ao filesystem, keychain ou IPC Tauri.
   - Watchdog de travamento: se o visual não responder ao handshake/update em 5 s, o sandbox é encerrado e substituído por aviso recuperável sem travar a UI.
   - Exportação PNG/PDF/PPTX captura snapshot do visual renderizado (quando aprovado) ou fallback explícito em modo CLI headless.
2. **Scripts R e Python:**
   - Exige aprovação explícita vinculada ao hash SHA-256 do script (qualquer edição externa invalida a aprovação até o usuário revisar novamente).
   - Ambiente sanitizado: limpa env vars sensíveis antes de spawn; executa com `stdin = null`, timeout configurável (padrão 30 s) e diretório temporário dedicado limpo após execução.
3. **Conectores `.mez` / `.pqx`:**
   - Avaliados exclusivamente dentro da VM segura de `pbi-m` (sem execução de binários nativos) e sujeitos ao mesmo sistema de consentimento de hosts de `pbi-net`.

---

## 6. Critérios de Aceite

- [ ] Importar um `.pbiviz` compatível com a Power BI Visuals API renderiza o visual no canvas dentro do iframe sandboxed, atualiza ao mudar slicers/filtros, dispara cross-filter via `ISelectionManager` e exibe tooltips via `ITooltipService`, com zero acesso ao IPC Tauri.
- [ ] Visuais R e Python executam scripts após opt-in/aprovação por hash, renderizam gráficos (`matplotlib`/`ggplot2`) no canvas, respeitam filtros do relatório e exibem erros de script sem travar o app.
- [ ] Relatórios `.rdl` renderizam tabelas/textboxes/parâmetros via `ext.rdl.renderPage`.
- [ ] Conectores `.mez`/`.pqx` confiáveis carregam suas funções M no `pbi-m` e funcionam em `Get Data`.
- [ ] Por padrão (sem opt-in), nenhum `.pbiviz`, script R/Python ou `.mez` é executado automaticamente.

---

## 7. Plano de Testes Automatizados

- **Segurança e Sandbox (`crates/pbi-ops/tests/`, `app/tests/`):**
  - Teste provando que `ext.script.execute` recusa execução sem `approvedHash` válido e quando o script muda de hash; teste de timeout de loop infinito; teste de sanitização de variáveis de ambiente.
  - Teste de CSP/sandbox do `CustomVisualSandbox` garantindo que tentativas de acesso a `window.parent` / `__TAURI__` / `fetch` são bloqueadas.
- **DataView & RDL (`crates/pbi-render/tests/`):** serialização JSON de `DataView` (categorical, table, matrix, single + selectionIds); renderização de fixtures `.rdl` sintéticas.
- **Fuzzing (`fuzz/`):** fuzz target para extração de `.pbiviz` / `.mez` e parser RDL expandido.
