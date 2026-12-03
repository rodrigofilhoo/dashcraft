<script lang="ts">
  import Icon, { type IconName } from '../primitives/Icon.svelte'

  let {
    label,
    icon,
    layout = 'large',
    pressed = false,
    disabled = false,
    menuDisabled,
    hasMenu = false,
    split = false,
    menuOpen = false,
    preserveFocus = false,
    onclick,
    onmenu,
  }: {
    label: string
    icon: IconName
    layout?: 'large' | 'small' | 'icon'
    pressed?: boolean
    disabled?: boolean
    menuDisabled?: boolean
    hasMenu?: boolean
    split?: boolean
    menuOpen?: boolean
    preserveFocus?: boolean
    onclick?: (event: MouseEvent) => void
    onmenu?: (anchor: HTMLElement, event: MouseEvent) => void
  } = $props()

  const isMenuDisabled = $derived(menuDisabled ?? disabled)

  let wrapEl = $state<HTMLSpanElement | null>(null)
</script>

{#if split && hasMenu && layout === 'large'}
  <span
    bind:this={wrapEl}
    class="dc-ribbon-split"
    data-pressed={pressed ? 'true' : undefined}
    data-disabled={disabled ? 'true' : undefined}
  >
    <button
      type="button"
      class="dc-ribbon-split-top dc-focus-ring"
      aria-label={label}
      aria-pressed={pressed}
      {disabled}
      onpointerdown={(e) => {
        if (preserveFocus) e.preventDefault()
      }}
      {onclick}
    >
      <Icon name={icon} size="lg" />
    </button>
    <button
      type="button"
      class="dc-ribbon-split-bottom dc-focus-ring"
      aria-haspopup="menu"
      aria-expanded={menuOpen}
      disabled={isMenuDisabled}
      onclick={(e) => {
        if (!isMenuDisabled && wrapEl) onmenu?.(wrapEl, e)
      }}
    >
      <span class="dc-ribbon-label-two-line">{label}</span>
      <Icon name="chevronDown" size="glyph-sm" />
    </button>
  </span>
{:else}
  <button
    type="button"
    class="dc-ribbon-btn dc-focus-ring"
    data-layout={layout}
    aria-label={layout === 'icon' ? label : undefined}
    aria-pressed={pressed || undefined}
    aria-haspopup={hasMenu ? 'menu' : undefined}
    aria-expanded={hasMenu ? menuOpen : undefined}
    {disabled}
    onpointerdown={(e) => {
      if (preserveFocus) e.preventDefault()
    }}
    onclick={(e) => {
      if (disabled) return
      if (hasMenu && onmenu) {
        onmenu(e.currentTarget as HTMLElement, e)
      } else {
        onclick?.(e)
      }
    }}
  >
    <Icon name={icon} size={layout === 'large' ? 'lg' : 'md'} />
    {#if layout !== 'icon'}
      <span class={layout === 'large' ? 'dc-ribbon-label-two-line' : 'dc-ribbon-label-inline'}>{label}</span>
    {/if}
    {#if hasMenu && layout !== 'icon'}
      <Icon name="chevronDown" size="glyph-sm" />
    {/if}
  </button>
{/if}

<style>
  .dc-ribbon-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: var(--dc-space-gap-inline);
    border: var(--dc-stroke-thin) solid transparent;
    border-radius: var(--dc-radius-control);
    background: transparent;
    color: var(--dc-text-normal);
    font-family: var(--dc-type-label-family);
    font-size: var(--dc-type-label-size);
    line-height: var(--dc-type-label-line);
    cursor: pointer;
    transition-property: background-color, border-color, color;
    transition-duration: var(--dc-motion-hover);
    transition-timing-function: var(--dc-motion-hover-ease);
  }

  .dc-ribbon-btn[data-layout='large'] {
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
    min-width: var(--dc-size-thumb-sample-md);
    max-width: var(--dc-size-length-short);
    height: 100%;
    padding: var(--dc-space-pad-chip) var(--dc-space-pad-control);
    text-align: center;
  }

  .dc-ribbon-btn[data-layout='small'] {
    justify-content: flex-start;
    height: var(--dc-size-control-md);
    padding: 0 var(--dc-space-pad-control);
    white-space: nowrap;
  }

  .dc-ribbon-btn[data-layout='icon'] {
    width: var(--dc-size-control-md);
    height: var(--dc-size-control-md);
    padding: 0;
  }

  .dc-ribbon-btn:hover:not(:disabled) {
    background-color: var(--dc-state-hover);
  }

  .dc-ribbon-btn:active:not(:disabled) {
    background-color: var(--dc-state-pressed);
  }

  .dc-ribbon-btn[aria-pressed='true'] {
    background-color: var(--dc-accent-soft);
    border-color: var(--dc-accent-border);
    color: var(--dc-accent-on-soft);
  }

  .dc-ribbon-btn:disabled {
    color: var(--dc-text-disabled);
    cursor: default;
  }

  .dc-ribbon-split {
    display: inline-flex;
    flex-direction: column;
    align-items: stretch;
    max-width: var(--dc-size-length-short);
    height: 100%;
    border: var(--dc-stroke-thin) solid transparent;
    border-radius: var(--dc-radius-control);
    overflow: hidden;
  }

  .dc-ribbon-split[data-pressed='true'] {
    background-color: var(--dc-accent-soft);
    border-color: var(--dc-accent-border);
  }

  .dc-ribbon-split-top,
  .dc-ribbon-split-bottom {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: var(--dc-space-gap-tight);
    padding: var(--dc-space-gap-tight) var(--dc-space-pad-control);
    border: 0;
    background: transparent;
    color: var(--dc-text-normal);
    font-family: var(--dc-type-caption-family);
    font-size: var(--dc-type-caption-size);
    line-height: var(--dc-type-caption-line);
    cursor: pointer;
  }

  .dc-ribbon-split-top {
    flex: 1 1 auto;
  }

  .dc-ribbon-split-top:hover:not(:disabled),
  .dc-ribbon-split-bottom:hover:not(:disabled) {
    background-color: var(--dc-state-hover);
  }

  .dc-ribbon-split-top:disabled,
  .dc-ribbon-split-bottom:disabled {
    color: var(--dc-text-disabled);
    cursor: default;
  }

  .dc-ribbon-label-two-line {
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }

  .dc-ribbon-label-inline {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
