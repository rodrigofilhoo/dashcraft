<script module lang="ts">
  import type { DaxQueryResult } from '../../lib/backend'

  /** One query tab of the DAX query view (kept by the parent across view switches). */
  export interface DaxTab {
    id: number
    name: string
    text: string
    result: DaxQueryResult | null
    error: string | null
    running: boolean
    cancelled: boolean
    resultIndex: number
  }

  export function newTab(id: number, text: string): DaxTab {
    return { id, name: `Query ${id}`, text, result: null, error: null, running: false, cancelled: false, resultIndex: 0 }
  }
</script>

<script lang="ts">
  import {
    Button,
    EmptyState,
    Icon,
    IconButton,
    Notice,
    Select,
    Spinner,
    Tab,
    TabStrip,
    Text,
    TextField,
    Tooltip,
  } from '../../lib/craft'
  import * as backend from '../../lib/backend'
  import { ops } from '../../lib/ops'
  import { copyFromTextControl, cutFromTextControl, pasteIntoTextControl } from '../../lib/clipboardDom'

  // DAX query view: a query editor (line numbers, Ctrl/⌘ + / to comment), the command bar
  // (Run = F5 or Ctrl/⌘ + Enter, Cancel), the results grid ("Result n of m", copy as TSV) and
  // query tabs at the bottom. Queries run on the backend over the loaded data; nothing changes
  // the model.
  let {
    tabs = $bindable(),
    active = $bindable(),
    hasData,
    nextId,
  }: {
    tabs: DaxTab[]
    active: number
    hasData: boolean
    /** Allocates a query tab number. */
    nextId: () => number
  } = $props()

  let editor = $state<HTMLTextAreaElement | null>(null)
  let gutter = $state<HTMLDivElement | null>(null)
  let copied = $state(false)
  let findOpen = $state(false)
  let replaceOpen = $state(false)
  let findQuery = $state('')
  let replaceQuery = $state('')

  const tab = $derived(tabs.find((t) => t.id === active) ?? tabs[0])
  const lineCount = $derived((tab?.text.match(/\n/g)?.length ?? 0) + 1)
  const result = $derived(tab?.result?.tables[tab.resultIndex] ?? tab?.result?.tables[0] ?? null)
  const resultOptions = $derived(
    (tab?.result?.tables ?? []).map((_, i) => ({
      value: String(i),
      label: `Result ${i + 1} of ${tab?.result?.tables.length ?? 0}`,
    })),
  )

  function update(id: number, patch: Partial<DaxTab>) {
    tabs = tabs.map((t) => (t.id === id ? { ...t, ...patch } : t))
  }

  /** Runs the current query (or the selected text, as in Desktop). */
  export async function run() {
    const t = tab
    if (!t || t.running) return
    const selection = editor && editor.selectionStart !== editor.selectionEnd ? t.text.slice(editor.selectionStart, editor.selectionEnd) : ''
    const query = selection.trim() ? selection : t.text
    update(t.id, { running: true, cancelled: false, error: null })
    const outcome = await backend.runDaxQuery(query)
    if (outcome.ok) update(t.id, { running: false, result: outcome.value, resultIndex: 0, error: null })
    else if (outcome.kind === 'cancelled') update(t.id, { running: false, cancelled: true })
    else update(t.id, { running: false, error: outcome.error })
  }

  export async function cancel() {
    await backend.cancelDaxQuery()
  }

  /** Comments (`//`) or uncomments the selected lines. */
  export function comment(add: boolean) {
    const t = tab
    if (!t || !editor) return
    const { selectionStart: s, selectionEnd: e } = editor
    const start = t.text.lastIndexOf('\n', s - 1) + 1
    const endBreak = t.text.indexOf('\n', Math.max(s, e - 1))
    const end = endBreak < 0 ? t.text.length : endBreak
    const lines = t.text.slice(start, end).split('\n')
    const changed = lines.map((l) => (add ? `// ${l}` : l.replace(/^(\s*)\/\/ ?/, '$1'))).join('\n')
    update(t.id, { text: t.text.slice(0, start) + changed + t.text.slice(end) })
    queueMicrotask(() => editor?.setSelectionRange(start, start + changed.length))
  }

  /** Opens `text` in a new query tab (Quick queries) and optionally runs it. */
  export function addQuery(text: string, runNow: boolean) {
    const t = newTab(nextId(), text)
    tabs = [...tabs, t]
    active = t.id
    if (runNow) queueMicrotask(() => void run())
  }

  /** Copies the selected DAX query text (or current line) for the Home → Clipboard ribbon. */
  export function copy(): string | null {
    if (!tab) return null
    if (editor) return copyFromTextControl(editor)
    return tab.text.length > 0 ? tab.text : null
  }

  /** Cuts the selected DAX query text (or current line) for the Home → Clipboard ribbon. */
  export function cut(): string | null {
    if (!tab || !editor) return null
    return cutFromTextControl(editor)
  }

  /** Pastes plain text at the DAX query editor cursor / selection. */
  export function paste(text: string): boolean {
    if (!tab || !editor) return false
    return pasteIntoTextControl(editor, text)
  }

  /** Formats the active DAX query using `dax.format`. */
  export async function format() {
    const t = tab
    if (!t) return
    const res = await ops.daxFormat({ text: t.text })
    if (res.ok) update(t.id, { text: res.value.text })
  }

  export function openFind() {
    findOpen = true
    replaceOpen = false
  }

  export function openReplace() {
    findOpen = true
    replaceOpen = true
  }

  function findNext() {
    const t = tab
    if (!t || !editor || !findQuery) return
    const hay = t.text.toLowerCase()
    const needle = findQuery.toLowerCase()
    const start = editor.selectionEnd ?? 0
    let idx = hay.indexOf(needle, start)
    if (idx < 0) idx = hay.indexOf(needle, 0)
    if (idx >= 0) {
      editor.focus()
      editor.setSelectionRange(idx, idx + findQuery.length)
    }
  }

  function replaceAll() {
    const t = tab
    if (!t || !findQuery) return
    const escaped = findQuery.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
    update(t.id, { text: t.text.replace(new RegExp(escaped, 'gi'), replaceQuery) })
  }

  function closeTab(id: number) {
    if (tabs.length <= 1) return
    const i = tabs.findIndex((t) => t.id === id)
    tabs = tabs.filter((t) => t.id !== id)
    if (active === id) active = (tabs[Math.max(0, i - 1)] ?? tabs[0]).id
  }

  function keydown(event: KeyboardEvent) {
    const mod = event.ctrlKey || event.metaKey
    if (event.key === 'F5' || (mod && event.key === 'Enter')) {
      event.preventDefault()
      event.stopPropagation()
      void run()
    } else if (mod && event.key === '/') {
      event.preventDefault()
      const t = tab
      if (!t || !editor) return
      const start = t.text.lastIndexOf('\n', editor.selectionStart - 1) + 1
      comment(!/^\s*\/\//.test(t.text.slice(start)))
    } else if (event.key === 'Tab' && !event.shiftKey && editor) {
      event.preventDefault()
      const { selectionStart: s, selectionEnd: e } = editor
      const t = tab
      if (!t) return
      update(t.id, { text: `${t.text.slice(0, s)}\t${t.text.slice(e)}` })
      queueMicrotask(() => editor?.setSelectionRange(s + 1, s + 1))
    }
  }

  function syncScroll() {
    if (gutter && editor) gutter.scrollTop = editor.scrollTop
  }

  async function copyResult() {
    if (!result) return
    const head = result.columns.map((c) => c.name).join('\t')
    const body = result.rows.map((r) => r.map((c) => c.text).join('\t')).join('\n')
    try {
      await navigator.clipboard.writeText(`${head}\n${body}`)
      copied = true
      setTimeout(() => (copied = false), 1200)
    } catch {
      copied = false
    }
  }
</script>

<div class="dax-view">
  <div class="command-bar">
    {#if tab?.running}
      <Tooltip text="Cancel the running query">
        <Button variant="danger" size="sm" icon="stop" onclick={() => void cancel()}>Cancel</Button>
      </Tooltip>
    {:else}
      <Tooltip text="Run the query, or the selected lines (F5, Ctrl+Enter)">
        <Button variant="primary" size="sm" icon="play" onclick={() => void run()} disabled={!tab || !backend.hasBackend}>
          Run
        </Button>
      </Tooltip>
    {/if}
    <span class="hint">
      {#if tab?.running}
        <Spinner size="sm" label="Running" />
        <Text role="label" shade="muted">Running…</Text>
      {:else if !hasData}
        <Text role="label" shade="muted">No data loaded: Refresh first, or queries return empty / blank results.</Text>
      {:else}
        <Text role="label" shade="muted">Read-only: queries never change the model.</Text>
      {/if}
    </span>
  </div>

  {#if findOpen}
    <div class="find-bar">
      <TextField bind:value={findQuery} ariaLabel="Find in DAX" placeholder="Find…" />
      <Button variant="secondary" size="sm" onclick={findNext}>Find next</Button>
      {#if replaceOpen}
        <TextField bind:value={replaceQuery} ariaLabel="Replace in DAX" placeholder="Replace with…" />
        <Button variant="secondary" size="sm" onclick={replaceAll}>Replace all</Button>
      {/if}
      <Button variant="subtle" size="sm" onclick={() => (findOpen = false)}>Close</Button>
    </div>
  {/if}

  <div class="editor-wrap">
    <div class="gutter" bind:this={gutter} aria-hidden="true">
      {#each Array.from({ length: lineCount }, (_, i) => i + 1) as n (n)}<div>{n}</div>{/each}
    </div>
    {#if tab}
      <!-- design: allow(primitive/bypass, textarea com calha de números de linha e seleção direta) -->
      <textarea
        bind:this={editor}
        class="editor dc-focus-ring"
        spellcheck="false"
        autocomplete="off"
        wrap="off"
        value={tab.text}
        oninput={(e) => update(tab.id, { text: (e.currentTarget as HTMLTextAreaElement).value })}
        onkeydown={keydown}
        onscroll={syncScroll}
        aria-label="DAX query"
      ></textarea>
    {/if}
  </div>

  <section class="results" aria-label="Results">
    <header>
      <Text role="body-strong">Results</Text>
      {#if tab?.result && tab.result.tables.length > 1}
        {@const tabId = tab.id}
        <Select
          size="sm"
          ariaLabel="Result table"
          options={resultOptions}
          value={String(tab.resultIndex)}
          onchange={(v) => update(tabId, { resultIndex: Number(v) })}
        />
      {/if}
      {#if result}
        <Text role="label" shade="muted">
          {result.totalRows.toLocaleString()} row{result.totalRows === 1 ? '' : 's'}{result.truncated ? ` (first ${result.rows.length.toLocaleString()} shown)` : ''} · {tab?.result?.durationMs.toLocaleString()} ms
        </Text>
        <Tooltip text="Copy the result as tab-separated text">
          <Button variant="secondary" size="sm" icon="copy" onclick={copyResult}>
            {copied ? 'Copied' : 'Copy'}
          </Button>
        </Tooltip>
      {/if}
    </header>
    <div class="grid">
      {#if tab?.error}
        <div class="grid-state" role="alert">
          <Notice tone="bad">
            <span class="error-text">{tab.error}</span>
          </Notice>
        </div>
      {:else if tab?.cancelled && !tab.result}
        <EmptyState icon="stop" title="The query was cancelled." />
      {:else if !tab?.result}
        <EmptyState icon="play" title="Run a query to see its results here." />
      {:else if !result}
        <EmptyState icon="table" title="The query returned no table." />
      {:else}
        <table>
          <thead>
            <tr>
              {#each result.columns as c, i (i)}
                <th class:num={c.numeric} title={`${c.name} · ${c.dataType}${c.formatString ? ` · ${c.formatString}` : ''}`}>{c.name}</th>
              {/each}
            </tr>
          </thead>
          <tbody>
            {#each result.rows as row, r (r)}
              <tr>
                {#each row as cell, i (i)}
                  <td class:num={result.columns[i]?.numeric} class:blank={cell.isBlank}>{cell.isBlank ? '' : cell.text}</td>
                {/each}
              </tr>
            {/each}
          </tbody>
        </table>
      {/if}
    </div>
  </section>

  <nav class="query-tabs" aria-label="Queries">
    <TabStrip ariaLabel="Queries">
      {#each tabs as t (t.id)}
        <span class="qtab" class:active={t.id === tab?.id}>
          <Tab selected={t.id === tab?.id} onclick={() => (active = t.id)}>
            {#if t.running}
              <Tooltip text="Running">
                <Spinner size="sm" label="Running" />
              </Tooltip>
            {:else if t.error}
              <Tooltip text="Error">
                <span class="state error"><Icon name="error" size="sm" /></span>
              </Tooltip>
            {:else if t.cancelled}
              <Tooltip text="Cancelled">
                <span class="state"><Icon name="stop" size="sm" /></span>
              </Tooltip>
            {:else if t.result}
              <Tooltip text="Succeeded">
                <span class="state ok"><Icon name="check" size="sm" /></span>
              </Tooltip>
            {/if}
            <span>{t.name}</span>
          </Tab>
          {#if tabs.length > 1}
            <Tooltip text="Close the query" placement="top">
              <IconButton icon="close" label={`Close ${t.name}`} size="sm" iconSize="sm" onclick={() => closeTab(t.id)} />
            </Tooltip>
          {/if}
        </span>
      {/each}
    </TabStrip>
    <Tooltip text="New query" placement="top">
      <IconButton icon="add" label="New query" size="sm" iconSize="md" onclick={() => addQuery('EVALUATE\n\t', false)} />
    </Tooltip>
  </nav>
</div>

<style>
  .dax-view {
    --dc-const-gutter-w: 48px; /* const: largura fixa da calha de números de linha */
    --dc-const-editor-min-h: 120px; /* const: altura mínima do editor de consulta DAX */
    --dc-const-results-min-h: 100px; /* const: altura mínima da área de resultados DAX */
    --dc-const-cell-max-w: 360px; /* const: largura máxima de coluna no grid de resultados */
    display: flex;
    flex-direction: column;
    height: 100%;
    background: var(--dc-surface-panel);
  }

  .command-bar {
    display: flex;
    flex: none;
    align-items: center;
    gap: var(--dc-space-gap-stack);
    padding: var(--dc-space-pad-control) var(--dc-space-pad-segment);
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-border);
  }

  .find-bar {
    display: flex;
    flex: none;
    align-items: center;
    gap: var(--dc-space-gap-stack);
    padding: var(--dc-space-pad-chip) var(--dc-space-pad-segment);
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-border);
    background: var(--dc-surface-sunken);
  }

  .state {
    display: inline-flex;
    color: var(--dc-text-muted);
  }

  .state.ok {
    color: var(--dc-accent-strong);
  }

  .state.error {
    color: var(--dc-status-bad-fg);
  }

  .hint {
    display: inline-flex;
    align-items: center;
    gap: var(--dc-space-gap-stack);
    margin-left: var(--dc-space-gap-item);
  }

  .editor-wrap {
    display: flex;
    flex: 1 1 50%;
    min-height: var(--dc-const-editor-min-h);
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-control-edge);
  }

  .gutter {
    flex: none;
    width: var(--dc-const-gutter-w);
    padding: var(--dc-space-pad-regular) var(--dc-space-pad-regular) var(--dc-space-pad-regular) 0;
    overflow: hidden;
    background: var(--dc-surface-sunken);
    color: var(--dc-text-faint);
    font-family: var(--dc-type-mono-family);
    font-size: var(--dc-type-mono-size);
    line-height: var(--dc-type-mono-line);
    text-align: right;
    user-select: none;
    -webkit-user-select: none;
  }

  .editor {
    flex: 1;
    min-width: 0;
    padding: var(--dc-space-pad-regular) var(--dc-space-pad-segment);
    border: none;
    outline: none;
    resize: none;
    background: var(--dc-surface-panel);
    color: var(--dc-text-normal);
    font-family: var(--dc-type-mono-family);
    font-size: var(--dc-type-mono-size);
    line-height: var(--dc-type-mono-line);
    tab-size: 4;
    white-space: pre;
  }

  .results {
    display: flex;
    flex: 1 1 50%;
    flex-direction: column;
    min-height: var(--dc-const-results-min-h);
  }

  .results header {
    display: flex;
    flex: none;
    align-items: center;
    gap: var(--dc-space-gap-item);
    padding: var(--dc-space-pad-chip) var(--dc-space-pad-segment);
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-border);
  }

  .grid {
    flex: 1;
    min-height: 0;
    overflow: auto;
  }

  .grid-state {
    margin: var(--dc-space-pad-segment);
  }

  .error-text {
    font-family: var(--dc-type-mono-family);
    font-size: var(--dc-type-mono-size);
    white-space: pre-wrap;
  }

  table {
    border-collapse: collapse;
    font-size: var(--dc-type-body-size);
    white-space: nowrap;
  }

  th,
  td {
    max-width: var(--dc-const-cell-max-w);
    padding: var(--dc-space-gap-tight) var(--dc-space-pad-segment);
    overflow: hidden;
    border-right: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-border);
    text-align: left;
    text-overflow: ellipsis;
  }

  th {
    position: sticky;
    top: 0;
    background: var(--dc-surface-chrome);
    font-weight: var(--dc-type-body-strong-weight);
  }

  .num {
    font-variant-numeric: tabular-nums;
    text-align: right;
  }

  tbody tr:nth-child(even) {
    background: var(--dc-state-stripe);
  }

  .query-tabs {
    display: flex;
    flex: none;
    align-items: center;
    gap: var(--dc-space-gap-inline);
    height: var(--dc-layout-pagetabs);
    padding-right: var(--dc-space-pad-chip);
    border-top: var(--dc-stroke-thin) solid var(--dc-line-border);
    background: var(--dc-surface-chrome);
    overflow-x: auto;
  }

  .qtab {
    display: inline-flex;
    align-items: center;
    gap: var(--dc-space-gap-tight);
    padding-right: var(--dc-space-pad-chip);
    border-right: var(--dc-stroke-thin) solid var(--dc-line-border);
  }

  .qtab.active {
    background: var(--dc-surface-panel);
  }
</style>
