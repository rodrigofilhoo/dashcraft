<script lang="ts">
  import type { ReportThemeDto } from '../../lib/bindings'
  import { Button, Dialog, DialogFooter, Text, TextField } from '../../lib/craft'

  export interface BuiltInThemeItem {
    id: string
    name: string
    rawName: string
    file: string
    dataColors: string[]
    background: string | null
    foreground: string | null
    tableAccent: string | null
  }

  let {
    galleryOpen = $bindable(false),
    customizeOpen = $bindable(false),
    builtInThemes = [],
    currentThemeName = 'CY26SU08',
    activeTheme = null,
    onapplybuiltin,
    oncustomize,
  }: {
    galleryOpen?: boolean
    customizeOpen?: boolean
    builtInThemes?: BuiltInThemeItem[]
    currentThemeName?: string
    activeTheme?: ReportThemeDto | null
    onapplybuiltin?: (themeId: string) => void
    oncustomize?: (name: string, patch: Record<string, unknown>) => void
  } = $props()

  /* design: allow-start(raw-colour/literal, paleta padrão de tema de relatório Power BI CY26SU08) */
  let customName = $state('Custom Theme')
  let color1 = $state('#118DFF')
  let color2 = $state('#12239E')
  let color3 = $state('#E66C37')
  let color4 = $state('#6B007B')
  let bgHex = $state('#FFFFFF')
  let fgHex = $state('#252423')
  let accentHex = $state('#118DFF')

  $effect(() => {
    if (!customizeOpen) return
    const colors = activeTheme?.dataColors ?? []
    customName = activeTheme?.name ?? (currentThemeName || 'Custom Theme')
    color1 = colors[0] ?? '#118DFF'
    color2 = colors[1] ?? '#12239E'
    color3 = colors[2] ?? '#E66C37'
    color4 = colors[3] ?? '#6B007B'
    bgHex = activeTheme?.background ?? '#FFFFFF'
    fgHex = activeTheme?.foreground ?? '#252423'
    accentHex = activeTheme?.tableAccent ?? colors[0] ?? '#118DFF'
  })
  /* design: allow-end */

  function submitCustomizeForm() {
    oncustomize?.(customName.trim() || 'Custom Theme', {
      dataColors: [color1, color2, color3, color4],
      background: bgHex,
      foreground: fgHex,
      tableAccent: accentHex,
    })
    customizeOpen = false
  }
</script>

{#if galleryOpen}
  <Dialog title="Theme gallery" width={840} onclose={() => (galleryOpen = false)}>
    <div class="gallery-wrap">
      <Text role="label" shade="muted">
        Select a built-in Power BI theme (layered over CY26SU08). Active: {currentThemeName}
      </Text>
      <div class="theme-grid">
        {#each builtInThemes as t (t.id)}
          <!-- design: allow(primitive/bypass, cartão da galeria de temas com amostras de cor) -->
          <button
            type="button"
            class="theme-card dc-focus-ring"
            class:active={t.name === currentThemeName || t.rawName === currentThemeName}
            onclick={() => {
              onapplybuiltin?.(t.id)
              galleryOpen = false
            }}
          >
            <span class="theme-name">{t.name}</span>
            <span class="swatches">
              {#each t.dataColors.slice(0, 6) as c, idx (idx)}
                <span class="swatch" style:background={c}></span>
              {/each}
            </span>
          </button>
        {/each}
      </div>
    </div>

    {#snippet footer()}
      <DialogFooter>
        <Button variant="secondary" onclick={() => (galleryOpen = false)}>Close</Button>
      </DialogFooter>
    {/snippet}
  </Dialog>
{/if}

{#if customizeOpen}
  <Dialog title="Customize theme" width={540} onclose={() => (customizeOpen = false)}>
    <form class="custom-form" onsubmit={(e) => { e.preventDefault(); submitCustomizeForm() }}>
      <div class="field-row">
        <Text role="label" as="span">Theme name</Text>
        <TextField ariaLabel="Theme name" bind:value={customName} />
      </div>
      <div class="color-grid">
        <div class="field-row">
          <Text role="label" as="span">Data color 1</Text>
          <TextField ariaLabel="Data color 1" bind:value={color1} />
        </div>
        <div class="field-row">
          <Text role="label" as="span">Data color 2</Text>
          <TextField ariaLabel="Data color 2" bind:value={color2} />
        </div>
        <div class="field-row">
          <Text role="label" as="span">Data color 3</Text>
          <TextField ariaLabel="Data color 3" bind:value={color3} />
        </div>
        <div class="field-row">
          <Text role="label" as="span">Data color 4</Text>
          <TextField ariaLabel="Data color 4" bind:value={color4} />
        </div>
        <div class="field-row">
          <Text role="label" as="span">Background</Text>
          <TextField ariaLabel="Background" bind:value={bgHex} />
        </div>
        <div class="field-row">
          <Text role="label" as="span">Foreground</Text>
          <TextField ariaLabel="Foreground" bind:value={fgHex} />
        </div>
        <div class="field-row">
          <Text role="label" as="span">Table accent</Text>
          <TextField ariaLabel="Table accent" bind:value={accentHex} />
        </div>
      </div>
    </form>

    {#snippet footer()}
      <DialogFooter>
        <Button variant="secondary" onclick={() => (customizeOpen = false)}>Cancel</Button>
        <Button variant="primary" onclick={submitCustomizeForm}>Apply</Button>
      </DialogFooter>
    {/snippet}
  </Dialog>
{/if}

<style>
  .gallery-wrap {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-stack);
  }

  .theme-grid {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: var(--dc-space-gap-item);
    max-height: var(--dc-size-float-height);
    overflow-y: auto;
  }

  .theme-card {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-inline);
    padding: var(--dc-space-pad-regular);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    background: var(--dc-surface-chrome);
    text-align: left;
    cursor: pointer;
  }

  .theme-card:hover {
    border-color: var(--dc-accent-border);
    background: var(--dc-state-hover);
  }

  .theme-card.active {
    border-color: var(--dc-accent-strong);
    background: var(--dc-accent-soft);
  }

  .theme-name {
    color: var(--dc-text-normal);
    font-family: var(--dc-type-body-strong-family);
    font-size: var(--dc-type-body-strong-size);
    font-weight: var(--dc-type-body-strong-weight);
  }

  .swatches {
    display: flex;
    gap: var(--dc-space-gap-tight);
  }

  .swatch {
    width: var(--dc-size-icon-sm);
    height: var(--dc-size-icon-sm);
    border: var(--dc-stroke-thin) solid var(--dc-line-control-edge);
    border-radius: var(--dc-radius-sm);
  }

  .custom-form {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-stack);
  }

  .field-row {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
  }

  .color-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: var(--dc-space-gap-item);
  }
</style>
