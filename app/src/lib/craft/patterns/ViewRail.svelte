<script module lang="ts">
  import type { IconName } from '../primitives/Icon.svelte'

  export interface ViewRailItem {
    id: string
    label: string
    hint?: string
    icon: IconName
    badge?: string
    disabled?: boolean
  }
</script>

<script lang="ts">
  import Icon from '../primitives/Icon.svelte'
  import Tooltip from '../composites/Tooltip.svelte'
  import { rovingFocus } from '../behavior/roving'

  let {
    items,
    active,
    ariaLabel = 'Views',
    onselect,
  }: {
    items: readonly ViewRailItem[]
    active: string
    ariaLabel?: string
    onselect: (id: string) => void
  } = $props()
</script>

<div
  class="dc-view-rail"
  role="toolbar"
  aria-label={ariaLabel}
  aria-orientation="vertical"
  use:rovingFocus={{ orientation: 'vertical', selector: 'button:not([disabled])' }}
>
  {#each items as item (item.id)}
    {@const isActive = item.id === active}
    <Tooltip text={item.hint ? `${item.label}\n${item.hint}` : item.label} placement="right-start">
      <button
        type="button"
        class="dc-rail-btn dc-focus-ring"
        aria-label={item.label}
        aria-current={isActive ? 'page' : undefined}
        data-active={isActive ? 'true' : undefined}
        disabled={item.disabled}
        onclick={() => onselect(item.id)}
      >
        <span class="dc-rail-icon">
          <Icon name={item.icon} size="lg" />
          {#if item.badge}
            <span class="dc-rail-tag" aria-hidden="true">{item.badge}</span>
          {/if}
        </span>
      </button>
    </Tooltip>
  {/each}
</div>

<style>
  .dc-view-rail {
    display: flex;
    flex: none;
    flex-direction: column;
    align-items: center;
    gap: var(--dc-space-gap-inline);
    width: var(--dc-layout-rail);
    padding-top: var(--dc-space-pad-regular);
    border-right: var(--dc-stroke-thin) solid var(--dc-line-border);
    background-color: var(--dc-surface-chrome);
  }

  .dc-rail-btn {
    position: relative;
    display: grid;
    place-items: center;
    width: var(--dc-size-rail-button);
    height: var(--dc-size-rail-button);
    padding: 0;
    border: var(--dc-stroke-thin) solid transparent;
    border-radius: var(--dc-radius-control);
    background: transparent;
    color: var(--dc-text-muted);
    cursor: pointer;
  }

  .dc-rail-btn:hover:not(:disabled) {
    background-color: var(--dc-state-hover);
    color: var(--dc-text-normal);
  }

  .dc-rail-btn[data-active='true'] {
    background-color: var(--dc-surface-panel);
    border-color: var(--dc-line-border);
    color: var(--dc-text-normal);
  }

  .dc-rail-btn[data-active='true']::before {
    content: '';
    position: absolute;
    top: var(--dc-space-pad-control);
    bottom: var(--dc-space-pad-control);
    left: calc(var(--dc-space-gap-inline) * -1);
    width: var(--dc-stroke-heavy);
    border-radius: var(--dc-radius-pill);
    background-color: var(--dc-accent-strong);
  }

  .dc-rail-btn:disabled {
    color: var(--dc-text-disabled);
    cursor: default;
  }

  .dc-rail-icon {
    position: relative;
    display: inline-grid;
    place-items: center;
  }

  .dc-rail-tag {
    --dc-const-tag-size: 7px;
    position: absolute;
    bottom: 0;
    left: 50%;
    transform: translateX(-50%);
    padding: 0 var(--dc-stroke-thin);
    background-color: var(--dc-surface-chrome);
    font-family: var(--dc-type-caption-family);
    font-size: var(--dc-const-tag-size);
    font-weight: var(--dc-type-heading-weight);
    line-height: 100%;
  }

  .dc-rail-btn[data-active='true'] .dc-rail-tag {
    background-color: var(--dc-surface-panel);
  }
</style>
