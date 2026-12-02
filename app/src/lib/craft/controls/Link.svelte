<script lang="ts">
  import type { Snippet } from 'svelte'
  import Icon, { type IconName } from '../primitives/Icon.svelte'

  let {
    href,
    size = 'md',
    icon,
    disabled = false,
    onclick,
    children,
  }: {
    href?: string
    size?: 'sm' | 'md'
    icon?: IconName
    disabled?: boolean
    onclick?: (event: MouseEvent) => void
    children: Snippet
  } = $props()
</script>

{#if href && !disabled}
  <a class="dc-link dc-focus-ring" data-size={size} {href} {onclick}>
    {#if icon}<Icon name={icon} size="sm" />{/if}
    <span>{@render children()}</span>
  </a>
{:else}
  <button
    type="button"
    class="dc-link dc-focus-ring"
    data-size={size}
    {disabled}
    {onclick}
  >
    {#if icon}<Icon name={icon} size="sm" />{/if}
    <span>{@render children()}</span>
  </button>
{/if}

<style>
  .dc-link {
    display: inline-flex;
    align-items: center;
    gap: var(--dc-space-gap-tight);
    padding: 0;
    border: 0;
    border-radius: var(--dc-radius-sm);
    background: transparent;
    color: var(--dc-accent-text);
    font-family: var(--dc-type-body-family);
    font-size: var(--dc-type-body-size);
    line-height: var(--dc-type-body-line);
    text-decoration: none;
    cursor: pointer;
  }

  .dc-link[data-size='sm'] {
    font-family: var(--dc-type-label-family);
    font-size: var(--dc-type-label-size);
    line-height: var(--dc-type-label-line);
  }

  .dc-link:hover:not(:disabled) {
    text-decoration: underline;
  }

  .dc-link:disabled {
    color: var(--dc-text-disabled);
    cursor: default;
  }
</style>
