<script module lang="ts">
  import type { IconName } from '../primitives/Icon.svelte'

  export interface BackstageNavEntry {
    id: string
    label: string
    icon: IconName
    enabled?: boolean
    separator?: boolean
    active?: boolean
    badge?: string
    title?: string
    onclick?: () => void
  }
</script>

<script lang="ts">
  import Icon from '../primitives/Icon.svelte'
  import Divider from '../primitives/Divider.svelte'
  import Badge from '../controls/Badge.svelte'
  import Tooltip from '../composites/Tooltip.svelte'
  import { rovingFocus } from '../behavior/roving'

  let {
    items,
    backLabel = 'Back',
    onback,
  }: {
    items: readonly BackstageNavEntry[]
    backLabel?: string
    onback: () => void
  } = $props()
</script>

<nav
  class="dc-backstage-nav"
  aria-label="File menu"
  use:rovingFocus={{ orientation: 'vertical', selector: 'button:not([disabled])' }}
>
  <Tooltip text="Back (Esc)" placement="right">
    <button type="button" class="dc-backstage-back dc-focus-ring" aria-label={backLabel} onclick={onback}>
      <Icon name="back" size="lg" />
    </button>
  </Tooltip>
  {#each items as item, i (item.id || `sep-${i}`)}
    {#if item.separator}
      <div class="dc-backstage-sep">
        <Divider inset />
      </div>
    {:else}
      <div class="dc-backstage-item-wrap">
        <Tooltip text={item.title ?? ''} disabled={!item.title} placement="right">
          <button
            type="button"
            class="dc-backstage-item dc-focus-ring"
            aria-current={item.active ? 'page' : undefined}
            data-active={item.active ? 'true' : undefined}
            disabled={item.enabled === false}
            onclick={item.onclick}
          >
            <Icon name={item.icon} size="md" />
            <span class="dc-backstage-item-label">{item.label}</span>
            {#if item.badge}
              <Badge size="sm" tone="accent">{item.badge}</Badge>
            {/if}
          </button>
        </Tooltip>
      </div>
    {/if}
  {/each}
</nav>

<style>
  .dc-backstage-nav {
    display: flex;
    flex: none;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
    width: var(--dc-size-float-width);
    padding: var(--dc-space-pad-regular) var(--dc-space-pad-control);
    background-color: var(--dc-accent-strong);
    color: var(--dc-text-on-strong);
    overflow-y: auto;
  }

  .dc-backstage-back {
    display: inline-grid;
    place-items: center;
    width: var(--dc-size-rail-button);
    height: var(--dc-size-rail-button);
    margin-bottom: var(--dc-space-gap-stack);
    padding: 0;
    border: 0;
    border-radius: var(--dc-radius-pill);
    background: transparent;
    color: var(--dc-text-on-strong);
    cursor: pointer;
  }

  .dc-backstage-back:hover {
    background-color: var(--dc-accent-strong-hover);
  }

  .dc-backstage-item-wrap :global(.dc-tooltip-trigger) {
    width: 100%;
  }

  .dc-backstage-item {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-item);
    width: 100%;
    min-height: var(--dc-size-control-md);
    padding: var(--dc-space-gap-inline) var(--dc-space-pad-regular);
    border: 0;
    border-radius: var(--dc-radius-control);
    background: transparent;
    color: var(--dc-text-on-strong);
    font-family: var(--dc-type-body-family);
    font-size: var(--dc-type-body-size);
    line-height: var(--dc-type-body-line);
    text-align: left;
    cursor: pointer;
  }

  .dc-backstage-item:hover:not(:disabled) {
    background-color: var(--dc-accent-strong-hover);
  }

  .dc-backstage-item[data-active='true'] {
    background-color: var(--dc-accent-strong-pressed);
    font-weight: var(--dc-type-body-strong-weight);
  }

  .dc-backstage-item:disabled {
    opacity: var(--dc-opacity-disabled);
    cursor: default;
  }

  .dc-backstage-item-label {
    flex: 1 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .dc-backstage-sep {
    margin: var(--dc-space-gap-inline) 0;
    opacity: var(--dc-opacity-disabled);
  }
</style>
