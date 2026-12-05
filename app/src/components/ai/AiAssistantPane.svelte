<script lang="ts">
  import { Badge, Button, Icon, Notice, Spinner, Stack, Text, TextArea } from '../../lib/craft'
  import { execute } from '../../lib/ops'
  import Markdown from './Markdown.svelte'

  export interface AiSuggestedField {
    role: string
    table: string
    field: string
    isMeasure: boolean
  }

  export interface AiSuggestedVisual {
    visualType: string
    title: string
    fields: AiSuggestedField[]
  }

  export interface AiSuggestedMeasure {
    table: string
    name: string
    expression: string
  }

  interface AiAssistOut {
    docId: string
    mode: 'local'
    answer: string
    matchedVerifiedAnswer?: { id: string; phrases: string[]; table?: string | null; measure?: string | null } | null
    suggestedVisual?: AiSuggestedVisual | null
    suggestedMeasure?: AiSuggestedMeasure | null
    usedTables: string[]
  }

  let {
    docId,
    aiReady,
    onaddvisual,
    oncreatemeasure,
    onopenprep,
    onopenverified,
    onoptions,
  }: {
    docId: string
    aiReady: boolean
    onaddvisual?: (visual: AiSuggestedVisual) => void | Promise<void>
    oncreatemeasure?: (measure: AiSuggestedMeasure) => void | Promise<void>
    onopenprep?: () => void
    onopenverified?: () => void
    onoptions: () => void
  } = $props()

  let prompt = $state('')
  let running = $state(false)
  let error = $state<string | null>(null)
  let result = $state.raw<AiAssistOut | null>(null)
  let applying = $state(false)

  const QUICK_PROMPTS = [
    'Summarize this model',
    'Show total sales by category',
    'Trend over time by date',
    'Suggest a DAX measure',
  ]

  async function ask(text?: string) {
    const q = (text ?? prompt).trim()
    if (!q) return
    if (text) prompt = text
    running = true
    error = null
    const res = await execute('ai.assist' as never, { docId, prompt: q, mode: 'local' } as never)
    running = false
    if (!res.ok) {
      error = res.error
      return
    }
    result = res.value as unknown as AiAssistOut
  }

  async function applyVisual() {
    if (!result?.suggestedVisual || !onaddvisual) return
    applying = true
    await onaddvisual(result.suggestedVisual)
    applying = false
  }

  async function applyMeasure() {
    if (!result?.suggestedMeasure || !oncreatemeasure) return
    applying = true
    await oncreatemeasure(result.suggestedMeasure)
    applying = false
  }
</script>

<div class="ai-pane">
  <div class="toolbar-links">
    {#if onopenprep}
      <Button variant="subtle" size="sm" onclick={onopenprep}>Prep model</Button>
    {/if}
    {#if onopenverified}
      <Button variant="subtle" size="sm" onclick={onopenverified}>Verified answers</Button>
    {/if}
    <Button variant="subtle" size="sm" onclick={onoptions}>AI options</Button>
  </div>

  <div class="chips">
    {#each QUICK_PROMPTS as qp (qp)}
      <Button variant="secondary" size="sm" onclick={() => ask(qp)}>{qp}</Button>
    {/each}
  </div>

  <Stack gap="stack">
    <TextArea
      bind:value={prompt}
      rows={3}
      placeholder="Ask about your model, request a visual, or ask for a DAX measure…"
      onkeydown={(e) => {
        if ((e.metaKey || e.ctrlKey) && e.key === 'Enter') {
          e.preventDefault()
          void ask()
        }
      }}
    />
    <div class="ask-row">
      <Text role="caption" shade="muted">
        {aiReady ? 'Local analysis + AI provider ready' : 'Local offline analysis (no data leaves device)'}
      </Text>
      <Button variant="primary" size="sm" disabled={running || !prompt.trim()} onclick={() => ask()}>
        <Icon name="ai" size="sm" />
        {running ? 'Thinking…' : 'Ask'}
      </Button>
    </div>
  </Stack>

  {#if running}
    <div class="loading">
      <Spinner size="sm" />
      <Text role="caption" shade="muted">Analyzing model metadata &amp; verified answers…</Text>
    </div>
  {:else if error}
    <Notice tone="bad" title="Assistant error">{error}</Notice>
  {:else if result}
    <div class="response">
      <div class="badges">
        <Badge tone="neutral">Local analysis</Badge>
        {#if result.matchedVerifiedAnswer}
          <Badge tone="accent">Verified answer</Badge>
        {/if}
      </div>

      <Markdown text={result.answer} />

      {#if result.suggestedVisual}
        <div class="card">
          <div class="card-head">
            <Text role="label">{result.suggestedVisual.title}</Text>
            <Badge tone="neutral">{result.suggestedVisual.visualType}</Badge>
          </div>
          <div class="fields">
            {#each result.suggestedVisual.fields as f (`${f.role}-${f.table}-${f.field}`)}
              <Text role="caption" shade="muted">{f.role}: {f.table}[{f.field}]</Text>
            {/each}
          </div>
          {#if onaddvisual}
            <Button variant="primary" size="sm" disabled={applying} onclick={applyVisual}>
              Add visual to page
            </Button>
          {/if}
        </div>
      {/if}

      {#if result.suggestedMeasure}
        <div class="card">
          <div class="card-head">
            <Text role="label">{result.suggestedMeasure.table}[{result.suggestedMeasure.name}]</Text>
            <Badge tone="neutral">DAX</Badge>
          </div>
          <pre class="code">{result.suggestedMeasure.expression}</pre>
          {#if oncreatemeasure}
            <Button variant="primary" size="sm" disabled={applying} onclick={applyMeasure}>
              Create measure
            </Button>
          {/if}
        </div>
      {/if}
    </div>
  {/if}
</div>

<style>
  .ai-pane {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-item);
    padding: var(--dc-space-pad-regular);
    overflow-y: auto;
    height: 100%;
  }
  .toolbar-links {
    display: flex;
    flex-wrap: wrap;
    gap: var(--dc-space-gap-tight);
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: var(--dc-space-gap-tight);
  }
  .ask-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--dc-space-gap-inline);
  }
  .loading {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-inline);
  }
  .response {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-item);
  }
  .badges {
    display: flex;
    flex-wrap: wrap;
    gap: var(--dc-space-gap-tight);
  }
  .card {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-inline);
    padding: var(--dc-space-pad-regular);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    background: var(--dc-surface-sunken);
  }
  .card-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--dc-space-gap-inline);
  }
  .fields {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
  }
  .code {
    margin: 0;
    padding: var(--dc-space-pad-control);
    border-radius: var(--dc-radius-control);
    background: var(--dc-surface-panel);
    font-family: var(--dc-type-mono-family);
    font-size: var(--dc-type-mono-size);
    overflow-x: auto;
  }
</style>
