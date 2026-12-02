// Generates src/lib/craft/tokens/{tokens.css,tokens.ts,tokens.manifest.json} from the
// resolved token dumps in ../craft-libs/crates/theme/tests/dumps/tokens/.
// Run with --write (`npm run gen:tokens`) to regenerate; without --write (`npm run check:tokens`)
// it verifies the committed files match the dumps byte-for-byte.
// Zero npm dependencies.

import { createHash } from 'node:crypto'
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { dirname, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const SCRIPT_VERSION = 1
const MODES = ['light', 'dark']
const CONTRASTS = ['standard', 'high']
const DENSITIES = ['compact', 'comfortable']

// Easing curves copied from craft-libs/crates/theme/src/scale.rs (`impl Easing::bezier`).
const EASINGS = {
  standard: 'cubic-bezier(0.2, 0, 0, 1)',
  enter: 'cubic-bezier(0, 0, 0, 1)',
  exit: 'cubic-bezier(0.3, 0, 1, 1)',
}

const FONT_SLOTS = {
  ui: { family: 'var(--dc-font-ui)', weight: '400' },
  ui_semibold: { family: 'var(--dc-font-ui)', weight: '600' },
  mono: { family: 'var(--dc-font-mono)', weight: '400' },
}

const COLOR_PREFIXES = new Set([
  'surface',
  'text',
  'line',
  'accent',
  'status',
  'state',
  'overlay',
  'data',
  'caption',
  'edge',
])

const PX_PREFIXES = new Set(['space', 'size'])

const SHAPE_STRING_KEYS = new Set(['shape.edge', 'shape.knob', 'shape.wells', 'shape.grip.mark'])
const SHAPE_INT_KEYS = new Set(['shape.grip.count'])
const SHAPE_PX_KEYS = new Set([
  'shape.grip.length',
  'shape.grip.width',
  'shape.grip.gap',
  'shape.locator.cell',
  'shape.locator.square',
])

const STROKE_PX_KEYS = new Set([
  'stroke.thin',
  'stroke.medium',
  'stroke.thick',
  'stroke.heavy',
  'stroke.focus',
  'stroke.dash',
  'stroke.dash_gap',
])
const STROKE_FLOAT_KEYS = new Set(['stroke.icon'])

const TYPE_ROLES = [
  'caption',
  'label',
  'body',
  'body_strong',
  'title',
  'heading',
  'body_large',
  'mono',
  'display',
]

const ELEVATION_LEVELS = ['popup', 'floating', 'knob']
const MOTION_NAMES = ['hover', 'open', 'move', 'caret', 'outline']

const scriptDir = dirname(fileURLToPath(import.meta.url))
const appDir = resolve(scriptDir, '..')
const repoRoot = resolve(appDir, '..')
const dumpsDir = resolve(repoRoot, 'craft-libs/crates/theme/tests/dumps/tokens')
const outDir = resolve(appDir, 'src/lib/craft/tokens')

const writeMode = process.argv.includes('--write')

function kebab(str) {
  return str.replace(/[._]/g, '-')
}

function camel(str) {
  return str.replace(/_([a-z0-9])/g, (_, ch) => ch.toUpperCase())
}

function normalizeColor(hex, key) {
  const m = /^#([0-9a-f]{6})([0-9a-f]{2})$/i.exec(hex)
  if (!m) {
    throw new Error(`Invalid color value "${hex}" for key "${key}"`)
  }
  const rgb = m[1].toLowerCase()
  const aa = m[2].toLowerCase()
  return aa === 'ff' ? `#${rgb}` : `#${rgb}${aa}`
}

function parseShadowRgb(hex, key) {
  const m = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})[0-9a-f]{2}$/i.exec(hex)
  if (!m) {
    throw new Error(`Invalid shadow hex "${hex}" for key "${key}"`)
  }
  return [parseInt(m[1], 16), parseInt(m[2], 16), parseInt(m[3], 16)]
}

function assertNumber(raw, key) {
  if (!/^-?\d+(?:\.\d+)?$/.test(raw)) {
    throw new Error(`Expected numeric value for "${key}", got "${raw}"`)
  }
  return Number(raw)
}

function parseDump(filePath) {
  const content = readFileSync(filePath, 'utf8')
  const sha256 = createHash('sha256').update(content, 'utf8').digest('hex')
  const entries = new Map()

  for (const rawLine of content.split(/\r?\n/)) {
    const line = rawLine.trim()
    if (!line || line.startsWith('#')) continue
    const eq = line.indexOf(' = ')
    if (eq === -1) {
      throw new Error(`Malformed line in ${filePath}: ${line}`)
    }
    const key = line.slice(0, eq)
    const value = line.slice(eq + 3)
    if (key === 'warning') continue
    if (entries.has(key)) {
      throw new Error(`Duplicate key "${key}" in ${filePath}`)
    }
    entries.set(key, value)
  }

  return { sha256, entries }
}

function classifyAndFormat(key, value) {
  const parts = key.split('.')
  const root = parts[0]

  if (COLOR_PREFIXES.has(root)) {
    return {
      group: 'theme',
      cssVar: `--dc-${kebab(key)}`,
      cssVal: normalizeColor(value, key),
    }
  }

  if (root === 'shape') {
    if (parts[1] === 'radius' && parts.length === 3) {
      const n = assertNumber(value, key)
      return {
        group: 'density',
        cssVar: `--dc-radius-${kebab(parts[2])}`,
        cssVal: `${n}px`,
        jsSection: 'radius',
        jsPath: [parts[2]],
        jsVal: n,
      }
    }
    if (SHAPE_STRING_KEYS.has(key)) {
      return {
        group: 'const',
        cssVar: `--dc-${kebab(key)}`,
        cssVal: value,
      }
    }
    if (SHAPE_INT_KEYS.has(key)) {
      const n = assertNumber(value, key)
      return {
        group: 'const',
        cssVar: `--dc-${kebab(key)}`,
        cssVal: `${n}`,
      }
    }
    if (SHAPE_PX_KEYS.has(key)) {
      const n = assertNumber(value, key)
      return {
        group: 'const',
        cssVar: `--dc-${kebab(key)}`,
        cssVal: `${n}px`,
      }
    }
    throw new Error(`Unknown shape token key: "${key}"`)
  }

  if (PX_PREFIXES.has(root)) {
    const n = assertNumber(value, key)
    return {
      group: 'density',
      cssVar: `--dc-${kebab(key)}`,
      cssVal: `${n}px`,
      jsSection: root,
      jsPath: parts.slice(1),
      jsVal: n,
    }
  }

  if (root === 'stroke') {
    if (STROKE_PX_KEYS.has(key)) {
      const n = assertNumber(value, key)
      return {
        group: 'const',
        cssVar: `--dc-${kebab(key)}`,
        cssVal: `${n}px`,
        jsSection: 'stroke',
        jsPath: parts.slice(1),
        jsVal: n,
      }
    }
    if (STROKE_FLOAT_KEYS.has(key)) {
      const n = assertNumber(value, key)
      return {
        group: 'const',
        cssVar: `--dc-${kebab(key)}`,
        cssVal: `${n}`,
        jsSection: 'stroke',
        jsPath: parts.slice(1),
        jsVal: n,
      }
    }
    throw new Error(`Unknown stroke token key: "${key}"`)
  }

  if (root === 'typography' && parts.length === 3) {
    const [, role, prop] = parts
    if (!TYPE_ROLES.includes(role)) {
      throw new Error(`Unknown typography role "${role}" in "${key}"`)
    }
    const roleKebab = kebab(role)
    if (prop === 'size') {
      const n = assertNumber(value, key)
      return {
        group: 'density',
        cssVar: `--dc-type-${roleKebab}-size`,
        cssVal: `${n}px`,
        jsSection: 'type',
        jsPath: [role, 'size'],
        jsVal: n,
      }
    }
    if (prop === 'line_height') {
      const n = assertNumber(value, key)
      return {
        group: 'density',
        cssVar: `--dc-type-${roleKebab}-line`,
        cssVal: `${n}px`,
        jsSection: 'type',
        jsPath: [role, 'lineHeight'],
        jsVal: n,
      }
    }
    if (prop === 'font') {
      const slot = FONT_SLOTS[value]
      if (!slot) {
        throw new Error(`Unknown typography font slot "${value}" for "${key}"`)
      }
      return {
        group: 'type-font',
        role,
        roleKebab,
        familyVar: `--dc-type-${roleKebab}-family`,
        familyVal: slot.family,
        weightVar: `--dc-type-${roleKebab}-weight`,
        weightVal: slot.weight,
      }
    }
    throw new Error(`Unknown typography property "${prop}" in "${key}"`)
  }

  if (root === 'elevation' && parts.length === 3) {
    const [, level, prop] = parts
    if (!ELEVATION_LEVELS.includes(level)) {
      throw new Error(`Unknown elevation level "${level}" in "${key}"`)
    }
    if (!['offset', 'blur', 'spread', 'alpha'].includes(prop)) {
      throw new Error(`Unknown elevation property "${prop}" in "${key}"`)
    }
    return { group: 'elevation', level, prop, value }
  }

  if (root === 'motion') {
    if (key === 'motion.reduced') {
      if (value !== 'true' && value !== 'false') {
        throw new Error(`Unexpected motion.reduced value "${value}"`)
      }
      return {
        group: 'motion-reduced',
        cssVar: '--dc-motion-reduced',
        cssVal: value === 'true' ? '1' : '0',
      }
    }
    if (parts.length === 3 && MOTION_NAMES.includes(parts[1])) {
      const [, name, prop] = parts
      if (prop === 'millis') {
        const n = assertNumber(value, key)
        return {
          group: 'motion-millis',
          cssVar: `--dc-motion-${kebab(name)}`,
          cssVal: `${n}ms`,
        }
      }
      if (prop === 'easing') {
        if (!Object.hasOwn(EASINGS, value)) {
          throw new Error(`Unknown motion easing "${value}" for "${key}"`)
        }
        return {
          group: 'motion-ease',
          cssVar: `--dc-motion-${kebab(name)}-ease`,
          cssVal: `var(--dc-ease-${value})`,
        }
      }
    }
    throw new Error(`Unknown motion token key: "${key}"`)
  }

  throw new Error(`Unknown token key: "${key}"`)
}

function setNested(obj, path, value) {
  let cur = obj
  for (let i = 0; i < path.length - 1; i++) {
    const seg = camel(path[i])
    if (!(seg in cur)) cur[seg] = {}
    cur = cur[seg]
  }
  cur[camel(path[path.length - 1])] = value
}

function buildElevationShadows(entries) {
  const shadowRgb = parseShadowRgb(entries.get('surface.shadow'), 'surface.shadow')
  const shadows = []
  for (const level of ELEVATION_LEVELS) {
    const offsetRaw = entries.get(`elevation.${level}.offset`)
    const blurRaw = entries.get(`elevation.${level}.blur`)
    const spreadRaw = entries.get(`elevation.${level}.spread`)
    const alphaRaw = entries.get(`elevation.${level}.alpha`)
    if (!offsetRaw || !blurRaw || !spreadRaw || !alphaRaw) {
      throw new Error(`Incomplete elevation tokens for level "${level}"`)
    }
    const offsetParts = offsetRaw.trim().split(/\s+/)
    if (offsetParts.length !== 2) {
      throw new Error(`Invalid elevation.${level}.offset "${offsetRaw}"`)
    }
    const ox = assertNumber(offsetParts[0], `elevation.${level}.offset`)
    const oy = assertNumber(offsetParts[1], `elevation.${level}.offset`)
    const blur = assertNumber(blurRaw, `elevation.${level}.blur`)
    const spread = assertNumber(spreadRaw, `elevation.${level}.spread`)
    const alpha = assertNumber(alphaRaw, `elevation.${level}.alpha`)
    const px = (n) => (n === 0 ? '0' : `${n}px`)
    shadows.push({
      cssVar: `--dc-shadow-${level}`,
      cssVal: `${px(ox)} ${px(oy)} ${px(blur)} ${px(spread)} rgba(${shadowRgb[0]}, ${shadowRgb[1]}, ${shadowRgb[2]}, ${alpha})`,
    })
  }
  return shadows
}

function main() {
  if (!existsSync(dumpsDir)) {
    throw new Error(`Dumps directory not found: ${dumpsDir}`)
  }

  const manifestInputs = {}
  const dumps = new Map()

  for (const mode of MODES) {
    for (const contrast of CONTRASTS) {
      for (const density of DENSITIES) {
        const fileName = `artcraft-${mode}-${contrast}-${density}.txt`
        const filePath = resolve(dumpsDir, fileName)
        if (!existsSync(filePath)) {
          throw new Error(`Missing token dump: ${filePath}`)
        }
        const parsed = parseDump(filePath)
        manifestInputs[`${mode}-${contrast}-${density}`] = parsed.sha256
        dumps.set(`${mode}:${contrast}:${density}`, parsed.entries)
      }
    }
  }

  const baseEntries = dumps.get('light:standard:compact')
  const baseKeys = [...baseEntries.keys()]

  // Verify every dump has the exact same set of keys.
  for (const [id, entries] of dumps) {
    const keys = [...entries.keys()]
    if (keys.length !== baseKeys.length || keys.some((k, i) => k !== baseKeys[i])) {
      throw new Error(`Key set mismatch in dump ${id}`)
    }
  }

  // Classify every key using light:standard:compact, and collect constant / density / theme groups.
  const allTokenNames = new Set()
  const constVars = []
  const motionMillisVars = []
  const motionEaseVars = []
  const typeFontVars = []
  const motionReducedDefault = []

  for (const key of baseKeys) {
    const item = classifyAndFormat(key, baseEntries.get(key))
    if (item.group === 'const') {
      allTokenNames.add(item.cssVar)
      constVars.push([item.cssVar, item.cssVal])
    } else if (item.group === 'motion-millis') {
      allTokenNames.add(item.cssVar)
      motionMillisVars.push([item.cssVar, item.cssVal])
    } else if (item.group === 'motion-ease') {
      allTokenNames.add(item.cssVar)
      motionEaseVars.push([item.cssVar, item.cssVal])
    } else if (item.group === 'motion-reduced') {
      allTokenNames.add(item.cssVar)
      motionReducedDefault.push([item.cssVar, item.cssVal])
    } else if (item.group === 'type-font') {
      allTokenNames.add(item.familyVar)
      allTokenNames.add(item.weightVar)
      typeFontVars.push([item.familyVar, item.familyVal])
      typeFontVars.push([item.weightVar, item.weightVal])
    }
  }

  for (const easingName of Object.keys(EASINGS)) {
    allTokenNames.add(`--dc-ease-${easingName}`)
  }

  // Verify constants don't secretly vary across dumps.
  for (const [id, entries] of dumps) {
    for (const key of baseKeys) {
      const item = classifyAndFormat(key, entries.get(key))
      if (
        item.group === 'const' ||
        item.group === 'motion-millis' ||
        item.group === 'motion-ease' ||
        item.group === 'motion-reduced' ||
        item.group === 'type-font'
      ) {
        const baseVal = baseEntries.get(key)
        if (entries.get(key) !== baseVal) {
          throw new Error(`Expected constant key "${key}" varied in ${id}: "${entries.get(key)}" !== "${baseVal}"`)
        }
      }
    }
  }

  // Build theme blocks (mode x contrast), verifying density invariance for colors/elevation.
  const themeBlocks = []
  for (const mode of MODES) {
    for (const contrast of CONTRASTS) {
      const compactEntries = dumps.get(`${mode}:${contrast}:compact`)
      const comfortableEntries = dumps.get(`${mode}:${contrast}:comfortable`)
      const vars = []

      for (const key of baseKeys) {
        const item = classifyAndFormat(key, compactEntries.get(key))
        if (item.group === 'theme') {
          if (comfortableEntries.get(key) !== compactEntries.get(key)) {
            throw new Error(`Theme key "${key}" varied with density for ${mode}:${contrast}`)
          }
          allTokenNames.add(item.cssVar)
          vars.push([item.cssVar, item.cssVal])
        }
      }

      const shadows = buildElevationShadows(compactEntries)
      for (const s of shadows) {
        allTokenNames.add(s.cssVar)
        vars.push([s.cssVar, s.cssVal])
      }

      const selector =
        mode === 'light' && contrast === 'standard'
          ? ':root,\n:root[data-theme="light"]'
          : contrast === 'standard'
            ? `:root[data-theme="${mode}"]`
            : `:root[data-theme="${mode}"][data-contrast="high"]`

      themeBlocks.push({ selector, vars })
    }
  }

  // Build density blocks + SIZES JS object, verifying theme invariance for density tokens.
  const densityBlocks = []
  const sizesJs = {}
  for (const density of DENSITIES) {
    const refEntries = dumps.get(`light:standard:${density}`)
    const vars = []
    const jsObj = {}

    for (const key of baseKeys) {
      const item = classifyAndFormat(key, refEntries.get(key))
      if (item.group === 'density') {
        for (const mode of MODES) {
          for (const contrast of CONTRASTS) {
            const otherVal = dumps.get(`${mode}:${contrast}:${density}`).get(key)
            if (otherVal !== refEntries.get(key)) {
              throw new Error(`Density key "${key}" varied with theme ${mode}:${contrast} in ${density}`)
            }
          }
        }
        allTokenNames.add(item.cssVar)
        vars.push([item.cssVar, item.cssVal])
        if (item.jsSection) {
          setNested(jsObj, [item.jsSection, ...item.jsPath], item.jsVal)
        }
      } else if (item.jsSection === 'stroke') {
        setNested(jsObj, [item.jsSection, ...item.jsPath], item.jsVal)
      }
    }

    const selector =
      density === 'compact'
        ? ':root,\n:root[data-density="compact"]'
        : `:root[data-density="${density}"]`
    densityBlocks.push({ selector, vars })
    sizesJs[density] = jsObj
  }

  // Render tokens.css
  const cssLines = [
    '/* GERADO por scripts/gen-tokens.mjs — não editar */',
    '/* Baseado nos tokens resolvidos do sistema Craft (storytold/craft-libs, MIT OR Apache-2.0). */',
    '',
    ':root {',
    '  /* Easing curves from craft-libs/crates/theme/src/scale.rs (impl Easing::bezier) */',
    `  --dc-ease-standard: ${EASINGS.standard};`,
    `  --dc-ease-enter: ${EASINGS.enter};`,
    `  --dc-ease-exit: ${EASINGS.exit};`,
    '',
  ]

  for (const [k, v] of [...motionMillisVars, ...motionEaseVars, ...motionReducedDefault]) {
    cssLines.push(`  ${k}: ${v};`)
  }
  cssLines.push('')
  for (const [k, v] of typeFontVars) {
    cssLines.push(`  ${k}: ${v};`)
  }
  cssLines.push('')
  for (const [k, v] of constVars) {
    cssLines.push(`  ${k}: ${v};`)
  }
  cssLines.push('}', '')

  for (const block of themeBlocks) {
    cssLines.push(`${block.selector} {`)
    for (const [k, v] of block.vars) {
      cssLines.push(`  ${k}: ${v};`)
    }
    cssLines.push('}', '')
  }

  for (const block of densityBlocks) {
    cssLines.push(`${block.selector} {`)
    for (const [k, v] of block.vars) {
      cssLines.push(`  ${k}: ${v};`)
    }
    cssLines.push('}', '')
  }

  cssLines.push(
    ':root[data-motion="reduced"] {',
    ...motionMillisVars.map(([k]) => `  ${k}: 0ms;`),
    '  --dc-motion-reduced: 1;',
    '}',
    '',
    '@media (prefers-reduced-motion: reduce) {',
    '  :root:not([data-motion="full"]) {',
    ...motionMillisVars.map(([k]) => `    ${k}: 0ms;`),
    '    --dc-motion-reduced: 1;',
    '  }',
    '}',
    '',
  )

  for (const role of TYPE_ROLES) {
    const roleKebab = kebab(role)
    cssLines.push(
      `.dc-type-${roleKebab} {`,
      `  font-family: var(--dc-type-${roleKebab}-family);`,
      `  font-size: var(--dc-type-${roleKebab}-size);`,
      `  line-height: var(--dc-type-${roleKebab}-line);`,
      `  font-weight: var(--dc-type-${roleKebab}-weight);`,
      '}',
      '',
    )
  }

  const tokensCss = cssLines.join('\n')

  // Render tokens.ts
  const sortedNames = [...allTokenNames].sort()
  const tsLines = [
    '// GERADO por scripts/gen-tokens.mjs — não editar',
    '// Baseado nos tokens resolvidos do sistema Craft (storytold/craft-libs, MIT OR Apache-2.0).',
    '',
    'export const TOKEN_NAMES = [',
    ...sortedNames.map((n) => `  '${n}',`),
    '] as const',
    '',
    'export type TokenName = (typeof TOKEN_NAMES)[number]',
    '',
    'export function cssVar(name: TokenName): `var(${TokenName})` {',
    '  return `var(${name})`',
    '}',
    '',
    `export type Density = 'compact' | 'comfortable'`,
    '',
    `export const SIZES = ${JSON.stringify(sizesJs, null, 2)} as const`,
    '',
  ]
  const tokensTs = tsLines.join('\n')

  // Render tokens.manifest.json
  const manifest = {
    version: SCRIPT_VERSION,
    inputs: manifestInputs,
    tokenCount: sortedNames.length,
  }
  const manifestJson = JSON.stringify(manifest, null, 2) + '\n'

  const targets = [
    [resolve(outDir, 'tokens.css'), tokensCss],
    [resolve(outDir, 'tokens.ts'), tokensTs],
    [resolve(outDir, 'tokens.manifest.json'), manifestJson],
  ]

  if (writeMode) {
    mkdirSync(outDir, { recursive: true })
    for (const [path, content] of targets) {
      writeFileSync(path, content, 'utf8')
    }
    console.log(`Generated ${sortedNames.length} tokens in ${outDir}`)
    return
  }

  // Check mode
  let stale = false
  for (const [path, expected] of targets) {
    if (!existsSync(path)) {
      console.error(`Missing generated file: ${path}`)
      stale = true
      continue
    }
    const actual = readFileSync(path, 'utf8')
    if (actual !== expected) {
      console.error(`Stale generated file: ${path}`)
      stale = true
    }
  }
  if (stale) {
    console.error('Run `npm run gen:tokens` in app/ to regenerate.')
    process.exit(1)
  }
  console.log(`Verified ${sortedNames.length} tokens up to date.`)
}

main()
