<script module lang="ts">
  export type HelpTopicId =
    | 'guidedLearning'
    | 'trainingVideos'
    | 'documentation'
    | 'support'
    | 'blog'
    | 'community'
    | 'developers'
    | 'submitIdea'
    | 'externalTools'
    | 'sampleReports'
    | 'communityGalleries'
    | 'partnerShowcase'
    | 'consultingServices'
</script>

<script lang="ts">
  import { onMount, untrack } from 'svelte'
  import { Badge, Button, Dialog, DialogFooter, Notice, Section, Spinner, Stack, Text } from '../../lib/craft'
  import { execute } from '../../lib/ops'

  interface SampleReportItem {
    id: string
    title: string
    description: string
    format: string
    path: string
    blobMapPath?: string | null
  }

  let {
    topic: initialTopic = 'guidedLearning',
    docName = null,
    aiEnabled = false,
    onopensample,
    onclose,
  }: {
    topic?: HelpTopicId
    docName?: string | null
    aiEnabled?: boolean
    onopensample?: (path: string) => void | Promise<void>
    onclose: () => void
  } = $props()

  let topic = $state<HelpTopicId>(untrack(() => initialTopic))
  let samples = $state<SampleReportItem[]>([])
  let samplesLoading = $state(false)
  let samplesError = $state<string | null>(null)
  let copiedKey = $state<string | null>(null)

  const TOPICS: { id: HelpTopicId; group: string; label: string }[] = [
    { id: 'guidedLearning', group: 'Help', label: 'Guided learning' },
    { id: 'trainingVideos', group: 'Help', label: 'Training videos' },
    { id: 'documentation', group: 'Help', label: 'Documentation' },
    { id: 'support', group: 'Help', label: 'Support' },
    { id: 'blog', group: 'Community', label: 'Blog' },
    { id: 'community', group: 'Community', label: 'Community' },
    { id: 'developers', group: 'Community', label: 'Developers' },
    { id: 'submitIdea', group: 'Community', label: 'Submit an idea' },
    { id: 'externalTools', group: 'Community', label: 'External tools' },
    { id: 'sampleReports', group: 'Resources', label: 'Sample reports' },
    { id: 'communityGalleries', group: 'Resources', label: 'Community galleries' },
    { id: 'partnerShowcase', group: 'Resources', label: 'Partner showcase' },
    { id: 'consultingServices', group: 'Resources', label: 'Consulting services' },
  ]

  const EXTERNAL_URLS: Partial<Record<HelpTopicId, { label: string; url: string }>> = {
    trainingVideos: { label: 'Power BI training videos', url: 'https://learn.microsoft.com/power-bi/fundamentals/desktop-getting-started' },
    documentation: { label: 'DashCraft & Power BI docs', url: 'https://learn.microsoft.com/power-bi/' },
    support: { label: 'DashCraft GitHub Issues', url: 'https://github.com/jxck-s/dashcraft/issues' },
    blog: { label: 'DashCraft Releases & Blog', url: 'https://github.com/jxck-s/dashcraft/releases' },
    community: { label: 'Power BI Community', url: 'https://community.fabric.microsoft.com/' },
    developers: { label: 'DashCraft Repository', url: 'https://github.com/jxck-s/dashcraft' },
    submitIdea: { label: 'Feature Requests', url: 'https://github.com/jxck-s/dashcraft/issues/new' },
    communityGalleries: { label: 'Data Stories Gallery', url: 'https://community.fabric.microsoft.com/t5/Data-Stories-Gallery/bd-p/DataStoriesGallery' },
    partnerShowcase: { label: 'Partner Showcase', url: 'https://powerbi.microsoft.com/partners/' },
    consultingServices: { label: 'Consulting Services', url: 'https://powerbi.microsoft.com/consulting-services/' },
  }

  onMount(() => {
    void loadSamples()
  })

  async function loadSamples() {
    samplesLoading = true
    samplesError = null
    const res = await execute('help.samples' as never, {} as never)
    samplesLoading = false
    if (res.ok) {
      const out = res.value as unknown as { samples?: SampleReportItem[] }
      samples = out.samples ?? []
    } else {
      samplesError = res.error
    }
  }

  async function copyText(key: string, text: string) {
    try {
      await navigator.clipboard.writeText(text)
      copiedKey = key
      setTimeout(() => {
        if (copiedKey === key) copiedKey = null
      }, 1500)
    } catch {
      copiedKey = null
    }
  }

  const currentMeta = $derived(TOPICS.find((t) => t.id === topic) ?? TOPICS[0])
  const externalLink = $derived(EXTERNAL_URLS[topic] ?? null)
</script>

<Dialog title={`Help — ${currentMeta.label}`} width={880} {onclose}>
  <div class="help-layout">
    <nav class="help-nav" aria-label="Help topics">
      {#each ['Help', 'Community', 'Resources'] as grp (grp)}
        <div class="group-title">
          <Text as="h3" role="caption" shade="muted">{grp.toUpperCase()}</Text>
        </div>
        {#each TOPICS.filter((t) => t.group === grp) as item (item.id)}
          <div class="nav-slot" class:active={topic === item.id}>
            <Button variant="subtle" size="sm" onclick={() => (topic = item.id)}>
              {item.label}
            </Button>
          </div>
        {/each}
      {/each}
    </nav>

    <div class="help-body">
      {#if topic === 'sampleReports'}
        <Stack gap="row">
          <Text role="body">
            Open any committed local sample report in one click. Acme Outfitters uses synthetic data; the Microsoft samples are MIT-licensed.
          </Text>
          {#if samplesLoading}
            <div class="loading">
              <Spinner size="sm" />
              <Text role="caption" shade="muted">Discovering local samples…</Text>
            </div>
          {:else if samplesError}
            <Notice tone="bad" title="Could not list samples">{samplesError}</Notice>
          {:else if samples.length === 0}
            <Notice tone="warn" title="No local samples found">
              Set DASHCRAFT_REFERENCE or run from the DashCraft repository root to discover local sample files.
            </Notice>
          {:else}
            <div class="cards">
              {#each samples as s (s.id)}
                <div class="card">
                  <div class="card-head">
                    <Text role="label">{s.title}</Text>
                    <Badge tone="neutral">{s.format}</Badge>
                  </div>
                  <Text role="caption" shade="muted">{s.description}</Text>
                  <div class="card-actions">
                    {#if onopensample}
                      <Button
                        variant="primary"
                        size="sm"
                        onclick={() => {
                          onclose()
                          void onopensample(s.path)
                        }}
                      >
                        Open sample
                      </Button>
                    {/if}
                    <Button variant="subtle" size="sm" onclick={() => copyText(s.id, s.path)}>
                      {copiedKey === s.id ? 'Copied path' : 'Copy path'}
                    </Button>
                  </div>
                </div>
              {/each}
            </div>
          {/if}
        </Stack>
      {:else if topic === 'externalTools'}
        <Stack gap="row">
          <Text role="body">
            DashCraft ships built-in CLI, MCP (Model Context Protocol), and LSP (Language Server Protocol) interfaces over the same command registry.
          </Text>
          <Section title="MCP Server (AI agents)">
            <Text role="caption" shade="muted">Expose DashCraft's agent-safe commands to MCP-compatible clients:</Text>
            <div class="code-row">
              <code>dashcraft mcp</code>
              <Button variant="secondary" size="sm" onclick={() => copyText('mcp', 'dashcraft mcp')}>
                {copiedKey === 'mcp' ? 'Copied' : 'Copy'}
              </Button>
            </div>
          </Section>
          <Section title="Language Server (DAX, M, TMDL)">
            <Text role="caption" shade="muted">Run the stdio language server for editor completions, hover, and diagnostics:</Text>
            <div class="code-row">
              <code>dashcraft lsp</code>
              <Button variant="secondary" size="sm" onclick={() => copyText('lsp', 'dashcraft lsp')}>
                {copiedKey === 'lsp' ? 'Copied' : 'Copy'}
              </Button>
            </div>
          </Section>
          <Section title="CLI & JSON-lines RPC">
            <div class="code-row">
              <code>dashcraft inspect &lt;file.pbip|pbix&gt; --json</code>
              <Button variant="secondary" size="sm" onclick={() => copyText('cli', 'dashcraft inspect <file.pbip> --json')}>
                {copiedKey === 'cli' ? 'Copied' : 'Copy'}
              </Button>
            </div>
          </Section>
        </Stack>
      {:else if topic === 'documentation'}
        <Stack gap="row">
          <Section title="DAX Engine (299+ functions)">
            <Text role="body" shade="muted">
              Full filter &amp; row context, CALCULATE context transition, time intelligence (TOTALYTD, SAMEPERIODLASTYEAR, DATEADD), calculation groups, and visual calculations (RUNNINGSUM, MOVINGAVERAGE, PREVIOUS, NEXT).
            </Text>
          </Section>
          <Section title="Power Query (M) &amp; TMDL">
            <Text role="body" shade="muted">
              Lossless TMDL round-trip (byte-identical on unchanged files), PBIR JSON preservation, and offline M evaluator with local CSV, Excel, JSON, XML, Parquet, and Folder connectors.
            </Text>
          </Section>
          <Section title="Keyboard Shortcuts">
            <Text role="caption" shade="muted">
              Ctrl/Cmd+O Open · Ctrl/Cmd+S Save · Ctrl/Cmd+Z Undo · Ctrl/Cmd+Y Redo · Ctrl/Cmd+F Find · Ctrl/Cmd+K Command Search
            </Text>
          </Section>
        </Stack>
      {:else if topic === 'guidedLearning'}
        <Stack gap="row">
          <Section title="1. Open or create a report">
            <Text role="body" shade="muted">
              Open a .pbip, .pbix, or .pbit file via File → Open or try the built-in Acme Outfitters sample from Help → Sample reports.
            </Text>
          </Section>
          <Section title="2. Explore the 5 views">
            <Text role="body" shade="muted">
              Use the left rail to switch between Report canvas, Table data grid, Model relationships diagram, DAX Query editor, and TMDL source view.
            </Text>
          </Section>
          <Section title="3. Author visuals, measures &amp; themes">
            <Text role="body" shade="muted">
              Add any of the 59 visuals from Insert, drag fields into Build visual wells, apply conditional formatting (fx), and customize CY26SU08 themes.
            </Text>
          </Section>
        </Stack>
      {:else if topic === 'support'}
        <Stack gap="row">
          <Section title="Session diagnostics">
            <Text role="body" shade="muted">
              Active document: {docName ?? 'None'} · Opt-in AI: {aiEnabled ? 'Enabled' : 'Off (offline)'}
            </Text>
            <div class="card-actions">
              <Button
                variant="secondary"
                size="sm"
                onclick={() => copyText('diag', `DashCraft Diagnostics\nDocument: ${docName ?? 'None'}\nAI enabled: ${aiEnabled}`)}
              >
                {copiedKey === 'diag' ? 'Copied diagnostics' : 'Copy diagnostics'}
              </Button>
            </div>
          </Section>
        </Stack>
      {:else if topic === 'submitIdea'}
        <Stack gap="row">
          <Text role="body">
            Share feature requests or improvements for DashCraft. Copy the template below and paste it into the issue tracker.
          </Text>
          <div class="code-row">
            <code>Feature: [short title] | Area: [Report / DAX / M / TMDL / UI] | Expected behavior: ...</code>
            <Button
              variant="secondary"
              size="sm"
              onclick={() => copyText('idea', 'Feature: \nArea: \nUse case: \nExpected behavior: ')}
            >
              {copiedKey === 'idea' ? 'Copied template' : 'Copy template'}
            </Button>
          </div>
        </Stack>
      {:else}
        <Stack gap="row">
          <Text role="body">
            {#if topic === 'trainingVideos'}
              Offline walkthroughs cover Getting Started, Star-Schema Modeling, DAX Measures, Report Authoring, and Performance Analyzer.
            {:else if topic === 'blog'}
              DashCraft release highlights: v0.1.0 (Data Explorer), v0.2.0 (Report Renderer), v0.3.0 (Command Registry, MCP/LSP, Opt-in AI, Full Authoring).
            {:else if topic === 'community'}
              Connect with BI authors and contributors, share PBIP templates, and discuss DAX/M/TMDL workflows.
            {:else if topic === 'developers'}
              DashCraft is built in Rust (L0–L6 layered crates) + Tauri 2 + Svelte 5 + Craft Design System. Run cargo xtask layers and cargo test to validate locally.
            {:else if topic === 'communityGalleries'}
              Explore community report patterns and open local samples in Help → Sample reports.
            {:else if topic === 'partnerShowcase'}
              DashCraft preserves PBIP, TMDL, and PBIR schemas for full interoperability with Power BI Desktop and partner solutions.
            {:else if topic === 'consultingServices'}
              Resources for semantic model architecture, DAX optimization, and Power BI Desktop migration workflows.
            {/if}
          </Text>
        </Stack>
      {/if}

      {#if externalLink}
        <div class="external-box">
          <Text role="caption" shade="muted">External reference (offline-safe — copy link to open in your browser):</Text>
          <div class="code-row">
            <code>{externalLink.url}</code>
            <Button variant="secondary" size="sm" onclick={() => copyText('url', externalLink.url)}>
              {copiedKey === 'url' ? 'Copied link' : 'Copy link'}
            </Button>
          </div>
        </div>
      {/if}
    </div>
  </div>

  {#snippet footer()}
    <DialogFooter>
      <Button variant="primary" onclick={onclose}>Close</Button>
    </DialogFooter>
  {/snippet}
</Dialog>

<style>
  .help-layout {
    display: grid;
    grid-template-columns: 24ch 1fr;
    gap: var(--dc-space-gap-section);
    min-height: var(--dc-const-consent-req-h);
    max-height: var(--dc-const-consent-body-h);
  }
  .help-nav {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
    border-right: var(--dc-stroke-thin) solid var(--dc-line-border);
    padding-right: var(--dc-space-pad-regular);
    overflow-y: auto;
  }
  .group-title {
    padding: var(--dc-space-pad-control) var(--dc-space-pad-control) var(--dc-space-gap-tight);
  }
  .nav-slot.active :global(button) {
    background: var(--dc-surface-sunken);
    font-weight: var(--dc-type-body-strong-weight);
  }
  .help-body {
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    gap: var(--dc-space-gap-section);
    overflow-y: auto;
    padding-right: var(--dc-space-gap-tight);
  }
  .loading {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-inline);
  }
  .cards {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-inline);
  }
  .card {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-inline);
    padding: var(--dc-space-pad-regular);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    background: var(--dc-surface-sunken);
  }
  .card-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--dc-space-gap-inline);
  }
  .card-actions {
    display: flex;
    gap: var(--dc-space-gap-inline);
  }
  .code-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--dc-space-gap-inline);
    padding: var(--dc-space-pad-control) var(--dc-space-pad-regular);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    background: var(--dc-surface-sunken);
  }
  .code-row code {
    font-family: var(--dc-type-mono-family);
    font-size: var(--dc-type-mono-size);
    overflow-x: auto;
  }
  .external-box {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
    padding-top: var(--dc-space-pad-regular);
    border-top: var(--dc-stroke-thin) solid var(--dc-line-border);
  }
</style>
