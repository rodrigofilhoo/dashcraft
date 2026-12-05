<script lang="ts">
  import { tick } from 'svelte'
  import {
    Icon,
    Menu,
    Ribbon as CraftRibbon,
    RibbonButton as CraftRibbonButton,
    RibbonGallery as CraftRibbonGallery,
    RibbonGroup as CraftRibbonGroup,
    RibbonTabs,
    Select,
    Text,
    TextField,
    Tooltip,
  } from '../../lib/craft'
  import type { MenuItem, RibbonButton, RibbonGroup, RibbonTab } from '../../lib/shell'

  // Desktop-style ribbon: File (opens the backstage) + view-dependent tabs (contextual tabs in
  // the accent color), groups of large / small buttons with their label underneath, and the
  // collapse chevron. Collapsed, a tab click shows the body floating over the content. When the
  // window is too narrow, groups collapse from the right into one dropdown button each, as
  // Desktop's ribbon does.
  let {
    tabs,
    active,
    collapsed,
    onselect,
    onfile,
    ontogglecollapse,
  }: {
    tabs: RibbonTab[]
    active: string
    collapsed: boolean
    onselect: (id: string) => void
    onfile: () => void
    ontogglecollapse: () => void
  } = $props()

  let floating = $state(false)
  let menu = $state<{ items: MenuItem[]; x: number; y: number; label: string } | null>(null)
  let root = $state<HTMLDivElement | null>(null)

  const tab = $derived(tabs.find((t) => t.id === active) ?? tabs[0] ?? null)
  const showBody = $derived(!collapsed || floating)
  const tabDescriptors = $derived(tabs.map((t) => ({ id: t.id, label: t.label, contextual: t.contextual })))

  // Group widths measured while expanded, per tab and group; the compacted groups.
  const COMPACT_WIDTH = 74
  const RESERVED = 44
  let bodyEl = $state<HTMLDivElement | null>(null)
  let bodyWidth = $state(0)
  let natural = $state<Record<string, number>>({})
  const key = (g: RibbonGroup) => `${tab?.id}:${g.id}:${g.controls.length}`
  const compact = $derived.by(() => {
    const set = new Set<string>()
    if (!tab || bodyWidth <= 0) return set
    const groups = tab.groups
    if (groups.some((g) => natural[key(g)] === undefined)) return set
    let total = groups.reduce((sum, g) => sum + natural[key(g)], 0)
    for (let i = groups.length - 1; i >= 0 && total > bodyWidth - RESERVED; i--) {
      total += COMPACT_WIDTH - natural[key(groups[i])]
      set.add(groups[i].id)
    }
    return set
  })

  // Measure the groups rendered expanded (after each render of the body).
  $effect(() => {
    void tab
    void compact
    void showBody
    void tick().then(() => {
      if (!bodyEl || !tab) return
      const next = { ...natural }
      let changed = false
      for (const el of bodyEl.querySelectorAll<HTMLElement>('.dc-ribbon-group[data-group]')) {
        if (el.dataset.compact === 'true') continue
        const g = tab.groups.find((x) => x.id === el.dataset.group)
        if (!g) continue
        const w = el.offsetWidth
        if (next[key(g)] !== w) {
          next[key(g)] = w
          changed = true
        }
      }
      if (changed) natural = next
    })
  })

  /** The menu of a compacted group: its buttons (and their own menus), read-only fields. */
  function groupMenu(g: RibbonGroup): MenuItem[] {
    const items: MenuItem[] = []
    const add = (b: RibbonButton) => {
      if (b.menu && !b.split) {
        items.push({ header: true, label: b.label }, ...b.menu)
      } else {
        items.push({ label: b.label, icon: b.icon, enabled: b.enabled, title: b.title, checked: b.pressed, onclick: b.onclick })
        if (b.menu) items.push(...b.menu.map((m) => ({ ...m })))
      }
    }
    for (const c of g.controls) {
      if (c.kind === 'button') add(c)
      else if (c.kind === 'stack') c.items.forEach(add)
      else if (c.kind === 'field') items.push({ label: `${c.label}: ${c.value}`, icon: c.icon, enabled: false, title: 'Read-only' })
      else items.push({ label: `Theme: ${c.theme?.customTheme ?? c.theme?.name ?? c.theme?.baseTheme ?? 'Default'}`, icon: 'themeGallery', enabled: false })
    }
    return items
  }

  function firstIcon(g: RibbonGroup) {
    for (const c of g.controls) {
      if (c.kind === 'button') return c.icon
      if (c.kind === 'stack' && c.items[0]) return c.items[0].icon
    }
    return 'more' as const
  }

  function fieldSizeToken(width?: number): string {
    if (width !== undefined && width <= 130) return 'var(--dc-size-length-short)'
    if (width !== undefined && width >= 165) return 'var(--dc-size-length-field-md)'
    return 'var(--dc-size-length-field-sm)'
  }

  function openGroupMenu(g: RibbonGroup, anchor: HTMLElement) {
    const r = anchor.getBoundingClientRect()
    menu = { items: groupMenu(g), x: r.left, y: r.bottom + 2, label: g.label }
  }

  function selectTab(id: string) {
    onselect(id)
    if (collapsed) floating = !(floating && id === active)
  }

  function openMenu(b: RibbonButton, anchor: HTMLElement) {
    if (!b.menu) return
    const r = anchor.getBoundingClientRect()
    menu = { items: b.menu, x: r.left, y: r.bottom + 2, label: b.label }
  }

  function press(b: RibbonButton, anchor: HTMLElement) {
    if (!b.enabled) return
    if (b.menu && !b.split) {
      openMenu(b, anchor)
      return
    }
    b.onclick?.()
    floating = false
  }

  function closeFloating(event: MouseEvent) {
    if (floating && root && !root.contains(event.target as Node)) floating = false
  }

  function tabKeydown(event: KeyboardEvent) {
    if (event.key !== 'ArrowRight' && event.key !== 'ArrowLeft') return
    const ids = tabs.map((t) => t.id)
    const i = ids.indexOf(active)
    const next = ids[(i + (event.key === 'ArrowRight' ? 1 : ids.length - 1)) % ids.length]
    if (next) onselect(next)
  }

  $effect(() => {
    if (!collapsed) floating = false
  })

  const FALLBACK_SWATCHES = [
    'var(--dc-report-swatch-fallback)',
    'var(--dc-report-border)',
    'var(--dc-report-border-input)',
    'var(--dc-report-text-muted)',
    'var(--dc-report-border-dark)',
    'var(--dc-report-text)',
  ]
</script>

<svelte:window onmousedown={closeFloating} />

{#snippet ribbonButton(b: RibbonButton)}
  {@const menuEnabled = !!b.menu && b.menu.some((m) => m.enabled !== false && !m.header && !m.separator)}
  <Tooltip text={b.title ?? b.label} placement="bottom">
    <CraftRibbonButton
      label={b.label}
      icon={b.icon}
      layout={b.size}
      pressed={b.pressed}
      disabled={!b.enabled}
      menuDisabled={!menuEnabled}
      hasMenu={!!b.menu}
      split={!!b.split}
      menuOpen={menu?.label === b.label}
      preserveFocus={!!b.preserveFocus}
      onclick={(e) => press(b, e.currentTarget as HTMLElement)}
      onmenu={(anchor) => openMenu(b, anchor)}
    />
  </Tooltip>
{/snippet}

<div class="ribbon-root" bind:this={root}>
  <CraftRibbon {collapsed} {floating}>
    {#snippet tabs()}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="ribbon-tabs-wrap" onkeydown={tabKeydown}>
        <RibbonTabs
          tabs={tabDescriptors}
          active={tab?.id ?? ''}
          {collapsed}
          fileTitle="File: open, recent files, options and about (backstage)"
          collapseTitle={collapsed ? 'Pin the ribbon (Ctrl+F1)' : 'Collapse the ribbon (Ctrl+F1)'}
          {onfile}
          onselect={selectTab}
          {ontogglecollapse}
        />
      </div>
    {/snippet}

    {#snippet body()}
      {#if tab}
        <div
          class="ribbon-body-inner"
          role="tabpanel"
          aria-label={tab.label}
          bind:this={bodyEl}
          bind:clientWidth={bodyWidth}
        >
          {#each tab.groups as g (g.id)}
            {#if compact.has(g.id)}
              <CraftRibbonGroup label={g.label} groupId={g.id} compact>
                <Tooltip text={`${g.label} (more commands)`} placement="bottom">
                  <CraftRibbonButton
                    label={g.label}
                    icon={firstIcon(g)}
                    layout="large"
                    hasMenu
                    menuOpen={menu?.label === g.label}
                    onmenu={(anchor) => openGroupMenu(g, anchor)}
                  />
                </Tooltip>
              </CraftRibbonGroup>
            {:else}
              <CraftRibbonGroup label={g.label} groupId={g.id}>
                <div class="controls" class:fields={g.controls.some((c) => c.kind === 'field')}>
                  {#each g.controls as c (c.id)}
                    {#if c.kind === 'button'}
                      {@render ribbonButton(c)}
                    {:else if c.kind === 'stack'}
                      <div class="stack">
                        {#each c.items as b (b.id)}
                          {@render ribbonButton(b)}
                        {/each}
                      </div>
                    {:else if c.kind === 'field'}
                      <Tooltip text={c.title ?? (c.editable ? `${c.label}: ${c.value}` : `${c.label}: ${c.value} (read-only)`)} placement="bottom">
                        <div class="field">
                          {#if c.icon}<Icon name={c.icon} size="md" />{/if}
                          <span class="field-label"><Text role="label" shade="muted">{c.label}</Text></span>
                          <div class="field-input" style:width={fieldSizeToken(c.width)}>
                            {#if c.editable && c.options}
                              <Select
                                options={c.options}
                                value={c.value}
                                size="sm"
                                disabled={c.disabled ?? false}
                                ariaLabel={c.label}
                                onchange={(val) => c.onchange?.(val)}
                              />
                            {:else if c.editable}
                              <TextField
                                value={c.value}
                                size="sm"
                                disabled={c.disabled ?? false}
                                ariaLabel={c.label}
                                oninput={(e) => c.oninput?.(e.currentTarget.value)}
                                onchange={(e) => c.onchange?.(e.currentTarget.value)}
                              />
                            {:else}
                              <TextField value={c.value} readonly size="sm" ariaLabel={c.label} />
                            {/if}
                          </div>
                        </div>
                      </Tooltip>
                    {:else if c.kind === 'themes'}
                      {@const colors = c.theme?.dataColors ?? []}
                      <CraftRibbonGallery ariaLabel="Themes">
                        <Tooltip
                          text={c.theme
                            ? `Current theme: ${c.theme.name ?? c.theme.customTheme ?? c.theme.baseTheme ?? 'default'} (read-only)`
                            : 'No report'}
                          placement="bottom"
                        >
                          <div class="themes">
                            <div
                              class="theme-tile selected"
                              style:background={c.theme?.background ?? 'var(--dc-report-page-bg)'}
                              style:color={c.theme?.foreground ?? 'var(--dc-report-text)'}
                            >
                              <span class="aa">Aa</span>
                              <span class="bars">
                                {#each (colors.length > 0 ? colors : FALLBACK_SWATCHES).slice(0, 6) as color, i (i)}
                                  <span style:background={color} style:height={`${40 + ((i * 37) % 55)}%`}></span>
                                {/each}
                              </span>
                            </div>
                            <span class="theme-name">
                              <Text role="caption" shade="muted" truncate>
                                {c.theme?.customTheme ?? c.theme?.name ?? c.theme?.baseTheme ?? 'Default'}{c.theme?.customTheme ? ' (custom)' : ''}
                              </Text>
                            </span>
                          </div>
                        </Tooltip>
                      </CraftRibbonGallery>
                    {/if}
                  {/each}
                </div>
              </CraftRibbonGroup>
            {/if}
          {/each}
        </div>
      {/if}
    {/snippet}
  </CraftRibbon>
</div>

{#if menu}
  <Menu items={menu.items} x={menu.x} y={menu.y} label={menu.label} onclose={() => (menu = null)} />
{/if}

<style>
  .ribbon-root {
    position: relative;
    z-index: var(--dc-layer-overlay);
    flex: none;
  }

  .ribbon-body-inner {
    display: flex;
    align-items: stretch;
    width: 100%;
    height: 100%;
    min-width: 0;
  }

  .controls {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-tight);
    height: 100%;
  }

  .controls.fields {
    flex-direction: column;
    flex-wrap: wrap;
    max-height: calc(var(--dc-layout-ribbon-body) - var(--dc-size-bar-column));
    align-content: flex-start;
  }

  .stack {
    display: flex;
    flex-direction: column;
    gap: var(--dc-stroke-thin);
  }

  .field {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-stack);
    height: var(--dc-size-control-md);
    margin: var(--dc-space-gap-tight) var(--dc-space-gap-inline);
    color: var(--dc-text-muted);
  }

  .field-label {
    min-width: var(--dc-size-length-number-md);
    white-space: nowrap;
  }

  .themes {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--dc-space-gap-tight);
  }

  .theme-tile {
    --dc-const-theme-tile-w: 74px; /* const: largura da amostra do tema do relatório */
    --dc-const-theme-tile-h: 44px; /* const: altura da amostra do tema do relatório */
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    width: var(--dc-const-theme-tile-w);
    height: var(--dc-const-theme-tile-h);
    padding: var(--dc-space-gap-tight) var(--dc-space-pad-chip);
    border: var(--dc-stroke-thin) solid var(--dc-line-control-edge);
    border-radius: var(--dc-radius-control);
  }

  .theme-tile.selected {
    outline: var(--dc-stroke-focus) solid var(--dc-accent-border);
    outline-offset: var(--dc-stroke-thin);
  }

  .aa {
    font-family: var(--dc-type-caption-family);
    font-size: var(--dc-type-caption-size);
    line-height: var(--dc-type-caption-line);
  }

  .bars {
    display: flex;
    align-items: flex-end;
    gap: var(--dc-space-gap-tight);
    height: var(--dc-size-icon-lg);
  }

  .bars span {
    flex: 1;
    border-radius: var(--dc-radius-sm) var(--dc-radius-sm) 0 0;
  }

  .theme-name {
    max-width: var(--dc-size-length-short);
    overflow: hidden;
  }
</style>
