<script lang="ts">
  import Stack from '../../primitives/Stack.svelte'
  import Row from '../../primitives/Row.svelte'
  import Surface from '../../primitives/Surface.svelte'
  import Text from '../../primitives/Text.svelte'
  import IconButton from '../../controls/IconButton.svelte'
  import TitleBar from '../../patterns/TitleBar.svelte'
  import CaptionButton from '../../patterns/CaptionButton.svelte'
  import Ribbon from '../../patterns/Ribbon.svelte'
  import RibbonTabs from '../../patterns/RibbonTabs.svelte'
  import RibbonGroup from '../../patterns/RibbonGroup.svelte'
  import RibbonButton from '../../patterns/RibbonButton.svelte'
  import StatusBar from '../../patterns/StatusBar.svelte'
  import StatusItem from '../../patterns/StatusItem.svelte'
  import ViewRail from '../../patterns/ViewRail.svelte'
  import PaneFrame from '../../patterns/PaneFrame.svelte'
  import PaneStrip from '../../patterns/PaneStrip.svelte'
  import DocumentTabs from '../../patterns/DocumentTabs.svelte'
  import Splitter from '../../patterns/Splitter.svelte'
  import Toolbar from '../../patterns/Toolbar.svelte'

  let activeTab = $state('home')
  let activeView = $state('report')
  let activePage = $state<string | number>(1)
  let paneCollapsed = $state(false)
  let ribbonCollapsed = $state(false)
</script>

<Stack gap="section">
  <Surface level="background" border radius="surface">
    <Stack gap="none">
      <TitleBar dragRegion={false}>
        {#snippet left()}
          <Toolbar ariaLabel="QAT">
            <IconButton icon="save" label="Save" size="sm" />
            <IconButton icon="undo" label="Undo" size="sm" />
            <IconButton icon="redo" label="Redo" size="sm" disabled />
          </Toolbar>
        {/snippet}
        {#snippet center()}
          <Text role="label">AcmeOutfitters.pbip — DashCraft</Text>
        {/snippet}
        {#snippet right()}
          <CaptionButton kind="minimize" label="Minimize" />
          <CaptionButton kind="maximize" label="Maximize" />
          <CaptionButton kind="close" label="Close" />
        {/snippet}
      </TitleBar>

      <Ribbon collapsed={ribbonCollapsed}>
        {#snippet tabs()}
          <RibbonTabs
            tabs={[
              { id: 'home', label: 'Home' },
              { id: 'insert', label: 'Insert' },
              { id: 'measure', label: 'Measure tools', contextual: true },
            ]}
            active={activeTab}
            collapsed={ribbonCollapsed}
            onfile={() => {}}
            onselect={(id) => (activeTab = id)}
            ontogglecollapse={() => (ribbonCollapsed = !ribbonCollapsed)}
          />
        {/snippet}
        {#snippet body()}
          <RibbonGroup label="Clipboard">
            <RibbonButton label="Paste" icon="paste" layout="large" hasMenu split />
            <Stack gap="tight">
              <RibbonButton label="Cut" icon="cut" layout="small" />
              <RibbonButton label="Copy" icon="copy" layout="small" />
            </Stack>
          </RibbonGroup>
          <RibbonGroup label="Data">
            <RibbonButton label="Get data" icon="getData" layout="large" hasMenu />
            <RibbonButton label="Refresh" icon="refresh" layout="large" />
          </RibbonGroup>
        {/snippet}
      </Ribbon>

      <Row gap="none" align="stretch">
        <ViewRail
          items={[
            { id: 'report', label: 'Report view', icon: 'report' },
            { id: 'table', label: 'Table view', icon: 'data' },
            { id: 'model', label: 'Model view', icon: 'model' },
            { id: 'dax', label: 'DAX query', icon: 'document', badge: 'DAX' },
          ]}
          active={activeView}
          onselect={(id) => (activeView = id)}
        />
        <Surface level="canvas" pad="roomy">
          <Text role="body" shade="muted">Canvas area ({activeView})</Text>
        </Surface>
        <Splitter onresize={() => {}} />
        {#if paneCollapsed}
          <PaneStrip title="Data" icon="data" onexpand={() => (paneCollapsed = false)} />
        {:else}
          <PaneFrame title="Data" ontogglecollapse={() => (paneCollapsed = true)}>
            <Stack pad="regular" gap="row">
              <Text role="body">Sales</Text>
              <Text role="body" shade="muted">Customer</Text>
            </Stack>
          </PaneFrame>
        {/if}
      </Row>

      <DocumentTabs
        items={[
          { id: 1, label: 'Overview' },
          { id: 2, label: 'Margin Detail' },
          { id: 3, label: 'Tooltip', hidden: true },
        ]}
        activeId={activePage}
        onselect={(id) => (activePage = id)}
      />

      <StatusBar>
        <StatusItem>Page 1 of 3</StatusItem>
        <StatusItem tone="good">Model loaded</StatusItem>
      </StatusBar>
    </Stack>
  </Surface>
</Stack>
