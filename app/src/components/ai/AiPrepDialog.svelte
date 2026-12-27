<script lang="ts">
  import { onMount } from 'svelte'
  import { Button, Checkbox, Dialog, DialogFooter, Notice, Section, Spinner, Stack, Text, TextArea } from '../../lib/craft'
  import { execute } from '../../lib/ops'

  interface AiPrepOut {
    docId: string
    instructions: string
    allowedTables: string[]
    excludedTables: string[]
    availableTables: string[]
  }

  let {
    docId,
    onopenqna,
    onapplied,
    onclose,
  }: {
    docId: string
    onopenqna?: () => void
    onapplied?: () => void
    onclose: () => void
  } = $props()

  let loading = $state(true)
  let saving = $state(false)
  let error = $state<string | null>(null)
  let instructions = $state('')
  let availableTables = $state<string[]>([])
  let includedTables = $state<Record<string, boolean>>({})
  let synonymCount = $state(0)

  onMount(async () => {
    loading = true
    error = null
    const [prepRes, qnaRes] = await Promise.all([
      execute('ai.prep.get' as never, { docId } as never),
      execute('qna.schema.get' as never, { docId } as never),
    ])
    if (prepRes.ok) {
      const data = prepRes.value as unknown as AiPrepOut
      instructions = data.instructions ?? ''
      availableTables = data.availableTables ?? []
      const allowedSet = new Set(data.allowedTables ?? [])
      const excludedSet = new Set(data.excludedTables ?? [])
      const map: Record<string, boolean> = {}
      for (const t of availableTables) {
        if (allowedSet.size > 0) {
          map[t] = allowedSet.has(t) && !excludedSet.has(t)
        } else {
          map[t] = !excludedSet.has(t)
        }
      }
      includedTables = map
    } else {
      error = prepRes.error
    }
    if (qnaRes.ok) {
      const q = qnaRes.value as unknown as { synonyms?: unknown[] }
      synonymCount = Array.isArray(q.synonyms) ? q.synonyms.length : 0
    }
    loading = false
  })

  function setAllTables(include: boolean) {
    const next: Record<string, boolean> = {}
    for (const t of availableTables) next[t] = include
    includedTables = next
  }

  async function save() {
    saving = true
    error = null
    const selected = availableTables.filter((t) => includedTables[t] !== false)
    const excluded = availableTables.filter((t) => includedTables[t] === false)
    const allowedTables = selected.length === availableTables.length ? [] : selected
    const res = await execute(
      'ai.prep.set' as never,
      { docId, instructions, allowedTables, excludedTables: excluded } as never,
    )
    saving = false
    if (!res.ok) {
      error = res.error
      return
    }
    onapplied?.()
    onclose()
  }
</script>

<Dialog title="Prep model for AI" width={720} {onclose}>
  {#if loading}
    <div class="loading">
      <Spinner size="md" />
      <Text role="body" shade="muted">Loading model AI preparation…</Text>
    </div>
  {:else}
    <Stack gap="item">
      {#if error}
        <Notice tone="bad" title="Could not update AI preparation">{error}</Notice>
      {/if}

      <Section title="AI instructions">
        <Text role="caption" shade="muted">
          Guide how the AI Assistant and local Q&amp;A interpret your semantic model, preferred KPIs, and business definitions. Stored in the model.
        </Text>
        <TextArea
          bind:value={instructions}
          rows={4}
          placeholder="Example: Focus on net revenue after discounts. Prefer the Stores[Region] column for geographic breakdowns."
        />
      </Section>

      <Section title="Included tables ({availableTables.filter((t) => includedTables[t] !== false).length} of {availableTables.length})">
        <div class="scope-actions">
          <Button variant="subtle" size="sm" onclick={() => setAllTables(true)}>Select all</Button>
          <Button variant="subtle" size="sm" onclick={() => setAllTables(false)}>Clear all</Button>
        </div>
        <div class="table-grid">
          {#each availableTables as t (t)}
            <label class="table-item">
              <Checkbox
                checked={includedTables[t] !== false}
                onchange={(v) => (includedTables = { ...includedTables, [t]: v })}
              />
              <Text role="body">{t}</Text>
            </label>
          {/each}
        </div>
      </Section>

      <Section title="Linguistic synonyms">
        <div class="synonym-row">
          <Text role="body" shade="muted">
            {synonymCount} synonym group{synonymCount === 1 ? '' : 's'} configured in the model's Q&amp;A linguistic schema.
          </Text>
          {#if onopenqna}
            <Button
              variant="secondary"
              size="sm"
              onclick={() => {
                onclose()
                onopenqna()
              }}
            >
              Edit Q&amp;A synonyms
            </Button>
          {/if}
        </div>
      </Section>
    </Stack>
  {/if}

  {#snippet footer()}
    <DialogFooter>
      <Button variant="secondary" onclick={onclose}>Cancel</Button>
      <Button variant="primary" disabled={loading || saving} onclick={save}>
        {saving ? 'Saving…' : 'Save'}
      </Button>
    </DialogFooter>
  {/snippet}
</Dialog>

<style>
  .loading {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-inline);
    padding: var(--dc-space-pad-roomy) 0;
  }
  .scope-actions {
    display: flex;
    gap: var(--dc-space-gap-inline);
    margin-bottom: var(--dc-space-gap-inline);
  }
  .table-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(22ch, 1fr));
    gap: var(--dc-space-gap-inline);
    max-height: var(--dc-const-consent-req-h);
    overflow-y: auto;
    padding: var(--dc-space-pad-control);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    background: var(--dc-surface-sunken);
  }
  .table-item {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-inline);
    cursor: pointer;
  }
  .synonym-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--dc-space-gap-item);
  }
</style>
