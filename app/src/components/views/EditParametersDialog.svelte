<script lang="ts">
  import { Button, Dialog, DialogFooter, EmptyState, Text, TextField } from '../../lib/craft'
  import { runOp } from '../../lib/pqHelpers'
  import type { QueryEntryOut } from '../../lib/ops.gen'

  let {
    open = $bindable(false),
    docId,
    onapplied,
  }: {
    open?: boolean
    docId: string
    onapplied?: (refreshAfter: boolean) => void
  } = $props()

  let params = $state<QueryEntryOut[]>([])
  let draftValues = $state<Record<string, string>>({})
  let loading = $state(false)
  let saving = $state(false)
  let error = $state<string | null>(null)

  $effect(() => {
    if (open && docId) {
      void loadParameters()
    }
  })

  function unquoteM(expr: string): string {
    const trimmed = expr.trim()
    if (trimmed.startsWith('"') && trimmed.endsWith('"') && trimmed.length >= 2) {
      return trimmed.slice(1, -1).replace(/""/g, '"')
    }
    return trimmed
  }

  function formatMValue(raw: string, ptype?: string): string {
    const t = (ptype ?? 'Text').toLowerCase()
    if (t.includes('number') || t.includes('decimal') || t.includes('int')) {
      const n = Number(raw)
      return Number.isFinite(n) ? String(n) : `"${raw.replace(/"/g, '""')}"`
    }
    if (t.includes('logical')) {
      return raw.trim().toLowerCase() === 'true' ? 'true' : 'false'
    }
    return `"${raw.replace(/"/g, '""')}"`
  }

  async function loadParameters() {
    loading = true
    error = null
    try {
      const res = await runOp('query.list', { docId })
      params = res.queries.filter((q) => q.isParameter)
      const next: Record<string, string> = {}
      for (const p of params) {
        next[p.name] = unquoteM(p.mExpression)
      }
      draftValues = next
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
    } finally {
      loading = false
    }
  }

  async function save(refreshAfter: boolean) {
    saving = true
    error = null
    try {
      for (const p of params) {
        const nextVal = formatMValue(draftValues[p.name] ?? '', p.parameterType ?? undefined)
        if (nextVal !== p.mExpression.trim()) {
          await runOp('query.update', {
            docId,
            name: p.name,
            mExpression: nextVal,
          })
        }
      }
      open = false
      onapplied?.(refreshAfter)
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
    } finally {
      saving = false
    }
  }
</script>

{#if open}
<Dialog title="Edit Parameters" width={560} onclose={() => (open = false)}>
  <div class="params-dlg">
    {#if loading}
      <Text role="body" shade="muted">Loading parameters…</Text>
    {:else if params.length === 0}
      <EmptyState icon="parameter" title="This model has no Power Query parameters." />
    {:else}
      <div class="param-list">
        {#each params as p (p.name)}
          <div class="param-row">
            <div class="param-meta">
              <Text role="body-strong">{p.name}</Text>
              <Text role="label" shade="muted">Type: {p.parameterType ?? 'Any'}</Text>
              {#if p.description}
                <Text role="label" shade="muted">{p.description}</Text>
              {/if}
            </div>
            <label class="field-lbl">
              <Text role="label">Current value</Text>
              <TextField bind:value={draftValues[p.name]} ariaLabel="{p.name} value" />
            </label>
          </div>
        {/each}
      </div>
    {/if}

    {#if error}
      <Text role="label" tone="bad">{error}</Text>
    {/if}
  </div>

  {#snippet footer()}
    <DialogFooter>
      <Button variant="secondary" onclick={() => (open = false)} disabled={saving}>Cancel</Button>
      {#if params.length > 0}
        <Button variant="secondary" onclick={() => void save(false)} disabled={saving}>Save</Button>
        <Button variant="primary" onclick={() => void save(true)} disabled={saving}>
          {saving ? 'Applying…' : 'Save & Refresh'}
        </Button>
      {/if}
    </DialogFooter>
  {/snippet}
</Dialog>
{/if}

<style>
  .params-dlg {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-section);
    width: 100%;
  }

  .param-list {
    --dc-const-param-list-h: 340px; /* const: altura máxima da lista de parâmetros */
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-inline);
    max-height: var(--dc-const-param-list-h);
    overflow: auto;
  }

  .param-row {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
    padding: var(--dc-space-pad-regular);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    background: var(--dc-surface-panel);
  }

  .param-meta {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
  }
</style>
