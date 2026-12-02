<script lang="ts">
  import type { Snippet } from 'svelte'

  let {
    tone = 'neutral',
    active = false,
    onclick,
    ariaPressed,
    children,
  }: {
    tone?: 'neutral' | 'good' | 'warn' | 'bad' | 'info'
    active?: boolean
    onclick?: (event: MouseEvent) => void
    ariaPressed?: boolean
    children: Snippet
  } = $props()
</script>

{#if onclick}
  <button
    type="button"
    class="dc-status-item dc-focus-ring"
    data-tone={tone}
    data-active={active ? 'true' : undefined}
    aria-pressed={ariaPressed}
    {onclick}
  >
    {@render children()}
  </button>
{:else}
  <span class="dc-status-item" data-tone={tone}>
    {@render children()}
  </span>
{/if}

<style>
  .dc-status-item {
    display: inline-flex;
    align-items: center;
    gap: var(--dc-space-gap-inline);
    height: var(--dc-size-control-sm);
    max-width: var(--dc-size-dock-column);
    padding: 0 var(--dc-space-pad-control);
    border: 0;
    border-radius: var(--dc-radius-sm);
    background: transparent;
    color: var(--dc-text-muted);
    font-family: var(--dc-type-label-family);
    font-size: var(--dc-type-label-size);
    line-height: var(--dc-type-label-line);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  button.dc-status-item {
    cursor: pointer;
  }

  button.dc-status-item:hover {
    background-color: var(--dc-state-hover);
    color: var(--dc-text-normal);
  }

  button.dc-status-item[data-active='true'] {
    background-color: var(--dc-state-selected);
    color: var(--dc-text-on-selected);
  }

  .dc-status-item[data-tone='good'] {
    color: var(--dc-status-good-fg);
  }

  .dc-status-item[data-tone='warn'] {
    color: var(--dc-status-warn-fg);
  }

  .dc-status-item[data-tone='bad'] {
    color: var(--dc-status-bad-fg);
  }

  .dc-status-item[data-tone='info'] {
    color: var(--dc-status-info-fg);
  }
</style>
