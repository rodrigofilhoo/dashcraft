<script lang="ts">
  import { onDestroy, untrack } from 'svelte'
  import { Button, Checkbox, Dialog, FieldRow, Icon, Notice, Row, Select, Spinner, Stack, Text, TextArea, Tooltip } from '../../lib/craft'
  import CodeView from '../CodeView.svelte'
  import Markdown from './Markdown.svelte'
  import { failureReason, placeOf, runAi, type AskConsent } from '../../lib/ai'
  import { daxColumnRef } from '../../lib/model'
  import { cancelLatest, ops, type AiStatusOut, type GenerateMeasureOut } from '../../lib/ops'

  // "Suggest a measure" (Home / Modeling → AI): a request in plain language → `ai.generateMeasure`
  // (consent dialog first if needed) → the suggested DAX, parsed locally with diagnostics. The
  // suggestion is never written to the model: copy it, open it in the DAX query view, or evaluate
  // it locally (`dax.query`, no AI call).
  let {
    docId,
    tables,
    initialTable,
    status,
    ask,
    onclose,
    onoptions,
    onopenquery,
    ondatachanged,
  }: {
    docId: string
    tables: string[]
    initialTable: string | null
    status: AiStatusOut | null
    ask: AskConsent
    onclose: () => void
    onoptions: () => void
    /** Opens a query in the DAX query view. */
    onopenquery: (query: string) => void
    /** The data was loaded by an evaluation. */
    ondatachanged: () => void
  } = $props()

  const LATEST = 'ai-generate'
  const EVAL = 'ai-evaluate'
  const SUGGESTION = '__DashCraftSuggestion'

  let prompt = $state('')
  let table = $state(untrack(() => initialTable ?? ''))
  let provider = $state('')
  let withSample = $state(false)
  let running = $state(false)
  let progress = $state('')
  let result = $state.raw<GenerateMeasureOut | null>(null)
  let error = $state<{ message: string; reason: string | null } | null>(null)
  let evaluation = $state<{ running: boolean; value: string | null; error: string | null } | null>(null)
  let seq = 0

  const providers = $derived(status?.providers ?? [])
  const sampleRows = $derived(status?.sampleRows ?? 0)
  const canSend = $derived(prompt.trim() !== '' && prompt.length <= 4000 && !running)
  const needsOptions = $derived(['disabled', 'noProvider', 'unknownProvider', 'apiKeyMissing', 'invalidSettings', 'keychain'].includes(error?.reason ?? ''))
  const errors = $derived(result?.diagnostics.filter((d) => d.severity === 'error') ?? [])
  const tableOptions = $derived([{ value: '', label: '(any)' }, ...tables.map((t) => ({ value: t, label: t }))])
  const providerOptions = $derived([
    { value: '', label: 'Default' },
    ...providers.map((p) => ({ value: p.id, label: `${p.label ?? p.id}${p.local ? ' (local)' : ''}` })),
  ])

  onDestroy(() => {
    seq += 1
    if (running) void cancelLatest(LATEST)
    if (evaluation?.running) void cancelLatest(EVAL)
  })

  async function suggest() {
    if (!canSend) return
    const mine = ++seq
    running = true
    progress = 'Preparing the request…'
    result = null
    error = null
    evaluation = null
    const params = {
      docId,
      prompt: prompt.trim(),
      table: table || null,
      provider: provider || null,
      sampleRows: withSample && table && sampleRows > 0 ? sampleRows : null,
    }
    const askHere: AskConsent = async (need, preview) => {
      progress = 'Waiting for your permission…'
      const ok = await ask(need, preview)
      if (mine !== seq) return false
      if (ok) progress = 'Sending…'
      return ok
    }
    const r = await runAi('ai.generateMeasure', params, { capability: 'dax.generate', ...params }, askHere, {
      latest: LATEST,
      onProgress: (p) => {
        if (mine === seq) progress = p.message
      },
    })
    if (mine !== seq) return
    running = false
    if (r.ok) result = r.value
    else error = { message: r.error, reason: failureReason(r) }
  }

  function evaluationQuery(r: GenerateMeasureOut): string {
    return `DEFINE\n\tMEASURE ${daxColumnRef(r.table, SUGGESTION)} =\n\t\t${r.expression.trim().replaceAll('\n', '\n\t\t')}\n\nEVALUATE\n\tROW("${r.name.replaceAll('"', '""')}", [${SUGGESTION}])\n`
  }

  /** Evaluates the suggestion over the loaded data (unfiltered); local only, nothing is sent. */
  async function evaluate() {
    if (!result) return
    const query = evaluationQuery(result)
    evaluation = { running: true, value: null, error: null }
    const r = await ops.daxQuery({ docId, query, maxRows: 1, formatted: true, blankAsNull: true }, { latest: EVAL })
    if (!evaluation) return
    if (r.ok) {
      const cell = r.value.tables[0]?.rows[0]?.[0]
      evaluation = { running: false, value: cell == null ? '(Blank)' : String(cell), error: null }
    } else evaluation = { running: false, value: null, error: r.error }
    ondatachanged()
  }

  function keydown(event: KeyboardEvent) {
    if (event.key === 'Enter' && (event.ctrlKey || event.metaKey)) {
      event.preventDefault()
      void suggest()
    }
  }
</script>

<Dialog title="Suggest a measure (AI)" width={720} {onclose}>
  <Stack gap="item">
    <Notice tone="info">
      Suggestions are <strong>never written to the model</strong>. DashCraft checks the DAX with its own parser; copy it, or open it in the DAX query view.
    </Notice>

    <FieldRow label="Describe the measure">
      <TextArea
        bind:value={prompt}
        rows={3}
        maxlength={4000}
        placeholder="e.g. Share of orders shipped late, as a percentage"
        onkeydown={keydown}
        disabled={running}
        ariaLabel="Describe the measure"
      />
    </FieldRow>

    <div class="row">
      <div class="select-field">
        <FieldRow label="Home table">
          <Select options={tableOptions} bind:value={table} disabled={running} ariaLabel="Home table" />
        </FieldRow>
      </div>
      {#if providers.length > 1}
        <div class="select-field">
          <FieldRow label="Provider">
            <Select options={providerOptions} bind:value={provider} disabled={running} ariaLabel="Provider" />
          </FieldRow>
        </div>
      {/if}
    </div>

    {#if sampleRows > 0}
      <Tooltip text={table ? 'Sends the first rows of the home table; needs a separate “sample” consent' : 'Choose a home table first'}>
        <Checkbox bind:checked={withSample} disabled={running || !table}>
          Include {sampleRows} sample {sampleRows === 1 ? 'row' : 'rows'} of the home table (row values leave this computer for remote providers)
        </Checkbox>
      </Tooltip>
    {/if}

    {#if running}
      <div class="progress" role="status">
        <Spinner size="sm" />
        <span class="progress-text"><Text role="body" shade="muted">{progress}</Text></span>
        <Button size="sm" onclick={() => void cancelLatest(LATEST)}>Cancel</Button>
      </div>
    {:else if error}
      <Notice tone="bad">
        <Row gap="item" align="center" wrap>
          <span class="error-msg">{error.message}</span>
          {#if needsOptions}
            <Button size="sm" icon="settings" onclick={onoptions}>AI options</Button>
          {/if}
        </Row>
      </Notice>
    {/if}

    {#if result}
      {@const r = result}
      <section class="result" aria-label="Suggestion">
        <Text as="h3" role="body-strong">
          {r.name}
          <Text role="label" shade="muted">in {r.table}{r.formatString ? ` · format ${r.formatString}` : ''}</Text>
        </Text>
        <CodeView text={r.expression} language="dax" label={r.name} />
        {#if r.diagnostics.length > 0}
          <ul class="diagnostics">
            {#each r.diagnostics as d, i (i)}
              <li class={d.severity}>
                <Icon name={d.severity === 'error' ? 'error' : 'warning'} size="sm" />
                <span>{d.line != null ? `Line ${d.line}, column ${d.column ?? 1}: ` : ''}{d.message}{(d.expected ?? []).length > 0 ? ` (expected ${(d.expected ?? []).slice(0, 6).join(', ')})` : ''}</span>
              </li>
            {/each}
          </ul>
        {:else}
          <p class="ok">
            <Icon name="check" size="sm" />
            <Text role="body" tone="accent">Parses as DAX; every table, column and measure it names exists.</Text>
          </p>
        {/if}
        <Markdown text={r.explanation} />
        {#if r.assumptions.length > 0}
          <Text as="h4" role="label" shade="muted">Assumptions</Text>
          <Markdown text={r.assumptions.map((a) => `- ${a.trim().replace(/\n/g, ' ')}`).join('\n')} />
        {/if}
        <div class="eval">
          <Tooltip text="Evaluates the suggestion on this computer over the loaded data (no filters); loads the data first if needed. Nothing is sent.">
            <Button size="sm" icon="play" onclick={() => void evaluate()} disabled={!r.parsed || evaluation?.running}>
              Evaluate locally
            </Button>
          </Tooltip>
          <Tooltip text="Open a DEFINE MEASURE … EVALUATE query in the DAX query view">
            <Button size="sm" icon="code" onclick={() => onopenquery(evaluationQuery(r))}>
              Open in DAX query view
            </Button>
          </Tooltip>
          {#if evaluation?.running}
            <Row gap="inline" align="center">
              <Spinner size="sm" />
              <Text role="body" shade="muted">Evaluating…</Text>
            </Row>
          {:else if evaluation?.error}
            <span class="eval-error"><Text role="body" tone="bad">{evaluation.error}</Text></span>
          {:else if evaluation}
            <Text role="body">Value (no filters): <strong>{evaluation.value}</strong></Text>
          {/if}
        </div>
        <Text as="p" role="caption" shade="muted">
          AI-generated by <strong>{r.call.provider}</strong>{r.call.model ? ` (${r.call.model})` : ''} at <code>{r.call.endpointHost}</code> — {placeOf(r.call.local)}; {(r.call.durationMs / 1000).toFixed(1)} s. Not applied to the model{errors.length > 0 ? '; fix the parse errors before using it' : ''}.
        </Text>
      </section>
    {/if}
  </Stack>

  {#snippet footer()}
    <Button onclick={onclose}>Close</Button>
    <Tooltip text="Ask the AI provider (Ctrl+Enter)">
      <Button variant="primary" onclick={() => void suggest()} disabled={!canSend} loading={running}>
        {result ? 'Suggest again' : 'Suggest'}
      </Button>
    </Tooltip>
  {/snippet}
</Dialog>

<style>
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: var(--dc-space-gap-section);
  }

  .select-field {
    --dc-const-suggest-select-w: 200px; /* const: largura mínima dos seletores de tabela e provedor */
    min-width: var(--dc-const-suggest-select-w);
  }

  .select-field :global(.dc-select) {
    width: 100%;
  }

  .progress {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-item);
  }

  .progress-text {
    flex: 1;
    min-width: 0;
  }

  .error-msg {
    flex: 1;
    overflow-wrap: anywhere;
  }

  .result {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-stack);
    margin-top: var(--dc-space-gap-inline);
    padding-top: var(--dc-space-pad-segment);
    border-top: var(--dc-stroke-thin) solid var(--dc-line-border);
  }

  .diagnostics {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .diagnostics li {
    display: flex;
    gap: var(--dc-space-gap-stack);
    align-items: flex-start;
    margin: var(--dc-space-gap-tight) 0;
  }

  .diagnostics li.error {
    color: var(--dc-status-bad-fg);
  }

  .diagnostics li.warning {
    color: var(--dc-status-warn-fg);
  }

  .ok {
    display: flex;
    gap: var(--dc-space-gap-stack);
    align-items: center;
    margin: 0;
    color: var(--dc-accent-text);
  }

  .eval {
    display: flex;
    flex-wrap: wrap;
    gap: var(--dc-space-gap-item);
    align-items: center;
  }

  .eval-error {
    overflow-wrap: anywhere;
  }
</style>
