<script lang="ts">
  import {
    Button,
    Checkbox,
    Dialog,
    DialogFooter,
    FieldRow,
    Notice,
    NumberField,
    Radio,
    RadioGroup,
    Select,
    Stack,
    TextField,
  } from '../../lib/craft'
  import type { ModelTreeDto } from '../../lib/bindings'
  import { ops } from '../../lib/ops'

  let {
    docId,
    tree,
    hasReport = false,
    onclose,
    oncreated,
  }: {
    docId: string
    tree: ModelTreeDto
    hasReport?: boolean
    onclose: () => void
    oncreated: () => Promise<void>
  } = $props()

  let mode = $state<'numeric' | 'fields'>('numeric')
  let name = $state('Parameter')
  let dataType = $state<'int64' | 'double' | 'decimal'>('int64')
  let minVal = $state(0)
  let maxVal = $state(20)
  let increment = $state(1)
  let defaultVal = $state(0)
  let addSlicer = $state(true)

  const allFields = $derived.by(() => {
    const out: Array<{ key: string; table: string; field: string; label: string }> = []
    for (const t of tree.tables) {
      if (t.kind === 'calculationGroup') continue
      for (const c of t.columns) {
        if (c.kind === 'rowNumber') continue
        out.push({ key: `${t.name}::${c.name}`, table: t.name, field: c.name, label: `${t.name}[${c.name}]` })
      }
      for (const m of t.measures) {
        out.push({ key: `${t.name}::${m.name}`, table: t.name, field: m.name, label: `${t.name}[${m.name}]` })
      }
    }
    return out
  })

  let selectedKeys = $state<string[]>([])
  let saving = $state(false)
  let error = $state<string | null>(null)

  function toggleField(key: string) {
    if (selectedKeys.includes(key)) {
      selectedKeys = selectedKeys.filter((k) => k !== key)
    } else {
      selectedKeys = [...selectedKeys, key]
    }
  }

  async function submit() {
    const trimmed = name.trim()
    if (!trimmed) {
      error = 'Parameter name is required.'
      return
    }
    saving = true
    error = null
    try {
      if (mode === 'numeric') {
        const res = await ops.modelParameterCreateNumericRange({
          docId,
          name: trimmed,
          dataType,
          min: Number(minVal),
          max: Number(maxVal),
          increment: Number(increment),
          defaultValue: Number(defaultVal),
          addSlicer: hasReport && addSlicer,
        })
        if (!res.ok) {
          error = res.error
          return
        }
      } else {
        const fields = selectedKeys
          .map((k) => allFields.find((f) => f.key === k))
          .filter((f): f is NonNullable<typeof f> => Boolean(f))
          .map((f) => ({ table: f.table, field: f.field, label: f.field }))
        if (fields.length === 0) {
          error = 'Select at least one column or measure.'
          return
        }
        const res = await ops.modelParameterCreateFields({
          docId,
          name: trimmed,
          fields,
          addSlicer: hasReport && addSlicer,
        })
        if (!res.ok) {
          error = res.error
          return
        }
      }
      await oncreated()
      onclose()
    } finally {
      saving = false
    }
  }
</script>

<Dialog title="New parameter" width={480} {onclose}>
  <Stack gap="item">
    {#if error}
      <Notice tone="bad">{error}</Notice>
    {/if}

    <FieldRow label="What will the parameter adjust?">
      <RadioGroup bind:value={mode} orientation="horizontal" ariaLabel="Parameter type">
        <Radio value="numeric" label="Numeric range" />
        <Radio value="fields" label="Fields" />
      </RadioGroup>
    </FieldRow>

    <FieldRow label="Name">
      <TextField bind:value={name} ariaLabel="Parameter name" />
    </FieldRow>

    {#if mode === 'numeric'}
      <FieldRow label="Data type">
        <Select
          ariaLabel="Parameter data type"
          value={dataType}
          options={[
            { value: 'int64', label: 'Whole number' },
            { value: 'decimal', label: 'Decimal number' },
            { value: 'double', label: 'Fixed decimal number' },
          ]}
          onchange={(v) => (dataType = v === 'double' ? 'double' : v === 'decimal' ? 'decimal' : 'int64')}
        />
      </FieldRow>
      <div class="num-grid">
        <FieldRow label="Minimum">
          <NumberField bind:value={minVal} ariaLabel="Minimum" />
        </FieldRow>
        <FieldRow label="Maximum">
          <NumberField bind:value={maxVal} ariaLabel="Maximum" />
        </FieldRow>
        <FieldRow label="Increment">
          <NumberField bind:value={increment} ariaLabel="Increment" />
        </FieldRow>
        <FieldRow label="Default">
          <NumberField bind:value={defaultVal} ariaLabel="Default value" />
        </FieldRow>
      </div>
    {:else}
      <FieldRow label="Fields (columns and measures)">
        <div class="fields-box" role="group" aria-label="Parameter fields">
          {#each allFields as f (f.key)}
            <Checkbox
              checked={selectedKeys.includes(f.key)}
              label={f.label}
              onchange={() => toggleField(f.key)}
            />
          {/each}
        </div>
      </FieldRow>
    {/if}

    {#if hasReport}
      <Checkbox bind:checked={addSlicer} label="Add slicer to this page" />
    {/if}
  </Stack>

  {#snippet footer()}
    <DialogFooter>
      <Button variant="secondary" disabled={saving} onclick={onclose}>Cancel</Button>
      <Button variant="primary" disabled={saving} onclick={submit}>{saving ? 'Creating…' : 'Create'}</Button>
    </DialogFooter>
  {/snippet}
</Dialog>

<style>
  .num-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--dc-space-gap-stack);
  }
  .fields-box {
    --dc-const-param-fields-h: 200px; /* const: altura máxima da lista de campos */
    max-height: var(--dc-const-param-fields-h);
    overflow-y: auto;
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    padding: var(--dc-space-pad-regular);
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
  }
</style>
