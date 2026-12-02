<script lang="ts">
  import type { Snippet } from 'svelte'
  import Icon, { type IconName } from '../primitives/Icon.svelte'
  import Kbd from '../controls/Kbd.svelte'

  let {
    label,
    icon,
    shortcut,
    checked = false,
    hasSubmenu = false,
    disabled = false,
    role = 'menuitem',
    onclick,
    onmouseenter,
    children,
  }: {
    label?: string
    icon?: IconName
    shortcut?: string
    checked?: boolean
    hasSubmenu?: boolean
    disabled?: boolean
    role?: 'menuitem' | 'menuitemcheckbox' | 'menuitemradio'
    onclick?: (event: MouseEvent) => void
    onmouseenter?: (event: MouseEvent) => void
    children?: Snippet
  } = $props()
</script>

<button
  type="button"
  {role}
  class="dc-menu-item"
  aria-checked={role === 'menuitem' ? undefined : checked}
  aria-haspopup={hasSubmenu ? 'menu' : undefined}
  {disabled}
  {onclick}
  {onmouseenter}
>
  <span class="dc-menu-check" aria-hidden="true">
    {#if checked}
      <Icon name="check" size="sm" />
    {/if}
  </span>
  {#if icon}
    <Icon name={icon} size="md" />
  {:else}
    <span class="dc-menu-no-icon" aria-hidden="true"></span>
  {/if}
  <span class="dc-menu-label">
    {#if children}
      {@render children()}
    {:else if label}
      {label}
    {/if}
  </span>
  {#if shortcut}
    <Kbd>{shortcut}</Kbd>
  {/if}
  {#if hasSubmenu}
    <span class="dc-menu-arrow" aria-hidden="true">
      <Icon name="chevron" size="glyph-sm" />
    </span>
  {/if}
</button>

<style>
  .dc-menu-item {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-item);
    width: 100%;
    min-height: var(--dc-size-row-menu);
    padding: var(--dc-space-gap-tight) var(--dc-space-pad-regular) var(--dc-space-gap-tight) var(--dc-space-pad-control);
    border: 0;
    background: transparent;
    color: var(--dc-text-normal);
    font-family: var(--dc-type-body-family);
    font-size: var(--dc-type-body-size);
    line-height: var(--dc-type-body-line);
    text-align: left;
    cursor: pointer;
  }

  .dc-menu-item:hover:not(:disabled) {
    background-color: var(--dc-state-hover);
  }

  .dc-menu-item:focus-visible {
    background-color: var(--dc-accent-strong);
    color: var(--dc-text-on-strong);
    outline: none;
  }

  .dc-menu-item:focus-visible .dc-menu-check,
  .dc-menu-item:focus-visible .dc-menu-arrow {
    color: var(--dc-text-on-strong);
  }

  .dc-menu-item:disabled {
    color: var(--dc-text-disabled);
    cursor: default;
  }

  .dc-menu-check {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    flex: none;
    width: var(--dc-size-icon-sm);
    color: var(--dc-accent-text);
  }

  .dc-menu-no-icon {
    flex: none;
    width: var(--dc-size-icon-md);
  }

  .dc-menu-label {
    flex: 1 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .dc-menu-arrow {
    display: inline-flex;
    align-items: center;
    flex: none;
    color: var(--dc-text-muted);
  }
</style>
