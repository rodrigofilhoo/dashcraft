<script lang="ts">
  import Stack from '../../primitives/Stack.svelte'
  import Badge from '../../controls/Badge.svelte'
  import Button from '../../controls/Button.svelte'
  import TabStrip from '../../composites/TabStrip.svelte'
  import Tab from '../../composites/Tab.svelte'
  import List from '../../composites/List.svelte'
  import ListRow from '../../composites/ListRow.svelte'
  import TreeRow from '../../composites/TreeRow.svelte'
  import Disclosure from '../../composites/Disclosure.svelte'
  import Section from '../../composites/Section.svelte'
  import EmptyState from '../../composites/EmptyState.svelte'

  let activeTab = $state('home')
  let selectedItem = $state('sales')
  let treeExpanded = $state(true)
  let discOpen = $state(true)
</script>

<Stack gap="section">
  <Section title="Tabs &amp; Contextual Tab">
    <TabStrip ariaLabel="Demo tabs">
      <Tab selected={activeTab === 'home'} onclick={() => (activeTab = 'home')}>Home</Tab>
      <Tab selected={activeTab === 'insert'} onclick={() => (activeTab = 'insert')}>Insert</Tab>
      <Tab selected={activeTab === 'tools'} accent badge={2} onclick={() => (activeTab = 'tools')}>
        Table tools
      </Tab>
      <Tab disabled>Disabled</Tab>
    </TabStrip>
  </Section>

  <Section title="List &amp; Tree">
    <List ariaLabel="Tables">
      <ListRow icon="table" selected={selectedItem === 'sales'} onclick={() => (selectedItem = 'sales')}>
        Sales
        {#snippet trailing()}<Badge size="sm">12k</Badge>{/snippet}
      </ListRow>
      <ListRow icon="table" selected={selectedItem === 'product'} onclick={() => (selectedItem = 'product')}>
        Product
      </ListRow>
      <ListRow icon="hidden" disabled>Hidden table</ListRow>
    </List>

    <div role="tree" aria-label="Model fields">
      <TreeRow level={0} expandable expanded={treeExpanded} icon="table" ontoggle={() => (treeExpanded = !treeExpanded)}>
        Sales
      </TreeRow>
      {#if treeExpanded}
        <TreeRow level={1} icon="measure" selected draggable>Total Sales</TreeRow>
        <TreeRow level={1} icon="numeric" draggable>Amount</TreeRow>
      {/if}
    </div>
  </Section>

  <Disclosure bind:open={discOpen} label="Advanced section">
    <EmptyState icon="search" title="No filters applied" description="Drag fields here to filter.">
      {#snippet action()}<Button size="sm">Add filter</Button>{/snippet}
    </EmptyState>
  </Disclosure>
</Stack>
