<script lang="ts">
  import type { Snippet } from 'svelte'
  import Text from '../primitives/Text.svelte'

  let {
    title,
    description,
    pad = 'none',
    actions,
    children,
  }: {
    title?: string
    description?: string
    pad?: 'none' | 'control' | 'regular'
    actions?: Snippet
    children: Snippet
  } = $props()
</script>

<section class="dc-section" data-pad={pad}>
  {#if title || actions}
    <header class="dc-section-header">
      <div class="dc-section-titles">
        {#if title}
          <Text role="title" as="h3">{title}</Text>
        {/if}
        {#if description}
          <Text role="caption" shade="muted" as="p">{description}</Text>
        {/if}
      </div>
      {#if actions}
        <div class="dc-section-actions">{@render actions()}</div>
      {/if}
    </header>
  {/if}
  <div class="dc-section-body">
    {@render children()}
  </div>
</section>

<style>
  .dc-section {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-stack);
    min-width: 0;
  }

  .dc-section[data-pad='control'] {
    padding: var(--dc-space-pad-control);
  }

  .dc-section[data-pad='regular'] {
    padding: var(--dc-space-pad-regular);
  }

  .dc-section-header {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: var(--dc-space-gap-item);
  }

  .dc-section-titles {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
    min-width: 0;
  }

  .dc-section-actions {
    display: inline-flex;
    align-items: center;
    gap: var(--dc-space-gap-inline);
    flex: none;
  }

  .dc-section-body {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-row);
    min-width: 0;
  }
</style>
