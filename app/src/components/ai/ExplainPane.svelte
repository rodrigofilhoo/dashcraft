<script module lang="ts">
  /** The measure the Explain pane is about; a new `seq` runs the request again. */
  export interface ExplainTarget {
    docId: string
    table: string
    measure: string
    expression: string
    seq: number
  }
</script>

<script lang="ts">
  import { onDestroy, untrack } from 'svelte'
  import { Button, Notice, Spinner, Text, Tooltip } from '../../lib/craft'
  import CodeView from '../CodeView.svelte'
  import Markdown from './Markdown.svelte'
  import { failureReason, placeOf, runAi, type AskConsent } from '../../lib/ai'
  import { cancelLatest, type ExplainMeasureOut } from '../../lib/ops'

  // "Explain with AI": runs `ai.explainMeasure` for the target measure (consent dialog first if
  // needed), with progress and Cancel, and shows the summary, the explanation (Markdown, rendered
  // safely), filter-context notes, dependencies, caveats and what the measure references
  // (computed locally). Nothing is written to the model.
  let { target, ask, onoptions }: { target: ExplainTarget; ask: AskConsent; onoptions: () => void } = $props()

  const LATEST = 'ai-explain'

  let phase = $state<'running' | 'done' | 'error' | 'cancelled'>('running')
  let progress = $state('Preparing the request…')
  let result = $state.raw<ExplainMeasureOut | null>(null)
  let error = $state<{ message: string; reason: string | null } | null>(null)
  let copied = $state(false)
  let seq = 0

  $effect(() => {
    void target.seq
    void target.measure
    untrack(() => void run())
  })

  onDestroy(() => {
    seq += 1
    if (phase === 'running') void cancelLatest(LATEST)
  })

  async function run() {
    const mine = ++seq
    const { docId, table, measure } = target
    phase = 'running'
    progress = 'Preparing the request…'
    result = null
    error = null
    const askHere: AskConsent = async (need, preview) => {
      progress = 'Waiting for your permission…'
      const ok = await ask(need, preview)
      // The pane was closed or moved on meanwhile: send nothing.
      if (mine !== seq) return false
      if (ok) progress = 'Sending…'
      return ok
    }
    const r = await runAi('ai.explainMeasure', { docId, measure, table }, { capability: 'dax.explain', docId, measure, table }, askHere, {
      latest: LATEST,
      onProgress: (p) => {
        if (mine === seq) progress = p.message
      },
    })
    if (mine !== seq) return
    if (r.ok) {
      result = r.value
      phase = 'done'
    } else {
      error = { message: r.error, reason: failureReason(r) }
      phase = r.kind === 'cancelled' ? 'cancelled' : 'error'
    }
  }

  async function cancel() {
    progress = 'Cancelling…'
    await cancelLatest(LATEST)
  }

  async function copy() {
    if (!result) return
    try {
      await navigator.clipboard.writeText(result.markdown)
      copied = true
      setTimeout(() => (copied = false), 1200)
    } catch {
      copied = false
    }
  }

  const bullets = (items: string[]) => items.filter((i) => i.trim() !== '').map((i) => `- ${i.trim().replace(/\n/g, ' ')}`).join('\n')
  const needsOptions = $derived(['disabled', 'noProvider', 'unknownProvider', 'apiKeyMissing', 'invalidSettings', 'keychain'].includes(error?.reason ?? ''))
</script>

<section class="explain" aria-label="Explain with AI" aria-busy={phase === 'running'}>
  <header class="object-header">
    <span class="kind"><Text role="caption" tone="accent">Measure</Text></span>
    <h3 title={target.measure}><Text role="heading" as="span">{target.measure}</Text></h3>
    <span class="parent"><Text role="label" shade="muted">in {target.table}</Text></span>
  </header>

  <div class="code-block">
    <CodeView text={target.expression} language="dax" compact />
  </div>

  {#if phase === 'running'}
    <div class="progress" role="status">
      <Spinner size="sm" />
      <span class="progress-text"><Text role="body" shade="muted">{progress}</Text></span>
      <Tooltip text="Stop waiting for the answer" placement="left">
        <Button size="sm" onclick={() => void cancel()}>Cancel</Button>
      </Tooltip>
    </div>
  {:else if phase === 'cancelled'}
    <div class="note" role="status">
      <Text role="body">{error?.message ?? 'Cancelled.'}</Text>
      <Button size="sm" onclick={() => void run()}>Try again</Button>
    </div>
  {:else if phase === 'error' && error}
    <div class="pad">
      <Notice tone="bad">{error.message}</Notice>
    </div>
    <div class="actions">
      {#if needsOptions}
        <Button size="sm" icon="settings" onclick={onoptions}>AI options</Button>
      {/if}
      <Button size="sm" onclick={() => void run()}>Try again</Button>
    </div>
  {:else if result}
    {@const r = result}
    <div class="answer">
      <p class="summary"><Text role="body-strong">{r.summary}</Text></p>
      <Markdown text={r.explanation} />
      {#if r.filterContext.length > 0}
        <div class="subhead"><Text as="h4" role="caption" shade="muted">Filter context</Text></div>
        <Markdown text={bullets(r.filterContext)} />
      {/if}
      {#if r.dependencies.length > 0}
        <div class="subhead"><Text as="h4" role="caption" shade="muted">Dependencies</Text></div>
        <ul class="deps">
          {#each r.dependencies as d, i (i)}
            <li><code>{d.name}</code> <Markdown text={d.note} /></li>
          {/each}
        </ul>
      {/if}
      {#if r.caveats.length > 0}
        <div class="subhead"><Text as="h4" role="caption" shade="muted">Caveats</Text></div>
        <Markdown text={bullets(r.caveats)} />
      {/if}
      <details class="refs">
        <summary><Tooltip text="Computed by DashCraft from the model, not by the AI">References (from the model)</Tooltip></summary>
        <dl>
          {#each [{ label: 'Measures', items: r.references.measures }, { label: 'Columns', items: r.references.columns }, { label: 'Tables', items: r.references.tables }, { label: 'Relationships', items: r.references.relationships }] as group (group.label)}
            {#if group.items.length > 0}
              <dt>{group.label}</dt>
              <dd>{group.items.join('\n')}</dd>
            {/if}
          {/each}
        </dl>
      </details>
    </div>
    <p class="call">
      <Text role="caption" shade="muted">
        AI-generated by <strong>{r.call.provider}</strong>{r.call.model ? ` (${r.call.model})` : ''} at <code>{r.call.endpointHost}</code> — {placeOf(r.call.local)}; {(r.call.durationMs / 1000).toFixed(1)} s. Review before relying on it; nothing was changed in the model.
      </Text>
    </p>
    <div class="actions">
      <Button size="sm" icon="copy" onclick={() => void copy()}>{copied ? 'Copied' : 'Copy as Markdown'}</Button>
      <Tooltip text="Ask again (a new request)">
        <Button size="sm" icon="refresh" onclick={() => void run()}>Explain again</Button>
      </Tooltip>
    </div>
  {/if}
</section>

<style>
  .explain {
    height: 100%;
    overflow: auto;
    padding-bottom: var(--dc-space-pad-roomy);
  }

  .object-header {
    padding: 0 var(--dc-space-pad-segment) var(--dc-space-pad-regular);
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-border);
  }

  .kind {
    display: block;
    font-weight: var(--dc-type-body-strong-weight);
    text-transform: uppercase;
  }

  h3 {
    margin: var(--dc-space-gap-tight) 0 0;
    overflow-wrap: anywhere;
  }

  .parent {
    display: block;
  }

  .code-block,
  .pad {
    margin: var(--dc-space-gap-item) var(--dc-space-pad-segment);
  }

  .progress,
  .note {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-item);
    margin: var(--dc-space-gap-item) var(--dc-space-pad-segment);
  }

  .progress-text {
    flex: 1;
    min-width: 0;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--dc-space-gap-stack);
    margin: var(--dc-space-gap-item) var(--dc-space-pad-segment);
  }

  .answer {
    margin: var(--dc-space-gap-inline) var(--dc-space-pad-segment) 0;
  }

  .summary {
    margin: 0 0 var(--dc-space-gap-item);
  }

  .subhead {
    margin: var(--dc-space-gap-item) 0 var(--dc-space-gap-inline);
    text-transform: uppercase;
  }

  .deps {
    margin: 0;
    padding-left: var(--dc-space-pad-roomy);
  }

  .deps li :global(.markdown) {
    display: inline;
  }

  .deps li :global(.markdown p) {
    display: inline;
  }

  .refs {
    margin: var(--dc-space-gap-item) 0 0;
    border-top: var(--dc-stroke-thin) solid var(--dc-line-border);
  }

  .refs summary {
    padding: var(--dc-space-pad-control) 0;
    color: var(--dc-text-muted);
    cursor: pointer;
  }

  .refs dl {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: var(--dc-space-gap-inline) var(--dc-space-gap-item);
    margin: 0 0 var(--dc-space-gap-stack);
    font-family: var(--dc-type-label-family);
    font-size: var(--dc-type-label-size);
    line-height: var(--dc-type-label-line);
  }

  .refs dt {
    color: var(--dc-text-muted);
  }

  .refs dd {
    margin: 0;
    font-family: var(--dc-type-mono-family);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  .call {
    margin: var(--dc-space-gap-item) var(--dc-space-pad-segment) 0;
  }
</style>
