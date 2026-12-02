<script lang="ts">
  import type { Snippet } from 'svelte'
  import Text from '../primitives/Text.svelte'

  let {
    label,
    forId,
    hint,
    layout = 'split',
    children,
  }: {
    label: string
    forId?: string
    hint?: string
    layout?: 'split' | 'stacked'
    children: Snippet
  } = $props()
</script>

<div class="dc-property-row" data-layout={layout}>
  <div class="dc-property-label">
    <Text role="label" shade="muted" as="label" {forId}>{label}</Text>
    {#if hint}
      <Text role="caption" shade="faint" as="p">{hint}</Text>
    {/if}
  </div>
  <div class="dc-property-value">
    {@render children()}
  </div>
</div>

<style>
  .dc-property-row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1.35fr);
    align-items: center;
    gap: var(--dc-space-gap-item);
    min-width: 0;
  }

  .dc-property-row[data-layout='stacked'] {
    grid-template-columns: minmax(0, 1fr);
    gap: var(--dc-space-gap-tight);
    align-items: stretch;
  }

  .dc-property-label {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
    min-width: 0;
  }

  .dc-property-value {
    min-width: 0;
  }
</style>
