// Tests of the Clipboard pure helpers (src/lib/clipboard.ts): OS clipboard JSON envelope,
// shortcut guards, and context-sensitive button states across all five Desktop views.

import assert from 'node:assert/strict'
import { test } from 'node:test'
import {
  VISUAL_CLIPBOARD_FORMAT,
  VISUAL_CLIPBOARD_VERSION,
  clipboardShortcut,
  computeClipboardStates,
  parseVisualClipboard,
  serializeVisualClipboard,
  type ClipboardContextInfo,
} from '../src/lib/clipboard.ts'
import type { ClipboardPayload } from '../src/lib/ops.gen.ts'

function samplePayload(): ClipboardPayload {
  return {
    format: VISUAL_CLIPBOARD_FORMAT,
    version: VISUAL_CLIPBOARD_VERSION,
    sourceDocId: 'd1',
    sourceReport: 'Overview',
    sourcePage: 'ReportSection1',
    pasteCount: 0,
    visuals: [{ name: 'v1', position: { x: 10, y: 20, z: 1000, width: 200, height: 150 } }],
    interactions: [],
    legacyContainers: null,
  }
}

function baseContext(overrides: Partial<ClipboardContextInfo> = {}): ClipboardContextInfo {
  return {
    view: 'report',
    hasDoc: true,
    hasBackend: true,
    isMac: false,
    textFocus: null,
    report: {
      hasPage: true,
      selectedVisual: null,
      hasVisualClipboard: false,
      osClipboardNeedsGesture: false,
      formatPainterSource: null,
    },
    dax: { hasTab: true, hasText: true },
    tmdl: { hasScript: true, hasSelection: false },
    table: { mode: 'grid', hasCellSelection: false, hasColumnSelection: false, hasSchemaSelection: false },
    ...overrides,
  }
}

test('visual clipboard JSON envelope round-trips and rejects non-visual payloads', () => {
  const payload = samplePayload()
  const json = serializeVisualClipboard(payload)
  assert.deepEqual(parseVisualClipboard(json), payload)
  assert.deepEqual(parseVisualClipboard(`  ${json}  `), payload)

  assert.equal(parseVisualClipboard('plain text'), null)
  assert.equal(parseVisualClipboard('{invalid json'), null)
  assert.equal(parseVisualClipboard('[]'), null)
  assert.equal(parseVisualClipboard(JSON.stringify({ ...payload, format: 'other' })), null)
  assert.equal(parseVisualClipboard(JSON.stringify({ ...payload, version: 2 })), null)
  assert.equal(parseVisualClipboard(JSON.stringify({ ...payload, visuals: [] })), null)
})

test('clipboardShortcut matches Ctrl/Cmd+C/X/V only outside editable targets and text selections', () => {
  assert.equal(clipboardShortcut({ key: 'c', ctrlKey: true, metaKey: false, shiftKey: false, altKey: false }, false), 'copy')
  assert.equal(clipboardShortcut({ key: 'x', ctrlKey: false, metaKey: true, shiftKey: false, altKey: false }, false), 'cut')
  assert.equal(clipboardShortcut({ key: 'v', ctrlKey: true, metaKey: false, shiftKey: false, altKey: false }, false), 'paste')
  assert.equal(clipboardShortcut({ key: 'v', code: 'KeyV', ctrlKey: true, metaKey: false, shiftKey: false, altKey: false }, false), 'paste')

  assert.equal(clipboardShortcut({ key: 'c', ctrlKey: true, metaKey: false, shiftKey: false, altKey: false }, true), null)
  assert.equal(clipboardShortcut({ key: 'v', ctrlKey: true, metaKey: false, shiftKey: false, altKey: false }, true), null)
  assert.equal(clipboardShortcut({ key: 'c', ctrlKey: true, metaKey: false, shiftKey: false, altKey: false }, false, 'selected text'), null)
  assert.equal(clipboardShortcut({ key: 'c', ctrlKey: true, metaKey: false, shiftKey: true, altKey: false }, false), null)
  assert.equal(clipboardShortcut({ key: 'c', ctrlKey: true, metaKey: false, shiftKey: false, altKey: true }, false), null)
})

test('computeClipboardStates handles Report view selection, groups, clipboard, and Format Painter', () => {
  const emptyReport = computeClipboardStates(baseContext())
  assert.equal(emptyReport.paste.enabled, false)
  assert.equal(emptyReport.cut.enabled, false)
  assert.equal(emptyReport.copy.enabled, false)
  assert.equal(emptyReport.formatPainter.enabled, false)

  const singleSelected = computeClipboardStates(
    baseContext({
      report: {
        hasPage: true,
        selectedVisual: { name: 'v1', isGroup: false, label: 'Sales Card' },
        hasVisualClipboard: true,
        osClipboardNeedsGesture: false,
        formatPainterSource: null,
      },
    }),
  )
  assert.equal(singleSelected.paste.enabled, true)
  assert.equal(singleSelected.cut.enabled, true)
  assert.equal(singleSelected.copy.enabled, true)
  assert.equal(singleSelected.formatPainter.enabled, true)
  assert.equal(singleSelected.formatPainter.pressed, false)

  const groupSelected = computeClipboardStates(
    baseContext({
      report: {
        hasPage: true,
        selectedVisual: { name: 'g1', isGroup: true, label: 'KPI Group' },
        hasVisualClipboard: false,
        osClipboardNeedsGesture: true,
        formatPainterSource: null,
      },
    }),
  )
  assert.equal(groupSelected.paste.enabled, true)
  assert.equal(groupSelected.cut.enabled, true)
  assert.equal(groupSelected.copy.enabled, true)
  assert.equal(groupSelected.formatPainter.enabled, false)

  const armed = computeClipboardStates(
    baseContext({
      report: {
        hasPage: true,
        selectedVisual: null,
        hasVisualClipboard: false,
        osClipboardNeedsGesture: false,
        formatPainterSource: { report: 'Overview', page: 'p1', visual: 'v1', visualId: 10, label: 'Sales Card' },
      },
    }),
  )
  assert.equal(armed.formatPainter.enabled, true)
  assert.equal(armed.formatPainter.pressed, true)
})

test('computeClipboardStates handles DAX, TMDL, Table, Model views and focused text fields', () => {
  const dax = computeClipboardStates(baseContext({ view: 'dax', dax: { hasTab: true, hasText: true } }))
  assert.equal(dax.paste.enabled, true)
  assert.equal(dax.cut.enabled, true)
  assert.equal(dax.copy.enabled, true)
  assert.equal(dax.formatPainter.enabled, false)

  const tmdl = computeClipboardStates(baseContext({ view: 'tmdl', tmdl: { hasScript: true, hasSelection: false } }))
  assert.equal(tmdl.paste.enabled, false)
  assert.equal(tmdl.cut.enabled, false)
  assert.equal(tmdl.copy.enabled, true)
  assert.equal(tmdl.formatPainter.enabled, false)

  const tableNone = computeClipboardStates(baseContext({ view: 'table' }))
  assert.equal(tableNone.copy.enabled, false)
  assert.equal(tableNone.cut.enabled, false)
  assert.equal(tableNone.paste.enabled, false)

  const tableCell = computeClipboardStates(
    baseContext({
      view: 'table',
      table: { mode: 'grid', hasCellSelection: true, hasColumnSelection: true, hasSchemaSelection: false },
    }),
  )
  assert.equal(tableCell.copy.enabled, true)
  assert.equal(tableCell.cut.enabled, false)
  assert.equal(tableCell.paste.enabled, false)
  assert.equal(tableCell.formatPainter.enabled, false)

  const modelDiagram = computeClipboardStates(baseContext({ view: 'model' }))
  assert.equal(modelDiagram.paste.enabled, false)
  assert.equal(modelDiagram.cut.enabled, false)
  assert.equal(modelDiagram.copy.enabled, false)
  assert.equal(modelDiagram.formatPainter.enabled, false)

  const modelInput = computeClipboardStates(
    baseContext({
      view: 'model',
      textFocus: { readonly: false, hasSelection: true, hasText: true, isTextarea: false },
    }),
  )
  assert.equal(modelInput.paste.enabled, true)
  assert.equal(modelInput.cut.enabled, true)
  assert.equal(modelInput.copy.enabled, true)
  assert.equal(modelInput.formatPainter.enabled, false)
})
