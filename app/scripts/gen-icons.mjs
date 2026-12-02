// Copies the Craft icon SVGs and licenses mapped in scripts/icon-map.json from
// ../craft-libs/crates/ui-contract/icons/{lucide,phosphor}/ into src/assets/icons/craft/
// and generates src/lib/craft/icons.gen.ts.
// Run with --write (`npm run gen:icons`) to update; without --write (`npm run check:icons`)
// it checks that every key in src/lib/icons.ts is mapped and every copied SVG/LICENSE matches
// craft-libs byte-for-byte.
// Zero npm dependencies.

import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { dirname, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'

const scriptDir = dirname(fileURLToPath(import.meta.url))
const appDir = resolve(scriptDir, '..')
const repoRoot = resolve(appDir, '..')

const iconMapPath = resolve(scriptDir, 'icon-map.json')
const iconsTsPath = resolve(appDir, 'src/lib/icons.ts')
const craftIconsSrcDir = resolve(repoRoot, 'craft-libs/crates/ui-contract/icons')
const craftIconsDstDir = resolve(appDir, 'src/assets/icons/craft')
const outTsPath = resolve(appDir, 'src/lib/craft/icons.gen.ts')

const writeMode = process.argv.includes('--write')

const SET_KIND = {
  lucide: 'stroke',
  phosphor: 'fill',
}

function parseIconKeysFromTs() {
  const src = readFileSync(iconsTsPath, 'utf8')
  const match = /export const ICONS = \{([\s\S]*?)\} as const/.exec(src)
  if (!match) {
    throw new Error(`Could not locate ICONS object in ${iconsTsPath}`)
  }
  const keys = []
  for (const line of match[1].split(/\r?\n/)) {
    const trimmed = line.trim()
    if (!trimmed || trimmed.startsWith('//') || trimmed.startsWith('/*') || trimmed.startsWith('*')) {
      continue
    }
    const prop = /^([A-Za-z0-9_]+)\s*:\s*'([^']+)'/.exec(trimmed)
    if (prop) {
      keys.push(prop[1])
    }
  }
  return keys
}

function extractSvg(raw, sourceLabel) {
  const m = /<svg\b([^>]*)>([\s\S]*?)<\/svg>/i.exec(raw)
  if (!m) {
    throw new Error(`Invalid SVG markup in ${sourceLabel}`)
  }
  const attrs = m[1]
  const body = m[2].trim()
  const vb = /viewBox="([^"]+)"/.exec(attrs)
  if (!vb) {
    throw new Error(`Missing viewBox in ${sourceLabel}`)
  }
  return { viewBox: vb[1], body }
}

function main() {
  const map = JSON.parse(readFileSync(iconMapPath, 'utf8'))
  const tsKeys = parseIconKeysFromTs()
  const mapKeys = Object.keys(map)

  const missingInMap = tsKeys.filter((k) => !(k in map))
  const extraInMap = mapKeys.filter((k) => !tsKeys.includes(k))
  if (missingInMap.length > 0) {
    throw new Error(`Keys in src/lib/icons.ts missing from icon-map.json: ${missingInMap.join(', ')}`)
  }
  if (extraInMap.length > 0) {
    throw new Error(`Extra keys in icon-map.json not in src/lib/icons.ts: ${extraInMap.join(', ')}`)
  }

  // Collect expected files to copy from craft-libs -> src/assets/icons/craft/
  const expectedFiles = new Map() // relative path under craftIconsDstDir -> Buffer
  const usedSets = new Set()
  const entries = {}

  for (const key of tsKeys) {
    const entry = map[key]
    if (!entry || typeof entry !== 'object') {
      throw new Error(`Invalid entry for "${key}" in icon-map.json`)
    }
    const { set, name } = entry
    if (set === 'fluent') {
      continue
    }
    if (!(set in SET_KIND)) {
      throw new Error(`Unknown icon set "${set}" for "${key}" in icon-map.json`)
    }
    if (typeof name !== 'string' || !name) {
      throw new Error(`Missing icon file name for "${key}" in icon-map.json`)
    }
    usedSets.add(set)
    const srcSvgPath = resolve(craftIconsSrcDir, set, `${name}.svg`)
    if (!existsSync(srcSvgPath)) {
      throw new Error(`Craft icon not found for "${key}": ${srcSvgPath}`)
    }
    const buf = readFileSync(srcSvgPath)
    expectedFiles.set(`${set}/${name}.svg`, buf)
    const { viewBox, body } = extractSvg(buf.toString('utf8'), srcSvgPath)
    entries[key] = {
      set,
      kind: SET_KIND[set],
      viewBox,
      body,
    }
  }

  for (const set of usedSets) {
    const srcLicPath = resolve(craftIconsSrcDir, set, 'LICENSE')
    if (!existsSync(srcLicPath)) {
      throw new Error(`Missing LICENSE file for icon set "${set}": ${srcLicPath}`)
    }
    expectedFiles.set(`${set}/LICENSE`, readFileSync(srcLicPath))
  }

  const tsLines = [
    '// GERADO por scripts/gen-icons.mjs — não editar',
    '// Ícones copiados de storytold/craft-libs (Lucide ISC, Phosphor MIT).',
    '',
    'export interface CraftIconGlyph {',
    "  set: 'lucide' | 'phosphor'",
    "  kind: 'stroke' | 'fill'",
    '  viewBox: string',
    '  body: string',
    '}',
    '',
    `export const CRAFT_ICONS: Record<string, CraftIconGlyph> = ${JSON.stringify(entries, null, 2)}`,
    '',
  ]
  const generatedTs = tsLines.join('\n')

  if (writeMode) {
    rmSync(craftIconsDstDir, { recursive: true, force: true })
    for (const [rel, buf] of expectedFiles) {
      const dst = resolve(craftIconsDstDir, rel)
      mkdirSync(dirname(dst), { recursive: true })
      writeFileSync(dst, buf)
    }
    mkdirSync(dirname(outTsPath), { recursive: true })
    writeFileSync(outTsPath, generatedTs, 'utf8')
    console.log(`Generated ${Object.keys(entries).length} Craft icons (${expectedFiles.size} files) in ${craftIconsDstDir}`)
    return
  }

  // Check mode
  let stale = false
  if (!existsSync(outTsPath) || readFileSync(outTsPath, 'utf8') !== generatedTs) {
    console.error(`Stale generated file: ${outTsPath}`)
    stale = true
  }

  for (const [rel, expectedBuf] of expectedFiles) {
    const dst = resolve(craftIconsDstDir, rel)
    if (!existsSync(dst)) {
      console.error(`Missing copied icon/license: ${dst}`)
      stale = true
      continue
    }
    if (!readFileSync(dst).equals(expectedBuf)) {
      console.error(`Modified copied icon/license: ${dst}`)
      stale = true
    }
  }

  if (existsSync(craftIconsDstDir)) {
    for (const setDir of readdirSync(craftIconsDstDir)) {
      const fullSetDir = resolve(craftIconsDstDir, setDir)
      for (const file of readdirSync(fullSetDir)) {
        const rel = `${setDir}/${file}`
        if (!expectedFiles.has(rel)) {
          console.error(`Unexpected extra file in craft icons dir: ${rel}`)
          stale = true
        }
      }
    }
  }

  if (stale) {
    console.error('Run `npm run gen:icons` in app/ to regenerate.')
    process.exit(1)
  }
  console.log(`Verified ${Object.keys(entries).length} Craft icons up to date.`)
}

main()
