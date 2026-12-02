<script lang="ts">
  import { Button, Dialog, DialogFooter, EmptyState, Icon, Link, Tooltip } from '../lib/craft'
  import type { RelationshipDto } from '../lib/bindings'
  import { CARDINALITY, CROSS_FILTER, daxColumnRef } from '../lib/model'
  import { NOT_AVAILABLE } from '../lib/shell'

  // Modeling / Home → Manage relationships (read-only): every relationship with its columns,
  // cardinality, cross-filter direction and state. Selecting one shows it in the Properties pane.
  let {
    relationships,
    selected,
    onselect,
    onclose,
  }: { relationships: RelationshipDto[]; selected: number | null; onselect: (id: number) => void; onclose: () => void } = $props()
</script>

<Dialog title="Manage relationships" width={860} {onclose}>
  {#if relationships.length === 0}
    <EmptyState title="The model has no relationships." />
  {:else}
    <table>
      <thead>
        <tr><th>Active</th><th>From: table (column)</th><th>To: table (column)</th><th>Cardinality</th><th>Cross-filter direction</th></tr>
      </thead>
      <tbody>
        {#each relationships as r (r.id)}
          <tr class:selected={selected === r.id} class:inactive={!r.active}>
            <td>
              <span class="box" class:checked={r.active} aria-label={r.active ? 'Active' : 'Inactive'}>
                {#if r.active}<Icon name="check" size="glyph-sm" />{/if}
              </span>
            </td>
            <td>
              <Tooltip text="Show in the Properties pane">
                <Link size="sm" onclick={() => onselect(r.id)}>
                  <code>{daxColumnRef(r.fromTable, r.fromColumn)}</code>
                </Link>
              </Tooltip>
            </td>
            <td><code>{daxColumnRef(r.toTable, r.toColumn)}</code></td>
            <td>{CARDINALITY[r.cardinality].long} ({CARDINALITY[r.cardinality].short})</td>
            <td>{CROSS_FILTER[r.crossFilter]}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}
  {#snippet footer()}
    <DialogFooter align="between">
      {#snippet leading()}
        <Tooltip text={NOT_AVAILABLE}>
          <Button disabled>New relationship</Button>
        </Tooltip>
        <Tooltip text={NOT_AVAILABLE}>
          <Button disabled>Autodetect</Button>
        </Tooltip>
      {/snippet}
      <Button variant="primary" onclick={onclose}>Close</Button>
    </DialogFooter>
  {/snippet}
</Dialog>

<style>
  table {
    width: 100%;
    border-collapse: collapse;
    font-family: var(--dc-type-label-family);
    font-size: var(--dc-type-label-size);
    line-height: var(--dc-type-label-line);
  }

  th,
  td {
    padding: var(--dc-space-pad-control) var(--dc-space-pad-regular);
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-border);
    text-align: left;
  }

  th {
    background-color: var(--dc-surface-chrome);
    font-weight: var(--dc-type-body-strong-weight);
  }

  tbody tr:hover {
    background-color: var(--dc-state-hover);
  }

  tr.selected {
    background-color: var(--dc-state-selected);
    color: var(--dc-text-on-selected);
  }

  tr.inactive {
    color: var(--dc-text-muted);
  }

  .box {
    display: inline-grid;
    place-items: center;
    width: var(--dc-size-icon-md);
    height: var(--dc-size-icon-md);
    border: var(--dc-stroke-thin) solid var(--dc-line-control-edge);
    border-radius: var(--dc-radius-sm);
    background-color: var(--dc-surface-sunken);
    color: var(--dc-text-on-strong);
  }

  .box.checked {
    border-color: var(--dc-accent-strong);
    background-color: var(--dc-accent-strong);
  }
</style>
