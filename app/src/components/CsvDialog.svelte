<script lang="ts">
  import { Button, Checkbox, Dialog, Notice, Select, Stack, Text, TextField } from '../lib/craft'
  import * as backend from '../lib/backend'
  import type { CsvLoad } from '../lib/backend'
  import { baseName } from '../lib/format'

  // "Load CSV manually…": stand-in data for a table whose source cannot be refreshed offline.
  let {
    table,
    reason,
    onclose,
    onloaded,
  }: {
    table: string
    /** Why the table needs it (the refresh error), if known. */
    reason?: string | null
    onclose: () => void
    onloaded: (result: CsvLoad) => void
  } = $props()

  const DELIMITERS = [
    { value: ',', label: 'Comma (,)' },
    { value: ';', label: 'Semicolon (;)' },
    { value: '\t', label: 'Tab' },
    { value: '|', label: 'Pipe (|)' },
    { value: 'other', label: 'Other…' },
  ]
  const ENCODINGS = [
    { value: '', label: 'Detect (BOM, UTF-8, else Windows-1252)' },
    { value: 'utf-8', label: 'UTF-8' },
    { value: 'windows-1252', label: 'Windows-1252' },
    { value: 'utf-16le', label: 'UTF-16 LE' },
  ]

  let path = $state('')
  let delimiter = $state(',')
  let otherDelimiter = $state('')
  let hasHeader = $state(true)
  let encoding = $state('')
  let loading = $state(false)
  let error = $state<string | null>(null)

  const effectiveDelimiter = $derived(delimiter === 'other' ? otherDelimiter : delimiter)

  async function choose() {
    try {
      const picked = await backend.pickFile(`CSV for ${table}`, [{ name: 'CSV / text', extensions: ['csv', 'tsv', 'txt'] }])
      if (picked) {
        path = picked
        if (picked.toLowerCase().endsWith('.tsv')) delimiter = '\t'
      }
    } catch (e) {
      error = `Open dialog failed: ${String(e)}`
    }
  }

  async function load() {
    loading = true
    error = null
    const result = await backend.loadCsv(table, path, { delimiter: effectiveDelimiter, hasHeader, encoding: encoding || null })
    loading = false
    if (result.ok) onloaded(result.value)
    else error = result.error
  }
</script>

<Dialog title={`Load CSV manually — ${table}`} width={520} {onclose}>
  <Stack gap="section">
    {#if reason}
      <Notice tone="warn">{reason}</Notice>
    {/if}
    <Text as="p" role="label" shade="muted">
      Columns are matched by name (the model's source column, then the column name, case-insensitive), or by position
      without a header. Values that do not fit the column type load as blank. Calculated columns and tables that depend on
      the table are recomputed. The file is only read.
    </Text>
    <div class="form">
      <Text role="label" shade="muted">File</Text>
      <div class="file">
        <span class="path" title={path}>
          <Text role="mono" truncate>{path ? baseName(path) : 'No file chosen'}</Text>
        </span>
        <Button icon="csv" onclick={choose} disabled={!backend.hasBackend}>Choose…</Button>
      </div>
      <Text as="label" role="label" shade="muted" forId="csv-delimiter">Delimiter</Text>
      <div class="row">
        <Select id="csv-delimiter" options={DELIMITERS} bind:value={delimiter} ariaLabel="Delimiter" />
        {#if delimiter === 'other'}
          <div class="other">
            <TextField
              bind:value={otherDelimiter}
              mono
              maxlength={1}
              ariaLabel="Delimiter character"
              placeholder="e.g. ^"
            />
          </div>
        {/if}
      </div>
      <Text role="label" shade="muted">Header</Text>
      <Checkbox bind:checked={hasHeader} label="First row holds column names" />
      <Text as="label" role="label" shade="muted" forId="csv-encoding">Encoding</Text>
      <Select id="csv-encoding" options={ENCODINGS} bind:value={encoding} ariaLabel="Encoding" />
    </div>
    {#if error}
      <Notice tone="bad">{error}</Notice>
    {/if}
  </Stack>
  {#snippet footer()}
    <Button onclick={onclose}>Cancel</Button>
    <Button variant="primary" onclick={load} disabled={!path || !effectiveDelimiter || loading} {loading}>
      {loading ? 'Loading…' : 'Load'}
    </Button>
  {/snippet}
</Dialog>

<style>
  .form {
    --dc-const-csv-label-col: 90px; /* const: largura da coluna de rótulos no diálogo CSV */
    display: grid;
    grid-template-columns: var(--dc-const-csv-label-col) minmax(0, 1fr);
    align-items: center;
    gap: var(--dc-space-gap-item) var(--dc-space-gap-section);
  }

  .file,
  .row {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-item);
    min-width: 0;
  }

  .path {
    flex: 1;
    min-width: 0;
    overflow: hidden;
  }

  .other {
    --dc-const-csv-other-w: 56px; /* const: largura do campo de delimitador customizado */
    width: var(--dc-const-csv-other-w);
  }
</style>
