<script lang="ts">
  import { onMount } from 'svelte'
  import { getCurrentWindow } from '@tauri-apps/api/window'
  import { commands, events } from './lib/bindings'
  import * as backend from './lib/backend'
  import { execute } from './lib/ops'
  import { EmptyState } from './lib/craft'
  import PowerQueryEditor from './components/views/PowerQueryEditor.svelte'
  import GetDataDialog, { type LocalConnectorKind } from './components/views/GetDataDialog.svelte'
  import NetworkConnectorsDialog from './components/views/NetworkConnectorsDialog.svelte'
  import EnterDataDialog from './components/views/EnterDataDialog.svelte'
  import EditParametersDialog from './components/views/EditParametersDialog.svelte'
  import type { NetConnectorKind } from './lib/net'

  const search = new URLSearchParams(window.location.search)
  let docId = $state(search.get('docId') ?? '')
  let title = $state(search.get('title') ?? 'DashCraft')
  let initialQuery = $state<string | null>(search.get('initialQuery'))
  let refreshSeq = $state(0)

  let getDataOpen = $state(false)
  let getDataKind = $state<LocalConnectorKind>('csv')
  let getDataPath = $state('')
  let netConnOpen = $state(false)
  let netConnKind = $state<NetConnectorKind>('sqlServer')
  let enterDataOpen = $state(false)
  let editParamsOpen = $state(false)

  onMount(() => {
    let disposed = false
    let unlistenFocus: (() => void) | undefined

    void (async () => {
      if (!docId) {
        try {
          const current = await backend.currentDocument()
          if (!disposed && current) {
            docId = current.summary.docId
            title = current.summary.fileName
          }
        } catch {
          // Ignore if no document is open.
        }
      }
      try {
        const stop = await events.powerQueryFocus.listen((event) => {
          docId = event.payload.docId
          title = event.payload.title
          initialQuery = event.payload.initialQuery
          refreshSeq += 1
        })
        if (disposed) stop()
        else unlistenFocus = stop
      } catch {
        // Non-Tauri browser preview fallback.
      }
    })()

    return () => {
      disposed = true
      unlistenFocus?.()
    }
  })

  async function handleCloseAndApply(applied: boolean, closeWindow: boolean) {
    if (docId) {
      try {
        await commands.notifyPowerQueryApplied(docId, applied)
      } catch {
        // Main window may have closed.
      }
    }
    if (closeWindow) {
      try {
        await getCurrentWindow().close()
      } catch {
        // Ignore in non-Tauri preview.
      }
    }
  }
</script>

<main class="pq-window" aria-label={title ? `${title} - Power Query Editor` : 'Power Query Editor'}>
  {#if docId}
    <PowerQueryEditor
      standalone={true}
      {docId}
      {initialQuery}
      {refreshSeq}
      oncloseandapply={(applied, closeWindow) => void handleCloseAndApply(applied, closeWindow)}
      onopengetdata={() => {
        getDataKind = 'csv'
        getDataPath = ''
        getDataOpen = true
      }}
      onopenenterdata={() => (enterDataOpen = true)}
      onopenparams={() => (editParamsOpen = true)}
    />

    <EnterDataDialog
      bind:open={enterDataOpen}
      {docId}
      onloaded={(table) => {
        initialQuery = table
        refreshSeq += 1
      }}
      onedit={(table) => {
        initialQuery = table
        refreshSeq += 1
      }}
    />

    <GetDataDialog
      bind:open={getDataOpen}
      {docId}
      initialKind={getDataKind}
      initialPath={getDataPath}
      onimported={(table) => {
        initialQuery = table
        refreshSeq += 1
      }}
      ontransform={(table) => {
        initialQuery = table
        refreshSeq += 1
      }}
      onblankquery={async () => {
        const res = await execute('query.create', { docId, name: 'Query1' })
        if (res.ok) {
          initialQuery = res.value.name
          refreshSeq += 1
        }
      }}
      onselectnetwork={(kind) => {
        netConnKind = kind
        netConnOpen = true
      }}
    />

    <NetworkConnectorsDialog
      bind:open={netConnOpen}
      {docId}
      initialKind={netConnKind}
      onimported={(table) => {
        initialQuery = table
        refreshSeq += 1
      }}
    />

    <EditParametersDialog
      bind:open={editParamsOpen}
      {docId}
      onapplied={() => {
        refreshSeq += 1
      }}
    />
  {:else}
    <div class="pq-empty">
      <EmptyState
        icon="queries"
        title="No document open"
        description="Open a document in DashCraft and click Transform data to edit queries."
      />
    </div>
  {/if}
</main>

<style>
  .pq-window {
    width: 100vw;
    height: 100vh;
    overflow: hidden;
    display: flex;
    flex-direction: column;
    background: var(--dc-surface-background);
    color: var(--dc-text-normal);
  }

  .pq-empty {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
  }
</style>
