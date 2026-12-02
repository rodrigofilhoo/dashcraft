<script module lang="ts">
  export interface RibbonTabDescriptor {
    id: string
    label: string
    contextual?: boolean
  }
</script>

<script lang="ts">
  import TabStrip from '../composites/TabStrip.svelte'
  import Tab from '../composites/Tab.svelte'
  import IconButton from '../controls/IconButton.svelte'
  import Tooltip from '../composites/Tooltip.svelte'

  let {
    tabs,
    active,
    collapsed = false,
    fileLabel = 'File',
    fileTitle = 'File',
    collapseTitle,
    onfile,
    onselect,
    ontogglecollapse,
  }: {
    tabs: readonly RibbonTabDescriptor[]
    active: string
    collapsed?: boolean
    fileLabel?: string
    fileTitle?: string
    collapseTitle?: string
    onfile?: () => void
    onselect: (id: string) => void
    ontogglecollapse?: () => void
  } = $props()
</script>

<div class="dc-ribbon-tabs">
  {#if onfile}
    <Tooltip text={fileTitle} placement="bottom-start">
      <button type="button" class="dc-ribbon-file dc-focus-ring" onclick={onfile}>
        {fileLabel}
      </button>
    </Tooltip>
  {/if}
  <div class="dc-ribbon-strip">
    <TabStrip ariaLabel="Ribbon tabs">
      {#each tabs as tab (tab.id)}
        <Tab
          selected={tab.id === active}
          accent={tab.contextual}
          onclick={() => onselect(tab.id)}
          ondblclick={ontogglecollapse}
        >
          {tab.label}
        </Tab>
      {/each}
    </TabStrip>
  </div>
  {#if ontogglecollapse}
    <div class="dc-ribbon-collapse">
      <Tooltip text={collapseTitle ?? (collapsed ? 'Expand the ribbon' : 'Collapse the ribbon')}>
        <IconButton
          icon={collapsed ? 'chevronDown' : 'chevronUp'}
          label={collapsed ? 'Expand the ribbon' : 'Collapse the ribbon'}
          size="sm"
          onclick={ontogglecollapse}
        />
      </Tooltip>
    </div>
  {/if}
</div>

<style>
  .dc-ribbon-tabs {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-inline);
    height: var(--dc-layout-ribbon-tabs);
    padding: 0 var(--dc-space-pad-control);
    background-color: var(--dc-surface-chrome);
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-divider);
  }

  .dc-ribbon-file {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    height: var(--dc-size-control-sm);
    padding: 0 var(--dc-space-pad-segment);
    border: 0;
    border-radius: var(--dc-radius-control);
    background-color: var(--dc-accent-strong);
    color: var(--dc-text-on-strong);
    font-family: var(--dc-type-body-strong-family);
    font-size: var(--dc-type-body-strong-size);
    line-height: var(--dc-type-body-strong-line);
    font-weight: var(--dc-type-body-strong-weight);
    cursor: pointer;
  }

  .dc-ribbon-file:hover {
    background-color: var(--dc-accent-strong-hover);
  }

  .dc-ribbon-file:active {
    background-color: var(--dc-accent-strong-pressed);
  }

  .dc-ribbon-strip {
    flex: 1 1 auto;
    min-width: 0;
    overflow: hidden;
  }

  .dc-ribbon-strip :global(.dc-tab-strip) {
    border-bottom: 0;
  }

  .dc-ribbon-collapse {
    flex: none;
  }
</style>
