<script lang="ts">
  import { Badge, Button, Dialog, Notice, Stack, Text, Tooltip, VisuallyHidden } from '../lib/craft'
  import type { DocumentDiff, FileChange, ObjectDiff } from '../lib/backend'
  import { plural } from '../lib/format'
  import { diffLines } from '../lib/lineDiff'

  // Compare (M8.2, M8.3): the document compared object by object (`doc.diff`: "before" is the other
  // side, "after" this window, unsaved edits included) with its files on disk or, from File >
  // Compare, another file or folder (`against`). With the disk after another program changed the
  // files, it also lists them: Reload takes the disk's version; Keep mine keeps this one (Save then
  // asks before overwriting the files).
  let {
    fileName,
    against = null,
    changes,
    diff,
    error,
    onreload,
    onkeep,
    onclose,
  }: {
    fileName: string
    /** The other file or folder's name; `null`: the document's own files on disk. */
    against?: string | null
    /** Files another program changed on disk (shown when not empty). */
    changes: FileChange[]
    /** `null` while the comparison runs. */
    diff: DocumentDiff | null
    error: string | null
    /** Reload from disk / Keep mine; `null` hides the button (no external change to resolve). */
    onreload: (() => void) | null
    onkeep: (() => void) | null
    onclose: () => void
  } = $props()

  const FILE_CHANGE = { added: 'Added', modified: 'Changed', removed: 'Deleted' } as const
  const CHANGE_TONE = { added: 'good', removed: 'bad', changed: 'warn', modified: 'warn' } as const
  // `added`: only in this window; `removed`: only on the other side.
  const other = $derived(against === null ? 'on disk' : `in ${against}`)
  const OTHER = $derived(against === null ? 'On disk' : `In ${against}`)
  const OBJECT_CHANGE = $derived({ added: 'Only here', removed: `Only ${other}`, changed: 'Different' } as const)
  const MAX_VALUE = 4000
  const legendId = $props.id()
  let announcement = $state('')

  const KIND_LABEL: Record<ObjectDiff['kind'], string> = {
    model: 'Model',
    database: 'Database',
    table: 'Table',
    column: 'Column',
    measure: 'Measure',
    partition: 'Partition',
    hierarchy: 'Hierarchy',
    calculationItem: 'Calculation item',
    relationship: 'Relationship',
    expression: 'Expression',
    queryGroup: 'Query group',
    role: 'Role',
    culture: 'Culture',
    perspective: 'Perspective',
    report: 'Report',
    reportMeasure: 'Report measure',
    page: 'Page',
    visual: 'Visual',
  }

  function show(value: unknown): string {
    if (value === undefined) return '—'
    const text = typeof value === 'string' ? value : JSON.stringify(value, null, 2)
    return text.length > MAX_VALUE ? `${text.slice(0, MAX_VALUE)}…` : text
  }

  function origin(o: ObjectDiff['before']): string {
    if (!o) return ''
    return o.line != null ? `${o.path}:${o.line}` : o.path
  }

  const summary = $derived(
    diff
      ? diff.identical
        ? `The model and reports are the same ${other} and here.`
        : [diff.changed > 0 ? `${diff.changed} different` : '', diff.removed > 0 ? `${diff.removed} only ${other}` : '', diff.added > 0 ? `${diff.added} only here` : '']
            .filter((s) => s)
            .join(', ')
      : '',
  )

  $effect(() => {
    const message = summary
    if (!message) return
    // Let the dialog take focus and the live region mount before announcing the result.
    const timer = setTimeout(() => (announcement = message), 500)
    return () => clearTimeout(timer)
  })
</script>

<Dialog title={against === null ? `Compare ${fileName} with the files on disk` : `Compare ${fileName} with ${against}`} width={820} {onclose}>
  <Stack gap="section">
    {#if changes.length > 0}
      <section aria-labelledby="compare-files">
        <Text as="h3" role="body-strong">
          <span id="compare-files">{plural(changes.length, 'file')} changed on disk by another program</span>
        </Text>
        <ul class="files">
          {#each changes as c (c.path)}
            <li>
              <Badge size="sm" tone={CHANGE_TONE[c.change]} variant="outline">{FILE_CHANGE[c.change]}</Badge>
              <code>{c.path}</code>
            </li>
          {/each}
        </ul>
      </section>
    {/if}
    <section aria-labelledby="compare-objects">
      <Text as="h3" role="body-strong"><span id="compare-objects">Objects</span></Text>
      <span role="status"><VisuallyHidden>{announcement}</VisuallyHidden></span>
      {#if error}
        <Notice tone="bad">The comparison failed: {error}</Notice>
      {:else if !diff}
        <Text as="p" role="body" shade="muted">Comparing…</Text>
      {:else}
        <Text as="p" role="body">{summary}</Text>
        {#if diff.objects.length > 0}
          {#if diff.objects.some((o) => o.snippet)}
            <p class="legend" id={legendId}>
              <span><code aria-hidden="true">-</code><VisuallyHidden>Minus.</VisuallyHidden> Only {other}</span>
              <span><code aria-hidden="true">+</code><VisuallyHidden>Plus.</VisuallyHidden> Only here</span>
            </p>
          {/if}
          <ul class="objects" aria-label="Objects that differ">
            {#each diff.objects as o, i (`${o.kind}:${o.path}:${i}`)}
              <li>
                <details open={diff.objects.length <= 5}>
                  <summary>
                    <Badge size="sm" tone={CHANGE_TONE[o.change]} variant="outline">{OBJECT_CHANGE[o.change]}</Badge>
                    <Text role="label" shade="muted">{KIND_LABEL[o.kind]}</Text>
                    <Text as="strong" role="body-strong">{o.path}</Text>
                  </summary>
                  {#if o.before || o.after}
                    <p class="origins">
                      {#if o.before}{OTHER}: <code>{origin(o.before)}</code>{/if}
                      {#if o.before && o.after}; {/if}
                      {#if o.after}Here: <code>{origin(o.after)}</code>{/if}
                    </p>
                  {/if}
                  {#if o.snippet}
                    {@const lines = diffLines(o.snippet.before ?? '', o.snippet.after ?? '')}
                    <div
                      class="snippet"
                      role="textbox"
                      aria-readonly="true"
                      aria-multiline="true"
                      aria-label={`${o.snippet.language === 'tmdl' ? 'TMDL' : 'JSON'} of ${o.path}`}
                      aria-describedby={legendId}
                      tabindex="0"
                    >
                      {#each lines as l, k (k)}
                        <div class="line {l.kind}">
                          <span class="mark">{l.kind === 'removed' ? '-' : l.kind === 'added' ? '+' : ' '}</span>{l.text}
                        </div>
                      {/each}
                    </div>
                  {/if}
                  {#if o.properties.length > 0}
                    <table>
                      <thead>
                        <tr><th scope="col">Property</th><th scope="col">{OTHER}</th><th scope="col">Here</th></tr>
                      </thead>
                      <tbody>
                        {#each o.properties as p (p.name)}
                          <tr>
                            <th scope="row">{p.name}</th>
                            <td><pre>{show(p.before)}</pre></td>
                            <td><pre>{show(p.after)}</pre></td>
                          </tr>
                        {/each}
                      </tbody>
                    </table>
                  {/if}
                </details>
              </li>
            {/each}
          </ul>
        {/if}
      {/if}
    </section>
  </Stack>
  {#snippet footer()}
    {#if onreload}
      <Tooltip text="Reread the files on disk; your unsaved edits are discarded">
        <Button variant="primary" onclick={onreload}>Reload from disk</Button>
      </Tooltip>
    {/if}
    {#if onkeep}
      <Tooltip text="Keep this version; Save asks before overwriting the files on disk">
        <Button onclick={onkeep}>Keep mine</Button>
      </Tooltip>
    {/if}
    <Button variant={onreload ? 'secondary' : 'primary'} onclick={onclose}>Close</Button>
  {/snippet}
</Dialog>

<style>
  section {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-stack);
  }

  .legend {
    display: flex;
    align-items: baseline;
    flex-wrap: wrap;
    column-gap: var(--dc-space-gap-section);
    margin: 0;
    color: var(--dc-text-muted);
    font-family: var(--dc-type-label-family);
    font-size: var(--dc-type-label-size);
    line-height: var(--dc-type-label-line);
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .files {
    --dc-const-compare-files-h: 120px; /* const: altura máxima da lista de arquivos alterados */
    max-height: var(--dc-const-compare-files-h);
    overflow: auto;
    font-family: var(--dc-type-label-family);
    font-size: var(--dc-type-label-size);
    line-height: var(--dc-type-label-line);
  }

  .files li + li {
    margin-top: var(--dc-space-gap-tight);
  }

  .objects {
    --dc-const-compare-objects-h: 420px; /* const: altura máxima da árvore de diferenças */
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-stack);
    max-height: var(--dc-const-compare-objects-h);
    overflow: auto;
  }

  .objects li {
    padding: var(--dc-space-pad-control) var(--dc-space-pad-regular);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-surface);
  }

  summary {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-item);
    cursor: pointer;
  }

  .origins {
    margin: var(--dc-space-gap-stack) 0 0;
    color: var(--dc-text-muted);
    font-family: var(--dc-type-label-family);
    font-size: var(--dc-type-label-size);
    line-height: var(--dc-type-label-line);
  }

  table {
    --dc-const-compare-prop-col: 140px; /* const: largura da coluna de propriedade no diff */
    width: 100%;
    margin-top: var(--dc-space-gap-stack);
    border-collapse: collapse;
    table-layout: fixed;
    font-family: var(--dc-type-label-family);
    font-size: var(--dc-type-label-size);
    line-height: var(--dc-type-label-line);
  }

  th,
  td {
    padding: var(--dc-space-gap-tight) var(--dc-space-pad-control);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    text-align: left;
    vertical-align: top;
  }

  thead th:first-child,
  tbody th {
    width: var(--dc-const-compare-prop-col);
  }

  pre {
    --dc-const-compare-pre-h: 160px; /* const: altura máxima de célula de propriedade */
    max-height: var(--dc-const-compare-pre-h);
    margin: 0;
    overflow: auto;
    font-family: var(--dc-type-mono-family);
    font-size: var(--dc-type-mono-size);
    line-height: var(--dc-type-mono-line);
    white-space: pre-wrap;
    word-break: break-word;
  }

  .snippet {
    --dc-const-compare-snippet-h: 240px; /* const: altura máxima do trecho de código no diff */
    max-height: var(--dc-const-compare-snippet-h);
    margin-top: var(--dc-space-gap-stack);
    padding: var(--dc-space-gap-inline) 0;
    overflow: auto;
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    background-color: var(--dc-surface-sunken);
    font-family: var(--dc-type-mono-family);
    font-size: var(--dc-type-mono-size);
    line-height: var(--dc-type-mono-line);
    tab-size: 4;
  }

  .line {
    padding: 0 var(--dc-space-pad-control);
    white-space: pre;
  }

  .mark {
    display: inline-block;
    width: 1.5ch;
    color: var(--dc-text-muted);
  }

  .line.removed {
    background-color: var(--dc-status-bad-bg);
  }

  .line.added {
    background-color: var(--dc-status-good-bg);
  }
</style>
