<script module lang="ts">
  import type { IconName } from '../../lib/icons'

  /** A title bar search result: a ribbon command or a model field. */
  export interface SearchItem {
    kind: 'command' | 'field'
    label: string
    detail?: string
    icon: IconName
    enabled: boolean
    run: () => void
  }

  /** A Quick Access Toolbar button: its state, tooltip (with the shortcut) and action. */
  export interface QatAction {
    enabled: boolean
    title: string
    run: () => void
  }
</script>

<script lang="ts">
  import { IconButton, ListRow, SearchField, Text, TitleBar as CraftTitleBar, Tooltip } from '../../lib/craft'
  import { NOT_AVAILABLE } from '../../lib/shell'
  import { isSearchShortcut } from '../../lib/editing'

  // Title bar row: app mark, Quick Access Toolbar (Save, Undo and Redo of the document's edit
  // history), the centered document title and the search box (commands and fields).
  let { title, items, qat }: { title: string; items: SearchItem[]; qat: { save: QatAction; undo: QatAction; redo: QatAction } } = $props()

  const qatButtons = $derived<Array<{ action: QatAction; icon: IconName; label: string }>>([
    { action: qat.save, icon: 'save', label: 'Save' },
    { action: qat.undo, icon: 'undo', label: 'Undo' },
    { action: qat.redo, icon: 'redo', label: 'Redo' },
  ])

  let query = $state('')
  let open = $state(false)
  let input = $state<ReturnType<typeof SearchField> | null>(null)
  let active = $state(0)

  const q = $derived(query.trim().toLowerCase())
  const results = $derived.by(() => {
    if (!q) return []
    const hit = (i: SearchItem) => i.label.toLowerCase().includes(q) || (i.detail?.toLowerCase().includes(q) ?? false)
    const commands = items.filter((i) => i.kind === 'command' && hit(i)).slice(0, 8)
    const fields = items.filter((i) => i.kind === 'field' && hit(i)).slice(0, 10)
    return [...commands, ...fields]
  })

  function run(item: SearchItem) {
    if (!item.enabled) return
    item.run()
    query = ''
    open = false
    input?.blur()
  }

  function keydown(event: KeyboardEvent) {
    if (event.key === 'Escape') {
      query = ''
      open = false
      input?.blur()
    } else if (event.key === 'ArrowDown') {
      event.preventDefault()
      active = Math.min(results.length - 1, active + 1)
    } else if (event.key === 'ArrowUp') {
      event.preventDefault()
      active = Math.max(0, active - 1)
    } else if (event.key === 'Enter') {
      const item = results[active]
      if (item) run(item)
    }
  }

  $effect(() => {
    void q
    active = 0
  })

  /** Alt+Q focuses the search box, as in Desktop. */
  function globalKey(event: KeyboardEvent) {
    if (isSearchShortcut(event)) {
      event.preventDefault()
      input?.focus()
    }
  }
</script>

<svelte:window onkeydown={globalKey} />

<CraftTitleBar>
  {#snippet left()}
    <div class="left">
      <span class="mark" aria-hidden="true"></span>
      <div class="qat" role="toolbar" aria-label="Quick access toolbar">
        {#each qatButtons as b (b.label)}
          <Tooltip text={b.action.title} placement="bottom">
            <IconButton
              icon={b.icon}
              label={b.label}
              size="sm"
              iconSize="md"
              disabled={!b.action.enabled}
              onclick={b.action.run}
            />
          </Tooltip>
        {/each}
      </div>
    </div>
  {/snippet}

  {#snippet center()}
    <span class="title" title={title}>
      <Text role="body" truncate>{title}</Text>
    </span>
  {/snippet}

  {#snippet right()}
    <div class="search-wrap">
      <Tooltip text="Search commands and fields (Alt+Q)" placement="bottom">
        <div class="search-box">
          <SearchField
            bind:this={input}
            size="sm"
            placeholder="Search"
            bind:value={query}
            onfocus={() => (open = true)}
            onblur={() => setTimeout(() => (open = false), 150)}
            onkeydown={keydown}
            ariaLabel="Search commands and fields (Alt+Q)"
            role="combobox"
            ariaExpanded={open && results.length > 0}
            ariaControls="title-search-results"
          />
        </div>
      </Tooltip>
      {#if open && q}
        <div class="results" id="title-search-results" role="listbox">
          {#each results as item, i (i)}
            {#if i === 0 || results[i - 1].kind !== item.kind}
              <div class="section">
                <Text role="caption" shade="muted">{item.kind === 'command' ? 'Actions' : 'Fields'}</Text>
              </div>
            {/if}
            <Tooltip
              text={item.enabled ? (item.detail ?? '') : NOT_AVAILABLE}
              disabled={item.enabled && !item.detail}
              placement="left"
            >
              <ListRow
                selected={i === active}
                disabled={!item.enabled}
                icon={item.icon}
                onmousedown={(e) => e.preventDefault()}
                onclick={() => run(item)}
              >
                {item.label}
                {#snippet trailing()}
                  {#if item.detail}
                    <Text role="caption" shade="faint" truncate>{item.detail}</Text>
                  {/if}
                {/snippet}
              </ListRow>
            </Tooltip>
          {:else}
            <div class="none">
              <Text role="body" shade="faint" italic>No commands or fields match “{query}”.</Text>
            </div>
          {/each}
        </div>
      {/if}
    </div>
  {/snippet}
</CraftTitleBar>

<style>
  .left {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-item);
  }

  .mark {
    width: var(--dc-size-icon-md);
    height: var(--dc-size-icon-md);
    margin-left: var(--dc-space-gap-inline);
    background-image: url('/favicon.png');
    background-position: center;
    background-size: contain;
    background-repeat: no-repeat;
  }

  .qat {
    display: flex;
    gap: var(--dc-space-gap-tight);
  }

  .title {
    display: block;
    max-width: 100%;
    overflow: hidden;
    text-align: center;
  }

  .search-wrap {
    --dc-const-title-search-w: 360px; /* const: largura máxima da busca na barra de título */
    position: relative;
    width: min(100%, var(--dc-const-title-search-w));
  }

  .search-wrap :global(.dc-tooltip-trigger) {
    width: 100%;
  }

  .search-box {
    width: 100%;
  }

  .results {
    --dc-const-search-results-h: 420px; /* const: altura máxima do popover de busca no título */
    position: absolute;
    top: calc(100% + var(--dc-space-gap-tight));
    right: 0;
    left: 0;
    z-index: var(--dc-layer-popup);
    max-height: var(--dc-const-search-results-h);
    overflow: auto;
    padding: var(--dc-space-pad-chip) 0;
    border: var(--dc-stroke-thin) solid var(--dc-line-frame);
    border-radius: var(--dc-radius-surface);
    background-color: var(--dc-surface-raised);
    box-shadow: var(--dc-shadow-popup);
  }

  .section {
    padding: var(--dc-space-pad-control) var(--dc-space-pad-regular) var(--dc-space-gap-tight);
    font-weight: var(--dc-type-body-strong-weight);
  }

  .none {
    padding: var(--dc-space-pad-regular) var(--dc-space-pad-segment);
  }
</style>
