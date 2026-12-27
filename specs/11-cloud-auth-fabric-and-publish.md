# Spec 11 — Autenticação Entra ID/MSAL, OneLake/Fabric e Publicação Real no Power BI Service

## 1. Objetivo e Escopo

Substituir os fluxos stub de nuvem em `pbi-net` por integração completa e opt-in com o ecossistema **Microsoft Power BI Service** e **Microsoft Fabric**: autenticação interativa **Microsoft Entra ID (OAuth2 + PKCE / Device Code)** com refresh automático no OS Keychain, **Publicação real** (upload multipart de `.pbix` para Power BI Service e Item Definition API TMDL/PBIR para Fabric), **Download / Abertura** de artefatos da nuvem, **OneLake Data Hub** completo com paginação/itens, integração opcional com **Microsoft Purview (MIP)** e conclusão das capacidades restantes de `pbi-ai`.

---

## 2. Estado Atual e Gaps no Código

| Componente | Situação Atual no Código | Gap Exato |
|---|---|---|
| Autenticação (`crates/pbi-net/src/secrets.rs`, `commands.rs`) | Suporta apenas colar manualmente um Bearer token no OS Keychain (`Authorization: Bearer <secret>`), sem refresh nem multi-conta. | Implementar OAuth2 Authorization Code + PKCE (callback loopback `http://127.0.0.1:<port>`) e Device Code flow para Microsoft Entra ID, com gerenciamento de refresh tokens no Keychain, troca de escopos (`powerbi.com`, `api.fabric.microsoft.com`, `storage.azure.com`, `graph.microsoft.com`), seleção de tenant/conta e indicador de sessão no `TitleBar.svelte`. |
| Publicação (`crates/pbi-net/src/commands.rs` — `net.publish.execute`) | Envia POST para `https://api.powerbi.com/v1.0/myorg/imports` com um JSON stub de apenas 4 campos (`{"workspace", "modelName", "tableCount", "reportCount"}`). | Implementar dois backends reais de publicação: (1) **Power BI Service Imports API** (`multipart/form-data` com `.pbix` gerado pela Spec 12 + `nameConflict=CreateOrOverwrite` + polling de status `GET /imports/{id}` até `Succeeded`); (2) **Microsoft Fabric Item Definition API** (`POST /v1/workspaces/{id}/semanticModels` e `/reports` enviando payloads Base64 de TMDL + PBIR diretamente, com polling de operação assíncrona LRO). |
| OneLake Data Hub (`net.onelake.browse`) | Faz um único HTTP GET esperando JSON simples de workspaces; sem paginação, sem listar itens dentro de cada workspace. | Implementar paginação (`continuationToken`), listagem por tipo (`SemanticModel`, `Report`, `Lakehouse`, `Warehouse`, `SQLDatabase`, `Dataflow`, `KQLDatabase`), filtros por workspace/busca/endorsement (*Certified* / *Promoted*) e ações diretas (*Connect*, *Open thin report*, *Download*). |
| Download da nuvem | Inexistente. | Implementar `net.service.download` (`GET /groups/{g}/reports/{r}/Export` → `.pbix` ou Fabric `getDefinition` → projeto PBIP local). |
| Purview Sensitivity Labels (`crates/pbi-ops/src/commands/governance.rs`) | Grava apenas uma anotação local `dashcraft:sensitivityLabel`. | Integrar descoberta de rótulos do tenant via Microsoft Graph/Information Protection API e gravar metadados MIP compatíveis (incluindo herança de rótulo da fonte de dados e aviso em exportação). |
| Capacidades faltantes de `pbi-ai` (`crates/pbi-ai/src/capability.rs`) | Apenas `dax.explain` e `dax.generate` funcionam; `m.generate`, `report.lint` e `chart.suggest` retornam `AiError::Unsupported`. | Implementar `m.generate` (geração/explicação de código M validado por `pbi-m::parse`), `report.lint` (análise semântica + recomendações acionáveis sobre o resultado de `doc.lint`) e `chart.suggest` (sugestão de visual + projeções/medidas a partir de pergunta do usuário), mantendo 100% do fluxo de consentimento e `ai.preview`. |

---

## 3. Arquitetura por Camadas

- **L5 (`pbi-net`)**:
  - `crates/pbi-net/src/auth/`: cliente OAuth2 PKCE + Device Code, cache de access token em memória, persistência segura de refresh token e metadados de conta no OS Keychain (`service = "dashcraft"`), sem nunca gravar tokens em disco em texto claro.
  - `crates/pbi-net/src/service/`:
    - `workspaces.rs`: listagem paginada de Workspaces Power BI / Fabric.
    - `publish_pbix.rs`: upload streaming `multipart/form-data` (removendo o teto de 4 MiB de `UreqTransport` especificamente para uploads autorizados com limite configurável, ex.: 1 GiB, progresso por chunk e `CancellationToken`).
    - `publish_fabric.rs`: empacotamento de `SemanticModel` (TMDL) e `Report` (PBIR) em `ItemDefinition` Base64 + polling `x-ms-operation-id`.
    - `download.rs`: exportação `.pbix` e `getDefinition` Fabric → PBIP.
    - `onelake.rs`: navegação completa de Workspaces → Items → Tabelas/Arquivos OneLake.
    - `purview.rs`: listagem de rótulos de sensibilidade do tenant e aplicação de metadados MIP.
- **L5 (`pbi-ai`)**:
  - `crates/pbi-ai/src/capabilities/{m_generate.rs, report_lint.rs, chart_suggest.rs}` com validação local antes de devolver sugestão ao usuário (nunca auto-aplicado sem confirmação).
- **L6 (`app`)**:
  - Botão **Sign in / Conta** em `TitleBar.svelte` + diálogo de login (OAuth browser / Device Code com código copiável) + gestão de contas em `OptionsDialog.svelte`.
  - Evolução de `PublishDialog.svelte` (seletor de Workspace real, escolha entre *Power BI Service (.pbix)* e *Fabric Item Definition (TMDL/PBIR)*, tratamento de conflito de nome, barra de progresso de upload/LRO, link clicável para abrir no navegador).
  - Novo diálogo **OneLake Data Hub** (`OneLakeHubDialog.svelte`) e **Open from Service**.
  - Integração de `m.generate`, `report.lint` e `chart.suggest` no `PowerQueryEditor.svelte`, `DiagnosticsPanel.svelte` e `AiAssistantPane.svelte`.

---

## 4. Contratos de Domínio (`pbi-net`, `pbi-ai`)

| Comando | Parâmetros (`camelCase`, `deny_unknown_fields`) | Retorno |
|---|---|---|
| `net.auth.signIn` | `{ method: "pkce" \| "deviceCode", tenantId?: string, clientId?: string, scopes?: string[] }` | `{ accountId, userPrincipalName, displayName, tenantId }` (ou `deviceCodePrompt` intermediário) |
| `net.auth.accounts` / `signOut` | `{ accountId? }` | `{ accounts: AccountSummary[] }` |
| `net.onelake.browse` (extensão) | `{ accountId, workspaceId?, itemTypes?: string[], search?, continuationToken? }` | `{ items: OneLakeItem[], continuationToken? }` |
| `net.publish.preview` (extensão) | `{ docId, accountId, workspaceId, targetName, mode: "pbix" \| "fabricDefinition" }` | `{ mode, payloadEstimateBytes, existingConflict: boolean, endpoints[], dataClasses[] }` |
| `net.publish.execute` (extensão) | `{ docId, accountId, workspaceId, targetName, mode: "pbix" \| "fabricDefinition", conflictPolicy: "abort" \| "overwrite" }` | `{ itemId, workspaceId, webUrl, durationMs }` |
| `net.service.download` | `{ accountId, workspaceId, itemId, itemKind: "report" \| "semanticModel", format: "pbix" \| "pbip", outputPath }` | `{ outputPath, bytesWritten, docId? }` |
| `net.purview.labels` | `{ accountId }` | `{ labels: PurviewLabel[] }` |
| `ai.generateM` | `{ docId, query?, prompt, providerId? }` | `{ mCode, parseOk, diagnostics[], previewRequest }` |
| `ai.analyzeLint` | `{ docId, providerId? }` | `{ findings: AiLintAdvice[] }` |
| `ai.suggestVisual` | `{ docId, page?, prompt, providerId? }` | `{ visualType, projections[], suggestedMeasures[], rationale }` |

---

## 5. Segurança, Consentimento e Offline-First

- Todo recurso de `pbi-net` e `pbi-ai` continua **100% opt-in e desligado por padrão**; nenhuma requisição externa é disparada sem consentimento explícito por provedor/host e sem ação do usuário.
- Segredos (refresh tokens, access tokens, chaves) **nunca** entram em logs, snapshots, `Document`, `net.json` ou mensagens de erro — apenas no OS Keychain (`service = "dashcraft"`).
- `net.publish.preview` e `ai.preview` exibem exatamente o destino, payload e classes de dados antes do envio.

---

## 6. Critérios de Aceite

- [ ] Usuário consegue autenticar via Entra ID (PKCE ou Device Code), renovar tokens automaticamente e fazer sign-out limpando o Keychain.
- [ ] `net.publish.execute` publica um projeto real tanto como `.pbix` multipart no Power BI Service quanto como `ItemDefinition` TMDL/PBIR no Microsoft Fabric, com barra de progresso, resolução de conflito e URL final funcional.
- [ ] OneLake Data Hub lista workspaces e itens paginados com filtros e permite conectar ou baixar um modelo/relatório para edição local.
- [ ] `ai.generateM`, `ai.analyzeLint` e `ai.suggestVisual` funcionam com validação local (`pbi-m::parse`, `doc.lint`, `report.visual.capabilities`) e fluxo completo de consentimento.

---

## 7. Plano de Testes Automatizados

- **Mocks HTTP/OAuth locais (`crates/pbi-net/tests/`):** fluxo completo PKCE e Device Code contra servidor local efêmero (troca de código, refresh automático ao receber `401`, expiração); upload multipart PBIX com verificação do boundary/payload e polling LRO; publicação Fabric `ItemDefinition` validando Base64 de cada arquivo TMDL/PBIR; paginação `continuationToken` no OneLake; download respeitando `PathPolicy`.
- **AI (`crates/pbi-ai/tests/`):** testes com `MockProvider` para `m.generate` (incluindo detecção de erro sintático M), `report.lint` e `chart.suggest`, além de verificação de bloqueio sem consentimento.
- **Segurança:** testes garantindo zero vazamento de tokens em `Debug`/`Display`/erros JSON e conformidade com `cargo xtask layers`.
