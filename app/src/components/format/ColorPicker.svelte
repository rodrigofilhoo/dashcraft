<script module lang="ts">
  export interface HsvColor {
    h: number
    s: number
    v: number
  }

  export function normalizeHex(raw: string): string | null {
    const cleaned = raw.trim().replace(/^#/, '')
    if (/^[0-9a-fA-F]{3}$/.test(cleaned)) {
      const expanded = cleaned
        .split('')
        .map((c) => c + c)
        .join('')
      return `#${expanded.toUpperCase()}`
    }
    if (/^[0-9a-fA-F]{6}$/.test(cleaned)) {
      return `#${cleaned.toUpperCase()}`
    }
    return null
  }

  export function hexToRgb(hex: string): { r: number; g: number; b: number } {
    const norm = normalizeHex(hex)
    if (!norm) return { r: 0, g: 0, b: 0 }
    return {
      r: parseInt(norm.slice(1, 3), 16),
      g: parseInt(norm.slice(3, 5), 16),
      b: parseInt(norm.slice(5, 7), 16),
    }
  }

  export function rgbToHex(r: number, g: number, b: number): string {
    const clampByte = (n: number) => Math.max(0, Math.min(255, Math.round(n)))
    const toHex = (n: number) => clampByte(n).toString(16).padStart(2, '0').toUpperCase()
    return `#${toHex(r)}${toHex(g)}${toHex(b)}`
  }

  export function hexToHsv(hex: string): HsvColor {
    const { r: r0, g: g0, b: b0 } = hexToRgb(hex)
    const r = r0 / 255
    const g = g0 / 255
    const b = b0 / 255
    const max = Math.max(r, g, b)
    const min = Math.min(r, g, b)
    const d = max - min
    let h = 0
    if (d !== 0) {
      if (max === r) h = ((g - b) / d) % 6
      else if (max === g) h = (b - r) / d + 2
      else h = (r - g) / d + 4
      h = Math.round(h * 60)
      if (h < 0) h += 360
    }
    const s = max === 0 ? 0 : Math.round((d / max) * 100)
    const v = Math.round(max * 100)
    return { h, s, v }
  }

  export function hsvToHex(h: number, s: number, v: number): string {
    const hue = ((h % 360) + 360) % 360
    const sat = Math.max(0, Math.min(100, s)) / 100
    const val = Math.max(0, Math.min(100, v)) / 100
    const c = val * sat
    const x = c * (1 - Math.abs(((hue / 60) % 2) - 1))
    const m = val - c
    let rp = 0
    let gp = 0
    let bp = 0
    if (hue < 60) [rp, gp, bp] = [c, x, 0]
    else if (hue < 120) [rp, gp, bp] = [x, c, 0]
    else if (hue < 180) [rp, gp, bp] = [0, c, x]
    else if (hue < 240) [rp, gp, bp] = [0, x, c]
    else if (hue < 300) [rp, gp, bp] = [x, 0, c]
    else [rp, gp, bp] = [c, 0, x]
    return rgbToHex((rp + m) * 255, (gp + m) * 255, (bp + m) * 255)
  }

  /** Computes 5 lightness variations (3 lighter tints + 2 darker shades) for a theme color. */
  export function generateThemeVariations(hex: string): string[] {
    const { r, g, b } = hexToRgb(hex)
    const factors = [0.8, 0.6, 0.4, -0.25, -0.5]
    return factors.map((f) => {
      if (f >= 0) {
        return rgbToHex(r + (255 - r) * f, g + (255 - g) * f, b + (255 - b) * f)
      }
      const scale = 1 + f
      return rgbToHex(r * scale, g * scale, b * scale)
    })
  }
</script>

<script lang="ts">
  import { Button, Divider, Icon, Popover, Slider, Text, TextField, Tooltip } from '../../lib/craft'
  import { CY26SU08_DEFAULTS } from '../../lib/conditionalFormatting'

  let {
    value = $bindable(CY26SU08_DEFAULTS.swatches[0]),
    themeColors = CY26SU08_DEFAULTS.swatches.slice(0, 10),
    recentColors = $bindable<string[]>([]),
    supportsFx = false,
    hasFx = false,
    size = 'sm',
    disabled = false,
    id,
    ariaLabel = 'Color',
    onchange,
    onfx,
  }: {
    value?: string
    themeColors?: readonly string[]
    recentColors?: string[]
    supportsFx?: boolean
    hasFx?: boolean
    size?: 'sm' | 'md'
    disabled?: boolean
    id?: string
    ariaLabel?: string
    onchange?: (color: string) => void
    onfx?: () => void
  } = $props()

  let open = $state(false)
  let showMore = $state(false)
  let triggerWrap = $state<HTMLDivElement | null>(null)
  let svCanvas = $state<HTMLCanvasElement | null>(null)
  let draggingSv = $state(false)

  const baseThemeColors = $derived(themeColors.slice(0, 10))
  const themeColumns = $derived(
    baseThemeColors.map((base) => {
      const norm = normalizeHex(base) ?? base
      return [norm, ...generateThemeVariations(norm)]
    }),
  )

  const initialHsv = $derived(hexToHsv(value))
  let hue = $state(210)
  let sat = $state(93)
  let val = $state(100)
  let hexInput = $state('')

  $effect(() => {
    const parsed = normalizeHex(value)
    if (parsed) {
      const hsv = hexToHsv(parsed)
      hue = hsv.h
      sat = hsv.s
      val = hsv.v
      hexInput = parsed
    } else {
      hexInput = value
    }
  })

  function drawSvCanvas() {
    if (!svCanvas) return
    const ctx = svCanvas.getContext('2d')
    if (!ctx) return
    const w = svCanvas.width
    const h = svCanvas.height
    ctx.clearRect(0, 0, w, h)

    /* design: allow-start(raw-colour/literal, HSV 2D saturation-value canvas gradients) */
    ctx.fillStyle = hsvToHex(hue, 100, 100)
    ctx.fillRect(0, 0, w, h)

    const whiteGrad = ctx.createLinearGradient(0, 0, w, 0)
    whiteGrad.addColorStop(0, '#FFFFFF')
    whiteGrad.addColorStop(1, 'rgba(255, 255, 255, 0)')
    ctx.fillStyle = whiteGrad
    ctx.fillRect(0, 0, w, h)

    const blackGrad = ctx.createLinearGradient(0, 0, 0, h)
    blackGrad.addColorStop(0, 'rgba(0, 0, 0, 0)')
    blackGrad.addColorStop(1, '#000000')
    ctx.fillStyle = blackGrad
    ctx.fillRect(0, 0, w, h)
    /* design: allow-end */
  }

  $effect(() => {
    void open
    void showMore
    void hue
    void svCanvas
    if (open && showMore) {
      drawSvCanvas()
    }
  })

  function recordRecent(hex: string) {
    const norm = normalizeHex(hex) ?? hex
    const filtered = recentColors.filter((c) => c.toUpperCase() !== norm.toUpperCase())
    recentColors = [norm, ...filtered].slice(0, 10)
  }

  function commitColor(hex: string, closePopover = false) {
    const norm = normalizeHex(hex) ?? hex
    value = norm
    hexInput = norm
    const hsv = hexToHsv(norm)
    hue = hsv.h
    sat = hsv.s
    val = hsv.v
    recordRecent(norm)
    onchange?.(norm)
    if (closePopover) open = false
  }

  function updateFromHsv(nextH: number, nextS: number, nextV: number) {
    hue = nextH
    sat = nextS
    val = nextV
    const hex = hsvToHex(nextH, nextS, nextV)
    value = hex
    hexInput = hex
    onchange?.(hex)
  }

  function pickSvFromPointer(event: PointerEvent) {
    if (!svCanvas) return
    const rect = svCanvas.getBoundingClientRect()
    const x = Math.max(0, Math.min(rect.width, event.clientX - rect.left))
    const y = Math.max(0, Math.min(rect.height, event.clientY - rect.top))
    const nextS = Math.round((x / Math.max(1, rect.width)) * 100)
    const nextV = Math.round((1 - y / Math.max(1, rect.height)) * 100)
    updateFromHsv(hue, nextS, nextV)
  }

  function handleHexInput(event: Event & { currentTarget: HTMLInputElement }) {
    const raw = event.currentTarget.value
    hexInput = raw
    const norm = normalizeHex(raw)
    if (norm) {
      commitColor(norm, false)
    }
  }

  const displayColor = $derived(normalizeHex(value) ?? initialHsv ? (normalizeHex(value) ?? value) : value)
</script>

<div class="fmt-color-picker" bind:this={triggerWrap}>
  <Button
    {size}
    variant="secondary"
    {disabled}
    ariaLabel={`${ariaLabel}: ${displayColor}`}
    ariaExpanded={open}
    onclick={() => {
      if (!disabled) open = !open
    }}
  >
    <span class="fmt-color-swatch" style:background-color={displayColor} aria-hidden="true"></span>
    <span class="fmt-color-hex">{displayColor}</span>
    <Icon name="chevronDown" size="glyph-sm" />
  </Button>

  {#if supportsFx}
    <Tooltip text="Conditional formatting (fx)">
      <Button
        variant={hasFx ? 'primary' : 'subtle'}
        size="sm"
        ariaLabel="Conditional formatting"
        {disabled}
        onclick={() => onfx?.()}
      >
        fx
      </Button>
    </Tooltip>
  {/if}
</div>

<Popover
  {id}
  {open}
  anchor={triggerWrap}
  placement="bottom-start"
  pad="regular"
  role="dialog"
  ariaLabel={`${ariaLabel} palette`}
  ondismiss={() => {
    open = false
  }}
>
  <div class="fmt-color-popover">
    <Text role="label" shade="muted">Theme colors</Text>
    <!-- design: allow-start(primitive/bypass, 10x6 theme color swatch matrix) -->
    <div class="fmt-theme-grid" role="grid" aria-label="Theme colors">
      {#each [0, 1, 2, 3, 4, 5] as rowIdx (rowIdx)}
        <div class="fmt-theme-row" role="row">
          {#each themeColumns as col, colIdx (colIdx)}
            {@const swatch = col[rowIdx]}
            <button
              type="button"
              role="gridcell"
              class="fmt-swatch-btn dc-focus-ring"
              data-selected={swatch.toUpperCase() === displayColor.toUpperCase() ? 'true' : undefined}
              style:background-color={swatch}
              aria-label={swatch}
              onclick={() => commitColor(swatch, true)}
            ></button>
          {/each}
        </div>
      {/each}
    </div>
    <!-- design: allow-end -->

    {#if recentColors.length > 0}
      <Divider />
      <Text role="label" shade="muted">Recent colors</Text>
      <!-- design: allow-start(primitive/bypass, recent color swatches) -->
      <div class="fmt-recent-row">
        {#each recentColors as rc (rc)}
          <button
            type="button"
            class="fmt-swatch-btn dc-focus-ring"
            data-selected={rc.toUpperCase() === displayColor.toUpperCase() ? 'true' : undefined}
            style:background-color={rc}
            aria-label={rc}
            onclick={() => commitColor(rc, true)}
          ></button>
        {/each}
      </div>
      <!-- design: allow-end -->
    {/if}

    <Divider />

    <div class="fmt-more-toggle">
      <Button
        variant="subtle"
        size="sm"
        icon="themeGallery"
        onclick={() => {
          showMore = !showMore
        }}
      >
        {showMore ? 'Hide custom colors' : 'More colors…'}
      </Button>
    </div>

    {#if showMore}
      <div class="fmt-hsv-section">
        <div class="fmt-sv-wrap">
          <canvas
            bind:this={svCanvas}
            width="180"
            height="120"
            class="fmt-sv-canvas"
            aria-label="Saturation and brightness"
            onpointerdown={(e) => {
              draggingSv = true
              e.currentTarget.setPointerCapture(e.pointerId)
              pickSvFromPointer(e)
            }}
            onpointermove={(e) => {
              if (draggingSv) pickSvFromPointer(e)
            }}
            onpointerup={() => {
              draggingSv = false
              recordRecent(value)
            }}
          ></canvas>
          <span
            class="fmt-sv-cursor"
            style:left={`${sat}%`}
            style:top={`${100 - val}%`}
            aria-hidden="true"
          ></span>
        </div>

        <div class="fmt-hue-row">
          <Text role="label" shade="muted">Hue</Text>
          <Slider
            min={0}
            max={360}
            step={1}
            ariaLabel="Hue"
            value={hue}
            oninput={(nextHue) => updateFromHsv(nextHue, sat, val)}
            onchange={() => recordRecent(value)}
          />
        </div>

        <div class="fmt-hex-row">
          <Text role="label" shade="muted">Hex</Text>
          <TextField
            size="sm"
            mono
            maxlength={7}
            ariaLabel="Hex color"
            bind:value={hexInput}
            oninput={handleHexInput}
          />
        </div>
      </div>
    {/if}
  </div>
</Popover>

<style>
  .fmt-color-picker {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-tight);
    min-width: 0;
  }

  .fmt-color-swatch {
    display: inline-block;
    flex: none;
    width: var(--dc-size-icon-sm);
    height: var(--dc-size-icon-sm);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-sm);
  }

  .fmt-color-hex {
    font-family: var(--dc-type-mono-family);
    font-size: var(--dc-type-label-size);
    line-height: var(--dc-type-label-line);
    color: var(--dc-text-normal);
  }

  .fmt-color-popover {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-inline);
    min-width: var(--dc-size-popup-min);
  }

  .fmt-theme-grid {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
  }

  .fmt-theme-row {
    display: flex;
    gap: var(--dc-space-gap-tight);
  }

  .fmt-recent-row {
    display: flex;
    flex-wrap: wrap;
    gap: var(--dc-space-gap-tight);
  }

  .fmt-swatch-btn {
    width: var(--dc-size-icon-md);
    height: var(--dc-size-icon-md);
    padding: 0;
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-sm);
    cursor: pointer;
  }

  .fmt-swatch-btn[data-selected='true'] {
    border-color: var(--dc-line-focus);
    outline: var(--dc-stroke-focus) solid var(--dc-line-focus);
    outline-offset: var(--dc-stroke-thin);
  }

  .fmt-more-toggle {
    display: flex;
    justify-content: flex-start;
  }

  .fmt-hsv-section {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-inline);
  }

  .fmt-sv-wrap {
    position: relative;
    width: 100%;
    height: var(--dc-size-plot-height);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-sm);
    overflow: hidden;
  }

  .fmt-sv-canvas {
    display: block;
    width: 100%;
    height: 100%;
    cursor: crosshair;
  }

  .fmt-sv-cursor {
    position: absolute;
    width: var(--dc-size-icon-sm);
    height: var(--dc-size-icon-sm);
    border: var(--dc-stroke-focus) solid var(--dc-surface-page);
    border-radius: var(--dc-radius-pill);
    box-shadow: var(--dc-shadow-knob);
    transform: translate(-50%, -50%);
    pointer-events: none;
  }

  .fmt-hue-row,
  .fmt-hex-row {
    display: grid;
    grid-template-columns: auto 1fr;
    align-items: center;
    gap: var(--dc-space-gap-inline);
  }
</style>
