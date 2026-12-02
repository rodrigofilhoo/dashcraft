<script lang="ts">
  import type { Snippet } from 'svelte'
  import Divider from '../primitives/Divider.svelte'
  import Text from '../primitives/Text.svelte'

  let {
    label,
    groupId,
    compact = false,
    children,
  }: {
    label: string
    groupId?: string
    compact?: boolean
    children: Snippet
  } = $props()
</script>

<div class="dc-ribbon-group" data-group={groupId} data-compact={compact ? 'true' : undefined}>
  <div class="dc-ribbon-group-body">
    <div class="dc-ribbon-group-controls">
      {@render children()}
    </div>
    <div class="dc-ribbon-group-label">
      <Text role="caption" shade="muted" truncate>{label}</Text>
    </div>
  </div>
  <Divider orientation="vertical" inset />
</div>

<style>
  .dc-ribbon-group {
    display: flex;
    flex: none;
    align-items: stretch;
    height: 100%;
  }

  .dc-ribbon-group-body {
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    gap: var(--dc-space-gap-tight);
    padding: var(--dc-space-pad-chip) var(--dc-space-pad-control) var(--dc-space-gap-tight);
  }

  .dc-ribbon-group-controls {
    flex: 1 1 auto;
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-tight);
    min-height: 0;
  }

  .dc-ribbon-group-label {
    text-align: center;
  }
</style>
