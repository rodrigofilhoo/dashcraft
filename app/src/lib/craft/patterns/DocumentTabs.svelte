<script module lang="ts">
  export interface DocumentTabItem {
    id: string | number
    label: string
    hidden?: boolean
    detail?: string
  }
</script>

<script lang="ts">
  import type { Snippet } from 'svelte'
  import Icon from '../primitives/Icon.svelte'
  import Tooltip from '../composites/Tooltip.svelte'
  import { rovingFocus } from '../behavior/roving'

  let {
    items,
    activeId,
    ariaLabel = 'Pages',
    leading,
    trailing,
    onselect,
    oncontextmenu,
    editingId = null,
    ondblclick,
    onrenamecommit,
    onrenamecancel,
  }: {
    items: readonly DocumentTabItem[]
    activeId: string | number | null
    ariaLabel?: string
    leading?: Snippet
    trailing?: Snippet
    onselect: (id: string | number) => void
    oncontextmenu?: (id: string | number, event: MouseEvent) => void
    /** Tab shown as an inline text box (Desktop's in-place page rename). */
    editingId?: string | number | null
    ondblclick?: (id: string | number) => void
    /** Enter or focus loss: the typed text, untrimmed. */
    onrenamecommit?: (id: string | number, value: string) => void
    /** Escape. */
    onrenamecancel?: () => void
  } = $props()

  let stripEl = $state<HTMLDivElement | null>(null)
  // Guards against a second commit (Enter, then the blur caused by unmounting the input).
  let editDone = false

  function startEdit(node: HTMLInputElement) {
    editDone = false
    node.focus()
    node.select()
  }

  function finishEdit(id: string | number, value: string | null) {
    if (editDone) return
    editDone = true
    if (value === null) onrenamecancel?.()
    else onrenamecommit?.(id, value)
  }

  $effect(() => {
    void activeId
    stripEl?.querySelector<HTMLElement>('.dc-doc-tab[aria-selected="true"]')?.scrollIntoView({
      block: 'nearest',
      inline: 'nearest',
    })
  })
</script>

<nav class="dc-doc-tabs" aria-label={ariaLabel}>
  {#if leading}
    <div class="dc-doc-tabs-leading">{@render leading()}</div>
  {/if}
  <div
    bind:this={stripEl}
    class="dc-doc-tabs-strip"
    role="tablist"
    use:rovingFocus={{ orientation: 'horizontal', selector: '[role="tab"]' }}
  >
    {#each items as item (item.id)}
      {#if editingId !== null && item.id === editingId}
        <div class="dc-doc-tab dc-doc-tab-editing">
          <input
            class="dc-doc-tab-input"
            value={item.label}
            aria-label="Page name"
            spellcheck="false"
            use:startEdit
            onkeydown={(e) => {
              if (e.key === 'Enter') {
                e.preventDefault()
                finishEdit(item.id, e.currentTarget.value)
              } else if (e.key === 'Escape') {
                e.preventDefault()
                e.stopPropagation()
                finishEdit(item.id, null)
              }
              e.stopPropagation()
            }}
            onblur={(e) => finishEdit(item.id, e.currentTarget.value)}
          />
        </div>
      {:else}
        <Tooltip text={item.detail ?? ''} disabled={!item.detail} placement="top">
          <button
            type="button"
            role="tab"
            class="dc-doc-tab dc-focus-ring"
            aria-selected={item.id === activeId}
            data-hidden={item.hidden ? 'true' : undefined}
            onclick={() => onselect(item.id)}
            ondblclick={() => ondblclick?.(item.id)}
            oncontextmenu={(e) => {
              if (oncontextmenu) {
                e.preventDefault()
                oncontextmenu(item.id, e)
              }
            }}
          >
            {#if item.hidden}
              <Icon name="hidden" size="sm" />
            {/if}
            <span class="dc-doc-tab-label">{item.label}</span>
          </button>
        </Tooltip>
      {/if}
    {/each}
    {#if trailing}
      <div class="dc-doc-tabs-trailing">{@render trailing()}</div>
    {/if}
  </div>
</nav>

<style>
  .dc-doc-tabs {
    display: flex;
    flex: none;
    align-items: stretch;
    height: var(--dc-layout-pagetabs);
    border-top: var(--dc-stroke-thin) solid var(--dc-line-border);
    background-color: var(--dc-surface-chrome);
    color: var(--dc-text-normal);
  }

  .dc-doc-tabs-leading {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-tight);
    padding: 0 var(--dc-space-pad-control);
    border-right: var(--dc-stroke-thin) solid var(--dc-line-border);
  }

  .dc-doc-tabs-strip {
    display: flex;
    flex: 1 1 auto;
    align-items: stretch;
    min-width: 0;
    overflow-x: auto;
    overflow-y: hidden;
    scrollbar-width: none;
  }

  .dc-doc-tabs-strip :global(.dc-tooltip-trigger) {
    align-self: stretch;
    align-items: stretch;
  }

  .dc-doc-tab {
    position: relative;
    display: inline-flex;
    flex: none;
    align-items: center;
    gap: var(--dc-space-gap-inline);
    height: 100%;
    box-sizing: border-box;
    max-width: var(--dc-size-plot-width);
    padding: 0 var(--dc-space-pad-roomy) var(--dc-stroke-heavy);
    border: 0;
    border-right: var(--dc-stroke-thin) solid var(--dc-line-border);
    background: transparent;
    color: var(--dc-text-muted);
    font-family: var(--dc-type-body-family);
    font-size: var(--dc-type-body-size);
    line-height: var(--dc-type-body-line);
    white-space: nowrap;
    cursor: pointer;
  }

  .dc-doc-tab:hover {
    background-color: var(--dc-state-hover);
    color: var(--dc-text-normal);
  }

  .dc-doc-tab[aria-selected='true'] {
    background-color: var(--dc-surface-panel);
    color: var(--dc-text-normal);
    font-weight: var(--dc-type-body-strong-weight);
  }

  .dc-doc-tab[aria-selected='true']::after {
    content: '';
    position: absolute;
    right: 0;
    bottom: 0;
    left: 0;
    height: var(--dc-stroke-heavy);
    background-color: var(--dc-accent-strong);
  }

  .dc-doc-tab[data-hidden='true'] {
    font-style: italic;
  }

  .dc-doc-tab-label {
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .dc-doc-tab-editing {
    padding: 0 var(--dc-space-gap-inline);
    background-color: var(--dc-surface-panel);
    cursor: text;
  }

  .dc-doc-tab-input {
    width: var(--dc-size-popup-min);
    height: var(--dc-size-control-sm);
    padding: 0 var(--dc-space-pad-control);
    border: var(--dc-stroke-thin) solid var(--dc-line-focus);
    border-radius: var(--dc-radius-control);
    background-color: var(--dc-surface-sunken);
    color: var(--dc-text-normal);
    font-family: var(--dc-type-body-family);
    font-size: var(--dc-type-body-size);
    line-height: var(--dc-type-body-line);
    outline: var(--dc-stroke-focus) solid var(--dc-line-focus);
    outline-offset: calc(var(--dc-stroke-focus) * -1);
  }

  .dc-doc-tabs-trailing {
    display: flex;
    align-items: center;
    padding: 0 var(--dc-space-pad-control);
  }
</style>
