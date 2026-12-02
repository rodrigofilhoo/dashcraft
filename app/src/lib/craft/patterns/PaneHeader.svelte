<script lang="ts">
  import type { Snippet } from 'svelte'
  import IconButton from '../controls/IconButton.svelte'
  import Tooltip from '../composites/Tooltip.svelte'
  import Text from '../primitives/Text.svelte'

  let {
    title,
    side = 'right',
    ontogglecollapse,
    onclose,
    actions,
  }: {
    title: string
    side?: 'left' | 'right'
    ontogglecollapse?: () => void
    onclose?: () => void
    actions?: Snippet
  } = $props()
</script>

<header class="dc-pane-header">
  <div class="dc-pane-title">
    <Text role="heading" as="h2" truncate>{title}</Text>
  </div>
  <div class="dc-pane-actions">
    {#if actions}{@render actions()}{/if}
    {#if onclose}
      <Tooltip text={`Close ${title}`}>
        <IconButton icon="close" label={`Close ${title}`} size="sm" onclick={onclose} />
      </Tooltip>
    {/if}
    {#if ontogglecollapse}
      <Tooltip text={`Collapse ${title}`}>
        <IconButton
          icon={side === 'right' ? 'chevronDoubleRight' : 'chevronDoubleLeft'}
          label={`Collapse ${title}`}
          size="sm"
          onclick={ontogglecollapse}
        />
      </Tooltip>
    {/if}
  </div>
</header>

<style>
  .dc-pane-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--dc-space-gap-inline);
    min-height: var(--dc-size-panel-header);
    padding: var(--dc-space-pad-control) var(--dc-space-pad-control) var(--dc-space-gap-inline)
      var(--dc-space-pad-regular);
  }

  .dc-pane-title {
    flex: 1 1 auto;
    min-width: 0;
  }

  .dc-pane-actions {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-tight);
    flex: none;
  }
</style>
