import type { Density } from './tokens/tokens'

export type ThemeMode = 'system' | 'light' | 'dark'
export type ContrastMode = 'system' | 'standard' | 'high'
export type DensityMode = Density
export type MotionMode = 'system' | 'full' | 'reduced'

export interface Appearance {
  mode: ThemeMode
  contrast: ContrastMode
  density: DensityMode
  motion: MotionMode
}

export interface ResolvedAppearance {
  theme: 'light' | 'dark'
  contrast: 'standard' | 'high'
  density: DensityMode
  motion: 'full' | 'reduced'
}

const STORAGE_KEY = 'dashcraft.appearance'

const DEFAULT_APPEARANCE: Appearance = {
  mode: 'light',
  contrast: 'system',
  density: 'compact',
  motion: 'system',
}

function isOneOf<T extends string>(value: unknown, allowed: readonly T[]): value is T {
  return typeof value === 'string' && (allowed as readonly string[]).includes(value)
}

function loadStored(): Appearance {
  if (typeof localStorage === 'undefined') return { ...DEFAULT_APPEARANCE }
  try {
    const raw = localStorage.getItem(STORAGE_KEY)
    if (!raw) return { ...DEFAULT_APPEARANCE }
    const parsed: unknown = JSON.parse(raw)
    if (!parsed || typeof parsed !== 'object') return { ...DEFAULT_APPEARANCE }
    const rec = parsed as Record<string, unknown>
    return {
      mode: isOneOf(rec.mode, ['system', 'light', 'dark']) ? rec.mode : DEFAULT_APPEARANCE.mode,
      contrast: isOneOf(rec.contrast, ['system', 'standard', 'high'])
        ? rec.contrast
        : DEFAULT_APPEARANCE.contrast,
      density: isOneOf(rec.density, ['compact', 'comfortable'])
        ? rec.density
        : DEFAULT_APPEARANCE.density,
      motion: isOneOf(rec.motion, ['system', 'full', 'reduced'])
        ? rec.motion
        : DEFAULT_APPEARANCE.motion,
    }
  } catch {
    return { ...DEFAULT_APPEARANCE }
  }
}

function saveStored(value: Appearance): void {
  if (typeof localStorage === 'undefined') return
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(value))
  } catch {
    // Storage full or disabled; keep in-memory state.
  }
}

function queryMatches(query: string): boolean {
  if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return false
  try {
    return window.matchMedia(query).matches
  } catch {
    return false
  }
}

const state = $state<Appearance>(loadStored())
let systemDark = $state(queryMatches('(prefers-color-scheme: dark)'))
let systemHighContrast = $state(
  queryMatches('(prefers-contrast: more)') || queryMatches('(forced-colors: active)'),
)
let systemReducedMotion = $state(queryMatches('(prefers-reduced-motion: reduce)'))

const resolvedState = $derived<ResolvedAppearance>({
  theme: state.mode === 'system' ? (systemDark ? 'dark' : 'light') : state.mode,
  contrast:
    state.contrast === 'system' ? (systemHighContrast ? 'high' : 'standard') : state.contrast,
  density: state.density,
  motion: state.motion === 'system' ? (systemReducedMotion ? 'reduced' : 'full') : state.motion,
})

export const appearance: Readonly<Appearance> = {
  get mode() {
    return state.mode
  },
  get contrast() {
    return state.contrast
  },
  get density() {
    return state.density
  },
  get motion() {
    return state.motion
  },
}

export const resolved: Readonly<ResolvedAppearance> = {
  get theme() {
    return resolvedState.theme
  },
  get contrast() {
    return resolvedState.contrast
  },
  get density() {
    return resolvedState.density
  },
  get motion() {
    return resolvedState.motion
  },
}

function applyToDom(next: ResolvedAppearance): void {
  if (typeof document === 'undefined') return
  const root = document.documentElement
  root.dataset.theme = next.theme
  root.dataset.contrast = next.contrast
  root.dataset.density = next.density
  root.dataset.motion = next.motion
}

let lastNativeTheme: 'light' | 'dark' | null = null

function syncNativeWindowTheme(theme: 'light' | 'dark'): void {
  if (typeof window === 'undefined' || !('__TAURI_INTERNALS__' in window)) return
  if (lastNativeTheme === theme) return
  lastNativeTheme = theme
  void import('@tauri-apps/api/window')
    .then(({ getCurrentWindow }) => getCurrentWindow().setTheme(theme))
    .catch(() => {
      // Running outside Tauri window or missing permission.
    })
}

export function setAppearance(patch: Partial<Appearance>): void {
  if (patch.mode !== undefined) state.mode = patch.mode
  if (patch.contrast !== undefined) state.contrast = patch.contrast
  if (patch.density !== undefined) state.density = patch.density
  if (patch.motion !== undefined) state.motion = patch.motion
  saveStored({
    mode: state.mode,
    contrast: state.contrast,
    density: state.density,
    motion: state.motion,
  })
  applyToDom({
    theme: state.mode === 'system' ? (systemDark ? 'dark' : 'light') : state.mode,
    contrast:
      state.contrast === 'system' ? (systemHighContrast ? 'high' : 'standard') : state.contrast,
    density: state.density,
    motion: state.motion === 'system' ? (systemReducedMotion ? 'reduced' : 'full') : state.motion,
  })
}

export function resetAppearance(): void {
  setAppearance(DEFAULT_APPEARANCE)
}

let cleanupRoot: (() => void) | null = null

export function initAppearance(): () => void {
  if (cleanupRoot) return cleanupRoot

  // Apply synchronously before mounting Svelte to prevent any theme flash.
  applyToDom({
    theme: state.mode === 'system' ? (systemDark ? 'dark' : 'light') : state.mode,
    contrast:
      state.contrast === 'system' ? (systemHighContrast ? 'high' : 'standard') : state.contrast,
    density: state.density,
    motion: state.motion === 'system' ? (systemReducedMotion ? 'reduced' : 'full') : state.motion,
  })

  const listeners: Array<() => void> = []
  if (typeof window !== 'undefined' && typeof window.matchMedia === 'function') {
    const watch = (query: string, onChange: () => void) => {
      try {
        const mql = window.matchMedia(query)
        mql.addEventListener('change', onChange)
        listeners.push(() => mql.removeEventListener('change', onChange))
      } catch {
        // Unsupported media query in older WebKit.
      }
    }

    const syncSystem = () => {
      systemDark = queryMatches('(prefers-color-scheme: dark)')
      systemHighContrast =
        queryMatches('(prefers-contrast: more)') || queryMatches('(forced-colors: active)')
      systemReducedMotion = queryMatches('(prefers-reduced-motion: reduce)')
    }

    watch('(prefers-color-scheme: dark)', syncSystem)
    watch('(prefers-contrast: more)', syncSystem)
    watch('(forced-colors: active)', syncSystem)
    watch('(prefers-reduced-motion: reduce)', syncSystem)
  }

  const stopEffect = $effect.root(() => {
    $effect(() => {
      const next: ResolvedAppearance = {
        theme: resolvedState.theme,
        contrast: resolvedState.contrast,
        density: resolvedState.density,
        motion: resolvedState.motion,
      }
      applyToDom(next)
      syncNativeWindowTheme(next.theme)
    })
  })

  cleanupRoot = () => {
    stopEffect()
    for (const off of listeners) off()
    cleanupRoot = null
  }
  return cleanupRoot
}
