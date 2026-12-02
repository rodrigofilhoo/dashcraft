<script lang="ts">
  import { onMount, untrack } from 'svelte'
  import {
    Badge,
    Button,
    Checkbox,
    EmptyState,
    FieldRow,
    Icon,
    Notice,
    NumberField,
    Radio,
    Row,
    Section,
    Select,
    Stack,
    Text,
    TextField,
    Tooltip,
    VisuallyHidden,
  } from '../../lib/craft'
  import { CAPABILITY_LABELS, EXPOSURE_LABELS, KIND_LABELS, loadStatus, when } from '../../lib/ai'
  import { hasBackend, ops, type AiStatusOut, type OpsResult, type ProviderKind, type ProviderSettings, type ProviderStatus, type StructuredOutput } from '../../lib/ops'

  // Options → AI: the opt-in AI layer's settings (pbi-ai, docs/AI.md). Every change is one
  // registry command and applies at once: `ai.settings.set` (on/off, providers, default
  // provider, sample rows), `ai.apiKey.set` / `ai.apiKey.clear` (the OS keychain; keys are
  // write-only and never shown again), `ai.consent.revoke`. Consents are granted only from the
  // consent dialog, which shows the exact request first.
  let { status, demo, onstatus }: { status: AiStatusOut | null; demo: boolean; onstatus: (s: AiStatusOut) => void } = $props()

  interface Draft {
    /** The id of the provider being edited; `null` for a new one. */
    original: string | null
    id: string
    idTouched: boolean
    kind: ProviderKind
    label: string
    endpoint: string
    model: string
    deployment: string
    apiVersion: string
    structuredOutput: StructuredOutput | ''
    allowHttp: boolean
  }

  const ENDPOINT_HINT: Record<ProviderKind, string> = {
    openAiCompatible: 'https://api.openai.com/v1 (default)',
    azureOpenAi: 'https://<resource>.openai.azure.com (required)',
    ollama: 'http://127.0.0.1:11434 (default)',
    mock: 'none: answers locally',
  }
  const DEFAULT_IDS: Record<ProviderKind, string> = { openAiCompatible: 'openai', azureOpenAi: 'azure', ollama: 'ollama', mock: 'demo' }
  const ID = /^[a-z0-9][a-z0-9_-]{0,63}$/
  const STRUCTURED_OPTIONS = [
    { value: '', label: 'JSON schema (default)' },
    { value: 'jsonSchema', label: 'JSON schema' },
    { value: 'jsonObject', label: 'JSON object (servers without schema support)' },
    { value: 'none', label: 'Prompt only' },
  ]

  let current = $state.raw<AiStatusOut | null>(untrack(() => status))
  let busy = $state(false)
  let message = $state<{ kind: 'error' | 'info'; text: string } | null>(null)
  let draft = $state<Draft | null>(null)
  let keyFor = $state<string | null>(null)
  let keyValue = $state('')
  let removing = $state<{ id: string; clearKey: boolean } | null>(null)
  let sampleDraft = $state<number | string>(untrack(() => status?.settings.sampleRows ?? 0))

  const settings = $derived(current?.settings ?? null)
  const providers = $derived(settings?.providers ?? [])
  const enabled = $derived(current?.enabled ?? false)
  const kinds = $derived<ProviderKind[]>(demo || draft?.kind === 'mock' ? ['openAiCompatible', 'azureOpenAi', 'ollama', 'mock'] : ['openAiCompatible', 'azureOpenAi', 'ollama'])
  const kindOptions = $derived(kinds.map((k) => ({ value: k, label: KIND_LABELS[k] })))
  const draftErrors = $derived(draft ? validate(draft) : [])
  const sampleNum = $derived(typeof sampleDraft === 'number' ? sampleDraft : sampleDraft.trim() === '' ? NaN : Number(sampleDraft))
  const keychain = keychainName()

  onMount(() => void reload())

  function keychainName(): string {
    const platform = typeof navigator === 'undefined' ? '' : navigator.userAgent
    if (/Mac/i.test(platform)) return 'Keychain'
    if (/Windows/i.test(platform)) return 'Credential Manager'
    return 'the OS keychain'
  }

  async function reload() {
    const s = await loadStatus()
    if (!s) return
    current = s
    sampleDraft = s.settings.sampleRows
    onstatus(s)
  }

  /** Runs one command; reloads the status afterwards. */
  async function act<T>(run: () => Promise<OpsResult<T>>, note?: (value: T) => string | null): Promise<boolean> {
    busy = true
    message = null
    const result = await run()
    busy = false
    if (!result.ok) {
      message = { kind: 'error', text: result.error }
      return false
    }
    const text = note?.(result.value) ?? null
    if (text) message = { kind: 'info', text }
    await reload()
    return true
  }

  function statusOf(id: string): ProviderStatus | undefined {
    return current?.providers.find((p) => p.id === id)
  }

  function usesKey(kind: ProviderKind): boolean {
    return kind === 'openAiCompatible' || kind === 'azureOpenAi'
  }

  function keyLabel(p: ProviderStatus | undefined): string {
    switch (p?.apiKey) {
      case 'keychain':
        return `Key stored in ${keychain}`
      case 'environment':
        return 'Key from DASHCRAFT_AI_API_KEY'
      case 'missing':
        return p.local ? 'No key (not needed for a server on this computer)' : 'No key stored'
      case 'notRequired':
        return 'No key needed'
      default:
        return 'Saved after the provider is saved'
    }
  }

  // ---------------------------------------------------------------------------------------------
  // Providers
  // ---------------------------------------------------------------------------------------------

  function freeId(base: string, except: string | null = null): string {
    const taken = new Set(providers.map((p) => p.id).filter((id) => id !== except))
    if (!taken.has(base)) return base
    for (let n = 2; ; n += 1) if (!taken.has(`${base}-${n}`)) return `${base}-${n}`
  }

  function newProvider() {
    const kind: ProviderKind = 'ollama'
    draft = { original: null, id: freeId(DEFAULT_IDS[kind]), idTouched: false, kind, label: '', endpoint: '', model: '', deployment: '', apiVersion: '', structuredOutput: '', allowHttp: false }
    keyFor = null
  }

  function editProvider(p: ProviderSettings) {
    draft = {
      original: p.id,
      id: p.id,
      idTouched: true,
      kind: p.kind,
      label: p.label ?? '',
      endpoint: p.endpoint ?? '',
      model: p.model ?? '',
      deployment: p.deployment ?? '',
      apiVersion: p.apiVersion ?? '',
      structuredOutput: p.structuredOutput ?? '',
      allowHttp: p.allowHttp ?? false,
    }
    keyFor = null
  }

  function setKind(kind: ProviderKind) {
    if (!draft) return
    draft.kind = kind
    if (draft.original === null && !draft.idTouched) draft.id = freeId(DEFAULT_IDS[kind])
  }

  function validate(d: Draft): string[] {
    const errors: string[] = []
    if (!ID.test(d.id)) errors.push('Id: 1–64 lowercase letters, digits, “-” or “_”, starting with a letter or digit.')
    else if (providers.some((p) => p.id === d.id && p.id !== d.original)) errors.push(`A provider “${d.id}” already exists.`)
    const endpoint = d.endpoint.trim()
    if (endpoint && !/^https?:\/\/\S+$/i.test(endpoint)) errors.push('Endpoint: a URL starting with https:// (or http:// for this computer).')
    if (d.kind === 'azureOpenAi') {
      if (!endpoint) errors.push('Azure OpenAI needs the resource endpoint (https://<resource>.openai.azure.com).')
      if (!d.deployment.trim()) errors.push('Azure OpenAI needs a deployment name.')
    } else if (d.kind !== 'mock' && !d.model.trim()) errors.push('Enter the model name (for example gpt-4.1-mini or qwen2.5-coder:7b).')
    return errors
  }

  function toSettings(d: Draft): ProviderSettings {
    const original = providers.find((p) => p.id === d.original)
    const azure = d.kind === 'azureOpenAi'
    const mock = d.kind === 'mock'
    const opt = (v: string) => (v.trim() === '' ? undefined : v.trim())
    const p: ProviderSettings = {
      id: d.id,
      kind: d.kind,
      label: opt(d.label),
      endpoint: mock ? undefined : opt(d.endpoint),
      // Azure requests name the deployment; a model kept from the file is preserved.
      model: azure ? (original?.kind === d.kind ? (original.model ?? undefined) : undefined) : mock ? undefined : opt(d.model),
      deployment: azure ? opt(d.deployment) : undefined,
      apiVersion: azure ? opt(d.apiVersion) : undefined,
      structuredOutput: mock || d.structuredOutput === '' ? undefined : d.structuredOutput,
      allowHttp: !mock && d.allowHttp ? true : undefined,
    }
    return Object.fromEntries(Object.entries(p).filter(([, v]) => v !== undefined)) as unknown as ProviderSettings
  }

  async function saveDraft() {
    if (!draft || draftErrors.length > 0) return
    const next = toSettings(draft)
    const list = draft.original === null ? [...providers, next] : providers.map((p) => (p.id === draft?.original ? next : p))
    const ok = await act(
      () => ops.aiSettingsSet({ providers: list }),
      (out) => (out.consentsDropped > 0 ? `Saved. ${out.consentsDropped} consent(s) were dropped because the endpoint changed: you will be asked again.` : 'Provider saved.'),
    )
    if (ok) {
      const added = draft.original === null && usesKey(next.kind)
      draft = null
      if (added) keyFor = next.id
    }
  }

  async function remove(id: string, clearKey: boolean) {
    removing = null
    const ok = await act(
      () => ops.aiSettingsSet({ providers: providers.filter((p) => p.id !== id) }),
      (out) => `Removed ${id}${out.consentsDropped > 0 ? ` and its ${out.consentsDropped} consent(s)` : ''}.`,
    )
    if (ok && clearKey) await act(() => ops.aiApiKeyClear({ provider: id }))
  }

  // ---------------------------------------------------------------------------------------------
  // Keys (write-only)
  // ---------------------------------------------------------------------------------------------

  async function saveKey(provider: string) {
    const key = keyValue
    keyValue = ''
    if (!key.trim()) return
    const ok = await act(
      () => ops.aiApiKeySet({ provider, key }),
      (out) => `Key stored in ${keychain} (service “${out.service}”, account “${out.account}”). It is never shown again or written to the settings file.`,
    )
    if (ok) keyFor = null
  }

  async function clearKey(provider: string) {
    await act(
      () => ops.aiApiKeyClear({ provider }),
      (out) => (out.changed ? `Key of ${provider} removed from ${keychain}.` : `There was no key of ${provider} in ${keychain}.`),
    )
  }
</script>

<div class="ai-page" aria-busy={busy}>
  <Stack gap="section">
    <Row gap="item" align="center">
      <Icon name="ai" size="lg" />
      <Text as="h2" role="heading">AI</Text>
    </Row>

    <Notice tone="info" icon="lock" title="Off by default. Nothing leaves this computer unless you allow it.">
      <p class="privacy-copy">
        DashCraft works offline. With AI off it makes no network requests. With AI on, a request goes only to the provider you add here, only for a feature you allowed, and only with the kind of
        data you allowed: <em>model metadata</em> (table, column and measure names, types, descriptions, relationships and DAX), never whole tables. Before the first request to a provider DashCraft
        shows exactly what would be sent and asks you. There is no background activity, no telemetry and no DashCraft server: the provider you choose receives the request under its own terms. A local
        provider (Ollama, LM Studio) keeps everything on this computer.
      </p>
    </Notice>

    {#if demo}
      <Notice tone="warn" icon="info">
        <strong>Demo mode</strong> (<code>DASHCRAFT_AI_MOCK=1</code>, debug build): requests are previewed as configured, but answered with canned text. Nothing is sent.
      </Notice>
    {/if}
    {#if !hasBackend}
      <Text as="p" role="body" shade="muted">AI settings need the desktop app.</Text>
    {/if}
    {#if current?.settingsError}
      <Notice tone="bad">The settings file could not be read, so AI stays off: {current.settingsError}</Notice>
    {/if}
    {#if message}
      <Notice tone={message.kind === 'error' ? 'bad' : 'good'}>{message.text}</Notice>
    {/if}

    <Checkbox
      checked={enabled}
      disabled={busy || !current}
      onchange={(next) => void act(() => ops.aiSettingsSet({ enabled: next }))}
    >
      <Stack gap="tight">
        <Text role="body-strong">Turn on AI features</Text>
        <Text role="body" shade="muted">
          Explain with AI (measures) and Suggest a measure. Turning this off stops every request; your providers and consents are kept.
        </Text>
      </Stack>
    </Checkbox>

    <Section
      title="Providers"
      description="OpenAI-compatible servers (OpenAI, GitHub Models, LM Studio, vLLM, llama.cpp), Azure OpenAI, or Ollama on this computer. The default provider is used unless a feature asks for another."
    >
      {#if providers.length === 0}
        <EmptyState title="No provider yet." />
      {:else}
        <table class="grid">
          <thead>
            <tr>
              <th><Tooltip text="Default provider"><span>Default</span></Tooltip></th>
              <th>Provider</th>
              <th>Endpoint</th>
              <th>Model</th>
              <th>API key</th>
              <th></th>
            </tr>
          </thead>
          <tbody>
            {#each providers as p (p.id)}
              {@const st = statusOf(p.id)}
              <tr>
                <td class="center">
                  <Radio
                    value={p.id}
                    checked={st?.isDefault ?? false}
                    disabled={busy}
                    onselect={() => void act(() => ops.aiSettingsSet({ defaultProvider: p.id }))}
                  >
                    <VisuallyHidden>Use {p.id} by default</VisuallyHidden>
                  </Radio>
                </td>
                <td>
                  <strong>{p.label ?? p.id}</strong>
                  <span class="block"><Text role="label" shade="muted">{p.id} · {KIND_LABELS[p.kind]}</Text></span>
                </td>
                <td>
                  <code class="wrap">{st?.endpoint ?? p.endpoint ?? '—'}</code>
                  {#if st}
                    <Badge size="sm" tone={st.local ? 'accent' : 'warn'}>{st.local ? 'local' : 'remote'}</Badge>
                  {/if}
                </td>
                <td>{st?.model ?? p.model ?? p.deployment ?? '—'}</td>
                <td>
                  <Text role="label">{usesKey(p.kind) ? keyLabel(st) : 'No key needed'}</Text>
                </td>
                <td class="row-actions">
                  <Row gap="tight" justify="end">
                    <Button size="sm" disabled={busy} onclick={() => editProvider(p)}>Edit</Button>
                    {#if usesKey(p.kind)}
                      <Button size="sm" disabled={busy} onclick={() => ((keyFor = p.id), (keyValue = ''), (draft = null))}>
                        {st?.apiKey === 'keychain' ? 'Replace key…' : 'Set key…'}
                      </Button>
                      {#if st?.apiKey === 'keychain'}
                        <Button size="sm" disabled={busy} onclick={() => void clearKey(p.id)}>Clear key</Button>
                      {/if}
                    {/if}
                    <Button size="sm" disabled={busy} onclick={() => (removing = { id: p.id, clearKey: st?.apiKey === 'keychain' })}>
                      Remove
                    </Button>
                  </Row>
                </td>
              </tr>
              {#if removing?.id === p.id}
                <tr class="inline-form">
                  <td colspan="6">
                    <Row gap="item" align="center" wrap>
                      <span>Remove <strong>{p.id}</strong>? Its consents are dropped.</span>
                      {#if st?.apiKey === 'keychain'}
                        <Checkbox bind:checked={removing.clearKey} label={`Also remove its key from ${keychain}`} />
                      {/if}
                      <Button size="sm" variant="danger" disabled={busy} onclick={() => removing && void remove(p.id, removing.clearKey)}>
                        Remove
                      </Button>
                      <Button size="sm" onclick={() => (removing = null)}>Keep</Button>
                    </Row>
                  </td>
                </tr>
              {/if}
              {#if keyFor === p.id}
                <tr class="inline-form">
                  <td colspan="6">
                    <Stack gap="stack">
                      <form class="key-form" onsubmit={(e) => (e.preventDefault(), void saveKey(p.id))}>
                        <div class="key-input">
                          <FieldRow label={`API key for ${p.id}`}>
                            <TextField
                              type="password"
                              bind:value={keyValue}
                              spellcheck={false}
                              placeholder="Paste the key"
                              ariaLabel={`API key for ${p.id}`}
                            />
                          </FieldRow>
                        </div>
                        <Button size="sm" variant="primary" type="submit" disabled={busy || keyValue.trim() === ''}>
                          Save key
                        </Button>
                        <Button size="sm" type="button" onclick={() => ((keyFor = null), (keyValue = ''))}>Cancel</Button>
                      </form>
                      <Text as="p" role="label" shade="muted">
                        Stored only in {keychain} (service <code>dashcraft</code>, account <code>ai:{p.id}</code>), shared with <code>dashcraft ai login</code>. It is write-only: DashCraft never shows it again and never writes it to the settings file.
                      </Text>
                    </Stack>
                  </td>
                </tr>
              {/if}
            {/each}
          </tbody>
        </table>
      {/if}

      {#if draft}
        {@const d = draft}
        <form class="editor" onsubmit={(e) => (e.preventDefault(), void saveDraft())}>
          <Stack gap="item">
            <Text as="h4" role="body-strong">{d.original === null ? 'Add a provider' : `Edit ${d.original}`}</Text>
            <div class="fields">
              <FieldRow label="Kind">
                <Select options={kindOptions} value={d.kind} onchange={(v) => setKind(v as ProviderKind)} ariaLabel="Kind" />
              </FieldRow>
              <FieldRow
                label="Id"
                help={d.original !== null ? 'The id names the consents and the keychain entry: remove and add the provider to change it' : 'Lowercase letters, digits, - and _'}
              >
                <TextField
                  bind:value={d.id}
                  oninput={() => (d.idTouched = true)}
                  readonly={d.original !== null}
                  ariaLabel="Id"
                />
              </FieldRow>
              <FieldRow label="Display name (optional)">
                <TextField bind:value={d.label} placeholder={d.id} ariaLabel="Display name" />
              </FieldRow>
              {#if d.kind !== 'mock'}
                <div class="wide">
                  <FieldRow label="Endpoint">
                    <TextField
                      bind:value={d.endpoint}
                      placeholder={ENDPOINT_HINT[d.kind]}
                      spellcheck={false}
                      ariaLabel="Endpoint"
                    />
                  </FieldRow>
                </div>
              {/if}
              {#if d.kind === 'azureOpenAi'}
                <FieldRow label="Deployment">
                  <TextField bind:value={d.deployment} placeholder="gpt-4o" spellcheck={false} ariaLabel="Deployment" />
                </FieldRow>
                <FieldRow label="API version">
                  <TextField
                    bind:value={d.apiVersion}
                    placeholder="2024-10-21 (default)"
                    spellcheck={false}
                    ariaLabel="API version"
                  />
                </FieldRow>
              {:else if d.kind !== 'mock'}
                <FieldRow label="Model">
                  <TextField
                    bind:value={d.model}
                    placeholder={d.kind === 'ollama' ? 'qwen2.5-coder:7b' : 'gpt-4.1-mini'}
                    spellcheck={false}
                    ariaLabel="Model"
                  />
                </FieldRow>
              {/if}
            </div>
            {#if d.kind !== 'mock'}
              <details class="advanced">
                <summary>Advanced</summary>
                <Stack gap="stack">
                  <FieldRow label="JSON output">
                    <Select options={STRUCTURED_OPTIONS} bind:value={d.structuredOutput} ariaLabel="JSON output" />
                  </FieldRow>
                  <Checkbox bind:checked={d.allowHttp}>
                    Allow plain <code>http</code> to another computer (requests and keys travel unencrypted)
                  </Checkbox>
                </Stack>
              </details>
            {/if}
            {#if d.original !== null && (statusOf(d.original)?.consented.length ?? 0) > 0}
              <Text as="p" role="label" shade="muted">
                Changing the endpoint drops this provider's consents; you will be asked again before the next request.
              </Text>
            {/if}
            {#if draftErrors.length > 0}
              <Notice tone="bad">
                <ul class="draft-errors">
                  {#each draftErrors as e (e)}<li>{e}</li>{/each}
                </ul>
              </Notice>
            {/if}
            <Row gap="item">
              <Button size="sm" variant="primary" type="submit" disabled={busy || draftErrors.length > 0}>
                Save provider
              </Button>
              <Button size="sm" type="button" onclick={() => (draft = null)}>Cancel</Button>
            </Row>
          </Stack>
        </form>
      {:else}
        <div>
          <Button size="sm" icon="add" disabled={busy || !current} onclick={newProvider}>Add provider</Button>
        </div>
      {/if}
    </Section>

    <Section
      title="Sample rows"
      description="At most this many rows of one table may be added to a “Suggest a measure” request when you tick “Include sample rows” (0 = never; at most 100). Row values need their own “sample” consent. Whole tables are never sent."
    >
      <div class="sample">
        <div class="sample-input">
          <NumberField
            bind:value={sampleDraft}
            min={0}
            max={100}
            step={1}
            disabled={busy || !current}
            ariaLabel="Sample rows"
          />
        </div>
        <Tooltip text="0–100 rows">
          <Button
            size="sm"
            disabled={busy || !current || sampleNum === settings?.sampleRows || !Number.isInteger(sampleNum) || sampleNum < 0 || sampleNum > 100}
            onclick={() => void act(() => ops.aiSettingsSet({ sampleRows: sampleNum }), () => 'Sample rows saved.')}
          >
            Apply
          </Button>
        </Tooltip>
      </div>
    </Section>

    <Section
      title="Consents"
      description="What you allowed, per provider endpoint, feature and kind of data. Granted only from the “Allow this AI request?” dialog; revoke to be asked again."
    >
      {#if (current?.consents.length ?? 0) === 0}
        <EmptyState title="No consent recorded: nothing has been allowed." />
      {:else}
        <table class="grid">
          <thead>
            <tr><th>Provider</th><th>Endpoint</th><th>Feature</th><th>Data</th><th>Granted</th><th></th></tr>
          </thead>
          <tbody>
            {#each current?.consents ?? [] as c (`${c.provider}|${c.endpointHost}|${c.capability}`)}
              <tr>
                <td>{c.provider}</td>
                <td>
                  <code class="wrap">{c.endpointHost}</code>
                  <Badge size="sm" tone={c.local ? 'accent' : 'warn'}>{c.local ? 'local' : 'remote'}</Badge>
                </td>
                <td>{CAPABILITY_LABELS[c.capability]}</td>
                <td title={EXPOSURE_LABELS[c.exposure]}>{c.exposure}</td>
                <td><Text role="label">{when(c.grantedAt)}{c.grantedBy ? ` · ${c.grantedBy}` : ''}</Text></td>
                <td class="row-actions">
                  <Button
                    size="sm"
                    disabled={busy}
                    onclick={() => void act(() => ops.aiConsentRevoke({ provider: c.provider, capability: c.capability }), () => 'Consent revoked.')}
                  >
                    Revoke
                  </Button>
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}
    </Section>

    {#if current?.settingsPath}
      <p class="path">
        <Text role="label" shade="muted">Settings file: <code>{current.settingsPath}</code> (never contains keys)</Text>
      </p>
    {/if}
  </Stack>
</div>

<style>
  .ai-page {
    --dc-const-options-page-max-w: 760px; /* const: largura de leitura das páginas de opções */
    max-width: var(--dc-const-options-page-max-w);
  }

  .privacy-copy {
    margin: 0;
  }

  .block {
    display: block;
  }

  .grid {
    width: 100%;
    border-collapse: collapse;
  }

  .grid th {
    padding: var(--dc-space-gap-inline) var(--dc-space-pad-control);
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-control-edge);
    color: var(--dc-text-muted);
    font-family: var(--dc-type-label-family);
    font-size: var(--dc-type-label-size);
    line-height: var(--dc-type-label-line);
    font-weight: var(--dc-type-body-strong-weight);
    text-align: left;
  }

  .grid td {
    padding: var(--dc-space-gap-stack) var(--dc-space-pad-control);
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-border);
    vertical-align: top;
  }

  .center {
    text-align: center;
  }

  .wrap {
    overflow-wrap: anywhere;
  }

  .row-actions {
    white-space: nowrap;
    text-align: right;
  }

  .inline-form td {
    background-color: var(--dc-surface-chrome);
  }

  .key-form {
    display: flex;
    flex-wrap: wrap;
    gap: var(--dc-space-gap-item);
    align-items: flex-end;
  }

  .key-input {
    --dc-const-ai-key-w: 320px; /* const: largura do campo de chave de API */
    width: var(--dc-const-ai-key-w);
    max-width: 100%;
  }

  .editor {
    padding: var(--dc-space-pad-regular) var(--dc-space-pad-segment);
    border: var(--dc-stroke-thin) solid var(--dc-line-control-edge);
    border-radius: var(--dc-radius-surface);
    background-color: var(--dc-surface-chrome);
  }

  .fields {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: var(--dc-space-gap-item) var(--dc-space-gap-section);
  }

  .fields :global(.dc-select) {
    width: 100%;
  }

  .wide {
    grid-column: 1 / -1;
  }

  .advanced summary {
    margin-bottom: var(--dc-space-gap-stack);
    color: var(--dc-text-muted);
    cursor: pointer;
  }

  .draft-errors {
    margin: 0;
    padding-left: var(--dc-space-pad-roomy);
  }

  .sample {
    display: flex;
    gap: var(--dc-space-gap-item);
    align-items: center;
  }

  .sample-input {
    width: var(--dc-size-length-number-md);
  }

  .path {
    margin: 0;
    overflow-wrap: anywhere;
  }
</style>
