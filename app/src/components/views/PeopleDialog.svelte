<script lang="ts">
  import { Button, Dialog, Notice, Stack, Text } from '../../lib/craft'
  import * as backend from '../../lib/backend'
  import type { PeoplePreview } from '../../lib/backend'
  import type { DerivedColumnOut } from '../../lib/ops'

  // "Parse people field": preview the transform on a text column, then add the parsed column
  // (session only; the source files are never changed).
  let {
    table,
    column,
    onclose,
    onadded,
  }: {
    table: string
    column: string
    onclose: () => void
    onadded: (column: DerivedColumnOut, name: string) => void
  } = $props()

  let preview = $state.raw<PeoplePreview | null>(null)
  let error = $state<string | null>(null)
  let adding = $state(false)

  $effect(() => {
    const [t, c] = [table, column]
    void backend.peoplePreview(t, c, 50).then((result) => {
      if (result.ok) preview = result.value
      else error = result.error
    })
  })

  const OUTCOME: Record<string, string> = {
    names: 'Parsed',
    unparsed: 'Kept as is (not a people list)',
    empty: 'Empty',
  }

  async function add() {
    if (!preview) return
    adding = true
    error = null
    const result = await backend.addPeopleColumn(table, column)
    adding = false
    if (result.ok) onadded(result.value, preview.newColumn)
    else error = result.error
  }
</script>

<Dialog title={`Parse people field — ${table}[${column}]`} width={720} {onclose}>
  <Stack gap="item">
    <Text as="p" role="label" shade="muted">
      Turns people-picker lists such as <code>[{"{"}'firstName': 'Ada', 'lastName': 'Lovelace'{"}"}]</code> into
      <code>Ada Lovelace</code> (several people joined with <code>; </code>). Text that is not a list is kept.
    </Text>
    {#if error}
      <Notice tone="bad">{error}</Notice>
    {/if}
    {#if preview}
      <Text as="p" role="body">
        <strong>{preview.rows.toLocaleString()}</strong> rows:
        <Text tone="accent">{preview.names.toLocaleString()} parsed</Text> ·
        <Text tone={preview.unparsed > 0 ? 'warn' : 'default'}>{preview.unparsed.toLocaleString()} kept as is</Text> ·
        <Text shade="muted">{preview.empty.toLocaleString()} empty</Text>
      </Text>
      <div class="table-scroll">
        <table>
          <thead>
            <tr><th>{column}</th><th>{preview.newColumn}</th></tr>
          </thead>
          <tbody>
            {#each preview.samples as s, i (i)}
              <tr class={s.outcome}>
                <td class="raw" title={s.raw ?? ''}>{s.raw ?? ''}</td>
                <td title={OUTCOME[s.outcome]}>{s.parsed ?? ''}</td>
              </tr>
            {:else}
              <tr><td colspan="2"><Text shade="muted">No non-empty values.</Text></td></tr>
            {/each}
          </tbody>
        </table>
      </div>
      <Text as="p" role="label" shade="muted">
        Adds <strong>{preview.newColumn}</strong> to the grid for this session: it sorts, filters and has statistics, is
        recomputed after each refresh, and is not part of the model or its measures.
      </Text>
    {:else if !error}
      <Text as="p" role="body" shade="muted">Parsing…</Text>
    {/if}
  </Stack>
  {#snippet footer()}
    <Button onclick={onclose}>Cancel</Button>
    <Button
      variant="primary"
      onclick={add}
      disabled={!preview || adding || preview.names === 0}
      loading={adding}
    >
      {adding ? 'Adding…' : `Add “${preview?.newColumn ?? `${column} (parsed)`}”`}
    </Button>
  {/snippet}
</Dialog>

<style>
  .table-scroll {
    --dc-const-people-table-h: 320px; /* const: altura máxima da pré-visualização da coluna */
    max-height: var(--dc-const-people-table-h);
    overflow: auto;
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-surface);
  }

  table {
    width: 100%;
    border-collapse: collapse;
    table-layout: fixed;
    font-family: var(--dc-type-label-family);
    font-size: var(--dc-type-label-size);
    line-height: var(--dc-type-label-line);
  }

  th,
  td {
    padding: var(--dc-space-gap-tight) var(--dc-space-pad-regular);
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-divider);
    overflow: hidden;
    text-align: left;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  th {
    position: sticky;
    top: 0;
    z-index: var(--dc-layer-sticky);
    background-color: var(--dc-surface-chrome);
    font-weight: var(--dc-type-body-strong-weight);
  }

  .raw {
    font-family: var(--dc-type-mono-family);
    font-size: var(--dc-type-mono-size);
    line-height: var(--dc-type-mono-line);
    color: var(--dc-text-muted);
  }

  tr.unparsed td:last-child {
    color: var(--dc-status-warn-fg);
    font-style: italic;
  }
</style>
