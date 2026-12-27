<script lang="ts">
  import { Button, Dialog, Select, Text, TextField } from '../../lib/craft'
  import type { TableDto, VisualDto } from '../../lib/bindings'

  export interface SparklineItem {
    name: string
    yField: string
    xField: string
    chartType: 'line' | 'column'
    color?: string | null
  }

  let {
    open = $bindable(false),
    visual = null,
    tables = [],
    sparklines = [],
    onsave,
  }: {
    open?: boolean
    visual?: VisualDto | null
    tables?: TableDto[]
    sparklines?: SparklineItem[]
    onsave?: (visualName: string, sparklines: SparklineItem[]) => void
  } = $props()

  const yOptions = $derived.by(() => {
    const out: Array<{ value: string; label: string }> = []
    for (const t of tables) {
      for (const m of t.measures) {
        out.push({ value: `${t.name}.${m.name}`, label: `${t.name} · ${m.name} (measure)` })
      }
      for (const c of t.columns) {
        if (!c.hidden) {
          out.push({ value: `${t.name}.${c.name}`, label: `${t.name} · ${c.name}` })
        }
      }
    }
    return out
  })

  const xOptions = $derived.by(() => {
    const out: Array<{ value: string; label: string }> = []
    for (const t of tables) {
      for (const c of t.columns) {
        if (!c.hidden) {
          out.push({ value: `${t.name}.${c.name}`, label: `${t.name} · ${c.name}` })
        }
      }
    }
    return out
  })

  let name = $state('Sparkline')
  let yField = $state('')
  let xField = $state('')
  let chartType = $state<'line' | 'column'>('line')
  // design: allow(raw-colour/literal, cor padrão de série de dados do Power BI CY26SU08)
  let color = $state('#118DFF')
  let items = $state<SparklineItem[]>([])

  $effect(() => {
    if (!open) return
    items = sparklines.map((s) => ({ ...s }))
    yField = yOptions[0]?.value ?? ''
    xField = xOptions[0]?.value ?? ''
    name = `Sparkline ${sparklines.length + 1}`
  })

  function addItem() {
    if (!visual || !name.trim() || !yField || !xField) return
    const next: SparklineItem[] = [
      ...items,
      { name: name.trim(), yField, xField, chartType, color },
    ]
    items = next
    onsave?.(visual.name, next)
    open = false
  }

  function removeAt(idx: number) {
    if (!visual) return
    const next = items.filter((_, i) => i !== idx)
    items = next
    onsave?.(visual.name, next)
  }
</script>

{#if open}
<Dialog onclose={() => (open = false)} title="Add sparkline" width={480}>
  <div class="spark-form">
    <Text role="label" shade="muted">
      Add a mini line or column chart inside each row of the selected table or matrix.
    </Text>

    <label class="field">
      <Text role="label">Column title</Text>
      <TextField
        ariaLabel="Sparkline column title"
        size="sm"
        value={name}
        oninput={(e) => (name = e.currentTarget.value)}
      />
    </label>

    <label class="field">
      <Text role="label">Y-axis (value / measure)</Text>
      <Select
        ariaLabel="Y-axis field"
        size="sm"
        options={yOptions}
        value={yField}
        onchange={(v) => (yField = v)}
      />
    </label>

    <label class="field">
      <Text role="label">X-axis (category / date)</Text>
      <Select
        ariaLabel="X-axis field"
        size="sm"
        options={xOptions}
        value={xField}
        onchange={(v) => (xField = v)}
      />
    </label>

    <div class="row">
      <label class="field">
        <Text role="label">Chart type</Text>
        <Select
          ariaLabel="Sparkline chart type"
          size="sm"
          options={[
            { value: 'line', label: 'Line' },
            { value: 'column', label: 'Column' },
          ]}
          value={chartType}
          onchange={(v) => (chartType = v === 'column' ? 'column' : 'line')}
        />
      </label>

      <label class="field">
        <Text role="label">Color</Text>
        <!-- design: allow(primitive/bypass, seletor nativo de cor HTML5 input type=color) -->
        <input class="color-input" type="color" bind:value={color} aria-label="Sparkline color" />
      </label>
    </div>

    {#if items.length > 0}
      <div class="existing">
        <Text role="label" shade="muted">Existing sparklines</Text>
        {#each items as item, i (`${item.name}-${i}`)}
          <div class="existing-row">
            <Text role="body">{item.name} ({item.chartType}: {item.yField} by {item.xField})</Text>
            <Button size="sm" variant="subtle" onclick={() => removeAt(i)}>Remove</Button>
          </div>
        {/each}
      </div>
    {/if}
  </div>

  {#snippet footer()}
    <Button variant="secondary" onclick={() => (open = false)}>Cancel</Button>
    <Button
      variant="primary"
      disabled={!visual || !name.trim() || !yField || !xField}
      onclick={addItem}
    >
      Create
    </Button>
  {/snippet}
</Dialog>
{/if}

<style>
  .spark-form {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-stack);
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
  }
  .row {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: var(--dc-space-gap-stack);
    align-items: end;
  }
  .color-input {
    width: var(--dc-size-control-md);
    height: var(--dc-size-control-sm);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-sm);
    background: var(--dc-surface-sunken);
    cursor: pointer;
  }
  .existing {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
    padding-top: var(--dc-space-pad-control);
    border-top: var(--dc-stroke-thin) solid var(--dc-line-border);
  }
  .existing-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--dc-space-gap-inline);
  }
</style>
