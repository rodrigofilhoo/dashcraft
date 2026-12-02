// Design-lint do DashCraft (equivalente ao craft-design-lint).
// Analisa .svelte, .css e .ts/.js com `svelte/compiler` + scanner léxico TS,
// aplica marcadores `design: allow(...)`, `design: allow-start(...)`/`allow-end`,
// constantes `--dc-const-*` / `design: const` e baseline por arquivo × regra.
//
// Uso:
//   node scripts/design-lint.mjs [--config <path>] [--summary] [--deny-unused]
//                                [--baseline [<path>]] [--write-baseline [<path>]]
// Códigos de saída: 0 = limpo, 1 = achados / regressão de baseline, 2 = erro de configuração.

import { existsSync, readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs'
import { dirname, relative, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { parse as parseSvelte, parseCss } from 'svelte/compiler'

const SCRIPT_DIR = dirname(fileURLToPath(import.meta.url))
const APP_ROOT = resolve(SCRIPT_DIR, '..')

const KNOWN_RULES = new Set([
  'parse',
  'raw-colour/literal',
  'raw-colour/const',
  'literal-size/markup',
  'literal-size/calc',
  'literal-size/radius',
  'style-mutation',
  'primitive/bypass',
  'tooltip/stock',
  'token/unknown',
  'token/legacy',
  'marker/empty',
  'marker/unused',
  'marker/invalid',
])

const RULE_FAMILIES = new Set(['raw-colour', 'literal-size', 'token', 'marker'])
const UNMARKABLE_RULES = new Set(['parse', 'marker/empty', 'marker/unused', 'marker/invalid'])

const LEGACY_TOKEN_RE =
  /^--(?:color-[a-z0-9-]+|font-(?:ui|mono)|titlebar-height|ribbon-tabs-height|ribbon-body-height|rail-width|statusbar-height|pagetabs-height|pane-width|pane-strip-width)$/

const HEX_COLOR_RE = /#(?:[0-9a-fA-F]{8}|[0-9a-fA-F]{6}|[0-9a-fA-F]{4}|[0-9a-fA-F]{3})\b/g
const COLOR_FN_RE = /\b(?:rgb|rgba|hsl|hsla|hwb|lab|lch|oklab|oklch|color)\s*\(/gi
const UNIT_LITERAL_RE = /(?<![\w$-])\d*\.?\d+(?:px|pt|rem|em)\b/gi
const VAR_RE = /var\(\s*(--[a-zA-Z0-9_-]+)/g

const CSS_COLOR_PROPERTIES = new Set([
  'color',
  'background',
  'background-color',
  'background-image',
  'border',
  'border-color',
  'border-top',
  'border-right',
  'border-bottom',
  'border-left',
  'border-top-color',
  'border-right-color',
  'border-bottom-color',
  'border-left-color',
  'border-block',
  'border-block-color',
  'border-inline',
  'border-inline-color',
  'outline',
  'outline-color',
  'fill',
  'stroke',
  'box-shadow',
  'text-shadow',
  'text-decoration-color',
  'caret-color',
  'accent-color',
  'scrollbar-color',
  'stop-color',
  'flood-color',
  'lighting-color',
])

const CSS_NAMED_COLORS = new Set([
  'aliceblue', 'antiquewhite', 'aqua', 'aquamarine', 'azure', 'beige', 'bisque', 'black',
  'blanchedalmond', 'blue', 'blueviolet', 'brown', 'burlywood', 'cadetblue', 'chartreuse',
  'chocolate', 'coral', 'cornflowerblue', 'cornsilk', 'crimson', 'cyan', 'darkblue', 'darkcyan',
  'darkgoldenrod', 'darkgray', 'darkgreen', 'darkgrey', 'darkkhaki', 'darkmagenta',
  'darkolivegreen', 'darkorange', 'darkorchid', 'darkred', 'darksalmon', 'darkseagreen',
  'darkslateblue', 'darkslategray', 'darkslategrey', 'darkturquoise', 'darkviolet', 'deeppink',
  'deepskyblue', 'dimgray', 'dimgrey', 'dodgerblue', 'firebrick', 'floralwhite', 'forestgreen',
  'fuchsia', 'gainsboro', 'ghostwhite', 'gold', 'goldenrod', 'gray', 'green', 'greenyellow',
  'grey', 'honeydew', 'hotpink', 'indianred', 'indigo', 'ivory', 'khaki', 'lavender',
  'lavenderblush', 'lawngreen', 'lemonchiffon', 'lightblue', 'lightcoral', 'lightcyan',
  'lightgoldenrodyellow', 'lightgray', 'lightgreen', 'lightgrey', 'lightpink', 'lightsalmon',
  'lightseagreen', 'lightskyblue', 'lightslategray', 'lightslategrey', 'lightsteelblue',
  'lightyellow', 'lime', 'limegreen', 'linen', 'magenta', 'maroon', 'mediumaquamarine',
  'mediumblue', 'mediumorchid', 'mediumpurple', 'mediumseagreen', 'mediumslateblue',
  'mediumspringgreen', 'mediumturquoise', 'mediumvioletred', 'midnightblue', 'mintcream',
  'mistyrose', 'moccasin', 'navajowhite', 'navy', 'oldlace', 'olive', 'olivedrab', 'orange',
  'orangered', 'orchid', 'palegoldenrod', 'palegreen', 'paleturquoise', 'palevioletred',
  'papayawhip', 'peachpuff', 'peru', 'pink', 'plum', 'powderblue', 'purple', 'rebeccapurple',
  'red', 'rosybrown', 'royalblue', 'saddlebrown', 'salmon', 'sandybrown', 'seagreen', 'seashell',
  'sienna', 'silver', 'skyblue', 'slateblue', 'slategray', 'slategrey', 'snow', 'springgreen',
  'steelblue', 'tan', 'teal', 'thistle', 'tomato', 'turquoise', 'violet', 'wheat', 'white',
  'whitesmoke', 'yellow', 'yellowgreen',
])

const BYPASS_TAGS = new Set(['button', 'input', 'select', 'textarea', 'dialog'])
const INTERACTIVE_TAGS = new Set(['button', 'a', 'input', 'select', 'textarea', 'summary'])
const INTERACTIVE_ROLES = new Set([
  'button', 'link', 'menuitem', 'menuitemcheckbox', 'menuitemradio', 'tab',
  'checkbox', 'radio', 'switch', 'combobox', 'option',
])
const INTERACTIVE_COMPONENTS = new Set([
  'Button', 'IconButton', 'ToggleButton', 'SplitButton', 'Link',
  'TextField', 'TextArea', 'NumberField', 'SearchField',
  'Select', 'ComboBox', 'Checkbox', 'Radio', 'Switch', 'Slider',
  'MenuItem', 'Tab', 'ListRow', 'TreeRow', 'RibbonButton', 'CaptionButton',
])

function usage() {
  console.error(
    'Uso: node scripts/design-lint.mjs [--config <path>] [--summary] [--deny-unused] [--baseline [<path>]] [--write-baseline [<path>]]',
  )
  process.exit(2)
}

function parseArgs(argv) {
  const opts = {
    configPath: resolve(APP_ROOT, 'design-lint.config.json'),
    summary: false,
    denyUnused: false,
    baseline: null,
    writeBaseline: null,
  }
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i]
    if (arg === '--summary') {
      opts.summary = true
    } else if (arg === '--deny-unused') {
      opts.denyUnused = true
    } else if (arg === '--config') {
      const next = argv[++i]
      if (!next || next.startsWith('--')) usage()
      opts.configPath = resolve(process.cwd(), next)
    } else if (arg === '--baseline') {
      const next = argv[i + 1]
      if (next && !next.startsWith('--')) {
        opts.baseline = next
        i++
      } else {
        opts.baseline = true
      }
    } else if (arg === '--write-baseline') {
      const next = argv[i + 1]
      if (next && !next.startsWith('--')) {
        opts.writeBaseline = next
        i++
      } else {
        opts.writeBaseline = true
      }
    } else {
      usage()
    }
  }
  if (opts.baseline && opts.writeBaseline) {
    console.error('design-lint: use --baseline ou --write-baseline, não ambos')
    process.exit(2)
  }
  return opts
}

function isValidSelector(selector) {
  return selector === '*' || KNOWN_RULES.has(selector) || RULE_FAMILIES.has(selector)
}

function selectorMatches(selector, rule) {
  if (selector === '*') return !UNMARKABLE_RULES.has(rule)
  if (selector === rule) return true
  if (RULE_FAMILIES.has(selector)) return rule.startsWith(`${selector}/`)
  return false
}

function loadConfig(configPath) {
  if (!existsSync(configPath)) {
    console.error(`design-lint: configuração não encontrada: ${configPath}`)
    process.exit(2)
  }
  let raw
  try {
    raw = JSON.parse(readFileSync(configPath, 'utf8'))
  } catch (err) {
    console.error(`design-lint: erro ao ler ${configPath}: ${err.message}`)
    process.exit(2)
  }
  if (!raw || typeof raw !== 'object' || !Array.isArray(raw.paths) || raw.paths.length === 0) {
    console.error(`design-lint: "paths" deve ser um array não vazio em ${configPath}`)
    process.exit(2)
  }
  const exempt = Array.isArray(raw.exempt) ? raw.exempt : []
  for (const item of exempt) {
    if (!item || typeof item.path !== 'string' || !Array.isArray(item.rules) || item.rules.length === 0) {
      console.error(`design-lint: entrada "exempt" inválida em ${configPath}`)
      process.exit(2)
    }
    if (typeof item.reason !== 'string' || item.reason.trim().length < 3) {
      console.error(`design-lint: entrada "exempt" para "${item.path}" exige "reason" (>= 3 caracteres)`)
      process.exit(2)
    }
    for (const r of item.rules) {
      if (typeof r !== 'string' || !isValidSelector(r)) {
        console.error(`design-lint: regra desconhecida "${r}" em exempt "${item.path}"`)
        process.exit(2)
      }
    }
  }
  const severity = {}
  if (raw.severity && typeof raw.severity === 'object') {
    for (const [rule, level] of Object.entries(raw.severity)) {
      if (!KNOWN_RULES.has(rule) || (level !== 'error' && level !== 'warn')) {
        console.error(`design-lint: severity inválida para "${rule}": "${level}"`)
        process.exit(2)
      }
      severity[rule] = level
    }
  }
  return {
    baseDir: dirname(configPath),
    paths: raw.paths,
    ignore: Array.isArray(raw.ignore) ? raw.ignore : [],
    baseline: typeof raw.baseline === 'string' ? raw.baseline : 'design-lint.baseline.json',
    severity,
    exempt,
  }
}

function loadKnownTokens(baseDir) {
  const known = new Set()
  const tokensTs = resolve(baseDir, 'src/lib/craft/tokens/tokens.ts')
  if (existsSync(tokensTs)) {
    const src = readFileSync(tokensTs, 'utf8')
    for (const m of src.matchAll(/'(--dc-[a-z0-9-]+)'/g)) {
      known.add(m[1])
    }
  }
  for (const cssRel of ['src/lib/craft/tokens/app.css', 'src/lib/craft/tokens/report.css']) {
    const cssPath = resolve(baseDir, cssRel)
    if (existsSync(cssPath)) {
      const src = readFileSync(cssPath, 'utf8')
      for (const m of src.matchAll(/(--dc-[a-z0-9-]+)\s*:/g)) {
        known.add(m[1])
      }
    }
  }
  return known
}

function globToRegex(pattern) {
  const normalized = pattern.replace(/\\/g, '/')
  if (normalized.endsWith('/**')) {
    const base = normalized.slice(0, -3).replace(/[.+^${}()|[\]\\]/g, '\\$&')
    return new RegExp(`^${base}(?:/.*)?$`)
  }
  const escaped = normalized
    .replace(/[.+^${}()|[\]\\]/g, '\\$&')
    .replace(/\*\*\//g, '(?:.+/)?')
    .replace(/\*\*/g, '.*')
    .replace(/\*/g, '[^/]*')
  return new RegExp(`^${escaped}$`)
}

function normalizeRel(baseDir, fullPath) {
  return relative(baseDir, fullPath).replace(/\\/g, '/')
}

function collectFiles(config) {
  const ignoreMatchers = config.ignore.map(globToRegex)
  const files = []
  const exts = new Set(['.svelte', '.css', '.ts', '.js', '.mjs'])

  function isIgnored(rel) {
    if (rel === 'node_modules' || rel.startsWith('node_modules/') || rel.includes('/node_modules/')) return true
    if (rel === 'dist' || rel.startsWith('dist/')) return true
    return ignoreMatchers.some((re) => re.test(rel))
  }

  function visit(absPath) {
    const rel = normalizeRel(config.baseDir, absPath)
    if (isIgnored(rel)) return
    const st = statSync(absPath)
    if (st.isDirectory()) {
      for (const entry of readdirSync(absPath)) {
        visit(resolve(absPath, entry))
      }
      return
    }
    const dot = absPath.lastIndexOf('.')
    const ext = dot >= 0 ? absPath.slice(dot) : ''
    if (exts.has(ext)) {
      files.push({ absPath, relPath: rel, ext })
    }
  }

  for (const p of config.paths) {
    const abs = resolve(config.baseDir, p)
    if (!existsSync(abs)) {
      console.error(`design-lint: caminho configurado não existe: ${p}`)
      process.exit(2)
    }
    visit(abs)
  }
  files.sort((a, b) => a.relPath.localeCompare(b.relPath))
  return files
}

function computeLineStarts(src) {
  const starts = [0]
  for (let i = 0; i < src.length; i++) {
    if (src.charCodeAt(i) === 10) starts.push(i + 1)
  }
  return starts
}

function posToLineCol(lineStarts, offset) {
  let lo = 0
  let hi = lineStarts.length - 1
  while (lo <= hi) {
    const mid = (lo + hi) >> 1
    if (lineStarts[mid] <= offset) lo = mid + 1
    else hi = mid - 1
  }
  return { line: hi + 1, column: offset - lineStarts[hi] + 1 }
}

function buildExemptPredicate(config, relPath) {
  const matched = config.exempt.filter(
    (ex) => relPath === ex.path || relPath.startsWith(`${ex.path.replace(/\/+$/, '')}/`),
  )
  return (rule) => matched.some((ex) => ex.rules.some((sel) => selectorMatches(sel, rule)))
}

function nextCodeLine(lines, fromLine) {
  for (let line = fromLine + 1; line <= lines.length; line++) {
    const trimmed = lines[line - 1].trim()
    if (!trimmed) continue
    if (trimmed.startsWith('//') || trimmed.startsWith('/*') || trimmed.startsWith('*') || trimmed.startsWith('<!--')) {
      continue
    }
    return line
  }
  return null
}

function parseMarkerDirectives(comments, lines) {
  const sorted = [...comments].sort((a, b) => a.startLine - b.startLine || a.column - b.column)
  const markers = []
  const openStack = []

  for (const c of sorted) {
    const text = c.text.trim()
    if (!text.includes('design:')) continue

    // Ignorar marcadores de constante (`design: const`)
    if (/^design:\s*const\b/.test(text)) continue

    const startMatch = text.match(/design:\s*allow-start\(([^)]*)\)/)
    if (startMatch) {
      const parsed = parseRuleAndReason(startMatch[1])
      const marker = {
        kind: 'block',
        startLine: c.startLine,
        endLine: c.endLine,
        column: c.column,
        rules: parsed.rules,
        problem: parsed.problem,
        used: false,
      }
      markers.push(marker)
      openStack.push(marker)
      continue
    }

    if (/design:\s*allow-end\b/.test(text)) {
      const open = openStack.pop()
      if (!open) {
        markers.push({
          kind: 'orphan-end',
          startLine: c.startLine,
          endLine: c.startLine,
          column: c.column,
          rules: [],
          problem: ['marker/invalid', 'marcador design: allow-end sem design: allow-start correspondente'],
          used: true,
        })
      } else {
        open.endLine = c.endLine
      }
      continue
    }

    const allowMatch = text.match(/design:\s*allow\(([^)]*)\)/)
    if (allowMatch) {
      const parsed = parseRuleAndReason(allowMatch[1])
      const lineText = lines[c.startLine - 1] ?? ''
      const beforeComment = lineText.slice(0, Math.max(0, c.column - 1)).trim()
      let targetStart = c.startLine
      let targetEnd = c.endLine
      if (!beforeComment) {
        const nextLine = nextCodeLine(lines, c.endLine)
        targetStart = nextLine ?? -1
        targetEnd = nextLine ?? -1
      }
      markers.push({
        kind: beforeComment ? 'line' : 'next',
        markerLine: c.startLine,
        startLine: targetStart,
        endLine: targetEnd,
        column: c.column,
        rules: parsed.rules,
        problem: parsed.problem,
        used: false,
      })
      continue
    }

    if (/design:\s*allow\b/.test(text)) {
      markers.push({
        kind: 'invalid',
        markerLine: c.startLine,
        startLine: -1,
        endLine: -1,
        column: c.column,
        rules: [],
        problem: ['marker/invalid', 'sintaxe de marcador inválida; use design: allow(regra, motivo)'],
        used: true,
      })
    }
  }

  for (const unclosed of openStack) {
    unclosed.problem = ['marker/invalid', 'marcador design: allow-start sem design: allow-end correspondente']
    unclosed.endLine = unclosed.startLine
  }

  return markers
}

function parseRuleAndReason(inner) {
  const commaIdx = inner.indexOf(',')
  if (commaIdx < 0) {
    const maybeRule = inner.trim()
    if (maybeRule && isValidSelector(maybeRule)) {
      return {
        rules: [maybeRule],
        problem: ['marker/empty', 'marcador design: allow exige motivo após vírgula (>= 3 caracteres)'],
      }
    }
    return {
      rules: [],
      problem: ['marker/invalid', 'marcador design: allow deve informar (regra, motivo)'],
    }
  }
  const rule = inner.slice(0, commaIdx).trim()
  const reason = inner.slice(commaIdx + 1).trim()
  if (!rule || !isValidSelector(rule)) {
    return {
      rules: [],
      problem: ['marker/invalid', `regra desconhecida no marcador: "${rule}"`],
    }
  }
  if (reason.length < 3) {
    return {
      rules: [rule],
      problem: ['marker/empty', 'motivo do marcador design: allow deve ter ao menos 3 caracteres'],
    }
  }
  return { rules: [rule], problem: null }
}

/**
 * Scanner léxico simples para JS/TS: extrai comentários (`//` e `/* ... *\/`) e
 * literais de string/template (`'...'`, `"..."`, `` `...` ``) ignorando regexes.
 */
function scanScript(src, baseOffset, lineStarts) {
  const comments = []
  const strings = []
  const n = src.length
  let i = 0
  let prevTokenType = 'start' // 'ident' | 'number' | 'close' | 'op' | 'start'

  while (i < n) {
    const ch = src[i]
    const next = src[i + 1]

    // Whitespace
    if (ch === ' ' || ch === '\t' || ch === '\n' || ch === '\r') {
      i++
      continue
    }

    // Line comment
    if (ch === '/' && next === '/') {
      const start = i
      i += 2
      while (i < n && src[i] !== '\n') i++
      const sLoc = posToLineCol(lineStarts, baseOffset + start)
      comments.push({
        text: src.slice(start + 2, i),
        startLine: sLoc.line,
        endLine: sLoc.line,
        column: sLoc.column,
      })
      continue
    }

    // Block comment
    if (ch === '/' && next === '*') {
      const start = i
      i += 2
      while (i < n && !(src[i] === '*' && src[i + 1] === '/')) i++
      const end = Math.min(n, i + 2)
      const sLoc = posToLineCol(lineStarts, baseOffset + start)
      const eLoc = posToLineCol(lineStarts, baseOffset + Math.max(start, end - 1))
      comments.push({
        text: src.slice(start + 2, i),
        startLine: sLoc.line,
        endLine: eLoc.line,
        column: sLoc.column,
      })
      i = end
      continue
    }

    // Regex literal heuristic
    if (ch === '/' && (prevTokenType === 'start' || prevTokenType === 'op')) {
      let j = i + 1
      let inClass = false
      let validRegex = false
      while (j < n && src[j] !== '\n') {
        if (src[j] === '\\') {
          j += 2
          continue
        }
        if (src[j] === '[') inClass = true
        else if (src[j] === ']') inClass = false
        else if (src[j] === '/' && !inClass) {
          validRegex = true
          j++
          while (j < n && /[a-z]/i.test(src[j])) j++
          break
        }
        j++
      }
      if (validRegex) {
        i = j
        prevTokenType = 'close'
        continue
      }
    }

    // Single / Double string
    if (ch === "'" || ch === '"') {
      const quote = ch
      const start = i
      i++
      while (i < n) {
        if (src[i] === '\\') {
          i += 2
          continue
        }
        if (src[i] === quote || src[i] === '\n') {
          if (src[i] === quote) i++
          break
        }
        i++
      }
      strings.push({
        quote,
        raw: src.slice(start, i),
        value: src.slice(start + 1, Math.max(start + 1, i - 1)),
        start: baseOffset + start,
        end: baseOffset + i,
      })
      prevTokenType = 'close'
      continue
    }

    // Template literal (captura segmentos inteiros simples ou cada trecho)
    if (ch === '`') {
      const start = i
      i++
      let depth = 0
      while (i < n) {
        if (src[i] === '\\') {
          i += 2
          continue
        }
        if (depth === 0 && src[i] === '$' && src[i + 1] === '{') {
          depth++
          i += 2
          continue
        }
        if (depth > 0) {
          if (src[i] === '{') depth++
          else if (src[i] === '}') depth--
          i++
          continue
        }
        if (src[i] === '`') {
          i++
          break
        }
        i++
      }
      strings.push({
        quote: '`',
        raw: src.slice(start, i),
        value: src.slice(start + 1, Math.max(start + 1, i - 1)),
        start: baseOffset + start,
        end: baseOffset + i,
      })
      prevTokenType = 'close'
      continue
    }

    // Identifiers / keywords / numbers / operators
    if (/[a-zA-Z_$]/.test(ch)) {
      const start = i
      while (i < n && /[a-zA-Z0-9_$]/.test(src[i])) i++
      const word = src.slice(start, i)
      prevTokenType = word === 'return' || word === 'case' || word === 'typeof' || word === 'in' || word === 'of'
        ? 'op'
        : 'ident'
      continue
    }
    if (/[0-9]/.test(ch)) {
      while (i < n && /[0-9._xXbBoOa-fA-Fn]/.test(src[i])) i++
      prevTokenType = 'number'
      continue
    }
    if (ch === ')' || ch === ']' || ch === '}') {
      prevTokenType = 'close'
    } else {
      prevTokenType = 'op'
    }
    i++
  }

  return { comments, strings }
}

function scanCssComments(src, baseOffset, lineStarts) {
  const comments = []
  let i = 0
  while (i < src.length) {
    const ch = src[i]
    if (ch === "'" || ch === '"') {
      const q = ch
      i++
      while (i < src.length) {
        if (src[i] === '\\') i += 2
        else if (src[i] === q) {
          i++
          break
        } else i++
      }
      continue
    }
    if (ch === '/' && src[i + 1] === '*') {
      const start = i
      i += 2
      while (i < src.length && !(src[i] === '*' && src[i + 1] === '/')) i++
      const end = Math.min(src.length, i + 2)
      const sLoc = posToLineCol(lineStarts, baseOffset + start)
      const eLoc = posToLineCol(lineStarts, baseOffset + Math.max(start, end - 1))
      comments.push({
        text: src.slice(start + 2, i),
        startLine: sLoc.line,
        endLine: eLoc.line,
        column: sLoc.column,
      })
      i = end
      continue
    }
    i++
  }
  return comments
}

function checkTokenReferences(text, offset, lineStarts, knownTokens, localConsts, findings, anchorLine) {
  VAR_RE.lastIndex = 0
  let m
  while ((m = VAR_RE.exec(text)) !== null) {
    const name = m[1]
    const loc = posToLineCol(lineStarts, offset + m.index)
    if (LEGACY_TOKEN_RE.test(name)) {
      findings.push({
        rule: 'token/legacy',
        line: loc.line,
        anchorLine: anchorLine ?? loc.line,
        column: loc.column,
        message: `token legado "${name}" deve migrar para --dc-*`,
      })
    } else if (name.startsWith('--dc-')) {
      if (!knownTokens.has(name) && !localConsts.has(name) && !name.startsWith('--dc-const-')) {
        findings.push({
          rule: 'token/unknown',
          line: loc.line,
          anchorLine: anchorLine ?? loc.line,
          column: loc.column,
          message: `token desconhecido "${name}"`,
        })
      }
    }
  }
}

function hasHexColorOutsideUrl(text) {
  const withoutUrls = text.replace(/url\(\s*['"]?#[^)]+\)/gi, 'url()')
  HEX_COLOR_RE.lastIndex = 0
  return HEX_COLOR_RE.test(withoutUrls)
}

function hasCalcWithLiteralUnit(text) {
  let idx = 0
  const lower = text.toLowerCase()
  while ((idx = lower.indexOf('calc(', idx)) !== -1) {
    let depth = 0
    let j = idx + 4
    while (j < text.length) {
      if (text[j] === '(') depth++
      else if (text[j] === ')') {
        depth--
        if (depth === 0) break
      }
      j++
    }
    const expr = text.slice(idx + 5, j)
    // Ignorar expressões puramente dinâmicas tipo `${x}px`
    const stripped = expr.replace(/\$\{[^}]+\}/g, '')
    UNIT_LITERAL_RE.lastIndex = 0
    if (UNIT_LITERAL_RE.test(stripped)) return true
    idx = j + 1
  }
  return false
}

function findNamedColorInValue(value) {
  const cleaned = value.replace(/var\([^)]*\)/g, '').replace(/['"][^'"]*['"]/g, '')
  for (const m of cleaned.matchAll(/\b[a-zA-Z]+\b/g)) {
    const word = m[0].toLowerCase()
    if (CSS_NAMED_COLORS.has(word)) return word
  }
  return null
}

function analyzeCssAst(ast, fullSrc, lineStarts, knownTokens, findings) {
  const localConsts = new Set()
  const declarations = []

  function walkCss(node) {
    if (!node || typeof node !== 'object') return
    if (node.type === 'Declaration') {
      declarations.push(node)
      if (node.property.startsWith('--dc-const-')) {
        localConsts.add(node.property)
      }
      return
    }
    if (Array.isArray(node.children)) {
      for (const child of node.children) walkCss(child)
    }
    if (node.block) walkCss(node.block)
  }

  walkCss(ast)

  for (const decl of declarations) {
    const prop = decl.property.toLowerCase()
    const val = decl.value
    const loc = posToLineCol(lineStarts, decl.start)
    const rawDecl = fullSrc.slice(decl.start, decl.end)
    const valOffset = decl.start + Math.max(0, rawDecl.indexOf(':')) + 1

    checkTokenReferences(val, valOffset, lineStarts, knownTokens, localConsts, findings, loc.line)

    const isConst = prop.startsWith('--dc-const-')
    if (!isConst) {
      if (hasHexColorOutsideUrl(val) || COLOR_FN_RE.test(val)) {
        COLOR_FN_RE.lastIndex = 0
        findings.push({
          rule: 'raw-colour/literal',
          line: loc.line,
          anchorLine: loc.line,
          column: loc.column,
          message: `cor literal em "${decl.property}: ${val}"`,
        })
      } else if (CSS_COLOR_PROPERTIES.has(prop)) {
        const named = findNamedColorInValue(val)
        if (named) {
          findings.push({
            rule: 'raw-colour/literal',
            line: loc.line,
            anchorLine: loc.line,
            column: loc.column,
            message: `cor nomeada "${named}" em "${decl.property}"`,
          })
        }
      }
      COLOR_FN_RE.lastIndex = 0
    }

    if (!isConst && hasCalcWithLiteralUnit(val)) {
      findings.push({
        rule: 'literal-size/calc',
        line: loc.line,
        anchorLine: loc.line,
        column: loc.column,
        message: `calc() com unidade literal em "${decl.property}: ${val}"`,
      })
    }

    if (
      !isConst &&
      (prop === 'border-radius' ||
        /^border-(?:top|bottom)-(?:left|right)-radius$/.test(prop) ||
        prop === 'rx' ||
        prop === 'ry')
    ) {
      UNIT_LITERAL_RE.lastIndex = 0
      if (UNIT_LITERAL_RE.test(val)) {
        findings.push({
          rule: 'literal-size/radius',
          line: loc.line,
          anchorLine: loc.line,
          column: loc.column,
          message: `raio literal em "${decl.property}: ${val}" (use var(--dc-radius-*))`,
        })
      }
      UNIT_LITERAL_RE.lastIndex = 0
    }
  }

  return localConsts
}

function analyzeScriptText(fullSrc, scriptSrc, baseOffset, lineStarts, knownTokens, localConsts, findings, lines) {
  const { comments, strings } = scanScript(scriptSrc, baseOffset, lineStarts)

  // Verificar raw-colour/const e style-mutation por linha/token em strings
  for (const str of strings) {
    const loc = posToLineCol(lineStarts, str.start)
    const lineText = lines[loc.line - 1] ?? ''
    if (/design:\s*const\b/.test(lineText)) continue

    checkTokenReferences(str.value, str.start + 1, lineStarts, knownTokens, localConsts, findings, loc.line)

    const isHex = hasHexColorOutsideUrl(str.value)
    COLOR_FN_RE.lastIndex = 0
    const isColorFn = COLOR_FN_RE.test(str.value)
    COLOR_FN_RE.lastIndex = 0

    if (isHex || isColorFn) {
      // Checar se é atribuição a style (style-mutation) ou constante de cor
      const before = fullSrc.slice(Math.max(0, str.start - 120), str.start)
      if (/\.style(?:\.[a-zA-Z0-9_]+|\s*\.setProperty\s*\([^,]+,)\s*=?\s*$/.test(before)) {
        findings.push({
          rule: 'style-mutation',
          line: loc.line,
          anchorLine: loc.line,
          column: loc.column,
          message: `mutação de estilo com cor literal (${str.raw})`,
        })
      } else if (/\bconst\b/.test(lineText) || /^\s*[a-zA-Z0-9_]+\s*:\s*$/.test(before.split('\n').pop() ?? '')) {
        findings.push({
          rule: 'raw-colour/const',
          line: loc.line,
          anchorLine: loc.line,
          column: loc.column,
          message: `constante de cor literal (${str.raw})`,
        })
      } else {
        findings.push({
          rule: 'raw-colour/literal',
          line: loc.line,
          anchorLine: loc.line,
          column: loc.column,
          message: `cor literal em string (${str.raw})`,
        })
      }
    }

    // style-mutation com unidades literais estáticas (permite `${expr}px` dinâmico)
    const before = fullSrc.slice(Math.max(0, str.start - 120), str.start)
    if (/\.style(?:\.[a-zA-Z0-9_]+|\s*\.setProperty\s*\([^,]+,)\s*=?\s*$/.test(before)) {
      const stripped = str.value.replace(/\$\{[^}]+\}/g, '')
      UNIT_LITERAL_RE.lastIndex = 0
      const hasUnit = UNIT_LITERAL_RE.test(stripped)
      UNIT_LITERAL_RE.lastIndex = 0
      if (hasUnit) {
        findings.push({
          rule: 'style-mutation',
          line: loc.line,
          anchorLine: loc.line,
          column: loc.column,
          message: `mutação de estilo com unidade literal (${str.raw})`,
        })
      }
    }
  }

  return comments
}

function staticAttrText(attr) {
  if (attr.value === true) return ''
  if (Array.isArray(attr.value)) {
    return attr.value.filter((v) => v.type === 'Text').map((v) => v.raw).join('')
  }
  return ''
}

function attrHasDynamicExpr(attr) {
  if (attr.value === true) return false
  if (!Array.isArray(attr.value)) return attr.value.type === 'ExpressionTag'
  return attr.value.some((v) => v.type === 'ExpressionTag')
}

function isIconSvg(el) {
  let w = null
  let h = null
  let vb = null
  for (const attr of el.attributes ?? []) {
    if (attr.type !== 'Attribute') continue
    if (attr.name === 'class' && staticAttrText(attr).includes('lines')) return false
    if (attr.name === 'width') w = attr
    if (attr.name === 'height') h = attr
    if (attr.name === 'viewBox') vb = staticAttrText(attr)
  }
  if (w && attrHasDynamicExpr(w)) return false
  if (h && attrHasDynamicExpr(h)) return false
  const wNum = w ? Number.parseFloat(staticAttrText(w)) : NaN
  const hNum = h ? Number.parseFloat(staticAttrText(h)) : NaN
  if ((!Number.isNaN(wNum) && wNum <= 48) || (!Number.isNaN(hNum) && hNum <= 48)) return true
  if (vb) {
    const parts = vb.trim().split(/[\s,]+/).map(Number)
    if (parts.length === 4 && parts[2] <= 48 && parts[3] <= 48) return true
  }
  return false
}

function analyzeSvelteMarkup(root, fullSrc, lineStarts, relPath, knownTokens, localConsts, findings) {
  const htmlComments = []
  const outsideCraft = !relPath.startsWith('src/lib/craft/')
  const isComponentOrApp = relPath === 'src/App.svelte' || relPath.startsWith('src/components/')

  function visitNode(node) {
    if (!node || typeof node !== 'object') return

    if (node.type === 'Comment') {
      const sLoc = posToLineCol(lineStarts, node.start)
      const eLoc = posToLineCol(lineStarts, Math.max(node.start, node.end - 1))
      htmlComments.push({
        text: node.data ?? '',
        startLine: sLoc.line,
        endLine: eLoc.line,
        column: sLoc.column,
      })
      return
    }

    if (node.type === 'RegularElement' || node.type === 'Component' || node.type === 'SvelteElement') {
      const tag = node.name
      const elLoc = posToLineCol(lineStarts, node.start)
      const attrs = node.attributes ?? []

      if (outsideCraft && isComponentOrApp && node.type === 'RegularElement') {
        if (BYPASS_TAGS.has(tag)) {
          findings.push({
            rule: 'primitive/bypass',
            line: elLoc.line,
            anchorLine: elLoc.line,
            column: elLoc.column,
            message: `<${tag}> nativo fora de src/lib/craft/ (use primitivo Craft)`,
          })
        } else if (tag === 'svg' && relPath !== 'src/components/Icon.svelte' && isIconSvg(node)) {
          findings.push({
            rule: 'primitive/bypass',
            line: elLoc.line,
            anchorLine: elLoc.line,
            column: elLoc.column,
            message: '<svg> de ícone escrito à mão fora de src/lib/craft/ (use Icon)',
          })
        }
      }

      let hasRoleMenu = false
      let hasInteractiveRole = false
      let hasClickHandler = false
      let titleAttr = null

      for (const attr of attrs) {
        if (attr.type === 'OnDirective' && attr.name === 'click') hasClickHandler = true
        if (attr.type !== 'Attribute') continue
        if (attr.name === 'onclick') hasClickHandler = true
        if (attr.name === 'role') {
          const r = staticAttrText(attr).trim()
          if (r === 'menu') hasRoleMenu = true
          if (INTERACTIVE_ROLES.has(r)) hasInteractiveRole = true
        }
        if (attr.name === 'title') titleAttr = attr
      }

      if (outsideCraft && isComponentOrApp && hasRoleMenu && node.type === 'RegularElement') {
        findings.push({
          rule: 'primitive/bypass',
          line: elLoc.line,
          anchorLine: elLoc.line,
          column: elLoc.column,
          message: 'role="menu" fora de src/lib/craft/ (use Menu)',
        })
      }

      if (
        titleAttr &&
        ((node.type === 'RegularElement' &&
          (INTERACTIVE_TAGS.has(tag) || hasInteractiveRole || hasClickHandler)) ||
          (node.type === 'Component' && INTERACTIVE_COMPONENTS.has(tag)))
      ) {
        const tLoc = posToLineCol(lineStarts, titleAttr.start)
        findings.push({
          rule: 'tooltip/stock',
          line: tLoc.line,
          anchorLine: elLoc.line,
          column: tLoc.column,
          message: `atributo title= em controle interativo <${tag}> (use Tooltip)`,
        })
      }

      for (const attr of attrs) {
        if (attr.type === 'StyleDirective') {
          const prop = attr.name.toLowerCase()
          const dLoc = posToLineCol(lineStarts, attr.start)
          const rawVal = fullSrc.slice(attr.start, attr.end)
          checkTokenReferences(rawVal, attr.start, lineStarts, knownTokens, localConsts, findings, dLoc.line)

          // Ignorar `--*` custom props sem literais ou expressões dinâmicas `${x}px`
          const staticParts = Array.isArray(attr.value)
            ? attr.value.filter((v) => v.type === 'Text').map((v) => v.raw).join('')
            : attr.value && attr.value.type === 'ExpressionTag'
              ? fullSrc.slice(attr.value.start + 1, attr.value.end - 1)
              : ''
          const staticClean = staticParts.replace(/\$\{[^}]+\}/g, '')
          const checkStatic = Array.isArray(attr.value)
            ? attr.value.filter((v) => v.type === 'Text').map((v) => v.raw).join('')
            : /^['"][^$`]+['"]$/.test(staticParts.trim())
              ? staticParts.trim().slice(1, -1)
              : ''

          if (checkStatic) {
            if (hasHexColorOutsideUrl(checkStatic) || COLOR_FN_RE.test(checkStatic)) {
              findings.push({
                rule: 'raw-colour/literal',
                line: dLoc.line,
                anchorLine: elLoc.line,
                column: dLoc.column,
                message: `cor literal em style:${attr.name}`,
              })
            }
            COLOR_FN_RE.lastIndex = 0
            if (hasCalcWithLiteralUnit(checkStatic)) {
              findings.push({
                rule: 'literal-size/calc',
                line: dLoc.line,
                anchorLine: elLoc.line,
                column: dLoc.column,
                message: `calc() literal em style:${attr.name}`,
              })
            }
            UNIT_LITERAL_RE.lastIndex = 0
            if (UNIT_LITERAL_RE.test(checkStatic)) {
              if (prop === 'border-radius' || /^border-.*-radius$/.test(prop)) {
                findings.push({
                  rule: 'literal-size/radius',
                  line: dLoc.line,
                  anchorLine: elLoc.line,
                  column: dLoc.column,
                  message: `raio literal em style:${attr.name}`,
                })
              } else {
                findings.push({
                  rule: 'literal-size/markup',
                  line: dLoc.line,
                  anchorLine: elLoc.line,
                  column: dLoc.column,
                  message: `tamanho literal em style:${attr.name}`,
                })
              }
            }
            UNIT_LITERAL_RE.lastIndex = 0
          } else if (staticClean && hasCalcWithLiteralUnit(staticClean)) {
            findings.push({
              rule: 'literal-size/calc',
              line: dLoc.line,
              anchorLine: elLoc.line,
              column: dLoc.column,
              message: `calc() literal em style:${attr.name}`,
            })
          }
        } else if (attr.type === 'Attribute') {
          const aName = attr.name.toLowerCase()
          const aLoc = posToLineCol(lineStarts, attr.start)
          const rawAttr = fullSrc.slice(attr.start, attr.end)
          checkTokenReferences(rawAttr, attr.start, lineStarts, knownTokens, localConsts, findings, aLoc.line)
          const text = staticAttrText(attr)
          if (!text) continue

          if (aName === 'style') {
            if (hasHexColorOutsideUrl(text) || COLOR_FN_RE.test(text)) {
              findings.push({
                rule: 'raw-colour/literal',
                line: aLoc.line,
                anchorLine: elLoc.line,
                column: aLoc.column,
                message: 'cor literal no atributo style=',
              })
            }
            COLOR_FN_RE.lastIndex = 0
            if (hasCalcWithLiteralUnit(text)) {
              findings.push({
                rule: 'literal-size/calc',
                line: aLoc.line,
                anchorLine: elLoc.line,
                column: aLoc.column,
                message: 'calc() literal no atributo style=',
              })
            }
            if (/border-(?:(?:top|bottom)-(?:left|right)-)?radius\s*:[^;]*\d+(?:px|pt|rem|em)/i.test(text)) {
              findings.push({
                rule: 'literal-size/radius',
                line: aLoc.line,
                anchorLine: elLoc.line,
                column: aLoc.column,
                message: 'border-radius literal no atributo style=',
              })
            }
            UNIT_LITERAL_RE.lastIndex = 0
            if (UNIT_LITERAL_RE.test(text)) {
              findings.push({
                rule: 'literal-size/markup',
                line: aLoc.line,
                anchorLine: elLoc.line,
                column: aLoc.column,
                message: 'unidade literal no atributo style=',
              })
            }
            UNIT_LITERAL_RE.lastIndex = 0
          } else if (aName === 'fill' || aName === 'stroke') {
            const trimmed = text.trim()
            if (
              trimmed &&
              trimmed !== 'none' &&
              trimmed !== 'currentColor' &&
              trimmed !== 'transparent' &&
              (hasHexColorOutsideUrl(trimmed) || COLOR_FN_RE.test(trimmed) || CSS_NAMED_COLORS.has(trimmed.toLowerCase()))
            ) {
              findings.push({
                rule: 'raw-colour/literal',
                line: aLoc.line,
                anchorLine: elLoc.line,
                column: aLoc.column,
                message: `cor literal em ${attr.name}="${trimmed}"`,
              })
            }
            COLOR_FN_RE.lastIndex = 0
          } else if (aName === 'rx' || aName === 'ry') {
            if (/^\s*\d+(?:\.\d+)?(?:px|pt|rem|em)?\s*$/i.test(text) && Number.parseFloat(text) !== 0) {
              findings.push({
                rule: 'literal-size/radius',
                line: aLoc.line,
                anchorLine: elLoc.line,
                column: aLoc.column,
                message: `raio literal em ${attr.name}="${text.trim()}"`,
              })
            }
          } else if (tag === 'svg' && (aName === 'width' || aName === 'height')) {
            const trimmed = text.trim()
            if (/^\d+(?:\.\d+)?(?:px|pt|rem|em)?$/i.test(trimmed) && Number.parseFloat(trimmed) !== 0) {
              findings.push({
                rule: 'literal-size/markup',
                line: aLoc.line,
                anchorLine: elLoc.line,
                column: aLoc.column,
                message: `dimensão literal em <svg ${attr.name}="${trimmed}">`,
              })
            }
          }
        }
      }
    }

    // Recursão nos filhos da AST do Svelte 5
    if (node.fragment) visitNode(node.fragment)
    if (Array.isArray(node.nodes)) {
      for (const child of node.nodes) visitNode(child)
    }
    if (node.body) visitNode(node.body)
    if (node.consequent) visitNode(node.consequent)
    if (node.alternate) visitNode(node.alternate)
    if (node.fallback) visitNode(node.fallback)
    if (node.pending) visitNode(node.pending)
    if (node.then) visitNode(node.then)
    if (node.catch) visitNode(node.catch)
  }

  visitNode(root.fragment)
  return htmlComments
}

function applyMarkersAndExempts(findings, comments, lines, exemptFn, denyUnused, severityOverrides) {
  const unexempted = findings.filter((f) => !exemptFn(f.rule))
  const markers = parseMarkerDirectives(comments, lines)
  const kept = []

  for (const f of unexempted) {
    if (UNMARKABLE_RULES.has(f.rule)) {
      kept.push(f)
      continue
    }
    const hit = markers.find(
      (m) =>
        !m.problem &&
        m.startLine > 0 &&
        ((f.line >= m.startLine && f.line <= m.endLine) ||
          (m.kind === 'next' && f.anchorLine >= m.startLine && f.anchorLine <= m.endLine)) &&
        m.rules.some((sel) => selectorMatches(sel, f.rule)),
    )
    if (hit) {
      hit.used = true
    } else {
      kept.push(f)
    }
  }

  for (const m of markers) {
    if (m.problem) {
      const [rule, message] = m.problem
      if (!exemptFn(rule)) {
        kept.push({
          rule,
          line: m.markerLine ?? m.startLine,
          column: m.column,
          message,
        })
      }
    } else if (!m.used && !exemptFn('marker/unused')) {
      kept.push({
        rule: 'marker/unused',
        line: m.markerLine ?? m.startLine,
        column: m.column,
        message: 'marcador não suprime nenhum achado; remova-o',
        forcedSeverity: denyUnused ? 'error' : 'warn',
      })
    }
  }

  const normalized = kept.map((f) => ({
    ...f,
    severity: f.forcedSeverity ?? severityOverrides[f.rule] ?? 'error',
  }))

  normalized.sort((a, b) => a.line - b.line || a.column - b.column || a.rule.localeCompare(b.rule))
  return normalized
}

function lintFile(file, config, knownTokens, denyUnused) {
  const src = readFileSync(file.absPath, 'utf8')
  const lineStarts = computeLineStarts(src)
  const lines = src.split(/\r?\n/)
  const exemptFn = buildExemptPredicate(config, file.relPath)
  const findings = []
  let comments = []

  if (file.ext === '.css') {
    let cssAst
    try {
      cssAst = parseCss(src)
    } catch (err) {
      return [
        {
          file: file.relPath,
          rule: 'parse',
          severity: 'error',
          line: err?.start?.line ?? 1,
          column: err?.start?.column ?? 1,
          message: `erro de sintaxe CSS: ${err.message}`,
        },
      ]
    }
    analyzeCssAst(cssAst, src, lineStarts, knownTokens, findings)
    comments = scanCssComments(src, 0, lineStarts)
  } else if (file.ext === '.svelte') {
    let ast
    try {
      ast = parseSvelte(src, { modern: true, filename: file.absPath })
    } catch (err) {
      return [
        {
          file: file.relPath,
          rule: 'parse',
          severity: 'error',
          line: err?.start?.line ?? 1,
          column: err?.start?.column ?? 1,
          message: `erro de sintaxe Svelte: ${err.message}`,
        },
      ]
    }
    let localConsts = new Set()
    if (ast.css) {
      localConsts = analyzeCssAst(ast.css, src, lineStarts, knownTokens, findings)
      const cssStart = ast.css.content?.start ?? ast.css.start
      const cssText = ast.css.content?.styles ?? ''
      comments.push(...scanCssComments(cssText, cssStart, lineStarts))
    }
    for (const script of [ast.module, ast.instance]) {
      if (!script) continue
      const bodyStart = script.content?.start ?? script.start
      const bodyEnd = script.content?.end ?? script.end
      const scriptText = src.slice(bodyStart, bodyEnd)
      comments.push(
        ...analyzeScriptText(src, scriptText, bodyStart, lineStarts, knownTokens, localConsts, findings, lines),
      )
    }
    comments.push(...analyzeSvelteMarkup(ast, src, lineStarts, file.relPath, knownTokens, localConsts, findings))
  } else {
    comments = analyzeScriptText(src, src, 0, lineStarts, knownTokens, new Set(), findings, lines)
  }

  return applyMarkersAndExempts(findings, comments, lines, exemptFn, denyUnused, config.severity).map((f) => ({
    file: file.relPath,
    ...f,
  }))
}

function buildBaselineCounts(allFindings) {
  const counts = {}
  for (const f of allFindings) {
    if (f.severity !== 'error' || f.rule === 'parse') continue
    if (!counts[f.file]) counts[f.file] = {}
    counts[f.file][f.rule] = (counts[f.file][f.rule] ?? 0) + 1
  }
  const sorted = {}
  for (const file of Object.keys(counts).sort()) {
    sorted[file] = {}
    for (const rule of Object.keys(counts[file]).sort()) {
      sorted[file][rule] = counts[file][rule]
    }
  }
  return sorted
}

function totalCounts(counts) {
  let total = 0
  for (const rules of Object.values(counts)) {
    for (const n of Object.values(rules)) total += n
  }
  return total
}

function main() {
  const opts = parseArgs(process.argv.slice(2))
  const config = loadConfig(opts.configPath)
  const knownTokens = loadKnownTokens(config.baseDir)
  const files = collectFiles(config)

  const allFindings = []
  for (const file of files) {
    allFindings.push(...lintFile(file, config, knownTokens, opts.denyUnused))
  }

  const parseFailures = allFindings.filter((f) => f.rule === 'parse')
  const errors = allFindings.filter((f) => f.severity === 'error')
  const warnings = allFindings.filter((f) => f.severity === 'warn')
  const nowCounts = buildBaselineCounts(allFindings)

  if (opts.writeBaseline) {
    const outPath = resolve(
      config.baseDir,
      typeof opts.writeBaseline === 'string' ? opts.writeBaseline : config.baseline,
    )
    writeFileSync(outPath, `${JSON.stringify(nowCounts, null, 2)}\n`, 'utf8')
    console.log(
      `design-lint: baseline gravada em ${normalizeRel(config.baseDir, outPath)} (${totalCounts(nowCounts)} achados)`,
    )
    process.exit(parseFailures.length > 0 ? 1 : 0)
  }

  if (opts.baseline) {
    const baselinePath = resolve(
      config.baseDir,
      typeof opts.baseline === 'string' ? opts.baseline : config.baseline,
    )
    if (!existsSync(baselinePath)) {
      console.error(`design-lint: baseline não encontrada: ${baselinePath}`)
      process.exit(2)
    }
    let baselineCounts
    try {
      baselineCounts = JSON.parse(readFileSync(baselinePath, 'utf8'))
    } catch (err) {
      console.error(`design-lint: baseline inválida em ${baselinePath}: ${err.message}`)
      process.exit(2)
    }

    const increases = []
    for (const [file, rules] of Object.entries(nowCounts)) {
      for (const [rule, now] of Object.entries(rules)) {
        const prev = baselineCounts?.[file]?.[rule] ?? 0
        if (now > prev) increases.push({ file, rule, prev, now })
      }
    }

    for (const f of parseFailures) {
      console.log(`${f.file}:${f.line}:${f.column}: ${f.severity} [${f.rule}] ${f.message}`)
    }
    for (const f of errors) {
      if (f.rule === 'parse') continue
      if (increases.some((inc) => inc.file === f.file && inc.rule === f.rule)) {
        console.log(`${f.file}:${f.line}:${f.column}: ${f.severity} [${f.rule}] ${f.message}`)
      }
    }
    for (const inc of increases) {
      console.log(`${inc.file}: [${inc.rule}] ${inc.now} achados, baseline ${inc.prev}`)
    }

    const nowTotal = totalCounts(nowCounts)
    const baseTotal = totalCounts(baselineCounts)
    const failed = increases.length > 0 || parseFailures.length > 0
    const status = failed ? 'falhou' : 'ok'
    console.log(
      `design-lint: baseline ${status}: ${nowTotal} achados agora, ${baseTotal} na baseline, ${increases.length} subiram (${warnings.length} avisos)`,
    )
    process.exit(failed ? 1 : 0)
  }

  for (const f of allFindings) {
    console.log(`${f.file}:${f.line}:${f.column}: ${f.severity} [${f.rule}] ${f.message}`)
  }

  if (opts.summary || allFindings.length > 0) {
    const byRule = new Map()
    for (const f of errors) byRule.set(f.rule, (byRule.get(f.rule) ?? 0) + 1)
    if (opts.summary) {
      for (const [rule, count] of [...byRule.entries()].sort()) {
        console.log(`  ${rule}: ${count}`)
      }
    }
    console.log(`design-lint: ${errors.length} erros, ${warnings.length} avisos em ${files.length} arquivos`)
  } else {
    console.log(`design-lint: limpo (${files.length} arquivos)`)
  }

  process.exit(errors.length > 0 ? 1 : 0)
}

main()
