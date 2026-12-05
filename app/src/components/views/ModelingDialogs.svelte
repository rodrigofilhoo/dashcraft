<script lang="ts">
  import {
    Button,
    Dialog,
    DialogFooter,
    FieldRow,
    Notice,
    NumberField,
    Radio,
    RadioGroup,
    Select,
    Stack,
    Text,
    TextField,
  } from '../../lib/craft'
  import type { ColumnDto, TableDto } from '../../lib/bindings'
  import type { DataGroupSpecParam } from '../../lib/ops'

  export type ModelingDialogRequest =
    | { kind: 'dateTable'; table: TableDto; focusCalendarOptions?: boolean }
    | { kind: 'dataGroup'; table: TableDto; column: ColumnDto; edit: boolean }

  let {
    request,
    onclose,
    onapplyDateTable,
    onapplyDataGroup,
  }: {
    request: ModelingDialogRequest
    onclose: () => void
    onapplyDateTable: (
      table: TableDto,
      dateColumn: string | null,
      calendarOptions: { calendarType: string | null; startMonth: number | null },
    ) => Promise<string | null>
    onapplyDataGroup: (
      table: TableDto,
      column: ColumnDto,
      edit: boolean,
      name: string | null,
      spec: DataGroupSpecParam,
    ) => Promise<string | null>
  } = $props()

  // Date table state
  const dateColumns = $derived(
    request.kind === 'dateTable'
      ? request.table.columns.filter((c) => c.dataType === 'dateTime')
      : [],
  )
  let selectedDateColumn = $state('')
  let calendarType = $state('Gregorian')
  let startMonth = $state(1)

  // Data group state
  let groupKind = $state<'bins' | 'list'>('bins')
  let groupName = $state('')
  let binSize = $state(10)
  let bucketName = $state('Group 1')
  let bucketValues = $state('')
  let otherLabel = $state('Other')

  let saving = $state(false)
  let error = $state<string | null>(null)

  $effect(() => {
    error = null
    if (request.kind === 'dateTable') {
      const currentKey = request.table.columns.find((c) => c.isKey && c.dataType === 'dateTime')
      selectedDateColumn = currentKey?.name ?? dateColumns[0]?.name ?? ''
      calendarType = 'Gregorian'
      startMonth = 1
    } else {
      const numeric = ['int64', 'double', 'decimal'].includes(request.column.dataType)
      groupKind = numeric ? 'bins' : 'list'
      groupName = request.edit ? request.column.name : ''
      binSize = 10
      bucketName = 'Group 1'
      bucketValues = ''
      otherLabel = 'Other'
    }
  })

  async function submitDateTable() {
    if (request.kind !== 'dateTable') return
    saving = true
    error = null
    const err = await onapplyDateTable(
      request.table,
      selectedDateColumn.trim() ? selectedDateColumn : null,
      { calendarType: calendarType || null, startMonth },
    )
    saving = false
    if (err) error = err
    else onclose()
  }

  async function submitDataGroup() {
    if (request.kind !== 'dataGroup') return
    saving = true
    error = null
    const spec: DataGroupSpecParam =
      groupKind === 'bins'
        ? { kind: 'bins', binSize: Math.max(0.0001, Number(binSize) || 10) }
        : {
            kind: 'list',
            groups: [
              {
                name: bucketName.trim() || 'Group 1',
                values: bucketValues
                  .split(',')
                  .map((v) => v.trim())
                  .filter(Boolean),
              },
            ],
            otherLabel: otherLabel.trim() || null,
          }
    const err = await onapplyDataGroup(
      request.table,
      request.column,
      request.edit,
      groupName.trim() || null,
      spec,
    )
    saving = false
    if (err) error = err
    else onclose()
  }
</script>

{#if request.kind === 'dateTable'}
  <Dialog
    title={request.focusCalendarOptions
      ? `Calendar options — ${request.table.name}`
      : `Mark as date table — ${request.table.name}`}
    width={460}
    {onclose}
  >
    <Stack gap="item">
      <Text as="p" role="label" shade="muted">
        Select a DateTime column as the table’s date key and configure calendar options.
      </Text>
      {#if error}
        <Notice tone="bad">{error}</Notice>
      {/if}
      <FieldRow label="Date column">
        <Select
          value={selectedDateColumn}
          options={[
            { value: '', label: 'None (unmark date table)' },
            ...dateColumns.map((c) => ({ value: c.name, label: c.name })),
          ]}
          onchange={(v) => (selectedDateColumn = v)}
          ariaLabel="Date column"
        />
      </FieldRow>
      <FieldRow label="Calendar type">
        <Select
          value={calendarType}
          options={[
            { value: 'Gregorian', label: 'Gregorian' },
            { value: 'Fiscal', label: 'Fiscal' },
            { value: 'Custom', label: 'Custom' },
          ]}
          onchange={(v) => (calendarType = v)}
          ariaLabel="Calendar type"
        />
      </FieldRow>
      <FieldRow label="Start month">
        <NumberField
          bind:value={startMonth}
          min={1}
          max={12}
          step={1}
          ariaLabel="Start month"
        />
      </FieldRow>
    </Stack>
    {#snippet footer()}
      <DialogFooter>
        <Button variant="secondary" onclick={onclose}>Cancel</Button>
        <Button variant="primary" disabled={saving} onclick={() => void submitDateTable()}>
          {saving ? 'Applying…' : 'OK'}
        </Button>
      </DialogFooter>
    {/snippet}
  </Dialog>
{:else}
  <Dialog
    title={request.edit
      ? `Edit data group — ${request.column.name}`
      : `New data group — ${request.table.name}[${request.column.name}]`}
    width={480}
    {onclose}
  >
    <Stack gap="item">
      {#if error}
        <Notice tone="bad">{error}</Notice>
      {/if}
      <FieldRow label="Name">
        <TextField
          bind:value={groupName}
          placeholder={`${request.column.name} (${groupKind})`}
          ariaLabel="Group name"
        />
      </FieldRow>
      <FieldRow label="Group type">
        <RadioGroup bind:value={groupKind} orientation="horizontal" ariaLabel="Group type">
          <Radio value="bins" label="Bin" />
          <Radio value="list" label="List" />
        </RadioGroup>
      </FieldRow>
      {#if groupKind === 'bins'}
        <FieldRow label="Size of bins">
          <NumberField bind:value={binSize} min={0.0001} step={1} ariaLabel="Size of bins" />
        </FieldRow>
      {:else}
        <FieldRow label="Group name">
          <TextField bind:value={bucketName} ariaLabel="Bucket name" />
        </FieldRow>
        <FieldRow label="Values (comma-separated)">
          <TextField
            bind:value={bucketValues}
            placeholder="e.g. East, West"
            ariaLabel="Bucket values"
          />
        </FieldRow>
        <FieldRow label="Other group">
          <TextField bind:value={otherLabel} placeholder="Other" ariaLabel="Other group label" />
        </FieldRow>
      {/if}
    </Stack>
    {#snippet footer()}
      <DialogFooter>
        <Button variant="secondary" onclick={onclose}>Cancel</Button>
        <Button variant="primary" disabled={saving} onclick={() => void submitDataGroup()}>
          {saving ? 'Applying…' : 'OK'}
        </Button>
      </DialogFooter>
    {/snippet}
  </Dialog>
{/if}
