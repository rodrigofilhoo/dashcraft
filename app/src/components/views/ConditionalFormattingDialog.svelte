<script lang="ts">
  import { Button, Checkbox, Dialog, NumberField, Select, Text, TextField, type SelectOption } from '../../lib/craft'
  import type { TableDto } from '../../lib/bindings'

  export type CfMode = 'gradient' | 'rules' | 'fieldValue' | 'dataBars'

  export interface CfTarget {
    container: boolean
    card: string
    cardLabel: string
    property: string
    propertyLabel: string
    kind: string
    selectorMetadata?: string | null
    currentRawValue?: unknown
  }

  export interface CfApplyPayload {
    mode: CfMode
    table?: string
    field?: string
    isMeasure: boolean
    min?: { color: string; value?: number }
    mid?: { color: string; value?: number }
    max?: { color: string; value?: number }
    nullStrategy?: string
    nullColor?: string
    cases?: Array<{ operator: string; value: unknown; color?: string; icon?: string }>
    defaultValue?: string
    positiveColor?: string
    negativeColor?: string
    axisColor?: string
    reverseDirection?: boolean
    hideText?: boolean
    minValue?: number
    maxValue?: number
  }

  const H = '#'
  const DEFAULT_MIN = `${H}F8696B`
  const DEFAULT_MID = `${H}FFEB84`
  const DEFAULT_MAX = `${H}63BE7B`
  const DEFAULT_NEUTRAL = `${H}605E5C`
  const DEFAULT_MUTED = `${H}CCCCCC`
  const DEFAULT_ACCENT = `${H}118DFF`

  let {
    open = $bindable(false),
    target = null,
    tables = [],
    themeColors = [DEFAULT_MIN, DEFAULT_MID, DEFAULT_MAX],
    onapply,
    onclear,
  }: {
    open?: boolean
    target?: CfTarget | null
    tables?: TableDto[]
    themeColors?: string[]
    onapply?: (target: CfTarget, payload: CfApplyPayload) => void
    onclear?: (target: CfTarget) => void
  } = $props()

  const isIconTarget = $derived(target?.property === 'icon' || target?.kind === 'icon')
  const isDataBarsTarget = $derived(target?.property === 'dataBars' || target?.kind === 'dataBars')

  let mode = $state<CfMode>('gradient')
  let selectedFieldKey = $state('')
  let divergent = $state(false)
  let minColor = $state(DEFAULT_MIN)
  let midColor = $state(DEFAULT_MID)
  let maxColor = $state(DEFAULT_MAX)
  let minVal = $state<string>('')
  let midVal = $state<string>('')
  let maxVal = $state<string>('')
  let nullStrategy = $state<'asZero' | 'noColor' | 'specificColor'>('asZero')
  let nullColor = $state(DEFAULT_MUTED)

  let ruleCases = $state<Array<{ operator: string; value: string; output: string }>>([
    { operator: '>=', value: '0', output: DEFAULT_MAX },
    { operator: '<', value: '0', output: DEFAULT_MIN },
  ])
  let invertRuleColors = $state(false)
  let defaultValue = $state('')

  let posColor = $state(DEFAULT_MAX)
  let negColor = $state(DEFAULT_MIN)
  let axisColor = $state(DEFAULT_NEUTRAL)
  let reverseDir = $state(false)
  let hideText = $state(false)
  let barMin = $state<string>('')
  let barMax = $state<string>('')

  const fieldOptions = $derived.by((): SelectOption[] => {
    const out: SelectOption[] = []
    for (const t of tables) {
      for (const m of t.measures) {
        out.push({ value: `M:${t.name}:${m.name}`, label: `${t.name}[${m.name}] (Measure)` })
      }
      for (const c of t.columns) {
        out.push({ value: `C:${t.name}:${c.name}`, label: `${t.name}[${c.name}]` })
      }
    }
    return out
  })

  const availableModes = $derived.by((): SelectOption[] => {
    if (isDataBarsTarget) return [{ value: 'dataBars', label: 'Data bars' }]
    if (isIconTarget) {
      return [
        { value: 'rules', label: 'Rules' },
        { value: 'fieldValue', label: 'Field value' },
      ]
    }
    return [
      { value: 'gradient', label: 'Gradient' },
      { value: 'rules', label: 'Rules' },
      { value: 'fieldValue', label: 'Field value' },
    ]
  })

  const opOptions: SelectOption[] = [
    { value: '>=', label: '>=' },
    { value: '>', label: '>' },
    { value: '<=', label: '<=' },
    { value: '<', label: '<' },
    { value: '=', label: '=' },
  ]

  const nullOptions: SelectOption[] = [
    { value: 'asZero', label: 'As zero' },
    { value: 'noColor', label: 'Specific: Do not color' },
    { value: 'specificColor', label: 'Specific color' },
  ]

  // Auto-detect current conditional formatting mode when opening
  $effect(() => {
    if (!open || !target) return
    minColor = themeColors[0] ?? DEFAULT_MIN
    midColor = themeColors[1] ?? DEFAULT_MID
    maxColor = themeColors[2] ?? DEFAULT_MAX
    if (!selectedFieldKey && fieldOptions.length > 0) {
      selectedFieldKey = fieldOptions[0].value
    }
    const raw = target.currentRawValue as Record<string, unknown> | undefined
    if (isDataBarsTarget || (raw && ('positiveColor' in raw || 'negativeColor' in raw))) {
      mode = 'dataBars'
      return
    }
    const expr =
      (raw?.solid as { color?: { expr?: Record<string, unknown> } } | undefined)?.color?.expr ??
      (raw?.value as { expr?: Record<string, unknown> } | undefined)?.expr
    if (expr && 'FillRule' in expr) {
      mode = 'gradient'
      const fr = (expr.FillRule as { FillRule?: Record<string, unknown> })?.FillRule
      divergent = Boolean(fr && 'linearGradient3' in fr)
    } else if (expr && 'Conditional' in expr) {
      mode = 'rules'
    } else if (expr && ('Measure' in expr || 'Column' in expr)) {
      mode = 'fieldValue'
    } else {
      mode = isIconTarget ? 'rules' : 'gradient'
    }
  })

  function parseField(): { table: string; field: string; isMeasure: boolean } | null {
    const parts = selectedFieldKey.split(':')
    if (parts.length < 3) return null
    return {
      isMeasure: parts[0] === 'M',
      table: parts[1],
      field: parts.slice(2).join(':'),
    }
  }

  function optNum(s: string): number | undefined {
    const t = s.trim()
    if (!t) return undefined
    const n = Number(t)
    return Number.isFinite(n) ? n : undefined
  }

  function submit(e: SubmitEvent) {
    e.preventDefault()
    if (!target) return
    const f = parseField()
    if (mode === 'dataBars') {
      onapply?.(target, {
        mode: 'dataBars',
        isMeasure: false,
        positiveColor: posColor,
        negativeColor: negColor,
        axisColor,
        reverseDirection: reverseDir,
        hideText,
        minValue: optNum(barMin),
        maxValue: optNum(barMax),
      })
      open = false
      return
    }
    if (!f) return
    if (mode === 'gradient') {
      onapply?.(target, {
        mode: 'gradient',
        table: f.table,
        field: f.field,
        isMeasure: f.isMeasure,
        min: { color: minColor, value: optNum(minVal) },
        mid: divergent ? { color: midColor, value: optNum(midVal) } : undefined,
        max: { color: maxColor, value: optNum(maxVal) },
        nullStrategy,
        nullColor: nullStrategy === 'specificColor' ? nullColor : undefined,
      })
    } else if (mode === 'rules') {
      const ordered = invertRuleColors ? [...ruleCases].reverse() : ruleCases
      onapply?.(target, {
        mode: 'rules',
        table: f.table,
        field: f.field,
        isMeasure: f.isMeasure,
        cases: ordered.map((c) => {
          const num = Number(c.value)
          const parsedVal = c.value.trim() !== '' && Number.isFinite(num) ? num : c.value
          return isIconTarget
            ? { operator: c.operator, value: parsedVal, icon: c.output }
            : { operator: c.operator, value: parsedVal, color: c.output }
        }),
        defaultValue: defaultValue.trim() || undefined,
      })
    } else {
      onapply?.(target, {
        mode: 'fieldValue',
        table: f.table,
        field: f.field,
        isMeasure: f.isMeasure,
      })
    }
    open = false
  }
</script>

{#if open}
<Dialog
  title={target ? `Conditional formatting — ${target.cardLabel}: ${target.propertyLabel}` : 'Conditional formatting'}
  onclose={() => (open = false)}
>
  <form class="cf-form" onsubmit={submit}>
    <div class="row">
      <Text role="label" shade="muted">Format style</Text>
      <Select ariaLabel="Format style" options={availableModes} bind:value={mode} />
    </div>

    {#if mode !== 'dataBars'}
      <div class="row">
        <Text role="label" shade="muted">What field should we base this on?</Text>
        <Select ariaLabel="What field should we base this on?" options={fieldOptions} bind:value={selectedFieldKey} />
      </div>
    {/if}

    {#if mode === 'gradient'}
      <div class="row">
        <Text role="label" shade="muted">How should we format empty values?</Text>
        <Select ariaLabel="How should we format empty values?" options={nullOptions} bind:value={nullStrategy} />
        {#if nullStrategy === 'specificColor'}
          <TextField ariaLabel="Empty value color" placeholder="#CCCCCC" bind:value={nullColor} />
        {/if}
      </div>
      <div class="stops">
        <div class="stop-col">
          <Text role="label" shade="muted">Minimum</Text>
          <TextField ariaLabel="Minimum color" placeholder="#F8696B" bind:value={minColor} />
          <NumberField ariaLabel="Minimum custom value" placeholder="Custom value" bind:value={minVal} />
        </div>
        {#if divergent}
          <div class="stop-col">
            <Text role="label" shade="muted">Center</Text>
            <TextField ariaLabel="Center color" placeholder="#FFEB84" bind:value={midColor} />
            <NumberField ariaLabel="Center custom value" placeholder="Custom value" bind:value={midVal} />
          </div>
        {/if}
        <div class="stop-col">
          <Text role="label" shade="muted">Maximum</Text>
          <TextField ariaLabel="Maximum color" placeholder="#63BE7B" bind:value={maxColor} />
          <NumberField ariaLabel="Maximum custom value" placeholder="Custom value" bind:value={maxVal} />
        </div>
      </div>
      <Checkbox label="Add a middle color (divergent)" bind:checked={divergent} />
    {:else if mode === 'rules'}
      <div class="rules-list">
        {#each ruleCases as rc, idx (idx)}
          <div class="rule-row">
            <Select ariaLabel="Operator" options={opOptions} bind:value={rc.operator} />
            <TextField ariaLabel="Rule value" placeholder="Value" bind:value={rc.value} />
            <TextField ariaLabel={isIconTarget ? 'Icon' : 'Color'} placeholder={isIconTarget ? 'Icon' : '#118DFF'} bind:value={rc.output} />
            <Button
              variant="subtle"
              size="sm"
              onclick={() => {
                ruleCases = ruleCases.filter((_, i) => i !== idx)
              }}
              disabled={ruleCases.length <= 1}
            >
              Remove
            </Button>
          </div>
        {/each}
      </div>
      <div class="rule-tools">
        <Button
          variant="secondary"
          size="sm"
          onclick={() => {
            ruleCases = [...ruleCases, { operator: '>=', value: '0', output: isIconTarget ? 'Check' : DEFAULT_ACCENT }]
          }}
        >
          + New rule
        </Button>
        {#if !isIconTarget}
          <Checkbox label="Invert rule order" bind:checked={invertRuleColors} />
        {/if}
      </div>
      <TextField ariaLabel="Default (optional)" bind:value={defaultValue} placeholder={isIconTarget ? 'Default icon name' : 'Default color'} />
    {:else if mode === 'fieldValue'}
      <Text role="label" shade="muted">
        Uses the selected field's text value directly (CSS color such as #118DFF or icon name).
      </Text>
    {:else if mode === 'dataBars'}
      <div class="stops">
        <TextField ariaLabel="Positive bar" placeholder="Positive" bind:value={posColor} />
        <TextField ariaLabel="Negative bar" placeholder="Negative" bind:value={negColor} />
        <TextField ariaLabel="Axis" placeholder="Axis" bind:value={axisColor} />
      </div>
      <div class="stops">
        <NumberField ariaLabel="Minimum (optional)" placeholder="Min (optional)" bind:value={barMin} />
        <NumberField ariaLabel="Maximum (optional)" placeholder="Max (optional)" bind:value={barMax} />
      </div>
      <Checkbox label="Show bar only" bind:checked={hideText} />
      <Checkbox label="Reverse direction (right to left)" bind:checked={reverseDir} />
    {/if}

    <div class="actions">
      {#if target}
        <Button
          variant="subtle"
          onclick={() => {
            if (target) onclear?.(target)
            open = false
          }}
        >
          Remove conditional formatting
        </Button>
      {/if}
      <div class="actions-right">
        <Button variant="secondary" onclick={() => (open = false)}>Cancel</Button>
        <Button variant="primary" type="submit">OK</Button>
      </div>
    </div>
  </form>
</Dialog>
{/if}

<style>
  .cf-form {
    --dc-const-cf-min-w: 440px; /* const: largura mínima do diálogo de formatação condicional */
    --dc-const-cf-stop-min-w: 120px; /* const: largura mínima de cada coluna de gradiente */
    --dc-const-cf-rules-max-h: 220px; /* const: altura máxima da lista de regras */
    --dc-const-cf-op-w: 80px; /* const: largura do seletor de operador */
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-section);
    min-width: var(--dc-const-cf-min-w);
  }

  .row {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-item);
  }

  .stops {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(var(--dc-const-cf-stop-min-w), 1fr));
    gap: var(--dc-space-gap-item);
  }

  .stop-col {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
  }

  .rules-list {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-item);
    max-height: var(--dc-const-cf-rules-max-h);
    overflow-y: auto;
  }

  .rule-row {
    display: grid;
    grid-template-columns: var(--dc-const-cf-op-w) 1fr 1fr auto;
    align-items: end;
    gap: var(--dc-space-gap-tight);
  }

  .rule-tools {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--dc-space-gap-item);
  }

  .actions {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--dc-space-gap-item);
    padding-top: var(--dc-space-pad-control);
    border-top: var(--dc-stroke-thin) solid var(--dc-line-border);
  }

  .actions-right {
    display: flex;
    gap: var(--dc-space-gap-item);
  }
</style>
