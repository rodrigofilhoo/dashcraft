<script module lang="ts">
  export type BackstageSection = 'home' | 'open' | 'export' | 'compare' | 'options' | 'about'

export interface ExportReportOptions {
  pages: string
  includeHidden: boolean
  currentPageFirst: boolean
  useCurrentState: boolean
  mobile: boolean
  dpi: number
  coverSlide: boolean
}
</script>

<script lang="ts">
  import {
    Backstage as CraftBackstage,
    BackstageNav,
    Button,
    Checkbox,
    EmptyState,
    Icon,
    IconButton,
    Link,
    NumberField,
    PropertyRow,
    Row,
    Stack,
    Text,
    TextField,
    Tooltip,
    type BackstageNavEntry,
    type IconName,
  } from '../../lib/craft'
  import type { BlobMapDto, RecentFileDto } from '../../lib/bindings'
  import { baseName } from '../../lib/format'
  import { NOT_AVAILABLE } from '../../lib/shell'

  // File menu (backstage), as in Desktop: a left command column and a content page. Save writes
  // the edits into the opened PBIP project and Save as into a new one (`doc.save`, `doc.saveAs`);
  // Export writes new files (PBIP project, PBIT template) through the registry's `convert.*`
  // commands and leaves the document as it is. Compare (not in Desktop) diffs the document, unsaved
  // edits included, with its files on disk or another file or folder (`doc.diff`).
  let {
    section,
    recent,
    blobMap,
    version,
    hasDoc,
    hasBackend,
    onsection,
    onback,
    onnew = null,
    onopen,
    onopenpath,
    onremoverecent,
    onchooseblobmap,
    onclearblobmap,
    onclosedoc,
    onsave,
    onsaveas,
    canExport = false,
    onexport,
    onprint = null,
    onprintreport = null,
    oncompare = null,
    onpublish = null,
    onoptions,
    aiEnabled = false,
  }: {
    section: BackstageSection
    recent: RecentFileDto[]
    blobMap: BlobMapDto | null
    version: string
    hasDoc: boolean
    hasBackend: boolean
    onsection: (s: BackstageSection) => void
    onback: () => void
    /** File → New / Blank report (Ctrl+N): `null` disables it. */
    onnew?: (() => void) | null
    onopen: (kind: 'file' | 'folder') => void
    onopenpath: (path: string) => void
    onremoverecent: (path: string | null) => void
    onchooseblobmap: () => void
    onclearblobmap: () => void
    onclosedoc: () => void
    /** File → Save (Ctrl+S): `null` disables it. */
    onsave?: (() => void) | null
    /** File → Save as (Ctrl+Shift+S): `null` disables it. */
    onsaveas?: (() => void) | null
    /** The open document can be written as PBIP / PBIT (it has a local model). */
    canExport?: boolean
    onexport?: (kind: 'pbip' | 'pbit' | 'pdf' | 'pptx', opts?: ExportReportOptions) => void
    /** File → Print current page (Ctrl+P): `null` without an active page. */
    onprint?: (() => void) | null
    /** File → Print report (PDF): `null` without an active report. */
    onprintreport?: ((opts: ExportReportOptions) => void) | null
    /** File → Compare: with the files on disk or a picked file or folder; `null` without a document. */
    oncompare?: ((against: 'disk' | 'file' | 'folder') => void) | null
    /** File → Publish: opt-in publish dialog; `null` without a document. */
    onpublish?: (() => void) | null
    /** Options and settings → Options (the AI page). */
    onoptions?: () => void
    /** The opt-in AI features are on (shown on the Options entry). */
    aiEnabled?: boolean
  } = $props()

  let exportPages = $state('')
  let exportIncludeHidden = $state(false)
  let exportCurrentPageFirst = $state(true)
  let exportUseCurrentState = $state(true)
  let exportMobile = $state(false)
  let exportCoverSlide = $state(false)
  let exportDpi = $state(192)

  function currentExportOptions(): ExportReportOptions {
    return {
      pages: exportPages,
      includeHidden: exportIncludeHidden,
      currentPageFirst: exportCurrentPageFirst,
      useCurrentState: exportUseCurrentState,
      mobile: exportMobile,
      dpi: Math.max(48, Math.min(600, Math.round(exportDpi || 192))),
      coverSlide: exportCoverSlide,
    }
  }

  type Nav = { id: string; label: string; icon: IconName; section?: BackstageSection; enabled: boolean; badge?: string; onclick?: () => void; title?: string }

  const rawNav = $derived<Array<Nav | null>>([
    { id: 'home', label: 'Home', icon: 'home', section: 'home', enabled: true },
    { id: 'new', label: 'New', icon: 'document', enabled: !!onnew && hasBackend, onclick: () => onnew?.(), title: 'Create a new blank report (Ctrl+N)' },
    { id: 'open', label: 'Open', icon: 'open', section: 'open', enabled: true },
    { id: 'save', label: 'Save', icon: 'save', enabled: !!onsave, onclick: () => onsave?.(), title: 'Save the edits into the project (Ctrl+S)' },
    { id: 'saveas', label: 'Save as', icon: 'save', enabled: !!onsaveas, onclick: () => onsaveas?.(), title: 'Save as a new Power BI project (PBIP) folder (Ctrl+Shift+S)' },
    null,
    { id: 'getdata', label: 'Get data', icon: 'getData', enabled: false },
    { id: 'import', label: 'Import', icon: 'importTheme', enabled: false },
    { id: 'export', label: 'Export', icon: 'export', section: 'export', enabled: true },
    { id: 'compare', label: 'Compare', icon: 'arrowBoth', section: 'compare', enabled: true },
    { id: 'publish', label: 'Publish', icon: 'publish', enabled: !!onpublish, onclick: () => onpublish?.(), title: 'Publish model and reports to Power BI / Fabric (opt-in)' },
    null,
    { id: 'options', label: 'Options and settings', icon: 'settings', section: 'options', enabled: true, badge: aiEnabled ? 'AI' : undefined },
    { id: 'about', label: 'Get help', icon: 'help', section: 'about', enabled: true },
    { id: 'close', label: 'Close', icon: 'exit', enabled: hasDoc, onclick: onclosedoc },
  ])

  const navItems = $derived<BackstageNavEntry[]>(
    rawNav.map((n, i) =>
      n === null
        ? { id: `sep-${i}`, label: '', icon: 'more', separator: true }
        : {
            id: n.id,
            label: n.label,
            icon: n.icon,
            enabled: n.enabled,
            active: n.section === section,
            badge: n.badge,
            title: n.enabled ? (n.title ?? n.label) : NOT_AVAILABLE,
            onclick: () => (n.section ? onsection(n.section) : n.onclick?.()),
          },
    ),
  )

  function when(ms: number): string {
    if (!ms) return ''
    const d = new Date(ms)
    return Number.isNaN(d.getTime()) ? '' : d.toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' })
  }

  function dirName(path: string): string {
    const i = Math.max(path.lastIndexOf('/'), path.lastIndexOf('\\'))
    return i > 0 ? path.slice(0, i) : path
  }
</script>

{#snippet recentList(limit: number)}
  {#if recent.length === 0}
    <EmptyState title="Files and folders you open appear here." />
  {:else}
    <ul class="recent">
      {#each recent.slice(0, limit) as r (r.path)}
        <li class:missing={!r.exists}>
          <div class="recent-btn-wrap">
            <Tooltip text={r.exists ? r.path : `${r.path}\n(not found)`} placement="bottom-start">
              <Button variant="subtle" disabled={!r.exists || !hasBackend} onclick={() => onopenpath(r.path)}>
                <Row gap="item" align="center">
                  <Icon name={/\.[a-z]+$/i.test(r.fileName) ? 'document' : 'folder'} size="lg" />
                  <span class="recent-text">
                    <Text role="body-strong" truncate>{r.fileName}</Text>
                    <Text role="label" shade="muted" truncate>{dirName(r.path)}</Text>
                  </span>
                  <span class="date">
                    <Text role="label" shade="muted">{r.exists ? when(r.openedAtMs) : 'Not found'}</Text>
                  </span>
                </Row>
              </Button>
            </Tooltip>
          </div>
          <Tooltip text="Remove from the list">
            <IconButton
              icon="close"
              label={`Remove ${r.fileName} from the list`}
              size="sm"
              onclick={() => onremoverecent(r.path)}
            />
          </Tooltip>
        </li>
      {/each}
    </ul>
  {/if}
{/snippet}

<CraftBackstage {onback}>
  {#snippet nav()}
    <BackstageNav items={navItems} {onback} />
  {/snippet}

  <section class="page" aria-label={rawNav.find((n) => n?.section === section)?.label ?? 'File'}>
    {#if section === 'home'}
      <Stack gap="section">
        <Stack gap="tight">
          <Text as="h1" role="display">Welcome to DashCraft</Text>
          <Text as="p" role="body-large" shade="muted">
            Opens Power BI files offline: PBIX, PBIT, PBIP, BIM and TMDL. Nothing leaves this computer.
          </Text>
        </Stack>
        <div class="tiles">
          <div class="tile-wrap">
            <Tooltip text="Open a Power BI file (Ctrl+O)">
              <Button variant="secondary" onclick={() => onopen('file')} disabled={!hasBackend}>
                <Stack gap="item" align="center">
                  <Icon name="open" size="lg" />
                  <span>Open file</span>
                </Stack>
              </Button>
            </Tooltip>
          </div>
          <div class="tile-wrap">
            <Tooltip text="Open a PBIP or TMDL folder (Ctrl+Shift+O)">
              <Button variant="secondary" onclick={() => onopen('folder')} disabled={!hasBackend}>
                <Stack gap="item" align="center">
                  <Icon name="folder" size="lg" />
                  <span>Open folder</span>
                </Stack>
              </Button>
            </Tooltip>
          </div>
          <div class="tile-wrap">
            <Tooltip text={onnew && hasBackend ? 'Create a new blank report (Ctrl+N)' : NOT_AVAILABLE}>
              <Button variant="secondary" onclick={() => onnew?.()} disabled={!hasBackend || !onnew}>
                <Stack gap="item" align="center">
                  <Icon name="document" size="lg" />
                  <span>Blank report</span>
                </Stack>
              </Button>
            </Tooltip>
          </div>
        </div>
        <div class="recent-section">
          <Text as="h2" role="heading">Recent</Text>
          {@render recentList(8)}
        </div>
      </Stack>
    {:else if section === 'open'}
      <Stack gap="section">
        <Text as="h1" role="display">Open</Text>
        <div class="open-actions">
          <div class="action-wrap">
            <Button variant="subtle" onclick={() => onopen('file')} disabled={!hasBackend}>
              <Row gap="section" align="center">
                <Icon name="open" size="lg" />
                <Stack gap="tight" align="start">
                  <Text role="body-strong">Browse this device</Text>
                  <Text role="label" shade="muted">PBIX, PBIT, PBIP, BIM, TMDL, ABF, VPAX… (Ctrl+O)</Text>
                </Stack>
              </Row>
            </Button>
          </div>
          <div class="action-wrap">
            <Button variant="subtle" onclick={() => onopen('folder')} disabled={!hasBackend}>
              <Row gap="section" align="center">
                <Icon name="folder" size="lg" />
                <Stack gap="tight" align="start">
                  <Text role="body-strong">Open a folder</Text>
                  <Text role="label" shade="muted">A PBIP project or TMDL folder (Ctrl+Shift+O)</Text>
                </Stack>
              </Row>
            </Button>
          </div>
        </div>
        <div class="recent-section">
          <Row gap="section" align="baseline">
            <Text as="h2" role="heading">Recent</Text>
            {#if recent.length > 0}
              <Link size="sm" onclick={() => onremoverecent(null)}>Clear list</Link>
            {/if}
          </Row>
          {@render recentList(20)}
        </div>
      </Stack>
    {:else if section === 'export'}
      <Stack gap="section">
        <Text as="h1" role="display">Export</Text>
        <Text as="p" role="body" shade="muted">
          Writes new files; the opened file is never changed. The <code>dashcraft</code> command-line tool runs the same commands (<code>convert.pbip</code>, <code>convert.pbit</code>) and also exports data.
        </Text>
        <div class="open-actions">
          <div class="action-wrap">
            <Tooltip text={canExport ? 'Choose an empty folder for the project' : 'Open a document with a local model first'}>
              <Button variant="subtle" disabled={!hasBackend || !canExport} onclick={() => onexport?.('pbip')}>
                <Row gap="section" align="center">
                  <Icon name="folder" size="lg" />
                  <Stack gap="tight" align="start">
                    <Text role="body-strong">Power BI project (PBIP)</Text>
                    <Text role="label" shade="muted">TMDL model and PBIR reports, into an empty folder</Text>
                  </Stack>
                </Row>
              </Button>
            </Tooltip>
          </div>
          <div class="action-wrap">
            <Tooltip text={canExport ? 'Save a template of the current report' : 'Open a document with a local model first'}>
              <Button variant="subtle" disabled={!hasBackend || !canExport} onclick={() => onexport?.('pbit')}>
                <Row gap="section" align="center">
                  <Icon name="document" size="lg" />
                  <Stack gap="tight" align="start">
                    <Text role="body-strong">Power BI template (PBIT)</Text>
                    <Text role="label" shade="muted">The model schema and the current report, without data</Text>
                  </Stack>
                </Row>
              </Button>
            </Tooltip>
          </div>
          <div class="action-wrap">
            <Tooltip text={hasDoc ? 'Render all visible pages into a PDF document' : 'Open a document with a report first'}>
              <Button variant="subtle" disabled={!hasBackend || !hasDoc} onclick={() => onexport?.('pdf', currentExportOptions())}>
                <Row gap="section" align="center">
                  <Icon name="document" size="lg" />
                  <Stack gap="tight" align="start">
                    <Text role="body-strong">Export to PDF</Text>
                    <Text role="label" shade="muted">Multi-page PDF with 0.25 in margins and current state</Text>
                  </Stack>
                </Row>
              </Button>
            </Tooltip>
          </div>
          <div class="action-wrap">
            <Tooltip text={hasDoc ? 'Render all visible pages into a PowerPoint (.pptx) deck' : 'Open a document with a report first'}>
              <Button variant="subtle" disabled={!hasBackend || !hasDoc} onclick={() => onexport?.('pptx', currentExportOptions())}>
                <Row gap="section" align="center">
                  <Icon name="document" size="lg" />
                  <Stack gap="tight" align="start">
                    <Text role="body-strong">Export to PowerPoint (.pptx)</Text>
                    <Text role="label" shade="muted">16:9 widescreen slides with editable page titles</Text>
                  </Stack>
                </Row>
              </Button>
            </Tooltip>
          </div>
          <div class="action-wrap">
            <Tooltip text={onprintreport ? 'Generate a multi-page PDF and open it in the system viewer' : 'Open a report page first'}>
              <Button variant="subtle" disabled={!hasBackend || !onprintreport} onclick={() => onprintreport?.(currentExportOptions())}>
                <Row gap="section" align="center">
                  <Icon name="document" size="lg" />
                  <Stack gap="tight" align="start">
                    <Text role="body-strong">Print report (PDF)</Text>
                    <Text role="label" shade="muted">Render report to a print job PDF and open in viewer</Text>
                  </Stack>
                </Row>
              </Button>
            </Tooltip>
          </div>
          <div class="action-wrap">
            <Tooltip text={onprint ? 'Print the current report page (Ctrl+P)' : 'Open a report page first'}>
              <Button variant="subtle" disabled={!onprint} onclick={() => onprint?.()}>
                <Row gap="section" align="center">
                  <Icon name="document" size="lg" />
                  <Stack gap="tight" align="start">
                    <Text role="body-strong">Print current page</Text>
                    <Text role="label" shade="muted">Send the current page to the OS print dialog</Text>
                  </Stack>
                </Row>
              </Button>
            </Tooltip>
          </div>
        </div>
        <div class="export-options">
          <Text role="body-strong">PDF / PowerPoint / Print options</Text>
          <div class="export-options-grid">
            <Checkbox bind:checked={exportCurrentPageFirst} label="Current page first" />
            <Checkbox bind:checked={exportIncludeHidden} label="Include hidden pages" />
            <Checkbox bind:checked={exportUseCurrentState} label="Use current filters & slicers" />
            <Checkbox bind:checked={exportMobile} label="Use 9:16 mobile layout" />
            <Checkbox bind:checked={exportCoverSlide} label="Include cover slide (PowerPoint)" />
            <PropertyRow label="Resolution (DPI)">
              <NumberField min={48} max={600} step={24} bind:value={exportDpi} />
            </PropertyRow>
            <PropertyRow label="Pages (optional)">
              <TextField bind:value={exportPages} placeholder="All pages (or comma-separated)" />
            </PropertyRow>
          </div>
        </div>
      </Stack>
    {:else if section === 'compare'}
      <Stack gap="section">
        <Text as="h1" role="display">Compare</Text>
        <Text as="p" role="body" shade="muted">
          Lists what differs between this document, unsaved edits included, and another version of it, object by object: tables, columns, measures, relationships, roles, pages and visuals, with the TMDL or JSON of each change. Nothing is changed. The <code>dashcraft</code> command-line tool runs the same command (<code>doc.diff</code>).
        </Text>
        <div class="open-actions">
          <div class="action-wrap">
            <Tooltip text={oncompare ? 'Compare with the saved files' : 'Open a document first'}>
              <Button variant="subtle" disabled={!hasBackend || !oncompare} onclick={() => oncompare?.('disk')}>
                <Row gap="section" align="center">
                  <Icon name="document" size="lg" />
                  <Stack gap="tight" align="start">
                    <Text role="body-strong">With the files on disk</Text>
                    <Text role="label" shade="muted">Your unsaved edits and any change another program made</Text>
                  </Stack>
                </Row>
              </Button>
            </Tooltip>
          </div>
          <div class="action-wrap">
            <Tooltip text={oncompare ? 'Choose a Power BI file to compare with' : 'Open a document first'}>
              <Button variant="subtle" disabled={!hasBackend || !oncompare} onclick={() => oncompare?.('file')}>
                <Row gap="section" align="center">
                  <Icon name="open" size="lg" />
                  <Stack gap="tight" align="start">
                    <Text role="body-strong">With another file</Text>
                    <Text role="label" shade="muted">PBIX, PBIT, PBIP, BIM, TMDL…</Text>
                  </Stack>
                </Row>
              </Button>
            </Tooltip>
          </div>
          <div class="action-wrap">
            <Tooltip text={oncompare ? 'Choose a PBIP or TMDL folder to compare with' : 'Open a document first'}>
              <Button variant="subtle" disabled={!hasBackend || !oncompare} onclick={() => oncompare?.('folder')}>
                <Row gap="section" align="center">
                  <Icon name="folder" size="lg" />
                  <Stack gap="tight" align="start">
                    <Text role="body-strong">With another folder</Text>
                    <Text role="label" shade="muted">A PBIP project or TMDL folder, for example another copy or branch</Text>
                  </Stack>
                </Row>
              </Button>
            </Tooltip>
          </div>
        </div>
      </Stack>
    {:else if section === 'options'}
      <Stack gap="section">
        <Text as="h1" role="display">Options and settings</Text>
        <div class="open-actions">
          <div class="action-wrap">
            <Button variant="subtle" onclick={onoptions} disabled={!hasBackend || !onoptions}>
              <Row gap="section" align="center">
                <Icon name="settings" size="lg" />
                <Stack gap="tight" align="start">
                  <Text role="body-strong">Options</Text>
                  <Text role="label" shade="muted">
                    Appearance, Auto recovery, and AI features (opt-in, {aiEnabled ? 'on' : 'off'}): providers, API keys in the OS keychain, consents. Other Desktop options are not available.
                  </Text>
                </Stack>
              </Row>
            </Button>
          </div>
          <div class="action-wrap">
            <Button variant="subtle" onclick={onchooseblobmap} disabled={!hasBackend}>
              <Row gap="section" align="center">
                <Icon name="blob" size="lg" />
                <Stack gap="tight" align="start">
                  <Text role="body-strong">Data source settings — Blob map…</Text>
                  <Text role="label" shade="muted">
                    {blobMap?.path
                      ? `Azure blob URLs resolve to local files through ${baseName(blobMap.path)}${blobMap.fromEnvironment ? ` (${blobMap.environmentVariable ?? 'DASHCRAFT_BLOB_MAP'})` : ''}.`
                      : 'Choose a blob-map.json: AzureStorage.Blobs URLs → local CSV files (no network).'}
                  </Text>
                </Stack>
              </Row>
            </Button>
          </div>
          {#if blobMap?.path}
            <div class="action-wrap">
              <Button variant="subtle" onclick={onclearblobmap}>
                <Row gap="section" align="center">
                  <Icon name="close" size="lg" />
                  <Stack gap="tight" align="start">
                    <Text role="body-strong">Stop using the blob map</Text>
                    <Text role="label" shade="muted">Blob sources fail offline and offer “Load CSV manually…”.</Text>
                  </Stack>
                </Row>
              </Button>
            </div>
          {/if}
        </div>
      </Stack>
    {:else}
      <Stack gap="section">
        <Stack gap="item">
          <Text as="h1" role="display">About DashCraft</Text>
          <Text as="p" role="body">
            <strong>DashCraft {version}</strong> — opens Power BI files offline. Files change only when you save; no telemetry, no network.
          </Text>
        </Stack>
        <Stack gap="stack">
          <Text as="h2" role="heading">Notice</Text>
          <Text as="p" role="label" shade="muted">
            DashCraft is an independent project. It is not affiliated with, endorsed or sponsored by Microsoft. “Power BI” and “Microsoft” are trademarks of Microsoft Corporation, used only to describe which files DashCraft opens. DashCraft is not affiliated with storytold/ArtCraft or with other products named “DashCraft”. The full notice is the <code>NOTICE</code> file installed with the app (<code>licenses/NOTICE</code>). DashCraft is open source under the MIT License (<code>licenses/LICENSE-MIT</code>) or the Apache License, Version 2.0 (<code>licenses/LICENSE-APACHE</code>), at your option.
          </Text>
        </Stack>
        <Stack gap="stack">
          <Text as="h2" role="heading">Third-party assets</Text>
          <ul class="notices">
            <li><strong>Fluent UI System Icons</strong> — MIT License, © Microsoft Corporation (<code>src/assets/icons/LICENSE</code>).</li>
            <li><strong>Selawik</strong> font — SIL Open Font License 1.1, © Microsoft Corporation (<code>src/assets/fonts/OFL.txt</code>).</li>
          </ul>
          <Text as="p" role="label" shade="muted">
            Every bundled component and its license: <code>licenses/THIRD_PARTY_NOTICES.md</code>.
          </Text>
        </Stack>
      </Stack>
    {/if}
  </section>
</CraftBackstage>

<style>
  .page {
    padding: var(--dc-space-pad-regular) var(--dc-space-inset-screen);
  }

  .tiles {
    display: flex;
    gap: var(--dc-space-gap-section);
  }

  .tile-wrap :global(.dc-button) {
    --dc-const-backstage-tile-w: 150px; /* const: largura dos botões de atalho na Home */
    --dc-const-backstage-tile-h: 104px; /* const: altura dos botões de atalho na Home */
    width: var(--dc-const-backstage-tile-w);
    height: var(--dc-const-backstage-tile-h);
    border-radius: var(--dc-radius-surface);
    background-color: var(--dc-surface-panel);
    box-shadow: var(--dc-shadow-popup);
  }

  .tile-wrap :global(.dc-button:hover:not(:disabled)) {
    border-color: var(--dc-accent-border);
  }

  .open-actions {
    --dc-const-backstage-actions-max-w: 640px; /* const: largura máxima da lista de ações do backstage */
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-inline);
    max-width: var(--dc-const-backstage-actions-max-w);
  }

  .action-wrap :global(.dc-tooltip-trigger) {
    width: 100%;
  }

  .action-wrap :global(.dc-button) {
    width: 100%;
    height: auto;
    justify-content: flex-start;
    padding: var(--dc-space-pad-regular) var(--dc-space-pad-segment);
    border-radius: var(--dc-radius-control);
    text-align: left;
    white-space: normal;
  }

  .recent-section {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-stack);
  }

  .recent {
    --dc-const-backstage-recent-max-w: 860px; /* const: largura máxima da lista de arquivos recentes */
    max-width: var(--dc-const-backstage-recent-max-w);
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .recent li {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-inline);
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-border);
  }

  .recent-btn-wrap {
    flex: 1;
    min-width: 0;
  }

  .recent-btn-wrap :global(.dc-tooltip-trigger),
  .recent-btn-wrap :global(.dc-button) {
    width: 100%;
  }

  .recent-btn-wrap :global(.dc-button) {
    height: auto;
    justify-content: flex-start;
    padding: var(--dc-space-pad-regular) var(--dc-space-pad-segment);
    border-radius: var(--dc-radius-control);
    text-align: left;
  }

  .recent-btn-wrap :global(.dc-button-label) {
    flex: 1;
    min-width: 0;
  }

  .recent-text {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
  }

  .date {
    flex: none;
  }

  .missing .recent-btn-wrap {
    opacity: var(--dc-opacity-disabled);
  }

  .notices {
    margin: 0;
    padding-left: var(--dc-space-pad-roomy);
    line-height: var(--dc-type-body-large-line);
  }

  .export-options {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-item);
    padding: var(--dc-space-pad-regular);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-panel);
    background: var(--dc-surface-panel);
    width: 100%;
  }

  .export-options-grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(var(--dc-size-popup-min), 1fr));
    gap: var(--dc-space-gap-item);
    align-items: center;
  }
</style>
