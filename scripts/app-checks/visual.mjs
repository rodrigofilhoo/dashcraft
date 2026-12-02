// Captures screenshots S01–S21 against the Acme Outfitters example (Windows/WebView2 only)
// into target/tmp/design/<phase>/<Sxx>.png (`before` | `after`).
//
// Usage:
//   node scripts/app-checks/visual.mjs <before|after> [path/to/dashcraft-app.exe] [--theme light|dark|high]
import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { launch, openFileMenu, openProperties, root, selectTotalSales, sleep, title } from './cdp.mjs'

const args = process.argv.slice(2)
const phase = args[0] === 'after' ? 'after' : 'before'
let exe
let themeArg = 'light'
for (let i = 1; i < args.length; i++) {
  if (args[i] === '--theme' && args[i + 1]) {
    themeArg = args[++i]
  } else if (!args[i].startsWith('--')) {
    exe = args[i]
  }
}

const outDir = join(root, 'target', 'tmp', 'design', phase, themeArg === 'light' ? '' : themeArg)
mkdirSync(outDir, { recursive: true })

let session
try {
  session = await launch(9340, exe)
  const { send, evaluate, waitFor, key, type } = session

  await send('Emulation.setDeviceMetricsOverride', {
    width: 1440,
    height: 900,
    deviceScaleFactor: 1,
    mobile: false,
  })

  async function snap(id) {
    await sleep(250)
    const { data } = await send('Page.captureScreenshot', { format: 'png' })
    const file = join(outDir, `${id}.png`)
    writeFileSync(file, Buffer.from(data, 'base64'))
    console.log(`CAPTURED ${id} -> ${file}`)
  }

  async function clickTab(label) {
    await evaluate(
      `[...document.querySelectorAll('[role="tab"]')].find((t) => t.textContent.trim() === ${JSON.stringify(label)})?.click(), true`,
    )
    await sleep(200)
  }

  async function clickView(label) {
    await evaluate(
      `document.querySelector('button[aria-label=' + ${JSON.stringify(label)} + ']')?.click(), true`,
    )
    await sleep(300)
  }

  await waitFor(`${title}.includes('AcmeOutfitters')`, 60000)

  if (phase === 'after' && themeArg !== 'light') {
    const attrTheme = themeArg === 'dark' ? 'dark' : 'light'
    const attrContrast = themeArg === 'high' ? 'high' : 'standard'
    await evaluate(
      `document.documentElement.dataset.theme = ${JSON.stringify(attrTheme)};` +
        `document.documentElement.dataset.contrast = ${JSON.stringify(attrContrast)}; true`,
    )
  }

  // S02 Report view (Acme, page 1) & S04 Ribbon Home
  await clickTab('Home')
  await snap('S02')
  await snap('S04')

  // S03 Report with selected visual
  await evaluate(`document.querySelector('.visual-host, .visual, [data-visual-id]')?.click(), true`)
  await snap('S03')

  // S05 Ribbon tabs (Design shows themes gallery)
  await clickTab('Design')
  await snap('S05')
  await clickTab('Home')

  // S06 Backstage
  await openFileMenu(session)
  await snap('S06')
  await key('Escape', 'Escape', 27)
  await sleep(200)

  // S07 Table view + DataGrid + ColumnStats
  await clickView('Table view')
  await snap('S07')

  // S08 Model view
  await clickView('Model view')
  await snap('S08')

  // S09 DAX query view
  await clickView('DAX query view')
  await snap('S09')

  // S10 TMDL view
  await clickView('TMDL view')
  await snap('S10')

  // Back to Report view for panes & dialogs
  await clickView('Report view')

  // S11 Queries view (Power Query)
  await evaluate(
    `[...document.querySelectorAll('button')].find((b) => b.textContent.includes('Transform data'))?.click(), true`,
  )
  await sleep(300)
  await snap('S11')
  await key('Escape', 'Escape', 27)
  await sleep(200)

  // S12 Panes expanded
  await snap('S12')

  // S13 Bookmarks / Selection panes
  await clickTab('View')
  await evaluate(
    `[...document.querySelectorAll('button')].find((b) => b.textContent.includes('Bookmarks'))?.click(), true`,
  )
  await evaluate(
    `[...document.querySelectorAll('button')].find((b) => b.textContent.includes('Selection'))?.click(), true`,
  )
  await snap('S13')

  // S14 Properties pane + S15 Formula bar
  await openProperties(session)
  await selectTotalSales(session)
  await snap('S14')
  await evaluate(`(() => { const t = document.querySelector('.formula-bar textarea'); t?.focus(); return true })()`)
  await type(' + SUM(')
  await snap('S15')
  await key('Escape', 'Escape', 27)

  // S16 Options dialog (representative modal)
  await openFileMenu(session)
  await evaluate(
    `[...document.querySelectorAll('.backstage button')].find((b) => b.textContent.trim() === 'Options')?.click(), true`,
  )
  await sleep(300)
  await snap('S16-options')
  await key('Escape', 'Escape', 27)

  // S01 Welcome screen (File -> Close -> Don't save if prompted)
  await openFileMenu(session)
  await evaluate(
    `[...document.querySelectorAll('.backstage button')].find((b) => b.textContent.trim() === 'Close')?.click(), true`,
  )
  await sleep(300)
  await evaluate(
    `[...document.querySelectorAll('[role="dialog"] button')].find((b) => b.textContent.trim() === "Don't save")?.click(), true`,
  )
  await waitFor(`!${title}.includes('AcmeOutfitters')`, 15000)
  await snap('S01')
} finally {
  session?.close()
}
