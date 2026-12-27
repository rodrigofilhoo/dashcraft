import assert from 'node:assert/strict'
import test from 'node:test'
import {
  CF_ICON_CATALOG,
  CY26SU08_DEFAULTS,
  buildConditionalPayload,
  getAvailableModes,
  getPropertyType,
  hydrateCfState,
  parseFieldKey,
  resolveThemeDefaults,
  resolveWireCfMode,
  serializeIconRules,
  serializeRuleCases,
} from '../src/lib/conditionalFormatting.ts'

test('conditionalFormatting maps all 8 property types to exact available modes', () => {
  assert.equal(getPropertyType('fill.solid.color'), 'Color')
  assert.equal(getPropertyType('icon'), 'Icon')
  assert.equal(getPropertyType('dataBars'), 'DataBars')
  assert.equal(getPropertyType('misc.webUrl'), 'WebUrl')
  assert.equal(getPropertyType('text'), 'Text')
  assert.equal(getPropertyType('numeric'), 'Numeric')
  assert.equal(getPropertyType('dateTime'), 'DateTime')
  assert.equal(getPropertyType('bool'), 'Boolean')

  assert.deepEqual(getAvailableModes('Color'), ['gradient', 'rules', 'fieldValue'])
  assert.deepEqual(getAvailableModes('Icon'), ['rules', 'fieldValue'])
  assert.deepEqual(getAvailableModes('Text'), ['fieldValue'])
  assert.deepEqual(getAvailableModes('WebUrl'), ['fieldValue'])
  assert.deepEqual(getAvailableModes('Numeric'), ['fieldValue'])
  assert.deepEqual(getAvailableModes('DateTime'), ['fieldValue'])
  assert.deepEqual(getAvailableModes('Boolean'), ['fieldValue'])
  assert.deepEqual(getAvailableModes('DataBars'), ['dataBars'])
})

test('conditionalFormatting uses CY26SU08 defaults when no theme overrides are provided', () => {
  const def = resolveThemeDefaults()
  assert.equal(def.minimum, '#DEEFFF')
  assert.equal(def.center, '#D9B300')
  assert.equal(def.maximum, '#118DFF')
  assert.equal(def.null, '#FF7F48')
  assert.ok(CY26SU08_DEFAULTS.swatches.length > 0)
})

test('conditionalFormatting opens Color on text field in rules mode when empty', () => {
  const state = hydrateCfState({
    kind: 'fill.solid.color',
    property: 'fontColor',
    isTextField: true,
  })
  assert.equal(state.mode, 'rules')
})

test('conditionalFormatting hydrates gradient (FillRule linearGradient3) from raw PBIR expression', () => {
  const raw = {
    solid: {
      color: {
        expr: {
          FillRule: {
            Input: {
              Measure: {
                Expression: { SourceRef: { Entity: 'Sales' } },
                Property: 'Margin',
              },
            },
            FillRule: {
              linearGradient3: {
                min: { color: { Literal: { Value: "'#FF0000'" } }, value: { Literal: { Value: '0D' } } },
                mid: { color: { Literal: { Value: "'#FFFF00'" } }, value: { Literal: { Value: '50D' } } },
                max: { color: { Literal: { Value: "'#00FF00'" } }, value: { Literal: { Value: '100D' } } },
                nullColoringStrategy: {
                  strategy: { Literal: { Value: "'specificColor'" } },
                  color: { Literal: { Value: "'#888888'" } },
                },
              },
            },
          },
        },
      },
    },
  }
  const state = hydrateCfState({ kind: 'fill.solid.color', property: 'backColor', currentRawValue: raw })
  assert.equal(state.mode, 'gradient')
  assert.equal(state.divergent, true)
  assert.equal(state.fieldKey, 'M:Sales:Margin')
  assert.equal(state.minColor, '#FF0000')
  assert.equal(state.minVal, '0')
  assert.equal(state.midColor, '#FFFF00')
  assert.equal(state.midVal, '50')
  assert.equal(state.maxColor, '#00FF00')
  assert.equal(state.maxVal, '100')
  assert.equal(state.nullStrategy, 'specificColor')
  assert.equal(state.nullColor, '#888888')
})

test('conditionalFormatting hydrates rules (Conditional with And interval) and serializes inversion', () => {
  const raw = {
    solid: {
      color: {
        expr: {
          Conditional: {
            Cases: [
              {
                Condition: {
                  And: {
                    Left: {
                      Comparison: {
                        ComparisonKind: 2,
                        Left: { Column: { Expression: { SourceRef: { Entity: 'Orders' } }, Property: 'Score' } },
                        Right: { Literal: { Value: '10D' } },
                      },
                    },
                    Right: {
                      Comparison: {
                        ComparisonKind: 3,
                        Left: { Column: { Expression: { SourceRef: { Entity: 'Orders' } }, Property: 'Score' } },
                        Right: { Literal: { Value: '50D' } },
                      },
                    },
                  },
                },
                Value: { Literal: { Value: "'#118DFF'" } },
              },
            ],
            DefaultValue: { Literal: { Value: "'#CCCCCC'" } },
          },
        },
      },
    },
  }
  const state = hydrateCfState({ kind: 'fill.solid.color', property: 'fontColor', currentRawValue: raw })
  assert.equal(state.mode, 'rules')
  assert.equal(state.fieldKey, 'C:Orders:Score')
  assert.equal(state.ruleCases.length, 1)
  assert.equal(state.ruleCases[0].operator, '>=')
  assert.equal(state.ruleCases[0].value, '10')
  assert.equal(state.ruleCases[0].maxOperator, '<')
  assert.equal(state.ruleCases[0].maxValue, '50')
  assert.equal(state.ruleCases[0].output, '#118DFF')
  assert.equal(state.defaultValue, '#CCCCCC')

  const serialized = serializeRuleCases(
    [
      ...state.ruleCases,
      { operator: '<', value: '10', maxOperator: '', maxValue: '', valueType: 'number', output: '#FF0000' },
    ],
    false,
    true,
  )
  assert.equal(serialized[0].color, '#FF0000')
  assert.equal(serialized[1].color, '#118DFF')
})

test('conditionalFormatting hydrates fieldValue and dataBars', () => {
  const fv = hydrateCfState({
    kind: 'misc.webUrl',
    property: 'webUrl',
    currentRawValue: {
      value: {
        expr: { Measure: { Expression: { SourceRef: { Entity: 'Links' } }, Property: 'Url' } },
      },
    },
  })
  assert.equal(fv.mode, 'fieldValue')
  assert.equal(fv.fieldKey, 'M:Links:Url')

  const db = hydrateCfState({
    kind: 'dataBars',
    property: 'dataBars',
    currentRawValue: {
      positiveColor: '#00AA00',
      negativeColor: '#AA0000',
      axisColor: '#333333',
      reverseDirection: true,
      hideText: true,
      minValue: 0,
      maxValue: 100,
    },
  })
  assert.equal(db.mode, 'dataBars')
  assert.equal(db.posColor, '#00AA00')
  assert.equal(db.negColor, '#AA0000')
  assert.equal(db.reverseDir, true)
  assert.equal(db.hideText, true)
  assert.equal(db.barMin, '0')
  assert.equal(db.barMax, '100')
})

test('conditionalFormatting resolves Spec 03 wire modes and parses field keys', () => {
  assert.equal(resolveWireCfMode('Icon', 'rules'), 'icons')
  assert.equal(resolveWireCfMode('WebUrl', 'fieldValue'), 'webUrl')
  assert.equal(resolveWireCfMode('Text', 'fieldValue'), 'textExpression')
  assert.equal(resolveWireCfMode('Color', 'gradient'), 'gradient')

  assert.deepEqual(parseFieldKey('M:Sales:Total Revenue'), {
    table: 'Sales',
    field: 'Total Revenue',
    isMeasure: true,
  })
  assert.deepEqual(parseFieldKey('C:Store:Region:Sub'), {
    table: 'Store',
    field: 'Region:Sub',
    isMeasure: false,
  })
  assert.equal(parseFieldKey('invalid'), null)
  assert.equal(parseFieldKey(null), null)
})

test('conditionalFormatting icon catalog and serializeIconRules handle bounds and inversion', () => {
  assert.ok(CF_ICON_CATALOG.length >= 6)
  const ids = new Set(CF_ICON_CATALOG.map((i) => i.id))
  assert.equal(ids.size, CF_ICON_CATALOG.length)

  const rows = [
    { operator: '>=', value: '0', maxOperator: '<', maxValue: '50', valueType: 'percent' as const, output: 'RedCircle' },
    { operator: '>=', value: '50', maxOperator: '<=', maxValue: '100', valueType: 'percent' as const, output: 'GreenCircle' },
  ]
  const forward = serializeIconRules(rows, false)
  assert.equal(forward.length, 2)
  assert.equal(forward[0].value, 0)
  assert.equal(forward[0].maxOperator, '<')
  assert.equal(forward[0].maxValue, 50)
  assert.equal(forward[0].valueType, 'percent')
  assert.equal(forward[0].icon, 'RedCircle')

  const inverted = serializeIconRules(rows, true)
  assert.equal(inverted[0].icon, 'GreenCircle')
  assert.equal(inverted[1].icon, 'RedCircle')
})

test('conditionalFormatting buildConditionalPayload supports icons, webUrl, textExpression, scopeId, and seriesSelector', () => {
  const iconState = hydrateCfState({ kind: 'icon', property: 'icon' })
  iconState.fieldKey = 'M:Sales:Margin'
  iconState.iconLayout = 'rightOfData'
  iconState.iconAlignment = 'top'
  iconState.iconStyle = 'trafficLight'
  iconState.ruleCases = [
    { operator: '>=', value: '0.2', maxOperator: '', maxValue: '', valueType: 'number', output: 'GreenCircle' },
  ]
  const iconPayload = buildConditionalPayload(iconState)
  assert.equal(iconPayload.mode, 'icons')
  assert.equal(iconPayload.table, 'Sales')
  assert.equal(iconPayload.field, 'Margin')
  assert.equal(iconPayload.isMeasure, true)
  assert.equal(iconPayload.iconLayout, 'rightOfData')
  assert.equal(iconPayload.iconAlignment, 'top')
  assert.equal(iconPayload.iconStyle, 'trafficLight')
  assert.ok(Array.isArray(iconPayload.iconRules) && iconPayload.iconRules.length === 1)

  const urlState = hydrateCfState({ kind: 'misc.webUrl', property: 'webUrl' })
  urlState.urlField = 'C:Stores:StoreUrl'
  urlState.summarization = 'first'
  const urlPayload = buildConditionalPayload(urlState)
  assert.equal(urlPayload.mode, 'webUrl')
  assert.equal(urlPayload.table, 'Stores')
  assert.equal(urlPayload.field, 'StoreUrl')
  assert.equal(urlPayload.isMeasure, false)
  assert.equal(urlPayload.urlField, 'C:Stores:StoreUrl')
  assert.equal(urlPayload.summarization, 'first')

  const textState = hydrateCfState({ kind: 'text', property: 'title.text' })
  textState.textField = 'M:KPI:DynamicTitle'
  textState.scopeId = "{'category':'East','series':'Online'}"
  textState.seriesSelector = 'Online'
  const textPayload = buildConditionalPayload(textState)
  assert.equal(textPayload.mode, 'textExpression')
  assert.equal(textPayload.textField, 'M:KPI:DynamicTitle')
  assert.equal(textPayload.scopeId, "{'category':'East','series':'Online'}")
  assert.equal(textPayload.seriesSelector, 'Online')
})
