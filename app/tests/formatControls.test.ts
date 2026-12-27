import assert from 'node:assert/strict'
import test from 'node:test'
import {
  CY26SU08_DEFAULTS,
  getAvailableModes,
  getPropertyType,
  resolveThemeDefaults,
} from '../src/lib/conditionalFormatting.ts'

test('Format control helpers resolve theme swatches and property CF modes', () => {
  const customTheme = resolveThemeDefaults(['#112233', '#445566', '#778899'])
  assert.deepEqual(customTheme.swatches, ['#112233', '#445566', '#778899'])

  const fallbackTheme = resolveThemeDefaults()
  assert.deepEqual(fallbackTheme.swatches, CY26SU08_DEFAULTS.swatches)

  assert.equal(getPropertyType('fill.solid.color'), 'Color')
  assert.deepEqual(getAvailableModes('Color'), ['gradient', 'rules', 'fieldValue'])
  assert.deepEqual(getAvailableModes('Icon'), ['rules', 'fieldValue'])
  assert.deepEqual(getAvailableModes('WebUrl'), ['fieldValue'])
  assert.deepEqual(getAvailableModes('Text'), ['fieldValue'])
})
