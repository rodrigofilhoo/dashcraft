<script lang="ts">
  import type { Snippet } from 'svelte'
  import Text from '../primitives/Text.svelte'

  let {
    label,
    forId,
    help,
    error,
    required = false,
    children,
  }: {
    label: string
    forId?: string
    help?: string
    error?: string | null
    required?: boolean
    children: Snippet
  } = $props()
</script>

<div class="dc-field-row">
  <div class="dc-field-row-header">
    <Text role="label" shade="muted" as="label" {forId}>
      {label}{#if required}<span class="dc-field-req" aria-hidden="true"> *</span>{/if}
    </Text>
  </div>
  <div class="dc-field-row-control">
    {@render children()}
  </div>
  {#if error}
    <Text role="caption" tone="bad" as="p">{error}</Text>
  {:else if help}
    <Text role="caption" shade="faint" as="p">{help}</Text>
  {/if}
</div>

<style>
  .dc-field-row {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
    min-width: 0;
  }

  .dc-field-row-header {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-tight);
  }

  .dc-field-row-control {
    min-width: 0;
  }

  .dc-field-req {
    color: var(--dc-status-bad-fg);
  }
</style>
