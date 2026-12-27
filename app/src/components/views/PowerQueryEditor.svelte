<script lang="ts">
  import {
    Badge,
    Button,
    Checkbox,
    Dialog,
    DialogFooter,
    EmptyState,
    IconButton,
    ListRow,
    Menu,
    Notice,
    Ribbon,
    RibbonButton,
    RibbonGroup,
    RibbonTabs,
    SearchField,
    Select,
    StatusBar,
    StatusItem,
    Text,
    TextField,
    Tooltip,
    TreeRow,
    type MenuEntry,
    type RibbonTabDescriptor,
  } from '../../lib/craft'
  import { runOp } from '../../lib/pqHelpers'
  import { netOps, type QueryFoldingInspectOut } from '../../lib/net'
  import type {
    JsonValue,
    QueryEntryOut,
    QueryGroupOut,
    QueryPreviewOut,
    QueryStepOut,
    TableLoadErrorsOut,
  } from '../../lib/ops.gen'
  import PqMergeDialog from './pq/PqMergeDialog.svelte'
  import PqAppendDialog from './pq/PqAppendDialog.svelte'
  import PqPivotUnpivotDialog from './pq/PqPivotUnpivotDialog.svelte'
  import PqConditionalColumnDialog from './pq/PqConditionalColumnDialog.svelte'
  import PqColumnFromExamplesPane from './pq/PqColumnFromExamplesPane.svelte'
  import PqDependenciesDialog from './pq/PqDependenciesDialog.svelte'
  import PqDataSourceSettingsDialog from './pq/PqDataSourceSettingsDialog.svelte'

  let {
    open = $bindable(false),
    standalone = false,
    docId,
    initialQuery = null,
    refreshSeq = 0,
    oncloseandapply,
    onopengetdata,
    onopenenterdata,
    onopenparams,
  }: {
    open?: boolean
    standalone?: boolean
    docId: string
    initialQuery?: string | null
    refreshSeq?: number
    oncloseandapply?: (applied: boolean, closeWindow: boolean) => void
    onopengetdata?: () => void
    onopenenterdata?: () => void
    onopenparams?: () => void
  } = $props()

  const RIBBON_TABS: RibbonTabDescriptor[] = [
    { id: 'home', label: 'Home' },
    { id: 'transform', label: 'Transform' },
    { id: 'addColumn', label: 'Add Column' },
    { id: 'view', label: 'View' },
  ]

  let activeTab = $state('home')
  let ribbonCollapsed = $state(false)
  let queriesCollapsed = $state(false)

  let queries = $state<QueryEntryOut[]>([])
  let groups = $state<QueryGroupOut[]>([])
  let collapsedGroups = $state<Record<string, boolean>>({})
  let filter = $state('')
  let activeName = $state<string | null>(null)
  let steps = $state<QueryStepOut[]>([])
  let activeStepName = $state<string | null>(null)
  let formulaDraft = $state('')
  let preview = $state<QueryPreviewOut | null>(null)
  let loadErrors = $state<TableLoadErrorsOut[]>([])
  let foldingInfo = $state<QueryFoldingInspectOut | null>(null)
  let stepFoldingMap = $state<Record<string, QueryFoldingInspectOut>>({})
  let nativeQueryOpen = $state(false)

  // View toggles
  let showFormulaBar = $state(true)
  let showQuality = $state(true)
  let showDistribution = $state(false)
  let showProfilePanel = $state(false)
  let monospaced = $state(false)

  let loading = $state(false)
  let busy = $state(false)
  let error = $state<string | null>(null)
  let selectedColumn = $state<string | null>(null)

  // Dropdown menu state
  let menuAnchor = $state<HTMLElement | null>(null)
  let menuItems = $state<MenuEntry[]>([])
  let menuKind = $state<string | null>(null)

  // Sub-dialogs
  let advOpen = $state(false)
  let advText = $state('')
  let advDiag = $state<string | null>(null)

  let mergeOpen = $state(false)
  let appendOpen = $state(false)
  let pivotOpen = $state(false)
  let pivotMode = $state<'pivot' | 'unpivot'>('pivot')
  let condColOpen = $state(false)
  let cfeOpen = $state(false)
  let depsOpen = $state(false)
  let privacyOpen = $state(false)
  let errorsOpen = $state(false)

  // Query Properties dialog
  let propsOpen = $state(false)
  let propGroup = $state('')
  let propEnableLoad = $state(true)
  let propIncludeRefresh = $state(true)
  let propDesc = $state('')

  // Group management dialog
  let groupDlgOpen = $state(false)
  let newGroupName = $state('')

  // Inline transform prompt
  let promptKind = $state<
    null | 'topRows' | 'bottomRows' | 'removeTopRows' | 'removeBottomRows' | 'replace' | 'split' | 'customCol' | 'groupBy' | 'renameCol' | 'newQuery' | 'duplicate' | 'reference' | 'indexCustom' | 'prefix' | 'suffix'
  >(null)
  let pArg1 = $state('')
  let pArg2 = $state('')
  let pArg3 = $state('')

  const activeQuery = $derived(queries.find((q) => q.name === activeName) ?? null)
  const filteredQueries = $derived(
    queries.filter((q) => !filter.trim() || q.name.toLowerCase().includes(filter.trim().toLowerCase())),
  )
  const totalErrorRows = $derived(loadErrors.reduce((sum, t) => sum + t.errorRowCount, 0))
  const previewColumns = $derived(preview?.columns.map((c) => c.name) ?? [])

  const groupedQueries = $derived.by(() => {
    const map = new Map<string, QueryEntryOut[]>()
    for (const g of groups) {
      map.set(g.folder, [])
    }
    const ungrouped: QueryEntryOut[] = []
    for (const q of filteredQueries) {
      const grp = q.queryGroup?.trim()
      if (grp) {
        const list = map.get(grp) ?? []
        list.push(q)
        map.set(grp, list)
      } else {
        ungrouped.push(q)
      }
    }
    return { map, ungrouped }
  })

  $effect(() => {
    void refreshSeq
    if ((open || standalone) && docId) {
      void loadAll(initialQuery)
      void refreshLoadErrors()
    }
  })

  async function refreshLoadErrors() {
    try {
      const res = await runOp('query.errors.list', { docId })
      loadErrors = res.tables.filter((t) => t.errorRowCount > 0)
    } catch {
      loadErrors = []
    }
  }

  async function loadAll(preferName: string | null = null) {
    loading = true
    error = null
    try {
      const res = await runOp('query.list', { docId })
      queries = res.queries
      groups = res.groups
      const target =
        (preferName ? res.queries.find((q) => q.name === preferName) : null) ??
        (activeName ? res.queries.find((q) => q.name === activeName) : null) ??
        res.queries[0] ??
        null
      if (target) {
        await selectQuery(target)
      } else {
        activeName = null
        steps = []
        preview = null
      }
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
    } finally {
      loading = false
    }
  }

  async function selectQuery(q: QueryEntryOut) {
    activeName = q.name
    steps = q.steps
    const lastStep = q.steps[q.steps.length - 1] ?? null
    activeStepName = lastStep?.name ?? null
    formulaDraft = lastStep?.formula ?? q.mExpression
    selectedColumn = null
    await runPreview(q.mExpression, activeStepName)
  }

  async function selectStep(step: QueryStepOut) {
    activeStepName = step.name
    formulaDraft = step.formula
    if (activeQuery) {
      await runPreview(activeQuery.mExpression, step.name)
    }
  }

  async function runPreview(mExpression: string, stepName: string | null) {
    busy = true
    error = null
    try {
      preview = await runOp('query.preview', {
        docId,
        mExpression,
        stepName: stepName ?? undefined,
        maxRows: 200,
        includeProfiles: showQuality || showDistribution || showProfilePanel,
      })
      try {
        foldingInfo = await netOps.inspectFolding({
          mExpression,
          stepName: stepName ?? undefined,
        })
      } catch {
        foldingInfo = null
      }
      void refreshStepFolding(mExpression)
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
      preview = null
    } finally {
      busy = false
    }
  }

  async function refreshStepFolding(mExpression: string) {
    const currentSteps = steps
    if (currentSteps.length === 0) {
      stepFoldingMap = {}
      return
    }
    const next: Record<string, QueryFoldingInspectOut> = {}
    await Promise.all(
      currentSteps.map(async (s) => {
        try {
          next[s.name] = await netOps.inspectFolding({
            mExpression,
            stepName: s.name,
          })
        } catch {
          // Ignore individual step inspection failures.
        }
      }),
    )
    stepFoldingMap = next
  }

  async function saveMText(nextM: string, focusLastStep = true) {
    if (!activeQuery) return
    busy = true
    error = null
    try {
      await runOp('query.update', {
        docId,
        name: activeQuery.name,
        mExpression: nextM,
      })
      const stepRes = await runOp('query.steps', { mExpression: nextM })
      queries = queries.map((q) =>
        q.name === activeQuery.name ? { ...q, mExpression: nextM, steps: stepRes.steps } : q,
      )
      steps = stepRes.steps
      const targetStep = focusLastStep
        ? stepRes.steps[stepRes.steps.length - 1]
        : stepRes.steps.find((s) => s.name === activeStepName) ?? stepRes.steps[stepRes.steps.length - 1]
      activeStepName = targetStep?.name ?? null
      formulaDraft = targetStep?.formula ?? nextM
      await runPreview(nextM, activeStepName)
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
    } finally {
      busy = false
    }
  }

  async function applyTransform(transform: Record<string, unknown>) {
    if (!activeQuery) return
    busy = true
    error = null
    try {
      const res = await runOp('query.applyTransform', {
        mExpression: activeQuery.mExpression,
        transform: transform as JsonValue,
      })
      await saveMText(res.mExpression, true)
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
      busy = false
    }
  }

  async function handleCloseAndApply(applyChanges: boolean) {
    busy = true
    error = null
    try {
      await runOp('query.closeAndApply', {
        docId,
        applyChanges,
      })
      await refreshLoadErrors()
      open = false
      oncloseandapply?.(applyChanges, true)
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
    } finally {
      busy = false
    }
  }

  async function deleteQuery(name: string) {
    busy = true
    error = null
    try {
      await runOp('query.delete', { docId, name })
      await loadAll(null)
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
    } finally {
      busy = false
    }
  }

  function openMenu(kind: string, anchor: HTMLElement, items: MenuEntry[]) {
    if (menuKind === kind && menuAnchor === anchor) {
      menuKind = null
      menuAnchor = null
      return
    }
    menuKind = kind
    menuAnchor = anchor
    menuItems = items
  }

  function closeMenu() {
    menuKind = null
    menuAnchor = null
  }

  function openProperties() {
    if (!activeQuery) return
    propGroup = activeQuery.queryGroup ?? ''
    propEnableLoad = activeQuery.enableLoad
    propIncludeRefresh = activeQuery.includeInReportRefresh
    propDesc = activeQuery.description ?? ''
    propsOpen = true
  }

  async function saveProperties() {
    if (!activeQuery) return
    busy = true
    error = null
    try {
      await runOp('query.setProperties', {
        docId,
        query: activeQuery.name,
        queryGroup: propGroup.trim() || null,
        enableLoad: propEnableLoad,
        includeInReportRefresh: propIncludeRefresh,
        description: propDesc.trim() || null,
      })
      propsOpen = false
      await loadAll(activeQuery.name)
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
    } finally {
      busy = false
    }
  }

  async function createGroup() {
    const folder = newGroupName.trim()
    if (!folder) return
    try {
      await runOp('query.group.manage', { docId, action: 'create', folder })
      newGroupName = ''
      groupDlgOpen = false
      await loadAll(activeName)
    } catch (e) {
      error = e instanceof Error ? e.message : String(e)
    }
  }

  function openAdvEditor() {
    if (!activeQuery) return
    advText = activeQuery.mExpression
    advDiag = null
    advOpen = true
  }

  async function formatAdv() {
    try {
      const res = await runOp('m.format', { text: advText })
      advText = res.text
    } catch (e) {
      advDiag = e instanceof Error ? e.message : String(e)
    }
  }

  async function saveAdv() {
    try {
      const diag = await runOp('m.diagnostics', { docId, text: advText })
      const firstErr = diag.diagnostics.find((d) => d.severity === 'error')
      if (firstErr) {
        advDiag = `${firstErr.message} (line ${firstErr.start.line})`
        return
      }
      advOpen = false
      await saveMText(advText, true)
    } catch (e) {
      advDiag = e instanceof Error ? e.message : String(e)
    }
  }

  async function submitPrompt() {
    const kind = promptKind
    promptKind = null
    if (kind === 'newQuery') {
      const name = pArg1.trim() || `Query${queries.length + 1}`
      await runOp('query.create', { docId, name })
      await loadAll(name)
      return
    }
    if (kind === 'duplicate' && activeQuery) {
      const newName = pArg1.trim() || `${activeQuery.name} (2)`
      await runOp('query.duplicate', { docId, sourceQuery: activeQuery.name, newName })
      await loadAll(newName)
      return
    }
    if (kind === 'reference' && activeQuery) {
      const newName = pArg1.trim() || `${activeQuery.name} Ref`
      await runOp('query.reference', { docId, sourceQuery: activeQuery.name, newName })
      await loadAll(newName)
      return
    }
    if (kind === 'indexCustom' && activeQuery) {
      const start = Number.parseInt(pArg1, 10) || 0
      const increment = Number.parseInt(pArg2, 10) || 1
      const res = await runOp('query.addIndexColumn', {
        docId,
        query: activeQuery.name,
        newColumnName: pArg3.trim() || 'Index',
        start,
        increment,
      })
      await loadAll(activeQuery.name)
      void res
      return
    }
    if (kind === 'topRows') {
      await applyTransform({ kind: 'keepTopRows', count: Math.max(1, Number.parseInt(pArg1, 10) || 10) })
    } else if (kind === 'bottomRows') {
      await applyTransform({ kind: 'keepBottomRows', count: Math.max(1, Number.parseInt(pArg1, 10) || 10) })
    } else if (kind === 'removeTopRows') {
      await applyTransform({ kind: 'removeTopRows', count: Math.max(1, Number.parseInt(pArg1, 10) || 1) })
    } else if (kind === 'removeBottomRows') {
      await applyTransform({ kind: 'removeBottomRows', count: Math.max(1, Number.parseInt(pArg1, 10) || 1) })
    } else if (kind === 'replace' && selectedColumn) {
      await applyTransform({ kind: 'replaceValue', column: selectedColumn, old_value: pArg1, new_value: pArg2 })
    } else if (kind === 'split' && selectedColumn) {
      await applyTransform({
        kind: 'splitColumn',
        column: selectedColumn,
        delimiter: pArg1 || ',',
        parts: Math.max(2, Number.parseInt(pArg2, 10) || 2),
      })
    } else if (kind === 'customCol') {
      await applyTransform({ kind: 'addCustomColumn', name: pArg1.trim() || 'Custom', formula: pArg2.trim() || 'null' })
    } else if (kind === 'renameCol' && selectedColumn) {
      await applyTransform({ kind: 'renameColumn', old_name: selectedColumn, new_name: pArg1.trim() || selectedColumn })
    } else if (kind === 'prefix' && selectedColumn) {
      await applyTransform({ kind: 'addPrefix', column: selectedColumn, prefix: pArg1 })
    } else if (kind === 'suffix' && selectedColumn) {
      await applyTransform({ kind: 'addSuffix', column: selectedColumn, suffix: pArg1 })
    } else if (kind === 'groupBy' && selectedColumn) {
      await applyTransform({
        kind: 'groupBy',
        group_columns: [selectedColumn],
        agg_name: pArg1.trim() || 'Count',
        agg_column: pArg2.trim() || null,
        agg_op: pArg3 || 'count',
      })
    }
  }

  function profileOf(colName: string) {
    return preview?.profiles.find((p) => p.name === colName) ?? null
  }
</script>

{#snippet pqShell()}
  <div class="pq-shell" class:standalone>
    <Ribbon collapsed={ribbonCollapsed}>
      {#snippet tabs()}
        <RibbonTabs
          tabs={RIBBON_TABS}
          active={activeTab}
          collapsed={ribbonCollapsed}
          onselect={(id) => (activeTab = id)}
          ontogglecollapse={() => (ribbonCollapsed = !ribbonCollapsed)}
        />
      {/snippet}

      {#snippet body()}
        {#if activeTab === 'home'}
          <RibbonGroup label="Close">
            <RibbonButton
              label="Close & Apply"
              icon="check"
              split
              hasMenu
              menuOpen={menuKind === 'closeApply'}
              disabled={busy}
              onclick={() => void handleCloseAndApply(true)}
              onmenu={(anchor) =>
                openMenu('closeApply', anchor, [
                  { label: 'Close & Apply', icon: 'check', onclick: () => void handleCloseAndApply(true) },
                  {
                    label: 'Apply (keep editor open)',
                    icon: 'refresh',
                    onclick: () =>
                      void runOp('query.closeAndApply', { docId, applyChanges: true }).then(async () => {
                        await refreshLoadErrors()
                        oncloseandapply?.(true, false)
                      }),
                  },
                  { separator: true, label: '' },
                  { label: 'Close & Discard Changes', icon: 'close', onclick: () => void handleCloseAndApply(false) },
                ])
              }
            />
          </RibbonGroup>

          <RibbonGroup label="New Query">
            <RibbonButton label="New Source" icon="getData" onclick={() => onopengetdata?.()} />
            <RibbonButton label="Enter Data" icon="enterData" onclick={() => onopenenterdata?.()} />
            <RibbonButton label="Data source settings" icon="settings" onclick={() => (privacyOpen = true)} />
            <RibbonButton label="Manage Parameters" icon="parameter" onclick={() => onopenparams?.()} />
          </RibbonGroup>

          <RibbonGroup label="Query">
            <RibbonButton
              label="Refresh Preview"
              icon="refresh"
              disabled={!activeQuery || busy}
              onclick={() => activeQuery && void runPreview(activeQuery.mExpression, activeStepName)}
            />
            <RibbonButton label="Properties" icon="info" disabled={!activeQuery} onclick={openProperties} />
            <RibbonButton label="Advanced Editor" icon="queries" disabled={!activeQuery} onclick={openAdvEditor} />
            <RibbonButton
              label="Manage"
              icon="more"
              hasMenu
              menuOpen={menuKind === 'manageQuery'}
              disabled={!activeQuery || busy}
              onmenu={(anchor) =>
                openMenu('manageQuery', anchor, [
                  {
                    label: 'Duplicate',
                    icon: 'copy',
                    onclick: () => {
                      pArg1 = `${activeQuery?.name ?? 'Query'} (2)`
                      promptKind = 'duplicate'
                    },
                  },
                  {
                    label: 'Reference',
                    icon: 'relationship',
                    onclick: () => {
                      pArg1 = `${activeQuery?.name ?? 'Query'} Ref`
                      promptKind = 'reference'
                    },
                  },
                  { separator: true, label: '' },
                  {
                    label: 'Delete',
                    icon: 'close',
                    onclick: () => activeQuery && void deleteQuery(activeQuery.name),
                  },
                ])
              }
            />
          </RibbonGroup>

          <RibbonGroup label="Reduce Rows">
            <RibbonButton
              label="Keep Rows"
              icon="add"
              hasMenu
              menuOpen={menuKind === 'keepRows'}
              disabled={!activeQuery || busy}
              onmenu={(anchor) =>
                openMenu('keepRows', anchor, [
                  { label: 'Keep Top Rows', onclick: () => { pArg1 = '100'; promptKind = 'topRows' } },
                  { label: 'Keep Bottom Rows', onclick: () => { pArg1 = '100'; promptKind = 'bottomRows' } },
                  { label: 'Keep Errors', onclick: () => void applyTransform({ kind: 'keepErrors', columns: selectedColumn ? [selectedColumn] : [] }) },
                ])
              }
            />
            <RibbonButton
              label="Remove Rows"
              icon="subtract"
              hasMenu
              menuOpen={menuKind === 'removeRows'}
              disabled={!activeQuery || busy}
              onmenu={(anchor) =>
                openMenu('removeRows', anchor, [
                  { label: 'Remove Top Rows', onclick: () => { pArg1 = '1'; promptKind = 'removeTopRows' } },
                  { label: 'Remove Bottom Rows', onclick: () => { pArg1 = '1'; promptKind = 'removeBottomRows' } },
                  { label: 'Remove Duplicates', onclick: () => void applyTransform({ kind: 'removeDuplicates', columns: selectedColumn ? [selectedColumn] : [] }) },
                  { label: 'Remove Errors', onclick: () => void applyTransform({ kind: 'removeErrors', columns: selectedColumn ? [selectedColumn] : [] }) },
                ])
              }
            />
          </RibbonGroup>

          <RibbonGroup label="Transform">
            <RibbonButton
              label="Remove Columns"
              icon="close"
              disabled={!selectedColumn || busy}
              onclick={() => selectedColumn && void applyTransform({ kind: 'removeColumns', columns: [selectedColumn] })}
            />
            <RibbonButton
              label="Split Column"
              icon="column"
              disabled={!selectedColumn || busy}
              onclick={() => { pArg1 = ','; pArg2 = '2'; promptKind = 'split' }}
            />
            <RibbonButton
              label="Group By"
              icon="dataGroups"
              disabled={!selectedColumn || busy}
              onclick={() => { pArg1 = 'Count'; pArg2 = ''; pArg3 = 'count'; promptKind = 'groupBy' }}
            />
            <RibbonButton
              label="Use First Row as Headers"
              icon="table"
              disabled={!activeQuery || busy}
              onclick={() => void applyTransform({ kind: 'promoteHeaders' })}
            />
          </RibbonGroup>

          <RibbonGroup label="Combine">
            <RibbonButton label="Merge Queries" icon="relationship" disabled={queries.length < 1 || busy} onclick={() => (mergeOpen = true)} />
            <RibbonButton label="Append Queries" icon="add" disabled={queries.length < 2 || busy} onclick={() => (appendOpen = true)} />
          </RibbonGroup>
        {:else if activeTab === 'transform'}
          <RibbonGroup label="Table">
            <RibbonButton
              label="Group By"
              icon="dataGroups"
              disabled={!selectedColumn || busy}
              onclick={() => { pArg1 = 'Count'; pArg2 = ''; pArg3 = 'count'; promptKind = 'groupBy' }}
            />
            <RibbonButton label="Transpose" icon="arrowBoth" disabled={!activeQuery || busy} onclick={() => void applyTransform({ kind: 'transpose' })} />
            <RibbonButton label="Reverse Rows" icon="sortDesc" disabled={!activeQuery || busy} onclick={() => void applyTransform({ kind: 'reverseRows' })} />
          </RibbonGroup>

          <RibbonGroup label="Any Column">
            <RibbonButton
              label="Rename"
              icon="format"
              disabled={!selectedColumn || busy}
              onclick={() => { pArg1 = selectedColumn ?? ''; promptKind = 'renameCol' }}
            />
            <RibbonButton
              label="Replace Values"
              icon="replace"
              disabled={!selectedColumn || busy}
              onclick={() => { pArg1 = ''; pArg2 = ''; promptKind = 'replace' }}
            />
            <RibbonButton
              label="Fill"
              icon="chevronDown"
              hasMenu
              menuOpen={menuKind === 'fill'}
              disabled={!selectedColumn || busy}
              onmenu={(anchor) =>
                openMenu('fill', anchor, [
                  { label: 'Down', onclick: () => selectedColumn && void applyTransform({ kind: 'fillDown', columns: [selectedColumn] }) },
                  { label: 'Up', onclick: () => selectedColumn && void applyTransform({ kind: 'fillUp', columns: [selectedColumn] }) },
                ])
              }
            />
            <RibbonButton
              label="Pivot Column"
              icon="calcTable"
              disabled={!activeQuery || previewColumns.length < 2 || busy}
              onclick={() => { pivotMode = 'pivot'; pivotOpen = true }}
            />
            <RibbonButton
              label="Unpivot Columns"
              icon="table"
              disabled={!activeQuery || previewColumns.length < 1 || busy}
              onclick={() => { pivotMode = 'unpivot'; pivotOpen = true }}
            />
          </RibbonGroup>

          <RibbonGroup label="Text Column">
            <RibbonButton
              label="Format"
              icon="textBox"
              hasMenu
              menuOpen={menuKind === 'textFormat'}
              disabled={!selectedColumn || busy}
              onmenu={(anchor) =>
                openMenu('textFormat', anchor, [
                  { label: 'lowercase', onclick: () => selectedColumn && void applyTransform({ kind: 'lowerText', column: selectedColumn }) },
                  { label: 'UPPERCASE', onclick: () => selectedColumn && void applyTransform({ kind: 'upperText', column: selectedColumn }) },
                  { label: 'Capitalize Each Word', onclick: () => selectedColumn && void applyTransform({ kind: 'properText', column: selectedColumn }) },
                  { label: 'Trim', onclick: () => selectedColumn && void applyTransform({ kind: 'trimText', column: selectedColumn }) },
                  { label: 'Clean', onclick: () => selectedColumn && void applyTransform({ kind: 'cleanText', column: selectedColumn }) },
                  { separator: true, label: '' },
                  { label: 'Add Prefix…', onclick: () => { pArg1 = ''; promptKind = 'prefix' } },
                  { label: 'Add Suffix…', onclick: () => { pArg1 = ''; promptKind = 'suffix' } },
                ])
              }
            />
            <RibbonButton
              label="Extract Length"
              icon="stats"
              disabled={!selectedColumn || busy}
              onclick={() => selectedColumn && void applyTransform({ kind: 'extractLength', column: selectedColumn })}
            />
          </RibbonGroup>

          <RibbonGroup label="Number & Date">
            <RibbonButton
              label="Rounding"
              icon="numeric"
              hasMenu
              menuOpen={menuKind === 'numberMath'}
              disabled={!selectedColumn || busy}
              onmenu={(anchor) =>
                openMenu('numberMath', anchor, [
                  { label: 'Round (0 digits)', onclick: () => selectedColumn && void applyTransform({ kind: 'round', column: selectedColumn, digits: 0 }) },
                  { label: 'Round Up (Ceiling)', onclick: () => selectedColumn && void applyTransform({ kind: 'ceiling', column: selectedColumn }) },
                  { label: 'Round Down (Floor)', onclick: () => selectedColumn && void applyTransform({ kind: 'floor', column: selectedColumn }) },
                  { separator: true, label: '' },
                  { label: 'Absolute Value', onclick: () => selectedColumn && void applyTransform({ kind: 'abs', column: selectedColumn }) },
                  { label: 'Sign', onclick: () => selectedColumn && void applyTransform({ kind: 'sign', column: selectedColumn }) },
                  { label: 'Square Root', onclick: () => selectedColumn && void applyTransform({ kind: 'sqrt', column: selectedColumn }) },
                ])
              }
            />
            <RibbonButton
              label="Date"
              icon="date"
              hasMenu
              menuOpen={menuKind === 'dateOps'}
              disabled={!selectedColumn || busy}
              onmenu={(anchor) =>
                openMenu('dateOps', anchor, [
                  { label: 'Year', onclick: () => selectedColumn && void applyTransform({ kind: 'dateYear', column: selectedColumn }) },
                  { label: 'Month', onclick: () => selectedColumn && void applyTransform({ kind: 'dateMonth', column: selectedColumn }) },
                  { label: 'Name of Month', onclick: () => selectedColumn && void applyTransform({ kind: 'dateMonthName', column: selectedColumn }) },
                  { label: 'Quarter of Year', onclick: () => selectedColumn && void applyTransform({ kind: 'dateQuarter', column: selectedColumn }) },
                  { label: 'Day', onclick: () => selectedColumn && void applyTransform({ kind: 'dateDay', column: selectedColumn }) },
                  { label: 'Start of Month', onclick: () => selectedColumn && void applyTransform({ kind: 'dateStartOfMonth', column: selectedColumn }) },
                  { label: 'End of Month', onclick: () => selectedColumn && void applyTransform({ kind: 'dateEndOfMonth', column: selectedColumn }) },
                ])
              }
            />
          </RibbonGroup>
        {:else if activeTab === 'addColumn'}
          <RibbonGroup label="General">
            <RibbonButton
              label="Column From Examples"
              icon="idea"
              disabled={!activeQuery || !preview || preview.columns.length === 0 || busy}
              onclick={() => (cfeOpen = true)}
            />
            <RibbonButton
              label="Custom Column"
              icon="calcColumn"
              disabled={!activeQuery || busy}
              onclick={() => { pArg1 = 'Custom'; pArg2 = ''; promptKind = 'customCol' }}
            />
            <RibbonButton
              label="Conditional Column"
              icon="newColumn"
              disabled={!activeQuery || previewColumns.length === 0 || busy}
              onclick={() => (condColOpen = true)}
            />
            <RibbonButton
              label="Index Column"
              icon="numeric"
              hasMenu
              menuOpen={menuKind === 'indexCol'}
              disabled={!activeQuery || busy}
              onmenu={(anchor) =>
                openMenu('indexCol', anchor, [
                  {
                    label: 'From 0',
                    onclick: () => activeQuery && void runOp('query.addIndexColumn', { docId, query: activeQuery.name, start: 0, increment: 1 }).then(() => loadAll(activeQuery.name)),
                  },
                  {
                    label: 'From 1',
                    onclick: () => activeQuery && void runOp('query.addIndexColumn', { docId, query: activeQuery.name, start: 1, increment: 1 }).then(() => loadAll(activeQuery.name)),
                  },
                  {
                    label: 'Custom…',
                    onclick: () => { pArg1 = '0'; pArg2 = '1'; pArg3 = 'Index'; promptKind = 'indexCustom' },
                  },
                ])
              }
            />
          </RibbonGroup>
        {:else if activeTab === 'view'}
          <RibbonGroup label="Layout">
            <RibbonButton
              label="Formula Bar"
              icon="queries"
              pressed={showFormulaBar}
              onclick={() => (showFormulaBar = !showFormulaBar)}
            />
            <RibbonButton
              label="Monospaced"
              icon="document"
              pressed={monospaced}
              onclick={() => (monospaced = !monospaced)}
            />
          </RibbonGroup>
          <RibbonGroup label="Data Preview">
            <RibbonButton
              label="Column quality"
              icon="check"
              pressed={showQuality}
              onclick={() => {
                showQuality = !showQuality
                if (activeQuery) void runPreview(activeQuery.mExpression, activeStepName)
              }}
            />
            <RibbonButton
              label="Column distribution"
              icon="stats"
              pressed={showDistribution}
              onclick={() => {
                showDistribution = !showDistribution
                if (activeQuery) void runPreview(activeQuery.mExpression, activeStepName)
              }}
            />
            <RibbonButton
              label="Column profile"
              icon="analytics"
              pressed={showProfilePanel}
              onclick={() => {
                showProfilePanel = !showProfilePanel
                if (activeQuery) void runPreview(activeQuery.mExpression, activeStepName)
              }}
            />
          </RibbonGroup>
          <RibbonGroup label="Dependencies">
            <RibbonButton label="Query Dependencies" icon="relationship" onclick={() => (depsOpen = true)} />
          </RibbonGroup>
        {/if}
      {/snippet}
    </Ribbon>

    {#if menuAnchor}
      <Menu anchor={menuAnchor} items={menuItems} onclose={closeMenu} />
    {/if}

    <div class="pq-main" class:queries-collapsed={queriesCollapsed}>
      <aside class="pq-queries" class:collapsed={queriesCollapsed}>
        {#if queriesCollapsed}
          <Tooltip text="Expand Queries">
            <IconButton
              size="sm"
              icon="chevron"
              label="Expand Queries"
              onclick={() => (queriesCollapsed = false)}
            />
          </Tooltip>
        {:else}
        <div class="pane-head">
          <Text role="body-strong">Queries ({queries.length})</Text>
          <div class="head-actions">
            <Tooltip text="New query group">
              <IconButton size="sm" icon="folder" label="New query group" onclick={() => (groupDlgOpen = true)} />
            </Tooltip>
            <Tooltip text="New blank query">
              <IconButton
                size="sm"
                icon="add"
                label="New blank query"
                onclick={() => {
                  pArg1 = `Query${queries.length + 1}`
                  promptKind = 'newQuery'
                }}
              />
            </Tooltip>
            <Tooltip text="Collapse Queries">
              <IconButton
                size="sm"
                icon="chevronLeft"
                label="Collapse Queries"
                onclick={() => (queriesCollapsed = true)}
              />
            </Tooltip>
          </div>
        </div>
        <SearchField size="sm" placeholder="Filter queries" bind:value={filter} ariaLabel="Filter queries" />
        <div class="q-list" role="tree" aria-label="Queries">
          {#each groups as grp (grp.folder)}
            {@const list = groupedQueries.map.get(grp.folder) ?? []}
            {@const expanded = !collapsedGroups[grp.folder]}
            <TreeRow
              level={0}
              expandable
              {expanded}
              icon="folder"
              ontoggle={() => (collapsedGroups = { ...collapsedGroups, [grp.folder]: expanded })}
              onclick={() => (collapsedGroups = { ...collapsedGroups, [grp.folder]: expanded })}
            >
              {grp.folder} ({list.length})
            </TreeRow>
            {#if expanded}
              {#each list as q (q.name)}
                <TreeRow
                  level={1}
                  selected={q.name === activeName}
                  icon={q.isParameter ? 'parameter' : q.enableLoad ? 'table' : 'query'}
                  onclick={() => void selectQuery(q)}
                >
                  <span class:load-disabled={!q.enableLoad}>{q.name}</span>
                </TreeRow>
              {/each}
            {/if}
          {/each}

          {#each groupedQueries.ungrouped as q (q.name)}
            <TreeRow
              level={0}
              selected={q.name === activeName}
              icon={q.isParameter ? 'parameter' : q.enableLoad ? 'table' : 'query'}
              onclick={() => void selectQuery(q)}
            >
              <span class:load-disabled={!q.enableLoad}>{q.name}</span>
            </TreeRow>
          {/each}
        </div>
        {#if activeQuery}
          <div class="q-footer-actions">
            <Button size="sm" variant="secondary" onclick={openProperties} disabled={busy}>Properties</Button>
            <Button size="sm" variant="secondary" onclick={() => void deleteQuery(activeQuery.name)} disabled={busy}>
              Delete
            </Button>
          </div>
        {/if}
        {/if}
      </aside>

      <section class="pq-center">
        {#if showFormulaBar}
          <div class="formula-bar">
            <Text role="label" shade="muted">fx</Text>
            <div class="formula-input">
              <TextField size="sm" value={formulaDraft} readonly ariaLabel="Step M formula" />
            </div>
            {#if selectedColumn}
              <Select
                size="sm"
                ariaLabel="Change column data type"
                value=""
                options={[
                  { value: '', label: `Type: ${selectedColumn}` },
                  { value: 'type text', label: 'Text' },
                  { value: 'Int64.Type', label: 'Whole Number' },
                  { value: 'type number', label: 'Decimal Number' },
                  { value: 'type logical', label: 'True/False' },
                  { value: 'type date', label: 'Date' },
                  { value: 'type datetime', label: 'Date/Time' },
                ]}
                onchange={(v) => {
                  if (v && selectedColumn) {
                    void applyTransform({ kind: 'changeType', column: selectedColumn, m_type: v })
                  }
                }}
              />
            {/if}
          </div>
        {/if}

        {#if error}
          <Notice tone="bad">{error}</Notice>
        {/if}

        {#if totalErrorRows > 0}
          <Notice tone="warn">
            {totalErrorRows} cell error(s) were replaced with null during load.
            {#snippet actions()}
              <Button size="sm" variant="secondary" onclick={() => (errorsOpen = true)}>
                View errors ({totalErrorRows})
              </Button>
            {/snippet}
          </Notice>
        {/if}

        <div class="pq-grid-wrap" class:mono={monospaced}>
          {#if loading || busy}
            <div class="center-msg"><Text role="body" shade="muted">Evaluating query preview…</Text></div>
          {:else if preview && preview.valueKind === 'scalar'}
            <div class="center-msg"><Text role="heading">{preview.scalarText ?? 'null'}</Text></div>
          {:else if preview && preview.columns.length > 0}
            <table class="pq-table">
              <thead>
                <tr>
                  {#each preview.columns as col (col.name)}
                    {@const prof = profileOf(col.name)}
                    <th
                      class:col-selected={selectedColumn === col.name}
                      onclick={() => (selectedColumn = col.name)}
                    >
                      <div class="col-title">
                        <span>{col.name}</span>
                        <Text role="label" shade="muted">{col.dataType}</Text>
                      </div>
                      {#if (showQuality || showDistribution) && prof}
                        <div class="quality-bar" title="Valid: {prof.validCount}, Error: {prof.errorCount}, Empty: {prof.emptyCount}">
                          {#if showQuality}
                            <div class="q-segs">
                              <span
                                class="q-valid"
                                style:width="{prof.totalRows ? (prof.validCount / prof.totalRows) * 100 : 100}%"
                              ></span>
                              <span
                                class="q-err"
                                style:width="{prof.totalRows ? (prof.errorCount / prof.totalRows) * 100 : 0}%"
                              ></span>
                              <span
                                class="q-empty"
                                style:width="{prof.totalRows ? (prof.emptyCount / prof.totalRows) * 100 : 0}%"
                              ></span>
                            </div>
                          {/if}
                          {#if showDistribution}
                            <Text role="label" shade="muted">
                              {prof.distinctCount} distinct · {prof.uniqueCount} unique
                            </Text>
                          {/if}
                        </div>
                      {/if}
                    </th>
                  {/each}
                </tr>
              </thead>
              <tbody>
                {#each preview.rows as row, rIdx (rIdx)}
                  <tr>
                    {#each row as cell, cIdx (cIdx)}
                      <td class:col-selected={selectedColumn === preview.columns[cIdx]?.name}>
                        {cell === null ? '' : String(cell)}
                      </td>
                    {/each}
                  </tr>
                {/each}
              </tbody>
            </table>
          {:else}
            <EmptyState icon="queries" title="Select a query to preview its steps." />
          {/if}
        </div>

        {#if showProfilePanel && selectedColumn && profileOf(selectedColumn)}
          {@const prof = profileOf(selectedColumn)!}
          <div class="profile-panel">
            <Text role="body-strong">Column Profile: {prof.name}</Text>
            <div class="profile-stats">
              <Badge tone="neutral" size="sm">Count: {prof.totalRows}</Badge>
              <Badge tone="good" size="sm">Valid: {prof.validCount}</Badge>
              <Badge tone={prof.errorCount > 0 ? 'bad' : 'neutral'} size="sm">Error: {prof.errorCount}</Badge>
              <Badge tone={prof.emptyCount > 0 ? 'warn' : 'neutral'} size="sm">Empty: {prof.emptyCount}</Badge>
              <Badge tone="info" size="sm">Distinct: {prof.distinctCount}</Badge>
              <Badge tone="info" size="sm">Unique: {prof.uniqueCount}</Badge>
              {#if prof.min != null}<Badge tone="neutral" size="sm">Min: {prof.min}</Badge>{/if}
              {#if prof.max != null}<Badge tone="neutral" size="sm">Max: {prof.max}</Badge>{/if}
            </div>
          </div>
        {/if}
      </section>

      <aside class="pq-steps">
        <div class="steps-head">
          <Text role="body-strong">Applied Steps</Text>
          {#if foldingInfo}
            <Tooltip text={foldingInfo.breakReason ?? (foldingInfo.status === 'folded' ? 'This step will be evaluated by the data source' : 'Query folding status')}>
              <Badge
                tone={foldingInfo.status === 'folded' ? 'good' : foldingInfo.status === 'partial' ? 'warn' : 'neutral'}
                size="sm"
              >
                {foldingInfo.status === 'folded' ? 'Folded' : foldingInfo.status === 'partial' ? 'Partial fold' : 'Local'}
              </Badge>
            </Tooltip>
          {/if}
        </div>
        <div class="steps-list">
          {#each steps as step (step.name)}
            {@const sf = stepFoldingMap[step.name]}
            <div class="step-row">
              <ListRow selected={activeStepName === step.name} onclick={() => void selectStep(step)}>
                <span class="step-label">
                  {#if sf && sf.status !== 'unknown'}
                    <Tooltip
                      text={sf.status === 'folded'
                        ? 'This step will be evaluated by the data source'
                        : sf.status === 'partial'
                          ? (sf.breakReason ?? 'Partial query folding')
                          : (sf.breakReason ?? 'This step breaks query folding')}
                    >
                      <span
                        class="fold-dot"
                        class:fold-good={sf.status === 'folded'}
                        class:fold-warn={sf.status === 'partial'}
                        class:fold-bad={sf.status === 'notFolded'}
                        aria-label={sf.status === 'folded'
                          ? 'Folded'
                          : sf.status === 'partial'
                            ? 'Partial fold'
                            : 'Breaks folding'}
                      ></span>
                    </Tooltip>
                  {/if}
                  <span class="step-name-text">{step.name}</span>
                </span>
              </ListRow>
              {#if steps.length > 1}
                <Tooltip text="Delete step">
                  <IconButton
                    size="sm"
                    icon="close"
                    label="Delete step"
                    onclick={() => void applyTransform({ kind: 'deleteStep', step_name: step.name })}
                  />
                </Tooltip>
              {/if}
            </div>
          {/each}
        </div>
        {#if foldingInfo?.nativeQuery}
          <Button size="sm" variant="secondary" onclick={() => (nativeQueryOpen = true)}>
            View Native Query…
          </Button>
        {/if}
      </aside>
    </div>

    <StatusBar>
      <StatusItem>
        {preview ? `${preview.columns.length} columns · ${preview.rows.length}${preview.truncated ? '+' : ''} rows` : 'No preview'}
      </StatusItem>
      {#if activeQuery}
        <StatusItem>
          {activeQuery.enableLoad ? 'Load enabled' : 'Load disabled'} · {activeQuery.includeInReportRefresh ? 'Included in refresh' : 'Excluded from refresh'}
        </StatusItem>
      {/if}
      {#if totalErrorRows > 0}
        <StatusItem tone="warn" onclick={() => (errorsOpen = true)}>
          {totalErrorRows} load error(s)
        </StatusItem>
      {/if}
    </StatusBar>
  </div>
{/snippet}

{#if standalone}
  {@render pqShell()}
{:else if open}
  <Dialog title="Power Query Editor" width={1240} onclose={() => (open = false)}>
    {@render pqShell()}
  </Dialog>
{/if}

<PqMergeDialog
  bind:open={mergeOpen}
  {docId}
  {queries}
  initialLeftQuery={activeName}
  onmerged={(qName) => void loadAll(qName)}
/>

<PqAppendDialog
  bind:open={appendOpen}
  {docId}
  {queries}
  initialQuery={activeName}
  onappended={(qName) => void loadAll(qName)}
/>

{#if nativeQueryOpen && foldingInfo?.nativeQuery}
  <Dialog title="Native Query" width={640} onclose={() => (nativeQueryOpen = false)}>
    <div class="native-query-body">
      <Text role="caption" shade="muted">
        Folded {foldingInfo.foldedSteps} of {foldingInfo.totalSteps} step(s).
      </Text>
      <pre class="native-query-code">{foldingInfo.nativeQuery}</pre>
      <DialogFooter>
        <Button variant="primary" onclick={() => (nativeQueryOpen = false)}>Close</Button>
      </DialogFooter>
    </div>
  </Dialog>
{/if}

{#if activeQuery}
  <PqPivotUnpivotDialog
    bind:open={pivotOpen}
    mode={pivotMode}
    {docId}
    queryName={activeQuery.name}
    columns={previewColumns}
    initialColumn={selectedColumn}
    onapplied={() => void loadAll(activeQuery.name)}
  />

  <PqConditionalColumnDialog
    bind:open={condColOpen}
    {docId}
    queryName={activeQuery.name}
    columns={previewColumns}
    initialColumn={selectedColumn}
    onapplied={() => void loadAll(activeQuery.name)}
  />

  <PqColumnFromExamplesPane
    bind:open={cfeOpen}
    {docId}
    queryName={activeQuery.name}
    mExpression={activeQuery.mExpression}
    {preview}
    onapplied={() => void loadAll(activeQuery.name)}
  />
{/if}

<PqDependenciesDialog bind:open={depsOpen} {docId} />
<PqDataSourceSettingsDialog bind:open={privacyOpen} {docId} />

{#if propsOpen && activeQuery}
<Dialog title={`Query Properties — ${activeQuery.name}`} width={460} onclose={() => (propsOpen = false)}>
  <div class="prompt-dlg">
    <label class="field-lbl">
      <Text role="label">Query group</Text>
      <Select
        size="sm"
        ariaLabel="Query group"
        options={[{ value: '', label: '(None)' }, ...groups.map((g) => ({ value: g.folder, label: g.folder }))]}
        bind:value={propGroup}
      />
    </label>
    <Checkbox bind:checked={propEnableLoad} label="Enable load to model" />
    <Checkbox bind:checked={propIncludeRefresh} label="Include in report refresh" />
    <label class="field-lbl">
      <Text role="label">Description</Text>
      <TextField size="sm" bind:value={propDesc} ariaLabel="Description" />
    </label>
    <DialogFooter>
      <Button variant="secondary" onclick={() => (propsOpen = false)}>Cancel</Button>
      <Button variant="primary" onclick={() => void saveProperties()}>OK</Button>
    </DialogFooter>
  </div>
</Dialog>
{/if}

{#if groupDlgOpen}
<Dialog title="New Query Group" width={420} onclose={() => (groupDlgOpen = false)}>
  <div class="prompt-dlg">
    <label class="field-lbl">
      <Text role="label">Group name</Text>
      <TextField size="sm" bind:value={newGroupName} ariaLabel="Group name" placeholder="Staging Queries" />
    </label>
    <DialogFooter>
      <Button variant="secondary" onclick={() => (groupDlgOpen = false)}>Cancel</Button>
      <Button variant="primary" onclick={() => void createGroup()} disabled={!newGroupName.trim()}>Create</Button>
    </DialogFooter>
  </div>
</Dialog>
{/if}

{#if errorsOpen}
<Dialog title="Query Load Errors" width={680} onclose={() => (errorsOpen = false)}>
  <div class="adv-dlg">
    {#if loadErrors.length === 0}
      <EmptyState icon="check" title="No cell errors recorded." />
    {:else}
      <div class="err-list">
        {#each loadErrors as tbl (tbl.table)}
          <div class="err-tbl">
            <Text role="body-strong">{tbl.table} ({tbl.errorRowCount} error rows)</Text>
            {#each tbl.sampleErrors.slice(0, 10) as ce, idx (idx)}
              <Text role="label" shade="muted">
                Row {ce.rowIndex + 1} · {ce.column}: {ce.message}
              </Text>
            {/each}
          </div>
        {/each}
      </div>
    {/if}
    <DialogFooter>
      <Button variant="primary" onclick={() => (errorsOpen = false)}>Close</Button>
    </DialogFooter>
  </div>
</Dialog>
{/if}

{#if advOpen}
<Dialog title="Advanced Editor" width={720} onclose={() => (advOpen = false)}>
  <div class="adv-dlg">
    <!-- design: allow(primitive/bypass, editor de texto M multilinha no Editor Avançado) -->
    <textarea class="adv-editor dc-focus-ring" bind:value={advText} rows="14" spellcheck="false"></textarea>
    {#if advDiag}
      <Text role="label" tone="bad">{advDiag}</Text>
    {/if}
    <DialogFooter>
      <Button variant="secondary" onclick={() => void formatAdv()}>Format M</Button>
      <Button variant="secondary" onclick={() => (advOpen = false)}>Cancel</Button>
      <Button variant="primary" onclick={() => void saveAdv()}>Done</Button>
    </DialogFooter>
  </div>
</Dialog>
{/if}

{#if promptKind !== null}
<Dialog title="Transform Option" width={460} onclose={() => (promptKind = null)}>
  <div class="prompt-dlg">
    {#if promptKind === 'newQuery' || promptKind === 'duplicate' || promptKind === 'reference'}
      <label class="field-lbl"><Text role="label">Query name</Text><TextField bind:value={pArg1} ariaLabel="Query name" /></label>
    {:else if promptKind === 'topRows' || promptKind === 'bottomRows' || promptKind === 'removeTopRows' || promptKind === 'removeBottomRows'}
      <label class="field-lbl"><Text role="label">Number of rows</Text><TextField bind:value={pArg1} ariaLabel="Number of rows" /></label>
    {:else if promptKind === 'renameCol'}
      <label class="field-lbl"><Text role="label">New column name</Text><TextField bind:value={pArg1} ariaLabel="New column name" /></label>
    {:else if promptKind === 'prefix'}
      <label class="field-lbl"><Text role="label">Prefix</Text><TextField bind:value={pArg1} ariaLabel="Prefix" /></label>
    {:else if promptKind === 'suffix'}
      <label class="field-lbl"><Text role="label">Suffix</Text><TextField bind:value={pArg1} ariaLabel="Suffix" /></label>
    {:else if promptKind === 'replace'}
      <label class="field-lbl"><Text role="label">Value to find</Text><TextField bind:value={pArg1} ariaLabel="Value to find" /></label>
      <label class="field-lbl"><Text role="label">Replace with</Text><TextField bind:value={pArg2} ariaLabel="Replace with" /></label>
    {:else if promptKind === 'split'}
      <label class="field-lbl"><Text role="label">Delimiter</Text><TextField bind:value={pArg1} ariaLabel="Delimiter" /></label>
      <label class="field-lbl"><Text role="label">Number of columns</Text><TextField bind:value={pArg2} ariaLabel="Number of columns" /></label>
    {:else if promptKind === 'customCol'}
      <label class="field-lbl"><Text role="label">New column name</Text><TextField bind:value={pArg1} ariaLabel="New column name" /></label>
      <label class="field-lbl"><Text role="label">Custom column formula (each …)</Text><TextField bind:value={pArg2} ariaLabel="Custom column formula" /></label>
    {:else if promptKind === 'indexCustom'}
      <label class="field-lbl"><Text role="label">Starting index</Text><TextField bind:value={pArg1} ariaLabel="Starting index" /></label>
      <label class="field-lbl"><Text role="label">Increment</Text><TextField bind:value={pArg2} ariaLabel="Increment" /></label>
      <label class="field-lbl"><Text role="label">New column name</Text><TextField bind:value={pArg3} ariaLabel="New column name" /></label>
    {:else if promptKind === 'groupBy'}
      <label class="field-lbl"><Text role="label">New column name</Text><TextField bind:value={pArg1} ariaLabel="New column name" /></label>
      <label class="field-lbl"><Text role="label">Aggregation (count, sum, average, min, max)</Text><TextField bind:value={pArg3} ariaLabel="Aggregation" /></label>
      <label class="field-lbl"><Text role="label">Column to aggregate (optional for count)</Text><TextField bind:value={pArg2} ariaLabel="Column to aggregate" /></label>
    {/if}
    <DialogFooter>
      <Button variant="secondary" onclick={() => (promptKind = null)}>Cancel</Button>
      <Button variant="primary" onclick={() => void submitPrompt()}>OK</Button>
    </DialogFooter>
  </div>
</Dialog>
{/if}

<style>
  .pq-shell {
    --dc-const-pq-w: 1200px; /* const: largura do editor Power Query */
    --dc-const-pq-h: 660px; /* const: altura do editor Power Query */
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
    width: min(var(--dc-const-pq-w), 95vw);
    height: min(var(--dc-const-pq-h), 86vh);
  }

  .pq-shell.standalone {
    width: 100%;
    height: 100%;
    padding: var(--dc-space-gap-tight);
    box-sizing: border-box;
  }

  .pq-shell :global(.dc-ribbon-body) {
    overflow-x: auto;
    overflow-y: hidden;
  }

  .pq-main {
    --dc-const-pq-queries-w: 240px; /* const: largura da coluna de consultas */
    --dc-const-pq-queries-collapsed-w: 36px; /* const: largura da coluna de consultas recolhida */
    --dc-const-pq-steps-w: 240px; /* const: largura da coluna de etapas aplicadas */
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: var(--dc-const-pq-queries-w) minmax(0, 1fr) var(--dc-const-pq-steps-w);
    gap: var(--dc-space-gap-inline);
  }

  .pq-main.queries-collapsed {
    grid-template-columns: var(--dc-const-pq-queries-collapsed-w) minmax(0, 1fr) var(--dc-const-pq-steps-w);
  }

  .pq-queries.collapsed {
    align-items: center;
    padding: var(--dc-space-gap-tight);
  }

  .pq-queries,
  .pq-steps {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
    padding: var(--dc-space-pad-control);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    background: var(--dc-surface-chrome);
    min-height: 0;
  }

  .steps-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--dc-space-gap-tight);
  }

  .native-query-body {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-inline);
  }

  .native-query-code {
    margin: 0;
    padding: var(--dc-space-pad-control);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    background: var(--dc-surface-chrome);
    font-family: var(--dc-font-mono);
    font-size: var(--dc-type-caption-size);
    white-space: pre-wrap;
    overflow: auto;
  }

  .pane-head,
  .head-actions,
  .q-footer-actions {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--dc-space-gap-tight);
  }

  .q-list,
  .steps-list {
    flex: 1;
    overflow: auto;
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
  }

  .load-disabled {
    font-style: italic;
    color: var(--dc-text-muted);
  }

  .step-row {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-tight);
  }

  .step-row :global(> :first-child) {
    flex: 1;
    min-width: 0;
  }

  .step-label {
    display: inline-flex;
    align-items: center;
    gap: var(--dc-space-gap-tight);
    min-width: 0;
  }

  .step-name-text {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .fold-dot {
    --dc-const-fold-dot: 8px; /* const: diâmetro do indicador de query folding */
    width: var(--dc-const-fold-dot);
    height: var(--dc-const-fold-dot);
    border-radius: var(--dc-radius-pill);
    flex-shrink: 0;
    display: inline-block;
  }

  .fold-dot.fold-good {
    background: var(--dc-status-good-solid);
  }

  .fold-dot.fold-warn {
    background: var(--dc-status-warn-solid);
  }

  .fold-dot.fold-bad {
    background: var(--dc-status-bad-solid);
  }

  .pq-center {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
    min-width: 0;
    min-height: 0;
  }

  .formula-bar {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-inline);
  }

  .formula-input {
    flex: 1;
    min-width: 0;
  }

  .pq-grid-wrap {
    flex: 1;
    min-height: 0;
    overflow: auto;
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    background: var(--dc-surface-panel);
  }

  .pq-grid-wrap.mono {
    font-family: var(--dc-font-mono);
  }

  .center-msg {
    padding: var(--dc-space-gap-section);
  }

  .pq-table {
    width: 100%;
    border-collapse: collapse;
    font-size: var(--dc-type-body-size);
  }

  .pq-table th,
  .pq-table td {
    padding: var(--dc-space-gap-tight) var(--dc-space-pad-control);
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-divider);
    border-right: var(--dc-stroke-thin) solid var(--dc-line-divider);
    text-align: left;
    white-space: nowrap;
  }

  .pq-table th {
    background: var(--dc-surface-chrome);
    position: sticky;
    top: 0;
    cursor: pointer;
    vertical-align: top;
  }

  .pq-table th.col-selected,
  .pq-table td.col-selected {
    background: var(--dc-state-selected);
  }

  .col-title {
    display: flex;
    justify-content: space-between;
    gap: var(--dc-space-gap-inline);
  }

  .quality-bar {
    margin-top: var(--dc-space-gap-tight);
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
  }

  .q-segs {
    --dc-const-quality-bar-h: 4px; /* const: altura da barra de qualidade da coluna */
    display: flex;
    height: var(--dc-const-quality-bar-h);
    border-radius: var(--dc-radius-control);
    overflow: hidden;
    background: var(--dc-line-divider);
  }

  .q-valid {
    background: var(--dc-status-good-solid);
  }

  .q-err {
    background: var(--dc-status-bad-solid);
  }

  .q-empty {
    background: var(--dc-status-warn-solid);
  }

  .profile-panel {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
    padding: var(--dc-space-pad-control);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    background: var(--dc-surface-chrome);
  }

  .profile-stats {
    display: flex;
    flex-wrap: wrap;
    gap: var(--dc-space-gap-tight);
  }

  .adv-dlg {
    --dc-const-adv-w: 680px; /* const: largura do Editor Avançado */
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-inline);
    width: min(var(--dc-const-adv-w), 88vw);
  }

  .adv-editor {
    width: 100%;
    font-family: var(--dc-font-mono);
    font-size: var(--dc-type-body-size);
    background: var(--dc-surface-panel);
    color: var(--dc-text-normal);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    padding: var(--dc-space-pad-regular);
  }

  .err-list {
    --dc-const-err-h: 280px; /* const: altura máxima da lista de erros de carga */
    max-height: var(--dc-const-err-h);
    overflow: auto;
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-inline);
  }

  .err-tbl {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
    padding: var(--dc-space-pad-control);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
  }

  .prompt-dlg {
    --dc-const-pr-w: 420px; /* const: largura dos diálogos de opção */
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-inline);
    width: min(var(--dc-const-pr-w), 85vw);
  }

  .field-lbl {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
  }
</style>
