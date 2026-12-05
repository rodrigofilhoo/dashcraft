<script lang="ts">
  import { Button, Checkbox, EmptyState, Text, TextField } from '../../lib/craft'
  import type { PageDto, VisualDto } from '../../lib/bindings'

  let {
    page,
    canEdit = false,
    onsetsyncgroup,
  }: {
    page: PageDto | null
    canEdit?: boolean
    onsetsyncgroup?: (visualName: string, groupName: string | null, syncFilter: boolean, syncVisible: boolean) => void
  } = $props()

  const slicers = $derived(
    (page?.visuals ?? []).filter((v) =>
      ['slicer', 'advancedSlicerVisual', 'listSlicer', 'textSlicer', 'filterSlicer'].includes(v.visualType),
    ),
  )

  let drafts = $state<Record<string, { groupName: string; syncFilter: boolean; syncVisible: boolean }>>({})

  function draftFor(v: VisualDto) {
    return drafts[v.name] ?? { groupName: '', syncFilter: true, syncVisible: false }
  }
</script>

<div class="sync-slicers">
  <div class="head">
    <Text role="title" as="span">Sync slicers</Text>
    <Text role="label" shade="muted">Synchronize slicer selections across pages using a sync group name.</Text>
  </div>

  {#if !page}
    <EmptyState title="No active page." />
  {:else if slicers.length === 0}
    <EmptyState title="No slicers on this page." />
  {:else}
    <div class="list">
      {#each slicers as s (s.name)}
        {@const d = draftFor(s)}
        <div class="item">
          <Text role="body-strong">{s.title || s.name}</Text>
          <TextField
            ariaLabel="Sync group"
            size="sm"
            value={d.groupName}
            placeholder="Group name (e.g. Region)"
            disabled={!canEdit}
            onchange={(e) => {
              drafts = { ...drafts, [s.name]: { ...d, groupName: e.currentTarget.value } }
            }}
          />
          <div class="checks">
            <Checkbox
              label="Sync filter"
              checked={d.syncFilter}
              disabled={!canEdit}
              onchange={(checked) => {
                drafts = { ...drafts, [s.name]: { ...d, syncFilter: checked } }
              }}
            />
            <Checkbox
              label="Sync visibility"
              checked={d.syncVisible}
              disabled={!canEdit}
              onchange={(checked) => {
                drafts = { ...drafts, [s.name]: { ...d, syncVisible: checked } }
              }}
            />
          </div>
          <div class="actions">
            <Button
              variant="secondary"
              size="sm"
              disabled={!canEdit}
              onclick={() => onsetsyncgroup?.(s.name, d.groupName.trim() || null, d.syncFilter, d.syncVisible)}
            >
              Apply
            </Button>
            <Button
              variant="subtle"
              size="sm"
              disabled={!canEdit}
              onclick={() => {
                drafts = { ...drafts, [s.name]: { groupName: '', syncFilter: true, syncVisible: false } }
                onsetsyncgroup?.(s.name, null, true, false)
              }}
            >
              Clear
            </Button>
          </div>
        </div>
      {/each}
    </div>
  {/if}
</div>

<style>
  .sync-slicers {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-section);
    padding: var(--dc-space-pad-regular);
  }

  .head {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
  }

  .list {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-section);
  }

  .item {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-item);
    padding: var(--dc-space-pad-control);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
  }

  .checks {
    display: flex;
    gap: var(--dc-space-gap-section);
  }

  .actions {
    display: flex;
    gap: var(--dc-space-gap-item);
  }
</style>
