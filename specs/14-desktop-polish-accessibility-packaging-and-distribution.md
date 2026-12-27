# Spec 14 — Acabamento Desktop Nativo, Múltiplas Janelas, Localização, Acessibilidade e Distribuição 1.0

## 1. Objetivo e Escopo

Entregar o acabamento de produto desktop nativo nível 1.0 em macOS, Windows e Linux: **barra de menus nativa do SO**, suporte a **múltiplas janelas** (abrir Power Query Editor e múltiplos documentos em janelas independentes sincronizadas), **atualização automática opt-in (`tauri-plugin-updater`)**, **internacionalização (i18n)** completa da interface, conformidade **WCAG 2.2 AA** em todas as novas superfícies, **assinatura de código e notarização**, builds **ARM64 para Windows e Linux**, e consolidação dos portões de qualidade 1.0 (CI, fuzzing, performance e auditoria).

---

## 2. Estado Atual e Gaps no Código

| Área | Situação Atual no Código | Gap Exato |
|---|---|---|
| Barra de menus nativa do SO (`app/src-tauri/src/lib.rs`) | Sem `tauri::menu`; apenas ribbon web dentro da webview. | Implementar menus nativos de sistema (macOS menu bar completo: App, File, Edit, View, Model, Window, Help; atalhos nativos sincronizados com o estado do documento ativo). |
| Múltiplas janelas (`app/src-tauri/`) | Aplicativo single-window; `PowerQueryEditor.svelte` abre como modal sobre a janela principal; abrir um 2º arquivo substitui o documento atual. | Suportar múltiplas janelas de documento (`WindowState` por `WebviewWindow` ligado ao `docId` no `Workspace` compartilhado em Rust) e abrir o **Power Query Editor em janela própria** (como no Power BI Desktop), com sincronização de eventos `doc/changed` entre janelas. |
| Auto-updater (`app/src-tauri/tauri.conf.json`) | Sem `tauri-plugin-updater` nem endpoint/UI de verificação de atualização. | Integrar `tauri-plugin-updater` estritamente **opt-in** (desligado por padrão ou acionado manualmente via *Help → Check for updates* / opção em *Options → Updates*), com verificação de assinatura criptográfica (minisign/pubkey). |
| Internacionalização (i18n) (`app/src/`) | Todas as strings da UI estão hardcoded em inglês nos componentes Svelte e em `ribbon.ts`. | Criar camada de i18n tipada (`app/src/lib/i18n/`), extrair 100% das strings visíveis da UI e entregar pacotes completos iniciais (`en-US`, `pt-BR`, `es-ES`, `de-DE`, `fr-FR`, `ja-JP`), com seletor de idioma em *Options → Regional settings* + formatação regional de datas/números na UI. |
| Acessibilidade WCAG 2.2 AA | M6/M7 possuem cobertura Guidepup (NVDA obrigatório, VoiceOver/Orca informativos), mas todas as novas telas das Specs 01–13 precisam de auditoria e cobertura contínua. | Garantir navegação completa por teclado, foco gerenciado, contraste ≥ 4.5:1 (inclusive modo Alto Contraste e Tema Escuro), `prefers-reduced-motion`, anúncios ARIA live e expandir jornadas Guidepup + checklist manual com Narrator/NVDA/VoiceOver/Orca para cobrir Report Authoring, Filters, Format Pane, Power Query, Model View, DAX/TMDL Editors e Publish. |
| Assinatura, Notarização e Plataformas (`.github/workflows/`, `app/src-tauri/`) | Instaladores `.dmg`/`.msi`/`.AppImage` são gerados sem assinatura; sem builds ARM64 para Windows e Linux; scan de arquivos staged fora do CI. | Configurar assinatura e notarização macOS (Apple Developer ID + `xcrun notarytool`), assinatura Windows (Authenticode / Azure Trusted Signing), builds `windows-aarch64` e `linux-aarch64` (AppImage/deb), verificação de licença/SBOM (`cargo-deny` + `license-inventory.py`), scan de vazamento de segredos/dados no CI e gate de performance no app. |

---

## 3. Arquitetura por Camadas

- **L5 (`pbi-ops`)**:
  - `Workspace` já suporta múltiplos `docId` simultâneos; adicionar broadcasting de eventos `doc/changed` filtrado por `docId` para todas as janelas assinantes (ex.: janela do Power Query Editor atualizando a janela do Report View ao clicar *Close & Apply*).
  - Comando `app.update.check` / `app.update.install` (opt-in, nunca automático sem consentimento).
- **L6 (`app/src-tauri`)**:
  - `app/src-tauri/src/menu.rs`: construção do menu nativo (`tauri::menu::MenuBuilder`) com atualização dinâmica de itens habilitados/desabilitados (`Save`, `Undo`, `Redo`, `Cut/Copy/Paste`, `Window list`).
  - `app/src-tauri/src/windows.rs`: gerenciador de janelas (`open_document_window`, `open_power_query_window(doc_id)`, foco em janela já aberta para o mesmo arquivo, confirmação de alterações não salvas por janela ao fechar).
  - `app/src-tauri/tauri.conf.json` e `Cargo.toml`: `tauri-plugin-updater` configurado com `pubkey` e canal de release.
- **L6 (`app/src/`)**:
  - `app/src/lib/i18n/`: `index.ts` (store reativa Svelte 5 `$state`, interpolação tipada, fallback determinístico para `en-US`, pluralização) + `locales/{en-US,pt-BR,es-ES,de-DE,fr-FR,ja-JP}.json` + checagem de chaves faltantes no build (`npm run check:i18n`).
  - `app/src/routes/PowerQueryWindow.svelte`: entrypoint dedicado quando a janela é aberta com `?view=powerquery&docId=...`.
  - `OptionsDialog.svelte`: novas abas *Regional settings* (idioma da UI + idioma do modelo) e *Updates* (manual vs. check opt-in + canal stable/beta).
- **Tooling (`xtask/`, `perf/`, `.github/workflows/`)**:
  - Novos cenários de performance em `perf/budgets.toml` cobrindo abertura do app e latência de renderização/interação no canvas (`P14`–`P19` + `P20`–`P23` da Spec 09).
  - Workflow de release multi-plataforma assinado (macOS universal/arm64+x64, Windows x64+arm64, Linux x64+arm64) com publicação do manifesto `latest.json` para o updater e SBOM CycloneDX/SPDX.

---

## 4. Contratos de IPC e Comandos

### 4.1 Novos Comandos Tauri (`app/src-tauri/src/commands.rs` → `bindings.ts`)

- `window_open_document(path: Option<String>) -> Result<String, String>` (abre nova janela vinculada a um `docId` novo ou existente)
- `window_open_power_query(doc_id: String) -> Result<(), String>` (abre ou foca a janela do Power Query Editor daquele documento)
- `window_list() -> Vec<WindowSummary>`
- `menu_sync_state(state: MenuEnableState) -> Result<(), String>`
- `updater_check(channel: String) -> Result<Option<UpdateInfo>, String>` (somente quando opt-in habilitado)
- `updater_install() -> Result<(), String>`

---

## 5. Critérios de Aceite

- [ ] macOS exibe barra de menus nativa completa e funcional; `Cmd+N`, `Cmd+O`, `Cmd+W`, `Cmd+Q`, `Cmd+S`, `Cmd+Z` funcionam nativamente em cada janela.
- [ ] É possível manter 2+ relatórios abertos simultaneamente em janelas separadas e abrir o **Power Query Editor** em janela independente, refletindo *Close & Apply* em tempo real na janela do relatório pai.
- [ ] Interface 100% traduzível sem strings hardcoded (`npm run check:i18n` com 0 chaves faltantes ou órfãs) nos 6 idiomas iniciais (incluindo `pt-BR`).
- [ ] *Check for updates* verifica e aplica atualizações assinadas apenas com opt-in explícito (zero tráfego de rede na inicialização quando desativado).
- [ ] Todas as jornadas críticas (Specs 01–13) passam em WCAG 2.2 AA (contraste, teclado, foco, reduced-motion e testes de leitor de tela NVDA/VoiceOver/Orca + validação manual Narrator).
- [ ] Artefatos de release são gerados e assinados para macOS (arm64/x64 notarizado), Windows (x64/arm64 Authenticode) e Linux (x64/arm64), com `cargo deny check`, `cargo xtask layers`, `cargo xtask perf`, suite fuzzing e scan de segredos 100% verdes.

---

## 6. Plano de Testes Automatizados

- **Rust (`app/src-tauri`):** testes com mock runtime Tauri validando `windows.rs` (multi-documento, bloqueio de fechamento com dirty state, foco em Power Query window) e `menu.rs` (sincronização de estado habilitado/desabilitado).
- **Front-end (`app/`):**
  - `npm run check:i18n`: verifica paridade exata de chaves entre `en-US.json` e todos os demais arquivos de tradução + detector AST de strings hardcoded em templates Svelte.
  - `npm run check:tokens && npm run check:icons && npm run lint && npm run check && npm run build`.
  - Testes E2E/acessibilidade Guidepup expandidos cobrindo os novos fluxos de autoria e multi-janela.
- **CI & Supply Chain:**
  - `cargo fmt --all --check`
  - `cargo xtask layers`
  - `cargo clippy --all-targets --locked -- -D warnings`
  - `cargo clippy -p dashcraft-app --all-targets -- -D warnings`
  - `cargo test --locked --no-fail-fast`
  - `cargo deny check` + `python3 scripts/license-inventory.py --check`
  - `cargo xtask perf --quick` (e baseline completa pré-release)
  - Job noturno de fuzzing cobrindo todos os alvos existentes + novos alvos adicionados nas Specs 05, 06, 07, 12 e 13.
