<script lang="ts">
  import { onMount } from 'svelte'
  import { Badge, Button, Dialog, DialogFooter, FieldRow, Notice, Section, Select, Spinner, Stack, Text, TextArea, TextField } from '../../lib/craft'
  import { execute } from '../../lib/ops'
  import type { TableDto } from '../../lib/bindings'

  interface VerifiedAnswer {
    id: string
    phrases: string[]
    table?: string | null
    measure?: string | null
    pageName?: string | null
    visualId?: string | null
    answer?: string | null
  }

  let {
    docId,
    tables,
    onapplied,
    onclose,
  }: {
    docId: string
    tables: TableDto[]
    onapplied?: () => void
    onclose: () => void
  } = $props()

  let loading = $state(true)
  let saving = $state(false)
  let error = $state<string | null>(null)
  let answers = $state<VerifiedAnswer[]>([])

  let editId = $state('')
  let phrasesText = $state('')
  let selectedTable = $state('')
  let selectedMeasure = $state('')
  let customAnswer = $state('')

  const tableOptions = $derived([
    { value: '', label: '(None)' },
    ...tables.map((t) => ({ value: t.name, label: t.name })),
  ])

  const measureOptions = $derived.by(() => {
    const t = tables.find((tbl) => tbl.name === selectedTable)
    if (!t) return [{ value: '', label: '(None)' }]
    return [{ value: '', label: '(None)' }, ...t.measures.map((m) => ({ value: m.name, label: m.name }))]
  })

  onMount(async () => {
    loading = true
    const res = await execute('ai.verifiedAnswers.list' as never, { docId } as never)
    if (res.ok) {
      const data = res.value as unknown as { answers?: VerifiedAnswer[] }
      answers = data.answers ?? []
    } else {
      error = res.error
    }
    if (tables.length > 0) {
      selectedTable = tables[0].name
      if (tables[0].measures.length > 0) selectedMeasure = tables[0].measures[0].name
    }
    loading = false
  })

  function startNew() {
    editId = ''
    phrasesText = ''
    customAnswer = ''
  }

  function loadForEdit(va: VerifiedAnswer) {
    editId = va.id
    phrasesText = va.phrases.join(', ')
    selectedTable = va.table ?? ''
    selectedMeasure = va.measure ?? ''
    customAnswer = va.answer ?? ''
  }

  async function saveAnswer() {
    const phrases = phrasesText
      .split(',')
      .map((s) => s.trim())
      .filter((s) => s.length > 0)
    if (phrases.length === 0) {
      error = 'Enter at least one trigger phrase (comma-separated).'
      return
    }
    saving = true
    error = null
    const id = editId || `va-${Date.now()}`
    const payload: VerifiedAnswer = {
      id,
      phrases,
      table: selectedTable || null,
      measure: selectedMeasure || null,
      answer: customAnswer.trim() || null,
    }
    const res = await execute('ai.verifiedAnswers.upsert' as never, { docId, answer: payload } as never)
    saving = false
    if (!res.ok) {
      error = res.error
      return
    }
    const data = res.value as unknown as { answers?: VerifiedAnswer[] }
    answers = data.answers ?? []
    startNew()
    onapplied?.()
  }

  async function removeAnswer(id: string) {
    saving = true
    error = null
    const res = await execute('ai.verifiedAnswers.remove' as never, { docId, id } as never)
    saving = false
    if (!res.ok) {
      error = res.error
      return
    }
    const data = res.value as unknown as { answers?: VerifiedAnswer[] }
    answers = data.answers ?? []
    if (editId === id) startNew()
    onapplied?.()
  }
</script>

<Dialog title="Verified answers" width={760} {onclose}>
  {#if loading}
    <div class="loading">
      <Spinner size="md" />
      <Text role="body" shade="muted">Loading verified answers…</Text>
    </div>
  {:else}
    <Stack gap="item">
      {#if error}
        <Notice tone="bad" title="Error">{error}</Notice>
      {/if}

      <Section title="Configured verified answers ({answers.length})">
        {#if answers.length === 0}
          <Text role="body" shade="muted">
            No verified answers yet. Map common questions or phrases to trusted measures so the AI Assistant and Q&amp;A return consistent answers.
          </Text>
        {:else}
          <div class="list">
            {#each answers as va (va.id)}
              <div class="item">
                <div class="item-main">
                  <div class="phrases">
                    {#each va.phrases as p (p)}
                      <Badge tone="neutral">{p}</Badge>
                    {/each}
                  </div>
                  {#if va.table && va.measure}
                    <Text role="caption" shade="muted">Target: {va.table}[{va.measure}]</Text>
                  {/if}
                  {#if va.answer}
                    <Text role="caption">{va.answer}</Text>
                  {/if}
                </div>
                <div class="item-actions">
                  <Button variant="subtle" size="sm" onclick={() => loadForEdit(va)}>Edit</Button>
                  <Button variant="subtle" size="sm" disabled={saving} onclick={() => removeAnswer(va.id)}>Remove</Button>
                </div>
              </div>
            {/each}
          </div>
        {/if}
      </Section>

      <Section title={editId ? 'Edit verified answer' : 'Add verified answer'}>
        <Stack gap="row">
          <FieldRow label="Trigger phrases">
            <TextField
              bind:value={phrasesText}
              placeholder="total sales, net revenue, sales amount (comma-separated)"
            />
          </FieldRow>
          <FieldRow label="Table">
            <Select bind:value={selectedTable} options={tableOptions} />
          </FieldRow>
          <FieldRow label="Measure">
            <Select bind:value={selectedMeasure} options={measureOptions} />
          </FieldRow>
          <FieldRow label="Answer note">
            <TextArea
              bind:value={customAnswer}
              rows={2}
              placeholder="Optional explanation shown when this phrase matches."
            />
          </FieldRow>
          <div class="form-actions">
            {#if editId}
              <Button variant="subtle" size="sm" onclick={startNew}>Cancel edit</Button>
            {/if}
            <Button variant="primary" size="sm" disabled={saving} onclick={saveAnswer}>
              {saving ? 'Saving…' : editId ? 'Update answer' : 'Add verified answer'}
            </Button>
          </div>
        </Stack>
      </Section>
    </Stack>
  {/if}

  {#snippet footer()}
    <DialogFooter>
      <Button variant="secondary" onclick={onclose}>Close</Button>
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
  .list {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-inline);
    max-height: var(--dc-const-consent-req-h);
    overflow-y: auto;
  }
  .item {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--dc-space-gap-item);
    padding: var(--dc-space-pad-control) var(--dc-space-pad-regular);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    background: var(--dc-surface-sunken);
  }
  .item-main {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
    min-width: 0;
  }
  .phrases {
    display: flex;
    flex-wrap: wrap;
    gap: var(--dc-space-gap-tight);
  }
  .item-actions,
  .form-actions {
    display: flex;
    gap: var(--dc-space-gap-inline);
    justify-content: flex-end;
  }
</style>
