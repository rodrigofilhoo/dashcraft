<script lang="ts">
  import { Checkbox, Disclosure, EmptyState, Notice, Text, TextField, Tooltip } from '../../lib/craft'
  import type { PageDto, VisualDto } from '../../lib/bindings'

  export interface SyncMatrixRowModel {
    pageName: string
    pageDisplayName: string
    sync: boolean
    visible: boolean
    disabledReason?: string | null
  }

  export interface SyncMatrixModel {
    groupName?: string | null
    suggestedGroupName: string
    fieldChanges: boolean
    filterChanges: boolean
    rows: SyncMatrixRowModel[]
  }

  let {
    page,
    selectedVisual = null,
    canEdit = false,
    onloadmatrix,
    onapplymatrix,
  }: {
    page: PageDto | null
    selectedVisual?: VisualDto | null
    canEdit?: boolean
    onloadmatrix?: (pageName: string, visualName: string) => Promise<SyncMatrixModel | null>
    onapplymatrix?: (
      pageName: string,
      visualName: string,
      groupName: string,
      fieldChanges: boolean,
      filterChanges: boolean,
      pages: { pageId: string; sync: boolean; visible: boolean }[],
    ) => Promise<void>
  } = $props()

  const SLICER_TYPES = new Set(['slicer', 'advancedSlicerVisual', 'listSlicer', 'textSlicer', 'filterSlicer'])

  const activeSlicer = $derived(
    selectedVisual && SLICER_TYPES.has(selectedVisual.visualType)
      ? selectedVisual
      : ((page?.visuals ?? []).find((v) => SLICER_TYPES.has(v.visualType)) ?? null),
  )

  let matrix = $state<SyncMatrixModel | null>(null)
  let loading = $state(false)
  let error = $state<string | null>(null)
  let groupNameInput = $state('')
  let advancedOpen = $state(false)

  $effect(() => {
    const p = page?.name
    const v = activeSlicer?.name
    if (!p || !v || !onloadmatrix) {
      matrix = null
      error = null
      return
    }
    let cancelled = false
    loading = true
    error = null
    void onloadmatrix(p, v)
      .then((m) => {
        if (cancelled) return
        matrix = m
        groupNameInput = m?.groupName ?? m?.suggestedGroupName ?? ''
      })
      .catch((e) => {
        if (cancelled) return
        error = e instanceof Error ? e.message : String(e)
      })
      .finally(() => {
        if (!cancelled) loading = false
      })
    return () => {
      cancelled = true
    }
  })

  async function commitMatrix(
    nextRows: SyncMatrixRowModel[],
    nextGroupName = groupNameInput.trim() || matrix?.suggestedGroupName || 'SyncGroup',
    nextFieldChanges = matrix?.fieldChanges ?? true,
    nextFilterChanges = matrix?.filterChanges ?? true,
  ) {
    if (!page || !activeSlicer || !onapplymatrix || !matrix) return
    matrix = {
      ...matrix,
      groupName: nextGroupName,
      fieldChanges: nextFieldChanges,
      filterChanges: nextFilterChanges,
      rows: nextRows,
    }
    await onapplymatrix(
      page.name,
      activeSlicer.name,
      nextGroupName,
      nextFieldChanges,
      nextFilterChanges,
      nextRows.map((r) => ({ pageId: r.pageName, sync: r.sync, visible: r.visible })),
    )
  }

  function toggleSync(row: SyncMatrixRowModel, checked: boolean) {
    if (!matrix) return
    const nextRows = matrix.rows.map((r) => {
      if (r.pageName !== row.pageName) return r
      // Unchecking Sync clears syncGroup and unhides the slicer (`EX-SYNC-003`).
      return checked ? { ...r, sync: true } : { ...r, sync: false, visible: true }
    })
    void commitMatrix(nextRows)
  }

  function toggleVisible(row: SyncMatrixRowModel, checked: boolean) {
    if (!matrix) return
    const nextRows = matrix.rows.map((r) => {
      if (r.pageName !== row.pageName) return r
      // Checking Visible on an unsynced page auto-enables Sync (`EX-SYNC-002`).
      return checked ? { ...r, sync: true, visible: true } : { ...r, visible: false }
    })
    void commitMatrix(nextRows)
  }
</script>

<div class="sync-slicers">
  <div class="head">
    <Text role="title" as="span">Sync slicers</Text>
    <Text role="label" shade="muted">Add and sync this slicer across report pages.</Text>
  </div>

  {#if !page}
    <EmptyState title="No active page." />
  {:else if !activeSlicer}
    <EmptyState title="Select a slicer on this page to sync." />
  {:else if error}
    <Notice tone="bad">{error}</Notice>
  {:else if loading && !matrix}
    <EmptyState title="Loading sync matrix…" />
  {:else if matrix}
    <div class="slicer-label">
      <Text role="body-strong" truncate>{activeSlicer.title || activeSlicer.name}</Text>
    </div>

    <table class="matrix" aria-label="Sync slicers matrix">
      <thead>
        <tr>
          <th scope="col"><Text role="label" shade="muted">Page name</Text></th>
          <th scope="col" class="col-check"><Text role="label" shade="muted">Sync</Text></th>
          <th scope="col" class="col-check"><Text role="label" shade="muted">Visible</Text></th>
        </tr>
      </thead>
      <tbody>
        {#each matrix.rows as r (r.pageName)}
          {@const disabled = !canEdit || Boolean(r.disabledReason)}
          <tr>
            <td>
              {#if r.disabledReason}
                <Tooltip text="Multiple slicers in the same sync group exist on this page">
                  <Text role="label" shade="faint" truncate>{r.pageDisplayName}</Text>
                </Tooltip>
              {:else}
                <Text role="label" truncate>{r.pageDisplayName}</Text>
              {/if}
            </td>
            <td class="col-check">
              <Checkbox
                checked={r.sync}
                {disabled}
                onchange={(checked) => toggleSync(r, checked)}
              />
            </td>
            <td class="col-check">
              <Checkbox
                checked={r.visible}
                {disabled}
                onchange={(checked) => toggleVisible(r, checked)}
              />
            </td>
          </tr>
        {/each}
      </tbody>
    </table>

    <Disclosure label="Advanced options" bind:open={advancedOpen}>
      <div class="advanced-body">
        <TextField
          size="sm"
          ariaLabel="Group name"
          placeholder={matrix.suggestedGroupName}
          bind:value={groupNameInput}
          disabled={!canEdit}
          onchange={() => {
            if (matrix) void commitMatrix(matrix.rows)
          }}
        />
        <Checkbox
          label="Sync field changes to other slicers"
          checked={matrix.fieldChanges}
          disabled={!canEdit}
          onchange={(checked) => {
            if (matrix) void commitMatrix(matrix.rows, groupNameInput, checked, matrix.filterChanges)
          }}
        />
        <Checkbox
          label="Sync filter changes to other slicers"
          checked={matrix.filterChanges}
          disabled={!canEdit}
          onchange={(checked) => {
            if (matrix) void commitMatrix(matrix.rows, groupNameInput, matrix.fieldChanges, checked)
          }}
        />
      </div>
    </Disclosure>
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

  .slicer-label {
    padding-bottom: var(--dc-space-gap-tight);
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-border);
  }

  .matrix {
    width: 100%;
    border-collapse: collapse;
  }

  .matrix th,
  .matrix td {
    padding: var(--dc-space-gap-tight) var(--dc-space-gap-tight);
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-border);
    text-align: left;
  }

  .matrix th.col-check,
  .matrix td.col-check {
    --dc-const-sync-col-w: 48px; /* const: largura fixa das colunas Sync e Visible */
    width: var(--dc-const-sync-col-w);
    text-align: center;
  }

  .advanced-body {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-inline);
    padding-top: var(--dc-space-gap-inline);
  }
</style>
