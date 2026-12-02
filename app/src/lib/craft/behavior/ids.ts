// Deterministic unique ID generator for ARIA attributes (`aria-labelledby`, `aria-controls`, etc.).

let counter = 0

export function uid(prefix = 'dc'): string {
  counter += 1
  return `${prefix}-${counter}`
}
