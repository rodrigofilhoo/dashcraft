<script lang="ts">
  import { Button, Checkbox, Dialog, DialogFooter, NumberField, Select, Text, TextField, Tooltip, type SelectOption } from '../../lib/craft'
  import type { TableDto } from '../../lib/bindings'
  import {
    CF_ICON_CATALOG,
    CY26SU08_DEFAULTS,
    getAvailableModes,
    hydrateCfState,
    parseFieldKey,
    resolveThemeDefaults,
    resolveWireCfMode,
    serializeIconRules,
    serializeRuleCases,
    type CfApplyTo,
    type CfIconAlignment,
    type CfIconLayout,
    type CfIconStyle,
    type CfMode,
    type CfNullStrategy,
    type CfPropertyType,
    type CfRuleRow,
    type CfSummarization,
    type CfThemeDefaults,
    type CfValueType,
  } from '../../lib/conditionalFormatting'

  export type { CfMode }

  export interface CfTarget {
    container: boolean
    card: string
    cardLabel: string
    property: string
    propertyLabel: string
    kind: string
    selectorMetadata?: string | null
    currentRawValue?: unknown
    isTextField?: boolean
    scopeId?: string | null
    seriesSelector?: string | null
    availableSeries?: string[]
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
    iconLayout?: CfIconLayout
    iconAlignment?: CfIconAlignment
    iconStyle?: CfIconStyle
    iconRules?: Array<{
      operator: string
      value: unknown
      maxOperator?: string
      maxValue?: unknown
      valueType?: CfValueType
      icon: string
    }>
    urlField?: string
    textField?: string
    summarization?: CfSummarization
    scopeId?: string
    seriesSelector?: string
  }

  let {
    open = $bindable(false),
    target = null,
    tables = [],
    themeColors = CY26SU08_DEFAULTS.swatches,
    themeDefaults,
    onapply,
    onclear,
  }: {
    open?: boolean
    target?: CfTarget | null
    tables?: TableDto[]
    themeColors?: string[]
    themeDefaults?: Partial<Omit<CfThemeDefaults, 'swatches'>>
    onapply?: (target: CfTarget, payload: CfApplyPayload) => void
    onclear?: (target: CfTarget) => void
  } = $props()

  const resolvedTheme = $derived(resolveThemeDefaults(themeColors, themeDefaults))

  let propType = $state<CfPropertyType>('Color')
  let mode = $state<CfMode>('gradient')
  let selectedFieldKey = $state('')
  let applyTo = $state<CfApplyTo>('values')
  let divergent = $state(false)
  let minColor = $state(CY26SU08_DEFAULTS.minimum)
  let midColor = $state(CY26SU08_DEFAULTS.center)
  let maxColor = $state(CY26SU08_DEFAULTS.maximum)
  let minVal = $state<string>('')
  let midVal = $state<string>('')
  let maxVal = $state<string>('')
  let minType = $state<CfValueType>('number')
  let midType = $state<CfValueType>('number')
  let maxType = $state<CfValueType>('number')
  let nullStrategy = $state<CfNullStrategy>('asZero')
  let nullColor = $state(CY26SU08_DEFAULTS.null)

  let ruleCases = $state<CfRuleRow[]>([])
  let invertRuleColors = $state(false)
  let defaultValue = $state('')

  let posColor = $state(CY26SU08_DEFAULTS.maximum)
  let negColor = $state(CY26SU08_DEFAULTS.null)
  let axisColor = $state(CY26SU08_DEFAULTS.axis)
  let reverseDir = $state(false)
  let hideText = $state(false)
  let barMin = $state<string>('')
  let barMax = $state<string>('')

  let iconLayout = $state<CfIconLayout>('leftOfData')
  let iconAlignment = $state<CfIconAlignment>('middle')
  let iconStyle = $state<CfIconStyle>('checkCross')
  let summarization = $state<CfSummarization>('first')
  let scopeId = $state('')
  let seriesSelector = $state('')

  const isIconTarget = $derived(propType === 'Icon' || target?.property === 'icon' || target?.kind === 'icon')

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

  const MODE_LABELS: Record<CfMode, string> = {
    gradient: 'Gradient',
    rules: 'Rules',
    fieldValue: 'Field value',
    dataBars: 'Data bars',
    icons: 'Icons',
    webUrl: 'Web URL',
    textExpression: 'Field value (Text)',
  }

  const availableModes = $derived.by((): SelectOption[] => {
    if (!target) return [{ value: 'gradient', label: 'Gradient' }]
    const h = hydrateCfState(target, resolvedTheme)
    if (h.propType === 'Icon') {
      return [
        { value: 'icons', label: MODE_LABELS.icons },
        { value: 'fieldValue', label: MODE_LABELS.fieldValue },
      ]
    }
    if (h.propType === 'WebUrl') {
      return [{ value: 'webUrl', label: MODE_LABELS.webUrl }]
    }
    if (h.propType === 'Text') {
      return [{ value: 'textExpression', label: MODE_LABELS.textExpression }]
    }
    return getAvailableModes(h.propType).map((m) => ({ value: m, label: MODE_LABELS[m] }))
  })

  const iconLayoutOptions: SelectOption[] = [
    { value: 'leftOfData', label: 'Left of data' },
    { value: 'rightOfData', label: 'Right of data' },
    { value: 'iconOnly', label: 'Icon only' },
  ]

  const iconAlignmentOptions: SelectOption[] = [
    { value: 'top', label: 'Top' },
    { value: 'middle', label: 'Middle' },
    { value: 'bottom', label: 'Bottom' },
  ]

  const iconStyleOptions: SelectOption[] = [
    { value: 'checkCross', label: 'Check / Cross' },
    { value: 'trafficLight', label: 'Traffic lights' },
    { value: 'shapes', label: 'Shapes' },
    { value: 'arrows', label: 'Arrows' },
    { value: 'flags', label: 'Flags' },
    { value: 'stars', label: 'Stars' },
    { value: 'custom', label: 'Custom' },
  ]

  const summarizationOptions: SelectOption[] = [
    { value: 'first', label: 'First' },
    { value: 'last', label: 'Last' },
  ]

  const iconOptions = $derived.by((): SelectOption[] =>
    CF_ICON_CATALOG.map((ic) => ({
      value: ic.id,
      label: `${ic.glyph} ${ic.label}`,
    })),
  )

  function iconGlyph(iconId: string): string {
    return CF_ICON_CATALOG.find((ic) => ic.id === iconId)?.glyph ?? '●'
  }

  function applyIconStylePreset(nextStyle: CfIconStyle) {
    iconStyle = nextStyle
    if (nextStyle === 'custom') return
    const matching = CF_ICON_CATALOG.filter((ic) => ic.style === nextStyle)
    if (matching.length === 0) return
    ruleCases = ruleCases.map((rc, i) => ({
      ...rc,
      output: matching[i % matching.length].id,
    }))
  }

  const opOptions: SelectOption[] = [
    { value: '>=', label: '>=' },
    { value: '>', label: '>' },
    { value: '<=', label: '<=' },
    { value: '<', label: '<' },
    { value: '=', label: '=' },
  ]

  const maxOpOptions: SelectOption[] = [
    { value: '', label: 'None' },
    { value: '<', label: '<' },
    { value: '<=', label: '<=' },
  ]

  const valueTypeOptions: SelectOption[] = [
    { value: 'number', label: 'Number' },
    { value: 'percent', label: 'Percent' },
  ]

  const applyToOptions: SelectOption[] = [
    { value: 'values', label: 'Values only' },
    { value: 'totals', label: 'Totals only' },
    { value: 'both', label: 'Values and totals' },
  ]

  const nullOptions: SelectOption[] = [
    { value: 'asZero', label: 'As zero' },
    { value: 'noColor', label: 'Do not color' },
    { value: 'specificColor', label: 'Specific color' },
  ]

  // Auto-detect mode and hydrate all fields when opening
  $effect(() => {
    if (!open || !target) return
    const h = hydrateCfState(target, resolvedTheme)
    propType = h.propType
    mode = resolveWireCfMode(h.propType, h.mode)
    applyTo = h.applyTo
    divergent = h.divergent
    minColor = h.minColor
    midColor = h.midColor
    maxColor = h.maxColor
    minVal = h.minVal
    midVal = h.midVal
    maxVal = h.maxVal
    minType = h.minType
    midType = h.midType
    maxType = h.maxType
    nullStrategy = h.nullStrategy
    nullColor = h.nullColor
    ruleCases = h.ruleCases
    invertRuleColors = false
    defaultValue = h.defaultValue
    posColor = h.posColor
    negColor = h.negColor
    axisColor = h.axisColor
    reverseDir = h.reverseDir
    hideText = h.hideText
    barMin = h.barMin
    barMax = h.barMax
    iconLayout = h.iconLayout
    iconAlignment = h.iconAlignment
    iconStyle = h.iconStyle
    summarization = h.summarization
    scopeId = h.scopeId ?? ''
    seriesSelector = h.seriesSelector ?? ''
    const hydratedField = h.urlField ?? h.textField ?? h.fieldKey
    if (hydratedField) {
      selectedFieldKey = hydratedField
    } else if (!selectedFieldKey && fieldOptions.length > 0) {
      selectedFieldKey = fieldOptions[0].value
    }
  })

  function parseField(): { table: string; field: string; isMeasure: boolean } | null {
    return parseFieldKey(selectedFieldKey)
  }

  function optNum(s: string): number | undefined {
    const t = s.trim()
    if (!t) return undefined
    const n = Number(t)
    return Number.isFinite(n) ? n : undefined
  }

  function submitForm() {
    if (!target) return
    const wireMode = resolveWireCfMode(propType, mode)
    const scopeExtras = {
      ...(scopeId.trim() ? { scopeId: scopeId.trim() } : {}),
      ...(seriesSelector.trim() ? { seriesSelector: seriesSelector.trim() } : {}),
    }
    const f = parseField()
    if (wireMode === 'dataBars') {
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
        ...scopeExtras,
      })
      open = false
      return
    }
    if (!f) return
    if (wireMode === 'gradient') {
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
        ...scopeExtras,
      })
    } else if (wireMode === 'icons') {
      onapply?.(target, {
        mode: 'icons',
        table: f.table,
        field: f.field,
        isMeasure: f.isMeasure,
        iconLayout,
        iconAlignment,
        iconStyle,
        iconRules: serializeIconRules(ruleCases, invertRuleColors),
        cases: serializeRuleCases(ruleCases, true, invertRuleColors),
        defaultValue: defaultValue.trim() || undefined,
        ...scopeExtras,
      })
    } else if (wireMode === 'rules') {
      onapply?.(target, {
        mode: 'rules',
        table: f.table,
        field: f.field,
        isMeasure: f.isMeasure,
        cases: serializeRuleCases(ruleCases, isIconTarget, invertRuleColors),
        defaultValue: defaultValue.trim() || undefined,
        ...scopeExtras,
      })
    } else if (wireMode === 'webUrl') {
      onapply?.(target, {
        mode: 'webUrl',
        table: f.table,
        field: f.field,
        isMeasure: f.isMeasure,
        urlField: selectedFieldKey,
        summarization,
        ...scopeExtras,
      })
    } else if (wireMode === 'textExpression') {
      onapply?.(target, {
        mode: 'textExpression',
        table: f.table,
        field: f.field,
        isMeasure: f.isMeasure,
        textField: selectedFieldKey,
        summarization,
        ...scopeExtras,
      })
    } else {
      onapply?.(target, {
        mode: 'fieldValue',
        table: f.table,
        field: f.field,
        isMeasure: f.isMeasure,
        ...scopeExtras,
      })
    }
    open = false
  }
</script>

{#if open}
<Dialog
  title={target ? `Conditional formatting — ${target.cardLabel}: ${target.propertyLabel}` : 'Conditional formatting'}
  width={660}
  onclose={() => (open = false)}
>
  <form class="cf-form" onsubmit={(e) => { e.preventDefault(); submitForm() }}>
    <div class="row-split">
      <div class="row">
        <Text role="label" shade="muted">Format style</Text>
        <Select ariaLabel="Format style" options={availableModes} bind:value={mode} />
      </div>
      {#if !target?.container}
        <div class="row">
          <Text role="label" shade="muted">Apply to</Text>
          <Select ariaLabel="Apply to" options={applyToOptions} bind:value={applyTo} />
        </div>
      {/if}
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
        <div class="null-row">
          <Select ariaLabel="How should we format empty values?" options={nullOptions} bind:value={nullStrategy} />
          {#if nullStrategy === 'specificColor'}
            <div class="color-combo">
              <!-- design: allow(primitive/bypass, seletor nativo de cor HTML5 input type=color) -->
              <input type="color" class="color-swatch" aria-label="Empty value color picker" bind:value={nullColor} />
              <TextField ariaLabel="Empty value color" placeholder={CY26SU08_DEFAULTS.null} bind:value={nullColor} />
            </div>
          {/if}
        </div>
      </div>

      <!-- design: allow-start(primitive/bypass, seletores nativos de cor HTML5 e amostras de paleta do tema) -->
      <div class="stops">
        <div class="stop-col">
          <Text role="label" shade="muted">Minimum</Text>
          <div class="color-combo">
            <input type="color" class="color-swatch" aria-label="Minimum color picker" bind:value={minColor} />
            <TextField ariaLabel="Minimum color" placeholder={CY26SU08_DEFAULTS.minimum} bind:value={minColor} />
          </div>
          <Select ariaLabel="Minimum value type" options={valueTypeOptions} bind:value={minType} />
          <NumberField ariaLabel="Minimum custom value" placeholder={minType === 'percent' ? 'Percent (0-100)' : 'Custom value'} bind:value={minVal} />
        </div>
        {#if divergent}
          <div class="stop-col">
            <Text role="label" shade="muted">Center</Text>
            <div class="color-combo">
              <input type="color" class="color-swatch" aria-label="Center color picker" bind:value={midColor} />
              <TextField ariaLabel="Center color" placeholder={CY26SU08_DEFAULTS.center} bind:value={midColor} />
            </div>
            <Select ariaLabel="Center value type" options={valueTypeOptions} bind:value={midType} />
            <NumberField ariaLabel="Center custom value" placeholder={midType === 'percent' ? 'Percent (0-100)' : 'Custom value'} bind:value={midVal} />
          </div>
        {/if}
        <div class="stop-col">
          <Text role="label" shade="muted">Maximum</Text>
          <div class="color-combo">
            <input type="color" class="color-swatch" aria-label="Maximum color picker" bind:value={maxColor} />
            <TextField ariaLabel="Maximum color" placeholder={CY26SU08_DEFAULTS.maximum} bind:value={maxColor} />
          </div>
          <Select ariaLabel="Maximum value type" options={valueTypeOptions} bind:value={maxType} />
          <NumberField ariaLabel="Maximum custom value" placeholder={maxType === 'percent' ? 'Percent (0-100)' : 'Custom value'} bind:value={maxVal} />
        </div>
      </div>

      <div class="swatch-strip" aria-label="Theme color swatches">
        {#each resolvedTheme.swatches.slice(0, 10) as sw (sw)}
          <Tooltip text={sw}>
            <button
              type="button"
              class="swatch-btn"
              style={`background:${sw}`}
              aria-label={`Select theme color ${sw}`}
              onclick={() => {
                maxColor = sw
              }}
            ></button>
          </Tooltip>
        {/each}
      </div>
      <!-- design: allow-end -->

      <Checkbox label="Add a middle color (divergent)" bind:checked={divergent} />
    {:else if mode === 'rules'}
      <div class="rules-list">
        {#each ruleCases as rc, idx (idx)}
          <div class="rule-row">
            <Select ariaLabel="Operator" options={opOptions} bind:value={rc.operator} />
            <TextField ariaLabel="Rule value" placeholder="Value" bind:value={rc.value} />
            <Select ariaLabel="Max operator" options={maxOpOptions} bind:value={rc.maxOperator} />
            {#if rc.maxOperator}
              <TextField ariaLabel="Max value" placeholder="Max" bind:value={rc.maxValue} />
            {:else}
              <Select ariaLabel="Value type" options={valueTypeOptions} bind:value={rc.valueType} />
            {/if}
            <div class="color-combo">
              {#if !isIconTarget}
                <!-- design: allow(primitive/bypass, seletor nativo de cor HTML5 input type=color) -->
                <input type="color" class="color-swatch" aria-label="Rule color picker" bind:value={rc.output} />
              {/if}
              <TextField ariaLabel={isIconTarget ? 'Icon' : 'Color'} placeholder={isIconTarget ? 'Icon' : CY26SU08_DEFAULTS.maximum} bind:value={rc.output} />
            </div>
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
            ruleCases = [
              ...ruleCases,
              {
                operator: '>=',
                value: '0',
                maxOperator: '',
                maxValue: '',
                valueType: 'number',
                output: isIconTarget ? 'Check' : resolvedTheme.maximum,
              },
            ]
          }}
        >
          + New rule
        </Button>
        <Button
          variant="subtle"
          size="sm"
          onclick={() => {
            const outputs = ruleCases.map((r) => r.output).reverse()
            ruleCases = ruleCases.map((r, i) => ({ ...r, output: outputs[i] }))
          }}
        >
          Reverse {isIconTarget ? 'icons' : 'colors'}
        </Button>
        {#if !isIconTarget}
          <Checkbox label="Invert rule order" bind:checked={invertRuleColors} />
        {/if}
      </div>
      <TextField ariaLabel="Default (optional)" bind:value={defaultValue} placeholder={isIconTarget ? 'Default icon name' : 'Default color'} />
    {:else if mode === 'icons'}
      <div class="row-split">
        <div class="row">
          <Text role="label" shade="muted">Icon layout</Text>
          <Select ariaLabel="Icon layout" options={iconLayoutOptions} bind:value={iconLayout} />
        </div>
        <div class="row">
          <Text role="label" shade="muted">Icon alignment</Text>
          <Select ariaLabel="Icon alignment" options={iconAlignmentOptions} bind:value={iconAlignment} />
        </div>
        <div class="row">
          <Text role="label" shade="muted">Style</Text>
          <Select
            ariaLabel="Icon style"
            options={iconStyleOptions}
            value={iconStyle}
            onchange={(val) => applyIconStylePreset(val as CfIconStyle)}
          />
        </div>
      </div>

      <div class="rules-list">
        {#each ruleCases as rc, idx (idx)}
          <div class="rule-row">
            <Select ariaLabel="Operator" options={opOptions} bind:value={rc.operator} />
            <TextField ariaLabel="Rule value" placeholder="Value" bind:value={rc.value} />
            <Select ariaLabel="Max operator" options={maxOpOptions} bind:value={rc.maxOperator} />
            {#if rc.maxOperator}
              <TextField ariaLabel="Max value" placeholder="Max" bind:value={rc.maxValue} />
            {:else}
              <Select ariaLabel="Value type" options={valueTypeOptions} bind:value={rc.valueType} />
            {/if}
            <div class="icon-combo">
              <span class="icon-preview" aria-hidden="true">{iconGlyph(rc.output)}</span>
              <Select ariaLabel="Rule icon" options={iconOptions} bind:value={rc.output} />
            </div>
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
            ruleCases = [
              ...ruleCases,
              {
                operator: '>=',
                value: '0',
                maxOperator: '',
                maxValue: '',
                valueType: 'number',
                output: 'Check',
              },
            ]
          }}
        >
          + New rule
        </Button>
        <Button
          variant="subtle"
          size="sm"
          onclick={() => {
            const outputs = ruleCases.map((r) => r.output).reverse()
            ruleCases = ruleCases.map((r, i) => ({ ...r, output: outputs[i] }))
          }}
        >
          Reverse icons
        </Button>
      </div>
      <TextField ariaLabel="Default icon (optional)" bind:value={defaultValue} placeholder="Default icon name" />
    {:else if mode === 'webUrl'}
      <div class="row">
        <Text role="label" shade="muted">Summarization</Text>
        <Select ariaLabel="Summarization" options={summarizationOptions} bind:value={summarization} />
      </div>
      <Text role="label" shade="muted">
        Renders cell values as clickable links using the URL from the selected field.
      </Text>
    {:else if mode === 'textExpression'}
      <div class="row">
        <Text role="label" shade="muted">Summarization</Text>
        <Select ariaLabel="Summarization" options={summarizationOptions} bind:value={summarization} />
      </div>
      <Text role="label" shade="muted">
        Binds the text property dynamically to the selected field or measure value.
      </Text>
    {:else if mode === 'fieldValue'}
      <Text role="label" shade="muted">
        Uses the selected field's text value directly (CSS color such as #118DFF, URL, text, number, or icon name).
      </Text>
    {:else if mode === 'dataBars'}
      <!-- design: allow-start(primitive/bypass, seletores nativos de cor HTML5 input type=color para barras de dados) -->
      <div class="stops">
        <div class="stop-col">
          <Text role="label" shade="muted">Positive bar</Text>
          <div class="color-combo">
            <input type="color" class="color-swatch" aria-label="Positive bar color picker" bind:value={posColor} />
            <TextField ariaLabel="Positive bar" placeholder="Positive" bind:value={posColor} />
          </div>
        </div>
        <div class="stop-col">
          <Text role="label" shade="muted">Negative bar</Text>
          <div class="color-combo">
            <input type="color" class="color-swatch" aria-label="Negative bar color picker" bind:value={negColor} />
            <TextField ariaLabel="Negative bar" placeholder="Negative" bind:value={negColor} />
          </div>
        </div>
        <div class="stop-col">
          <Text role="label" shade="muted">Axis</Text>
          <div class="color-combo">
            <input type="color" class="color-swatch" aria-label="Axis color picker" bind:value={axisColor} />
            <TextField ariaLabel="Axis" placeholder="Axis" bind:value={axisColor} />
          </div>
        </div>
      </div>
      <!-- design: allow-end -->
      <div class="stops">
        <NumberField ariaLabel="Minimum (optional)" placeholder="Min (optional)" bind:value={barMin} />
        <NumberField ariaLabel="Maximum (optional)" placeholder="Max (optional)" bind:value={barMax} />
      </div>
      <Checkbox label="Show bar only" bind:checked={hideText} />
      <Checkbox label="Reverse direction (right to left)" bind:checked={reverseDir} />
    {/if}

    <details class="scope-section" open={Boolean(scopeId || seriesSelector || target?.availableSeries?.length)}>
      <summary class="scope-summary">Target series / scope (optional)</summary>
      <div class="row-split scope-fields">
        <div class="row">
          <Text role="label" shade="muted">Series</Text>
          {#if target?.availableSeries && target.availableSeries.length > 0}
            <Select
              ariaLabel="Series selector"
              options={[{ value: '', label: 'All series' }, ...target.availableSeries.map((s) => ({ value: s, label: s }))]}
              bind:value={seriesSelector}
            />
          {:else}
            <TextField ariaLabel="Series selector" placeholder="All series (or series ID)" bind:value={seriesSelector} />
          {/if}
        </div>
        <div class="row">
          <Text role="label" shade="muted">Scope ID</Text>
          <TextField ariaLabel="Scope ID" placeholder="Optional data point scopeId" bind:value={scopeId} />
        </div>
      </div>
    </details>
  </form>

  {#snippet footer()}
    <DialogFooter align={target ? 'between' : 'end'}>
      {#snippet leading()}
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
      {/snippet}
      <Button variant="secondary" onclick={() => (open = false)}>Cancel</Button>
      <Button variant="primary" onclick={submitForm}>OK</Button>
    </DialogFooter>
  {/snippet}
</Dialog>
{/if}

<style>
  .cf-form {
    --dc-const-cf-stop-min-w: 130px; /* const: largura mínima de cada coluna de gradiente */
    --dc-const-cf-rules-max-h: 240px; /* const: altura máxima da lista de regras */
    --dc-const-cf-op-w: 72px; /* const: largura do seletor de operador */
    --dc-const-cf-swatch-sz: 24px; /* const: tamanho do seletor de cor */
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-section);
    width: 100%;
  }

  .row {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-item);
    flex: 1;
  }

  .row-split {
    display: flex;
    gap: var(--dc-space-gap-item);
  }

  .null-row {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--dc-space-gap-item);
    align-items: center;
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

  .color-combo {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-tight);
  }

  .color-swatch {
    width: var(--dc-const-cf-swatch-sz);
    height: var(--dc-const-cf-swatch-sz);
    padding: 0;
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    background: transparent;
    cursor: pointer;
    flex-shrink: 0;
  }

  .swatch-strip {
    display: flex;
    gap: var(--dc-space-gap-tight);
    align-items: center;
  }

  .swatch-btn {
    --dc-const-cf-swatch-btn: 18px; /* const: tamanho das amostras de cor do tema */
    width: var(--dc-const-cf-swatch-btn);
    height: var(--dc-const-cf-swatch-btn);
    border-radius: var(--dc-radius-control);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    cursor: pointer;
    padding: 0;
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
    grid-template-columns: var(--dc-const-cf-op-w) 1fr var(--dc-const-cf-op-w) 1fr 1.2fr auto;
    align-items: end;
    gap: var(--dc-space-gap-tight);
  }

  .rule-tools {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--dc-space-gap-item);
  }

  .icon-combo {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-tight);
    min-width: 0;
  }

  .icon-preview {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: var(--dc-size-icon-lg);
    height: var(--dc-size-icon-lg);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    background-color: var(--dc-surface-chrome);
    font-size: var(--dc-type-body-size);
    flex-shrink: 0;
  }

  .scope-section {
    border-top: var(--dc-stroke-thin) solid var(--dc-line-border);
    padding-top: var(--dc-space-gap-inline);
  }

  .scope-summary {
    cursor: pointer;
    font-size: var(--dc-type-caption-size);
    color: var(--dc-text-muted);
  }

  .scope-fields {
    margin-top: var(--dc-space-gap-inline);
  }
</style>
