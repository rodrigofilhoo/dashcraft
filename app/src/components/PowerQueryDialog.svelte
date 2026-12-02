<script lang="ts">
  import { untrack } from 'svelte'
  import { Icon, IconButton, Text, Tooltip, focusTrap } from '../lib/craft'
  import QueriesView from './views/QueriesView.svelte'
  import type { ModelTreeDto } from '../lib/bindings'
  import { NOT_AVAILABLE } from '../lib/shell'

  // Home → Transform data: a read-only stand-in for Desktop's Power Query Editor window — the
  // M queries, parameters and DAX expressions of the model with their code.
  let {
    tree,
    initial,
    onclose,
  }: {
    tree: ModelTreeDto
    /** Object to show first (a parameter for Edit parameters). */
    initial: number | null
    onclose: () => void
  } = $props()

  let selected = $state<number | null>(untrack(() => initial))

  function keydown(event: KeyboardEvent) {
    if (event.key === 'Escape') {
      event.stopPropagation()
      onclose()
    }
  }
</script>

<div class="pq" role="dialog" aria-modal="true" aria-label="Power Query Editor (read-only)" tabindex="-1" use:focusTrap onkeydown={keydown}>
  <header>
    <Icon name="transformData" size="lg" />
    <Text as="h2" role="heading">
      Power Query Editor <Text role="heading" shade="muted">— read-only</Text>
    </Text>
    <span class="note">
      <Text role="label" shade="muted" truncate>
        Queries are evaluated offline by DashCraft's M engine on Refresh; editing is {NOT_AVAILABLE.toLowerCase()}.
      </Text>
    </span>
    <Tooltip text="Close (Esc)">
      <IconButton icon="close" label="Close" size="sm" onclick={onclose} />
    </Tooltip>
  </header>
  <div class="body">
    <QueriesView {tree} {selected} onselect={(id) => (selected = id)} />
  </div>
</div>

<style>
  .pq {
    position: fixed;
    inset: var(--dc-size-window-cascade);
    z-index: var(--dc-layer-dialog);
    display: flex;
    flex-direction: column;
    border: var(--dc-stroke-thin) solid var(--dc-line-frame);
    border-radius: var(--dc-radius-window);
    background-color: var(--dc-surface-raised);
    color: var(--dc-text-normal);
    box-shadow: var(--dc-shadow-floating);
    outline: none;
  }

  header {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-item);
    padding: var(--dc-space-pad-regular) var(--dc-space-pad-segment);
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-window) var(--dc-radius-window) 0 0;
    background-color: var(--dc-surface-chrome);
  }

  .note {
    flex: 1;
    min-width: 0;
    overflow: hidden;
  }

  .body {
    flex: 1;
    min-height: 0;
  }
</style>
