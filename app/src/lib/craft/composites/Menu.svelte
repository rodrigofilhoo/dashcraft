<script module lang="ts">
  import type { IconName } from '../primitives/Icon.svelte'

  export interface MenuEntry {
    label: string
    icon?: IconName
    shortcut?: string
    enabled?: boolean
    title?: string
    checked?: boolean
    header?: boolean
    separator?: boolean
    onclick?: () => void
    submenu?: MenuEntry[]
  }
</script>

<script lang="ts">
  import { onMount, type Snippet } from 'svelte'
  import Popover from '../patterns/Popover.svelte'
  import MenuItem from './MenuItem.svelte'
  import MenuSeparator from './MenuSeparator.svelte'
  import Tooltip from './Tooltip.svelte'
  import SelfMenu from './Menu.svelte'
  import { getMenuItems, menuKeys } from '../behavior/menu-keys'
  import type { AnchorPoint, PopoverPlacement } from '../behavior/popover-position'

  let {
    items,
    anchor,
    x,
    y,
    placement = 'bottom-start',
    label = 'Menu',
    onclose,
    children,
  }: {
    items?: readonly MenuEntry[]
    anchor?: HTMLElement | AnchorPoint | null
    x?: number
    y?: number
    placement?: PopoverPlacement
    label?: string
    onclose: () => void
    children?: Snippet
  } = $props()

  let menuEl = $state<HTMLDivElement | null>(null)
  let activeSubmenu = $state<{ item: MenuEntry; anchor: HTMLElement } | null>(null)

  const resolvedAnchor = $derived(
    anchor !== undefined ? anchor : x !== undefined && y !== undefined ? { x, y } : null,
  )

  onMount(() => {
    const opener =
      document.activeElement instanceof HTMLElement && document.activeElement !== document.body
        ? document.activeElement
        : null
    if (menuEl) {
      const enabled = getMenuItems(menuEl)
      if (enabled.length > 0) enabled[0].focus()
      else menuEl.focus()
    }
    return () => {
      queueMicrotask(() => {
        const now = document.activeElement
        if ((!now || now === document.body) && opener?.isConnected) opener.focus()
      })
    }
  })

  function choose(item: MenuEntry, trigger?: HTMLElement) {
    if (item.enabled === false) return
    if (item.submenu && trigger) {
      activeSubmenu = { item, anchor: trigger }
      return
    }
    onclose()
    item.onclick?.()
  }
</script>

<svelte:window onresize={onclose} />

<Popover open={resolvedAnchor !== null} anchor={resolvedAnchor} {placement} ondismiss={onclose}>
  <div
    bind:this={menuEl}
    class="dc-menu"
    role="menu"
    aria-label={label}
    tabindex="-1"
    use:menuKeys={{
      onClose: onclose,
      onSubmenuOpen: (el) => {
        const idx = Number(el.getAttribute('data-menu-index'))
        const entry = Number.isInteger(idx) && items ? items[idx] : undefined
        if (entry?.submenu) activeSubmenu = { item: entry, anchor: el }
      },
    }}
  >
    {#if children}
      {@render children()}
    {:else if items}
      {#each items as item, i (i)}
        {#if item.separator}
          <MenuSeparator />
        {:else if item.header}
          <div class="dc-menu-header">{item.label}</div>
        {:else}
          <div data-menu-index={i}>
            <Tooltip text={item.title ?? ''} disabled={!item.title} placement="right">
              <MenuItem
                label={item.label}
                icon={item.icon}
                shortcut={item.shortcut}
                checked={item.checked}
                hasSubmenu={!!item.submenu}
                disabled={item.enabled === false}
                onmouseenter={(e) => {
                  if (item.submenu) {
                    activeSubmenu = { item, anchor: e.currentTarget as HTMLElement }
                  } else {
                    activeSubmenu = null
                  }
                }}
                onclick={(e) => choose(item, e.currentTarget as HTMLElement)}
              />
            </Tooltip>
          </div>
        {/if}
      {/each}
    {/if}
  </div>
</Popover>

{#if activeSubmenu?.item.submenu}
  <SelfMenu
    items={activeSubmenu.item.submenu}
    anchor={activeSubmenu.anchor}
    placement="right-start"
    label={activeSubmenu.item.label}
    onclose={() => {
      activeSubmenu = null
    }}
  />
{/if}

<style>
  .dc-menu {
    display: flex;
    flex-direction: column;
    min-width: var(--dc-size-popup-min);
    outline: none;
  }

  .dc-menu-header {
    padding: var(--dc-space-pad-control) var(--dc-space-pad-regular) var(--dc-space-gap-tight)
      calc(var(--dc-size-icon-sm) + var(--dc-size-icon-md) + var(--dc-space-gap-item) * 2 + var(--dc-space-pad-control));
    color: var(--dc-text-muted);
    font-family: var(--dc-type-label-family);
    font-size: var(--dc-type-label-size);
    line-height: var(--dc-type-label-line);
    font-weight: var(--dc-type-title-weight);
  }
</style>
