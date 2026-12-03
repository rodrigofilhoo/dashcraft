// Pure clipboard state, OS clipboard envelope serialization, and shortcut detection for the
// Home → Clipboard ribbon group across all five Desktop views.

import type { ClipboardPayload } from './ops.gen.ts'

export type ClipboardViewId = 'report' | 'table' | 'model' | 'dax' | 'tmdl'

export const VISUAL_CLIPBOARD_FORMAT = 'dashcraft.visuals'
export const VISUAL_CLIPBOARD_VERSION = 1

export interface ClipboardButtonState {
  enabled: boolean
  pressed?: boolean
  title: string
}

export interface ClipboardStates {
  paste: ClipboardButtonState
  cut: ClipboardButtonState
  copy: ClipboardButtonState
  formatPainter: ClipboardButtonState
}

/** Snapshot of a focused editable text control (`<input>` or `<textarea>`). */
export interface FocusedTextTarget {
  readonly: boolean
  hasSelection: boolean
  hasText: boolean
  isTextarea: boolean
}

export interface FormatPainterSource {
  report: string
  page: string
  visual: string
  visualId: number
  label: string
}

export interface ClipboardContextInfo {
  view: ClipboardViewId
  hasDoc: boolean
  hasBackend: boolean
  isMac: boolean
  textFocus: FocusedTextTarget | null
  report: {
    hasPage: boolean
    selectedVisual: { name: string; isGroup: boolean; label: string } | null
    hasVisualClipboard: boolean
    osClipboardNeedsGesture: boolean
    formatPainterSource: FormatPainterSource | null
  }
  dax: {
    hasTab: boolean
    hasText: boolean
  }
  tmdl: {
    hasScript: boolean
    hasSelection: boolean
  }
  table: {
    mode: 'grid' | 'schema'
    hasCellSelection: boolean
    hasColumnSelection: boolean
    hasSchemaSelection: boolean
  }
}

export type ClipboardShortcut = 'copy' | 'cut' | 'paste'

/** Serializes a structured visual clipboard payload as JSON for the OS clipboard. */
export function serializeVisualClipboard(payload: ClipboardPayload): string {
  return JSON.stringify(payload)
}

/** Parses an OS clipboard string if it is a valid `dashcraft.visuals` v1 payload. */
export function parseVisualClipboard(text: string): ClipboardPayload | null {
  const trimmed = text.trim()
  if (!trimmed.startsWith('{')) return null
  try {
    const parsed: unknown = JSON.parse(trimmed)
    if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) return null
    const obj = parsed as Record<string, unknown>
    if (obj.format !== VISUAL_CLIPBOARD_FORMAT || obj.version !== VISUAL_CLIPBOARD_VERSION) return null
    if (typeof obj.sourceDocId !== 'string' || typeof obj.sourceReport !== 'string' || typeof obj.sourcePage !== 'string') {
      return null
    }
    if (!Array.isArray(obj.visuals) || obj.visuals.length === 0) return null
    if (!Array.isArray(obj.interactions)) return null
    return parsed as ClipboardPayload
  } catch {
    return null
  }
}

/**
 * Matches Ctrl/⌘ + C, X, V when `editableTarget` is false and no DOM text selection is active
 * (so native text copy/cut/paste always wins inside inputs and highlighted text).
 */
export function clipboardShortcut(
  event: {
    key: string
    code?: string
    ctrlKey: boolean
    metaKey: boolean
    shiftKey: boolean
    altKey: boolean
  },
  editableTarget: boolean,
  domSelectionText = '',
): ClipboardShortcut | null {
  if (editableTarget || !(event.ctrlKey || event.metaKey) || event.altKey || event.shiftKey) return null
  const key = event.key.toLowerCase()
  const code = event.code ?? ''
  if (key === 'c' || code === 'KeyC') return domSelectionText ? null : 'copy'
  if (key === 'x' || code === 'KeyX') return 'cut'
  if (key === 'v' || code === 'KeyV') return 'paste'
  return null
}

/** Computes enabled, pressed, and tooltip state for Home → Clipboard across all five views. */
export function computeClipboardStates(ctx: ClipboardContextInfo): ClipboardStates {
  const mod = ctx.isMac ? '⌘' : 'Ctrl+'
  const painterButton = formatPainterState(ctx)

  if (!ctx.hasDoc) {
    const msg = 'Open a Power BI file first'
    return {
      paste: { enabled: false, title: msg },
      cut: { enabled: false, title: msg },
      copy: { enabled: false, title: msg },
      formatPainter: { enabled: false, pressed: false, title: msg },
    }
  }

  // Focused editable text input / textarea / Formula Bar / SQL filter / Properties field.
  if (ctx.textFocus) {
    const tf = ctx.textFocus
    const canCut = !tf.readonly && (tf.hasSelection || (tf.isTextarea && tf.hasText))
    const canCopy = tf.hasSelection || (tf.isTextarea && tf.hasText)
    const canPaste = !tf.readonly
    return {
      paste: {
        enabled: canPaste,
        title: canPaste ? `Paste text (${mod}V)` : 'This field is read-only',
      },
      cut: {
        enabled: canCut,
        title: tf.readonly ? 'This field is read-only' : canCut ? `Cut text (${mod}X)` : 'Select text to cut',
      },
      copy: {
        enabled: canCopy,
        title: canCopy ? `Copy text (${mod}C)` : 'Select text to copy',
      },
      formatPainter: painterButton,
    }
  }

  switch (ctx.view) {
    case 'report': {
      const sel = ctx.report.selectedVisual
      const canEdit = ctx.hasBackend && ctx.report.hasPage
      const canPaste = canEdit && (ctx.report.hasVisualClipboard || ctx.report.osClipboardNeedsGesture)
      return {
        paste: {
          enabled: canPaste,
          title: !ctx.report.hasPage
            ? 'No report page'
            : !ctx.hasBackend
              ? 'Paste requires the desktop backend'
              : canPaste
                ? `Paste visual(s) (${mod}V)`
                : `Nothing to paste: copy or cut a visual first (${mod}V)`,
        },
        cut: {
          enabled: canEdit && sel !== null,
          title: !ctx.report.hasPage
            ? 'No report page'
            : sel
              ? `Cut ${sel.label} (${mod}X)`
              : `Select a visual to cut (${mod}X)`,
        },
        copy: {
          enabled: canEdit && sel !== null,
          title: !ctx.report.hasPage
            ? 'No report page'
            : sel
              ? `Copy ${sel.label} (${mod}C)`
              : `Select a visual to copy (${mod}C)`,
        },
        formatPainter: painterButton,
      }
    }

    case 'dax': {
      const hasTab = ctx.dax.hasTab
      const hasText = hasTab && ctx.dax.hasText
      return {
        paste: {
          enabled: hasTab,
          title: hasTab ? `Paste into DAX query (${mod}V)` : 'No active DAX query tab',
        },
        cut: {
          enabled: hasText,
          title: hasText ? `Cut from DAX query (${mod}X)` : 'Write or select DAX text to cut',
        },
        copy: {
          enabled: hasText,
          title: hasText ? `Copy from DAX query (${mod}C)` : 'Write or select DAX text to copy',
        },
        formatPainter: painterButton,
      }
    }

    case 'tmdl': {
      const hasScript = ctx.tmdl.hasScript
      return {
        paste: { enabled: false, title: 'TMDL view is read-only' },
        cut: { enabled: false, title: 'TMDL view is read-only' },
        copy: {
          enabled: hasScript,
          title: hasScript
            ? `Copy ${ctx.tmdl.hasSelection ? 'selected TMDL text' : 'TMDL script'} (${mod}C)`
            : 'No TMDL script selected',
        },
        formatPainter: painterButton,
      }
    }

    case 'table': {
      const canCopy =
        ctx.table.mode === 'grid'
          ? ctx.table.hasCellSelection || ctx.table.hasColumnSelection
          : ctx.table.hasSchemaSelection
      return {
        paste: { enabled: false, title: 'Table view grid is read-only' },
        cut: { enabled: false, title: 'Table view grid is read-only' },
        copy: {
          enabled: canCopy,
          title: canCopy
            ? ctx.table.mode === 'grid'
              ? `Copy ${ctx.table.hasCellSelection ? 'cell value' : 'column values'} (${mod}C)`
              : `Copy column metadata (${mod}C)`
            : 'Select a cell or column to copy',
        },
        formatPainter: painterButton,
      }
    }

    case 'model': {
      const msg = 'Not available in Model view diagram (focus an editable field)'
      return {
        paste: { enabled: false, title: msg },
        cut: { enabled: false, title: msg },
        copy: { enabled: false, title: msg },
        formatPainter: painterButton,
      }
    }
  }
}

function formatPainterState(ctx: ClipboardContextInfo): ClipboardButtonState {
  if (ctx.view !== 'report') {
    return {
      enabled: false,
      pressed: false,
      title: 'Format painter is only available in Report view',
    }
  }
  const armed = ctx.report.formatPainterSource
  if (armed) {
    return {
      enabled: true,
      pressed: true,
      title: `Format painter active from '${armed.label}': click a visual or group to apply, or press Esc to cancel`,
    }
  }
  if (!ctx.hasBackend || !ctx.report.hasPage) {
    return {
      enabled: false,
      pressed: false,
      title: ctx.report.hasPage ? 'Format painter requires the desktop backend' : 'No report page',
    }
  }
  const sel = ctx.report.selectedVisual
  if (!sel) {
    return {
      enabled: false,
      pressed: false,
      title: 'Format painter: select a visual first',
    }
  }
  if (sel.isGroup) {
    return {
      enabled: false,
      pressed: false,
      title: 'Format painter: select a single visual (not a group) as the source',
    }
  }
  return {
    enabled: true,
    pressed: false,
    title: `Format painter: copy formatting from '${sel.label}' to another visual or group`,
  }
}
