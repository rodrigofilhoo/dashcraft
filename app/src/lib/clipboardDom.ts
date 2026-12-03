// Browser DOM and OS clipboard helpers for the Home → Clipboard ribbon group.
// Pure state & envelope logic lives in `clipboard.ts` (unit-tested under Node).

import { lineText } from './daxEditor'
import { isEditableTarget } from './editing'
import type { FocusedTextTarget } from './clipboard'

/** Inspects `document.activeElement` for an editable `<input>` or `<textarea>`. */
export function probeFocusedTextTarget(
  active: Element | null = typeof document !== 'undefined' ? document.activeElement : null,
): FocusedTextTarget | null {
  if (!active || !isEditableTarget(active)) return null
  if (active instanceof HTMLInputElement || active instanceof HTMLTextAreaElement) {
    const start = active.selectionStart ?? 0
    const end = active.selectionEnd ?? 0
    return {
      readonly: active.readOnly || active.disabled,
      hasSelection: start !== end,
      hasText: active.value.length > 0,
      isTextarea: active instanceof HTMLTextAreaElement,
    }
  }
  const selText = typeof window !== 'undefined' ? (window.getSelection()?.toString() ?? '') : ''
  return {
    readonly: false,
    hasSelection: selText.length > 0,
    hasText: (active.textContent?.length ?? 0) > 0,
    isTextarea: false,
  }
}

/** Returns the active `<input>` or `<textarea>` if it is editable (`null` otherwise). */
export function activeTextControl(
  active: Element | null = typeof document !== 'undefined' ? document.activeElement : null,
): HTMLInputElement | HTMLTextAreaElement | null {
  if (!active || !isEditableTarget(active)) return null
  if (active instanceof HTMLInputElement || active instanceof HTMLTextAreaElement) return active
  return null
}

/** Replaces `[from, to)` inside an `<input>` or `<textarea>`, keeping undo history & Svelte `bind:value`. */
export function replaceInputRange(
  el: HTMLInputElement | HTMLTextAreaElement,
  from: number,
  to: number,
  text: string,
  selectionAfter?: { start: number; end: number },
): void {
  el.focus()
  el.setSelectionRange(from, to)
  // Prefer execCommand so native browser undo records the edit; fall back to setRangeText + input event.
  let inserted = false
  try {
    inserted = document.execCommand('insertText', false, text)
  } catch {
    inserted = false
  }
  if (!inserted) {
    el.setRangeText(text, from, to, 'end')
    el.dispatchEvent(new Event('input', { bubbles: true }))
  }
  if (selectionAfter) {
    el.setSelectionRange(selectionAfter.start, selectionAfter.end)
  }
}

/** Extracts text to copy from an `<input>` or `<textarea>` (selected text, or current line for textareas). */
export function copyFromTextControl(el: HTMLInputElement | HTMLTextAreaElement): string | null {
  const s = el.selectionStart ?? 0
  const e = el.selectionEnd ?? 0
  if (s !== e) return el.value.slice(s, e)
  if (el instanceof HTMLTextAreaElement && el.value.length > 0) {
    return lineText(el.value, { start: s, end: e }).text
  }
  return null
}

/** Cuts selected text (or current line for textareas) from an `<input>` or `<textarea>`. */
export function cutFromTextControl(el: HTMLInputElement | HTMLTextAreaElement): string | null {
  if (el.readOnly || el.disabled) return null
  const s = el.selectionStart ?? 0
  const e = el.selectionEnd ?? 0
  if (s !== e) {
    const text = el.value.slice(s, e)
    replaceInputRange(el, s, e, '', { start: s, end: s })
    return text
  }
  if (el instanceof HTMLTextAreaElement && el.value.length > 0) {
    const { text, edit } = lineText(el.value, { start: s, end: e })
    replaceInputRange(el, edit.from, edit.to, edit.text, edit.selection)
    return text
  }
  return null
}

/** Pastes `text` at the current selection of an `<input>` or `<textarea>`. */
export function pasteIntoTextControl(el: HTMLInputElement | HTMLTextAreaElement, text: string): boolean {
  if (el.readOnly || el.disabled) return false
  const s = el.selectionStart ?? el.value.length
  const e = el.selectionEnd ?? s
  const caret = s + text.length
  replaceInputRange(el, s, e, text, { start: caret, end: caret })
  return true
}

/** Writes `text` to the OS clipboard if available; returns `false` if blocked or unavailable. */
export async function writeSystemClipboard(text: string): Promise<boolean> {
  if (typeof navigator === 'undefined' || !navigator.clipboard?.writeText) return false
  try {
    await navigator.clipboard.writeText(text)
    return true
  } catch {
    return false
  }
}

export type ClipboardReadResult = { ok: true; text: string } | { ok: false; denied: boolean }

/** Reads plain text from the OS clipboard without throwing. */
export async function readSystemClipboard(): Promise<ClipboardReadResult> {
  if (typeof navigator === 'undefined' || !navigator.clipboard?.readText) {
    return { ok: false, denied: true }
  }
  try {
    const text = await navigator.clipboard.readText()
    return { ok: true, text }
  } catch {
    return { ok: false, denied: true }
  }
}
