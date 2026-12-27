export type CfMode =
  | 'gradient'
  | 'rules'
  | 'fieldValue'
  | 'dataBars'
  | 'icons'
  | 'webUrl'
  | 'textExpression'

export type CfPropertyType =
  | 'Color'
  | 'Icon'
  | 'Text'
  | 'WebUrl'
  | 'Numeric'
  | 'DateTime'
  | 'DataBars'
  | 'Boolean'

export type CfValueType = 'number' | 'percent'
export type CfApplyTo = 'values' | 'totals' | 'both'
export type CfNullStrategy = 'asZero' | 'noColor' | 'specificColor'
export type CfIconLayout = 'leftOfData' | 'rightOfData' | 'iconOnly'
export type CfIconAlignment = 'top' | 'middle' | 'bottom'
export type CfIconStyle = 'trafficLight' | 'shapes' | 'arrows' | 'flags' | 'checkCross' | 'stars' | 'custom'
export type CfSummarization = 'first' | 'last'

export interface CfIconDefinition {
  id: string
  label: string
  style: CfIconStyle
  glyph: string
}

export const CF_ICON_CATALOG: readonly CfIconDefinition[] = [
  { id: 'Check', label: 'Check', style: 'checkCross', glyph: '✓' },
  { id: 'Exclamation', label: 'Exclamation', style: 'checkCross', glyph: '!' },
  { id: 'Cross', label: 'Cross', style: 'checkCross', glyph: '✕' },
  { id: 'GreenCircle', label: 'Green circle', style: 'trafficLight', glyph: '●' },
  { id: 'YellowCircle', label: 'Yellow circle', style: 'trafficLight', glyph: '●' },
  { id: 'RedCircle', label: 'Red circle', style: 'trafficLight', glyph: '●' },
  { id: 'GreenTriangle', label: 'Green triangle', style: 'shapes', glyph: '▲' },
  { id: 'YellowTriangle', label: 'Yellow triangle', style: 'shapes', glyph: '▲' },
  { id: 'RedDiamond', label: 'Red diamond', style: 'shapes', glyph: '◆' },
  { id: 'ArrowUp', label: 'Arrow up', style: 'arrows', glyph: '↑' },
  { id: 'ArrowRight', label: 'Arrow right', style: 'arrows', glyph: '→' },
  { id: 'ArrowDown', label: 'Arrow down', style: 'arrows', glyph: '↓' },
  { id: 'FlagGreen', label: 'Green flag', style: 'flags', glyph: '⚑' },
  { id: 'FlagYellow', label: 'Yellow flag', style: 'flags', glyph: '⚑' },
  { id: 'FlagRed', label: 'Red flag', style: 'flags', glyph: '⚑' },
  { id: 'StarFull', label: 'Full star', style: 'stars', glyph: '★' },
  { id: 'StarHalf', label: 'Half star', style: 'stars', glyph: '⯨' },
  { id: 'StarEmpty', label: 'Empty star', style: 'stars', glyph: '☆' },
]

export interface CfSeriesSelector {
  series?: string
  category?: string
  scopeId?: string
}

export interface CfThemeDefaults {
  minimum: string
  center: string
  maximum: string
  null: string
  axis: string
  swatches: string[]
}

/* design: allow-start(raw-colour/const, paleta de dados padrão do Power BI CY26SU08) */
/* design: allow-start(raw-colour/literal, paleta de dados padrão do Power BI CY26SU08) */
export const CY26SU08_DEFAULTS: CfThemeDefaults = {
  minimum: '#DEEFFF',
  center: '#D9B300',
  maximum: '#118DFF',
  null: '#FF7F48',
  axis: '#605E5C',
  swatches: [
    '#118DFF',
    '#12239E',
    '#E66C37',
    '#6B007B',
    '#E044A7',
    '#744EC2',
    '#D9B300',
    '#D64550',
    '#197278',
    '#1AAB40',
    '#DEEFFF',
    '#FF7F48',
  ],
}
/* design: allow-end */
/* design: allow-end */

export interface CfRuleRow {
  operator: string
  value: string
  maxOperator: string
  maxValue: string
  valueType: CfValueType
  output: string
}

export interface CfHydratedState {
  propType: CfPropertyType
  mode: CfMode
  fieldKey: string | null
  applyTo: CfApplyTo
  divergent: boolean
  minColor: string
  midColor: string
  maxColor: string
  minVal: string
  midVal: string
  maxVal: string
  minType: CfValueType
  midType: CfValueType
  maxType: CfValueType
  nullStrategy: CfNullStrategy
  nullColor: string
  ruleCases: CfRuleRow[]
  defaultValue: string
  posColor: string
  negColor: string
  axisColor: string
  reverseDir: boolean
  hideText: boolean
  barMin: string
  barMax: string
  iconLayout: CfIconLayout
  iconAlignment: CfIconAlignment
  iconStyle: CfIconStyle
  urlField: string | null
  textField: string | null
  summarization: CfSummarization
  scopeId: string | null
  seriesSelector: string | null
}

export interface CfTargetLike {
  kind: string
  property: string
  currentRawValue?: unknown
  isTextField?: boolean
  scopeId?: string | null
  seriesSelector?: string | null
}

export function getPropertyType(kind: string, property?: string): CfPropertyType {
  const k = kind.trim()
  const p = property?.trim() ?? ''
  if (p === 'icon' || k === 'icon' || k === 'fxIcon') return 'Icon'
  if (p === 'dataBars' || k === 'dataBars') return 'DataBars'
  if (k === 'fill.solid.color' || k === 'color' || k === 'fxColor') return 'Color'
  if (k === 'misc.webUrl' || k === 'webUrl' || k === 'fxUrl' || p === 'webUrl') return 'WebUrl'
  if (
    k === 'text' ||
    k === 'textExpression' ||
    k === 'fxText' ||
    p === 'text' ||
    p === 'titleText' ||
    p === 'subTitleText'
  ) {
    return 'Text'
  }
  if (k === 'numeric' || k === 'integer' || k === 'formatting.fontSize') return 'Numeric'
  if (k === 'dateTime') return 'DateTime'
  if (k === 'bool' || k === 'boolean') return 'Boolean'
  return 'Color'
}

export function resolveWireCfMode(propType: CfPropertyType, mode: CfMode): CfMode {
  if (propType === 'Icon' && mode === 'rules') return 'icons'
  if (propType === 'WebUrl' && mode === 'fieldValue') return 'webUrl'
  if (propType === 'Text' && mode === 'fieldValue') return 'textExpression'
  return mode
}

export function getAvailableModes(propType: CfPropertyType): CfMode[] {
  switch (propType) {
    case 'Color':
      return ['gradient', 'rules', 'fieldValue']
    case 'Icon':
      return ['rules', 'fieldValue']
    case 'DataBars':
      return ['dataBars']
    case 'Text':
    case 'WebUrl':
    case 'Numeric':
    case 'DateTime':
    case 'Boolean':
      return ['fieldValue']
  }
}

export function resolveThemeDefaults(
  themeColors?: string[],
  overrides?: Partial<Omit<CfThemeDefaults, 'swatches'>>,
): CfThemeDefaults {
  const swatches = themeColors && themeColors.length > 0 ? themeColors : CY26SU08_DEFAULTS.swatches
  return {
    minimum: overrides?.minimum ?? CY26SU08_DEFAULTS.minimum,
    center: overrides?.center ?? CY26SU08_DEFAULTS.center,
    maximum: overrides?.maximum ?? CY26SU08_DEFAULTS.maximum,
    null: overrides?.null ?? CY26SU08_DEFAULTS.null,
    axis: CY26SU08_DEFAULTS.axis,
    swatches,
  }
}

function asObj(v: unknown): Record<string, unknown> | null {
  return v !== null && typeof v === 'object' && !Array.isArray(v) ? (v as Record<string, unknown>) : null
}

function stripLiteral(raw: unknown): string {
  if (typeof raw === 'number') return String(raw)
  if (typeof raw !== 'string') return ''
  const s = raw.trim()
  if (s.startsWith("'") && s.endsWith("'") && s.length >= 2) {
    return s.slice(1, -1)
  }
  if (s.endsWith('D') || s.endsWith('L') || s.endsWith('M')) {
    const inner = s.slice(0, -1)
    if (inner !== '' && Number.isFinite(Number(inner))) return inner
  }
  return s
}

function extractColor(node: unknown): string | null {
  const obj = asObj(node)
  if (!obj) return typeof node === 'string' ? node : null
  const solid = asObj(obj.solid)
  if (solid?.color) return extractColor(solid.color)
  const expr = asObj(obj.expr)
  if (expr) return extractColor(expr)
  const lit = asObj(obj.Literal)
  if (lit && 'Value' in lit) return stripLiteral(lit.Value)
  if (typeof obj.value === 'string') return obj.value
  return null
}

function extractLiteralValue(node: unknown): { value: string; isPercent: boolean } {
  const obj = asObj(node)
  if (!obj) return { value: typeof node === 'number' || typeof node === 'string' ? String(node) : '', isPercent: false }
  if ('Percentile' in obj || 'ScopedEval' in obj) {
    const inner = asObj(obj.ScopedEval)?.Expression ?? obj
    const pct = asObj(asObj(inner)?.Percentile)
    if (pct && typeof pct.K === 'number') {
      return { value: String(Math.round(pct.K * 100)), isPercent: true }
    }
    return { value: '', isPercent: true }
  }
  const lit = asObj(obj.Literal)
  if (lit && 'Value' in lit) return { value: stripLiteral(lit.Value), isPercent: false }
  if ('value' in obj) return extractLiteralValue(obj.value)
  return { value: '', isPercent: false }
}

function extractFieldKey(expr: unknown): string | null {
  const obj = asObj(expr)
  if (!obj) return null
  if ('Measure' in obj) {
    const m = asObj(obj.Measure)
    const entity = asObj(asObj(m?.Expression)?.SourceRef)?.Entity
    const prop = m?.Property
    if (typeof entity === 'string' && typeof prop === 'string') return `M:${entity}:${prop}`
  }
  if ('Column' in obj) {
    const c = asObj(obj.Column)
    const entity = asObj(asObj(c?.Expression)?.SourceRef)?.Entity
    const prop = c?.Property
    if (typeof entity === 'string' && typeof prop === 'string') return `C:${entity}:${prop}`
  }
  if ('Aggregation' in obj) {
    const a = asObj(obj.Aggregation)
    return extractFieldKey(a?.Expression)
  }
  return null
}

function compKindToOp(kind: unknown): string {
  switch (kind) {
    case 0:
      return '='
    case 1:
      return '>'
    case 2:
      return '>='
    case 3:
      return '<'
    case 4:
      return '<='
    default:
      return '>='
  }
}

function parseCondition(cond: unknown): {
  fieldKey: string | null
  operator: string
  value: string
  maxOperator: string
  maxValue: string
  valueType: CfValueType
} {
  const obj = asObj(cond)
  if (!obj) {
    return { fieldKey: null, operator: '>=', value: '0', maxOperator: '', maxValue: '', valueType: 'number' }
  }
  if ('And' in obj) {
    const and = asObj(obj.And)
    const left = parseCondition(and?.Left)
    const right = parseCondition(and?.Right)
    return {
      fieldKey: left.fieldKey ?? right.fieldKey,
      operator: left.operator,
      value: left.value,
      maxOperator: right.operator,
      maxValue: right.value,
      valueType: left.valueType === 'percent' || right.valueType === 'percent' ? 'percent' : 'number',
    }
  }
  if ('Comparison' in obj) {
    const cmp = asObj(obj.Comparison)
    const fieldKey = extractFieldKey(cmp?.Left)
    const { value, isPercent } = extractLiteralValue(cmp?.Right)
    return {
      fieldKey,
      operator: compKindToOp(cmp?.ComparisonKind),
      value,
      maxOperator: '',
      maxValue: '',
      valueType: isPercent ? 'percent' : 'number',
    }
  }
  return { fieldKey: null, operator: '>=', value: '0', maxOperator: '', maxValue: '', valueType: 'number' }
}

export function hydrateCfState(
  target: CfTargetLike,
  themeDefaults: CfThemeDefaults = CY26SU08_DEFAULTS,
): CfHydratedState {
  const propType = getPropertyType(target.kind, target.property)
  const modes = getAvailableModes(propType)
  const defaultMode: CfMode =
    propType === 'Color' && target.isTextField ? 'rules' : modes[0]

  const base: CfHydratedState = {
    propType,
    mode: defaultMode,
    fieldKey: null,
    applyTo: 'values',
    divergent: false,
    minColor: themeDefaults.minimum,
    midColor: themeDefaults.center,
    maxColor: themeDefaults.maximum,
    minVal: '',
    midVal: '',
    maxVal: '',
    minType: 'number',
    midType: 'number',
    maxType: 'number',
    nullStrategy: 'asZero',
    nullColor: themeDefaults.null,
    ruleCases: [
      {
        operator: '>=',
        value: '0',
        maxOperator: '',
        maxValue: '',
        valueType: 'number',
        output: propType === 'Icon' ? 'Check' : themeDefaults.maximum,
      },
      {
        operator: '<',
        value: '0',
        maxOperator: '',
        maxValue: '',
        valueType: 'number',
        output: propType === 'Icon' ? 'Cross' : themeDefaults.minimum,
      },
    ],
    defaultValue: '',
    posColor: themeDefaults.maximum,
    negColor: themeDefaults.null,
    axisColor: CY26SU08_DEFAULTS.axis,
    reverseDir: false,
    hideText: false,
    barMin: '',
    barMax: '',
    iconLayout: 'leftOfData',
    iconAlignment: 'middle',
    iconStyle: 'checkCross',
    urlField: null,
    textField: null,
    summarization: 'first',
    scopeId: target.scopeId ?? null,
    seriesSelector: target.seriesSelector ?? null,
  }

  const raw = asObj(target.currentRawValue)
  if (!raw) return base

  if (typeof raw.scopeId === 'string' && !base.scopeId) {
    base.scopeId = raw.scopeId
  }
  if (typeof raw.seriesSelector === 'string' && !base.seriesSelector) {
    base.seriesSelector = raw.seriesSelector
  }
  if (raw.iconLayout === 'leftOfData' || raw.iconLayout === 'rightOfData' || raw.iconLayout === 'iconOnly') {
    base.iconLayout = raw.iconLayout
  }
  if (raw.iconAlignment === 'top' || raw.iconAlignment === 'middle' || raw.iconAlignment === 'bottom') {
    base.iconAlignment = raw.iconAlignment
  }
  if (
    raw.iconStyle === 'trafficLight' ||
    raw.iconStyle === 'shapes' ||
    raw.iconStyle === 'arrows' ||
    raw.iconStyle === 'flags' ||
    raw.iconStyle === 'checkCross' ||
    raw.iconStyle === 'stars' ||
    raw.iconStyle === 'custom'
  ) {
    base.iconStyle = raw.iconStyle
  }
  if (raw.summarization === 'first' || raw.summarization === 'last') {
    base.summarization = raw.summarization
  }

  if (propType === 'DataBars' || 'positiveColor' in raw || 'negativeColor' in raw) {
    base.mode = 'dataBars'
    base.posColor = extractColor(raw.positiveColor) ?? base.posColor
    base.negColor = extractColor(raw.negativeColor) ?? base.negColor
    base.axisColor = extractColor(raw.axisColor) ?? base.axisColor
    base.reverseDir = Boolean(raw.reverseDirection)
    base.hideText = Boolean(raw.hideText)
    base.barMin = extractLiteralValue(raw.minValue).value
    base.barMax = extractLiteralValue(raw.maxValue).value
    return base
  }

  const expr =
    asObj(asObj(asObj(raw.solid)?.color)?.expr) ??
    asObj(asObj(raw.value)?.expr) ??
    asObj(raw.expr) ??
    raw

  if ('FillRule' in expr) {
    base.mode = 'gradient'
    const fillRule = asObj(expr.FillRule)
    base.fieldKey = extractFieldKey(fillRule?.Input)
    const fr = asObj(fillRule?.FillRule)
    const g3 = asObj(fr?.linearGradient3)
    const g2 = asObj(fr?.linearGradient2)
    const grad = g3 ?? g2
    base.divergent = Boolean(g3)
    if (grad) {
      const minStop = asObj(grad.min)
      const midStop = asObj(grad.mid)
      const maxStop = asObj(grad.max)
      if (minStop) {
        base.minColor = extractColor(minStop.color) ?? base.minColor
        const v = extractLiteralValue(minStop.value)
        base.minVal = v.value
        base.minType = v.isPercent ? 'percent' : 'number'
      }
      if (midStop) {
        base.midColor = extractColor(midStop.color) ?? base.midColor
        const v = extractLiteralValue(midStop.value)
        base.midVal = v.value
        base.midType = v.isPercent ? 'percent' : 'number'
      }
      if (maxStop) {
        base.maxColor = extractColor(maxStop.color) ?? base.maxColor
        const v = extractLiteralValue(maxStop.value)
        base.maxVal = v.value
        base.maxType = v.isPercent ? 'percent' : 'number'
      }
      const ncs = asObj(grad.nullColoringStrategy)
      const strat = stripLiteral(asObj(asObj(ncs?.strategy)?.Literal)?.Value ?? ncs?.strategy)
      if (strat === 'specificColor') {
        base.nullStrategy = 'specificColor'
        base.nullColor = extractColor(ncs?.color) ?? base.nullColor
      } else if (strat === 'noColor' || strat === 'dontColor') {
        base.nullStrategy = 'noColor'
      } else {
        base.nullStrategy = 'asZero'
      }
    }
    return base
  }

  if ('Conditional' in expr) {
    base.mode = 'rules'
    const cond = asObj(expr.Conditional)
    const cases = Array.isArray(cond?.Cases) ? cond.Cases : []
    if (cases.length > 0) {
      const parsed: CfRuleRow[] = []
      for (const c of cases) {
        const cObj = asObj(c)
        if (!cObj) continue
        const p = parseCondition(cObj.Condition)
        if (!base.fieldKey && p.fieldKey) base.fieldKey = p.fieldKey
        const output = extractColor(cObj.Value) ?? extractLiteralValue(cObj.Value).value
        parsed.push({
          operator: p.operator,
          value: p.value,
          maxOperator: p.maxOperator,
          maxValue: p.maxValue,
          valueType: p.valueType,
          output: output || (propType === 'Icon' ? 'Check' : themeDefaults.maximum),
        })
      }
      if (parsed.length > 0) base.ruleCases = parsed
    }
    if (cond?.DefaultValue) {
      base.defaultValue = extractColor(cond.DefaultValue) ?? extractLiteralValue(cond.DefaultValue).value
    }
    return base
  }

  const directField = extractFieldKey(expr)
  if (directField) {
    base.mode = 'fieldValue'
    base.fieldKey = directField
    if (propType === 'WebUrl') base.urlField = directField
    if (propType === 'Text') base.textField = directField
    return base
  }

  if (typeof raw.urlField === 'string' && raw.urlField !== '') {
    base.mode = 'webUrl'
    base.urlField = raw.urlField
    base.fieldKey = raw.urlField
    return base
  }
  if (typeof raw.textField === 'string' && raw.textField !== '') {
    base.mode = 'textExpression'
    base.textField = raw.textField
    base.fieldKey = raw.textField
    return base
  }

  return base
}

export function serializeRuleCases(
  rows: CfRuleRow[],
  isIcon: boolean,
  invert: boolean,
): Array<{ operator: string; value: unknown; color?: string; icon?: string }> {
  const ordered = invert ? [...rows].reverse() : rows
  return ordered.map((c) => {
    const num = Number(c.value)
    const parsedVal = c.value.trim() !== '' && Number.isFinite(num) ? num : c.value
    return isIcon
      ? { operator: c.operator, value: parsedVal, icon: c.output }
      : { operator: c.operator, value: parsedVal, color: c.output }
  })
}

export function serializeIconRules(
  rows: CfRuleRow[],
  invert = false,
): Array<{
  operator: string
  value: unknown
  maxOperator?: string
  maxValue?: unknown
  valueType: CfValueType
  icon: string
}> {
  const ordered = invert ? [...rows].reverse() : rows
  return ordered.map((c) => {
    const num = Number(c.value)
    const parsedVal = c.value.trim() !== '' && Number.isFinite(num) ? num : c.value
    const hasMax = c.maxOperator !== '' && c.maxValue.trim() !== ''
    const maxNum = Number(c.maxValue)
    const parsedMax = c.maxValue.trim() !== '' && Number.isFinite(maxNum) ? maxNum : c.maxValue
    return {
      operator: c.operator,
      value: parsedVal,
      ...(hasMax ? { maxOperator: c.maxOperator, maxValue: parsedMax } : {}),
      valueType: c.valueType,
      icon: c.output,
    }
  })
}

export function parseFieldKey(
  fieldKey: string | null | undefined,
): { table: string; field: string; isMeasure: boolean } | null {
  if (!fieldKey) return null
  const parts = fieldKey.split(':')
  if (parts.length < 3) return null
  const [kind, table, ...rest] = parts
  const field = rest.join(':')
  if (!table || !field) return null
  return { table, field, isMeasure: kind === 'M' }
}

export function buildConditionalPayload(
  state: CfHydratedState,
  opts?: { invertRules?: boolean },
): Record<string, unknown> {
  const wireMode = resolveWireCfMode(state.propType, state.mode)
  const parsed = parseFieldKey(state.fieldKey)
  const invert = Boolean(opts?.invertRules)

  const base: Record<string, unknown> = {
    mode: wireMode,
    table: parsed?.table ?? null,
    field: parsed?.field ?? null,
    isMeasure: parsed?.isMeasure ?? false,
    ...(state.scopeId ? { scopeId: state.scopeId } : {}),
    ...(state.seriesSelector ? { seriesSelector: state.seriesSelector } : {}),
  }

  if (wireMode === 'icons') {
    return {
      ...base,
      iconLayout: state.iconLayout,
      iconAlignment: state.iconAlignment,
      iconStyle: state.iconStyle,
      iconRules: serializeIconRules(state.ruleCases, invert),
      cases: serializeRuleCases(state.ruleCases, true, invert),
    }
  }

  if (wireMode === 'webUrl') {
    const urlRef = parseFieldKey(state.urlField ?? state.fieldKey)
    return {
      ...base,
      table: urlRef?.table ?? base.table,
      field: urlRef?.field ?? base.field,
      isMeasure: urlRef?.isMeasure ?? base.isMeasure,
      urlField: state.urlField ?? state.fieldKey,
      summarization: state.summarization,
    }
  }

  if (wireMode === 'textExpression') {
    const textRef = parseFieldKey(state.textField ?? state.fieldKey)
    return {
      ...base,
      table: textRef?.table ?? base.table,
      field: textRef?.field ?? base.field,
      isMeasure: textRef?.isMeasure ?? base.isMeasure,
      textField: state.textField ?? state.fieldKey,
      summarization: state.summarization,
    }
  }

  if (wireMode === 'rules') {
    return {
      ...base,
      cases: serializeRuleCases(state.ruleCases, state.propType === 'Icon', invert),
      defaultValue: state.defaultValue || null,
    }
  }

  if (wireMode === 'dataBars') {
    return {
      ...base,
      positiveColor: state.posColor,
      negativeColor: state.negColor,
      axisColor: state.axisColor,
      reverseDirection: state.reverseDir,
      hideText: state.hideText,
      minValue: state.barMin.trim() !== '' ? Number(state.barMin) : null,
      maxValue: state.barMax.trim() !== '' ? Number(state.barMax) : null,
    }
  }

  if (wireMode === 'gradient') {
    return {
      ...base,
      min: { color: state.minColor, value: state.minVal.trim() !== '' ? Number(state.minVal) : null },
      mid: state.divergent
        ? { color: state.midColor, value: state.midVal.trim() !== '' ? Number(state.midVal) : null }
        : null,
      max: { color: state.maxColor, value: state.maxVal.trim() !== '' ? Number(state.maxVal) : null },
      nullStrategy: state.nullStrategy,
      nullColor: state.nullStrategy === 'specificColor' ? state.nullColor : null,
    }
  }

  return base
}
