<script lang="ts">
  import {
    Button,
    Checkbox,
    Dialog,
    DialogFooter,
    Icon,
    IconButton,
    NumberField,
    PropertyRow,
    Slider,
    Text,
    Tooltip,
  } from '../../lib/craft'
  import type { PageDto, ReportDto, VisualDto } from '../../lib/backend'
  import { execute } from '../../lib/ops'
  import {
    CELL_H,
    CELL_W,
    DRAG_TOLERANCE,
    GRID_COLS,
    MIN_SIZE,
    PHONE_VIEWPORT_HEIGHT,
    PHONE_WIDTH,
    clampMobileRect,
    dropRect,
    firstFreeSlot,
    nextZ,
    renderedPhoneHeight,
    snapMove,
    snapResize,
    type MobileRect,
  } from '../../lib/mobileLayout'
  import { visualKind } from '../../lib/visuals'

  let {
    docId = null,
    report,
    page,
    canEdit = false,
    onsavemobilelayout,
  }: {
    docId?: string | null
    report: ReportDto
    page: PageDto
    canEdit?: boolean
    onsavemobilelayout?: (layout: { visuals: MobileRect[]; autoStack?: boolean }) => void | Promise<void>
  } = $props()

  let placed = $state<MobileRect[]>([])
  let previewSvg = $state<string | null>(null)
  let selectedName = $state<string | null>(null)
  let showGrid = $state(true)
  let snapEnabled = $state(false)
  let zoomPercent = $state(100)
  let loading = $state(false)
  let confirmDialog = $state<'auto' | 'clear' | null>(null)
  let draggedTrayVisual = $state<string | null>(null)
  let phoneScreenEl = $state<HTMLDivElement | null>(null)

  const zoom = $derived(Math.max(0.6, Math.min(1.6, zoomPercent / 100)))
  const placedNames = $derived(new Set(placed.map((p) => p.name)))
  const unplaced = $derived(
    page.visuals.filter((v) => !v.hidden && v.visualType !== 'group' && !placedNames.has(v.name)),
  )
  const canvasHeight = $derived(renderedPhoneHeight(placed))
  const selectedRect = $derived(placed.find((r) => r.name === selectedName) ?? null)
  const sortedPlaced = $derived([...placed].sort((a, b) => a.z - b.z))

  function visualByName(name: string): VisualDto | undefined {
    return page.visuals.find((v) => v.name === name)
  }

  function visualLabel(v: VisualDto | undefined, fallback: string): string {
    if (!v) return fallback
    return v.title ?? v.fields[0]?.displayName ?? visualKind(v.visualType).label
  }

  async function refreshPreview() {
    if (!docId) {
      previewSvg = null
      return
    }
    const res = await execute('render.page' as never, {
      docId,
      report: report.name,
      page: page.name,
      format: 'svg',
      layout: 'mobile',
    } as never)
    if (res.ok && res.value && typeof (res.value as { svg?: unknown }).svg === 'string') {
      previewSvg = (res.value as { svg: string }).svg
    }
  }

  async function loadMobileLayout() {
    if (!docId) {
      placed = []
      return
    }
    loading = true
    const res = await execute('report.page.getMobileLayout' as never, {
      docId,
      report: report.name,
      page: page.name,
    } as never)
    loading = false
    if (res.ok && res.value) {
      const data = res.value as { placed?: MobileRect[] }
      placed = (data.placed ?? []).map(clampMobileRect)
      if (selectedName && !placed.some((r) => r.name === selectedName)) {
        selectedName = null
      }
      void refreshPreview()
    }
  }

  $effect(() => {
    void page.id
    void docId
    void loadMobileLayout()
  })

  function commit(next: MobileRect[]) {
    placed = next.map(clampMobileRect)
    onsavemobilelayout?.({ visuals: placed })
    void refreshPreview()
  }

  function addVisualAt(v: VisualDto, rect2d: { x: number; y: number; width: number; height: number }) {
    if (!canEdit) return
    const rect = clampMobileRect({
      name: v.name,
      x: rect2d.x,
      y: rect2d.y,
      width: rect2d.width,
      height: rect2d.height,
      z: nextZ(placed),
      hidden: false,
    })
    selectedName = v.name
    commit([...placed, rect])
  }

  function addVisual(v: VisualDto) {
    addVisualAt(v, firstFreeSlot(placed))
  }

  function removeVisual(name: string) {
    if (!canEdit) return
    if (selectedName === name) selectedName = null
    commit(placed.filter((r) => r.name !== name))
  }

  function requestAutoCreate() {
    if (!canEdit) return
    if (placed.length > 0) {
      confirmDialog = 'auto'
    } else {
      executeAutoCreate()
    }
  }

  async function executeAutoCreate() {
    confirmDialog = null
    if (!canEdit) return
    await onsavemobilelayout?.({ visuals: [], autoStack: true })
    await loadMobileLayout()
  }

  function requestClear() {
    if (!canEdit || placed.length === 0) return
    confirmDialog = 'clear'
  }

  function executeClear() {
    confirmDialog = null
    if (!canEdit) return
    selectedName = null
    commit([])
  }

  function updateSelectedField(field: 'x' | 'y' | 'width' | 'height' | 'z', value: number) {
    if (!canEdit || !selectedRect || !Number.isFinite(value)) return
    const updated = clampMobileRect({ ...selectedRect, [field]: value })
    commit(placed.map((r) => (r.name === updated.name ? updated : r)))
  }

  function bringToFront() {
    if (!canEdit || !selectedRect) return
    const maxZ = placed.reduce((acc, r) => Math.max(acc, r.z), 0)
    const updated = { ...selectedRect, z: maxZ + 1000 }
    commit(placed.map((r) => (r.name === updated.name ? updated : r)))
  }

  function sendToBack() {
    if (!canEdit || !selectedRect) return
    const minZ = placed.reduce((acc, r) => Math.min(acc, r.z), 0)
    const updated = { ...selectedRect, z: minZ - 1000 }
    commit(placed.map((r) => (r.name === updated.name ? updated : r)))
  }

  type HandleDir = 'move' | 'nw' | 'n' | 'ne' | 'e' | 'se' | 's' | 'sw' | 'w'
  let dragState = $state<{
    name: string
    dir: HandleDir
    startX: number
    startY: number
    started: boolean
    orig: MobileRect
  } | null>(null)

  function beginDrag(e: PointerEvent, rect: MobileRect, dir: HandleDir) {
    if (!canEdit || e.button !== 0) return
    e.stopPropagation()
    selectedName = rect.name
    dragState = {
      name: rect.name,
      dir,
      startX: e.clientX,
      startY: e.clientY,
      started: false,
      orig: { ...rect },
    }
    ;(e.currentTarget as HTMLElement).setPointerCapture(e.pointerId)
  }

  function onPointerMove(e: PointerEvent) {
    if (!dragState) return
    const rawDx = e.clientX - dragState.startX
    const rawDy = e.clientY - dragState.startY
    if (!dragState.started) {
      if (Math.hypot(rawDx, rawDy) < DRAG_TOLERANCE) return
      dragState.started = true
    }
    const dx = rawDx / zoom
    const dy = rawDy / zoom
    const o = dragState.orig
    let next: MobileRect = { ...o }

    if (dragState.dir === 'move') {
      const moved = { x: o.x + dx, y: o.y + dy, width: o.width, height: o.height }
      const snapped = snapEnabled ? snapMove(moved) : moved
      next.x = snapped.x
      next.y = snapped.y
    } else {
      let rx = o.x
      let ry = o.y
      let rw = o.width
      let rh = o.height
      if (dragState.dir.includes('w')) {
        rw = Math.max(MIN_SIZE, o.width - dx)
        rx = o.x + o.width - rw
      }
      if (dragState.dir.includes('e')) {
        rw = Math.max(MIN_SIZE, o.width + dx)
      }
      if (dragState.dir.includes('n')) {
        rh = Math.max(MIN_SIZE, o.height - dy)
        ry = o.y + o.height - rh
      }
      if (dragState.dir.includes('s')) {
        rh = Math.max(MIN_SIZE, o.height + dy)
      }
      const resized = snapEnabled
        ? snapResize({ x: rx, y: ry, width: rw, height: rh })
        : { x: rx, y: ry, width: rw, height: rh }
      next.x = resized.x
      next.y = resized.y
      next.width = resized.width
      next.height = resized.height
    }

    const clamped = clampMobileRect(next)
    placed = placed.map((r) => (r.name === clamped.name ? clamped : r))
  }

  function onPointerUp() {
    if (!dragState) return
    const wasStarted = dragState.started
    dragState = null
    if (wasStarted) {
      commit(placed)
    }
  }

  function onWindowKeyDown(e: KeyboardEvent) {
    if (e.key === 'Escape' && dragState) {
      e.preventDefault()
      const orig = dragState.orig
      dragState = null
      placed = placed.map((r) => (r.name === orig.name ? orig : r))
      return
    }
    if ((e.key === 'Delete' || e.key === 'Backspace') && selectedName && canEdit) {
      const target = e.target as HTMLElement | null
      if (target && (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA')) return
      e.preventDefault()
      removeVisual(selectedName)
    }
  }

  function onTrayDragStart(e: DragEvent, v: VisualDto) {
    if (!canEdit) return
    draggedTrayVisual = v.name
    e.dataTransfer?.setData('text/plain', v.name)
    if (e.dataTransfer) e.dataTransfer.effectAllowed = 'copy'
  }

  function onPhoneDragOver(e: DragEvent) {
    if (!canEdit) return
    e.preventDefault()
    if (e.dataTransfer) e.dataTransfer.dropEffect = 'copy'
  }

  function onPhoneDrop(e: DragEvent) {
    if (!canEdit || !phoneScreenEl) return
    e.preventDefault()
    const name = draggedTrayVisual ?? e.dataTransfer?.getData('text/plain')
    draggedTrayVisual = null
    if (!name) return
    const visual = unplaced.find((v) => v.name === name)
    if (!visual) return
    const bounds = phoneScreenEl.getBoundingClientRect()
    const px = (e.clientX - bounds.left) / zoom
    const py = (e.clientY - bounds.top) / zoom
    addVisualAt(visual, dropRect(px, py, snapEnabled))
  }
</script>

<svelte:window onkeydown={onWindowKeyDown} />

<div class="mobile-editor">
  <div class="mobile-toolbar">
    <div class="toolbar-title">
      <Icon name="mobileLayout" size="md" />
      <Text role="body-strong">Mobile layout (9:16)</Text>
      <Text role="label" shade="muted">{placed.length} placed · {unplaced.length} not placed</Text>
    </div>
    <div class="toolbar-actions">
      <Button size="sm" variant="subtle" disabled={!canEdit} onclick={requestAutoCreate}>
        Auto-create mobile layout
      </Button>
      <Button size="sm" variant="subtle" disabled={!canEdit || placed.length === 0} onclick={requestClear}>
        Clear phone layout
      </Button>
      <Button
        size="sm"
        variant="primary"
        disabled={!canEdit}
        onclick={() => commit(placed)}
      >
        Save mobile layout
      </Button>
    </div>
  </div>

  <div class="mobile-workspace">
    <aside class="unplaced-tray" aria-label="Page visuals">
      <div class="tray-header">
        <Text role="body-strong">Page visuals</Text>
        <Text role="label" shade="muted">Drag onto phone or click to add (6×6 cells)</Text>
      </div>
      <div class="tray-list">
        {#if unplaced.length === 0}
          <div class="tray-empty">
            <Text role="label" shade="muted">All visible visuals are placed.</Text>
          </div>
        {:else}
          {#each unplaced as v (v.id)}
            <div
              class="tray-draggable"
              draggable={canEdit}
              role="listitem"
              ondragstart={(e) => onTrayDragStart(e, v)}
              ondragend={() => (draggedTrayVisual = null)}
            >
              <Button
                variant="subtle"
                disabled={!canEdit}
                onclick={() => addVisual(v)}
              >
                <div class="tray-item-row">
                  <Icon name={visualKind(v.visualType).icon} size="md" />
                  <div class="tray-meta">
                    <Text role="body">{visualLabel(v, v.name)}</Text>
                    <Text role="label" shade="muted">{visualKind(v.visualType).label}</Text>
                  </div>
                  <Icon name="add" size="sm" />
                </div>
              </Button>
            </div>
          {/each}
        {/if}
      </div>
    </aside>

    <div class="phone-stage">
      <div class="phone-bezel">
        <div class="phone-notch" aria-hidden="true"></div>
        <div
          class="phone-viewport"
          style:width="{PHONE_WIDTH * zoom}px"
          style:height="{Math.min(PHONE_VIEWPORT_HEIGHT + 40, canvasHeight * zoom)}px"
        >
          <div
            bind:this={phoneScreenEl}
            class="phone-screen"
            role="application"
            aria-label="Mobile layout canvas"
            style:width="{PHONE_WIDTH * zoom}px"
            style:height="{canvasHeight * zoom}px"
            onpointermove={onPointerMove}
            onpointerup={onPointerUp}
            ondragover={onPhoneDragOver}
            ondrop={onPhoneDrop}
          >
            {#if showGrid}
              <svg class="grid-overlay" width="100%" height="100%" aria-hidden="true">
                <defs>
                  <pattern
                    id="mobile-grid-18x20"
                    width={CELL_W * zoom}
                    height={CELL_H * zoom}
                    patternUnits="userSpaceOnUse"
                  >
                    <path
                      d="M {CELL_W * zoom} 0 L 0 0 0 {CELL_H * zoom}"
                      fill="none"
                      stroke="var(--dc-line-border)"
                      stroke-width="1"
                    />
                  </pattern>
                </defs>
                <rect width="100%" height="100%" fill="url(#mobile-grid-18x20)" />
              </svg>
            {/if}

            {#if previewSvg}
              <div class="svg-preview" aria-hidden="true">
                <!-- eslint-disable-next-line svelte/no-at-html-tags -->
                {@html previewSvg}
              </div>
            {/if}

            <div
              class="fold-line"
              style:top="{PHONE_VIEWPORT_HEIGHT * zoom}px"
              aria-hidden="true"
            >
              <span class="fold-label">Fold ({PHONE_VIEWPORT_HEIGHT} px)</span>
            </div>

            {#if placed.length === 0 && !loading}
              <div class="empty-phone">
                <Text role="body-strong">No visuals on phone canvas</Text>
                <Text role="label" shade="muted">Drag visuals from Page visuals or click Auto-create.</Text>
              </div>
            {/if}

            {#each sortedPlaced as rect (rect.name)}
              {@const vis = visualByName(rect.name)}
              {@const isSelected = selectedName === rect.name}
              <div
                class="placed-box"
                class:selected={isSelected}
                style:left="{rect.x * zoom}px"
                style:top="{rect.y * zoom}px"
                style:width="{rect.width * zoom}px"
                style:height="{rect.height * zoom}px"
                style:z-index={Math.max(1, Math.round(rect.z / 100) + 10)}
                role="button"
                tabindex="0"
                aria-label={visualLabel(vis, rect.name)}
                onpointerdown={(e) => beginDrag(e, rect, 'move')}
              >
                <div class="box-chrome">
                  <span class="box-title">{visualLabel(vis, rect.name)}</span>
                  {#if canEdit}
                    <Tooltip text="Remove from phone">
                      <IconButton
                        icon="close"
                        label="Remove from phone"
                        size="sm"
                        iconSize="sm"
                        onclick={(e: MouseEvent) => {
                          e.stopPropagation()
                          removeVisual(rect.name)
                        }}
                      />
                    </Tooltip>
                  {/if}
                </div>
                {#if canEdit && isSelected}
                  {#each ['nw', 'n', 'ne', 'e', 'se', 's', 'sw', 'w'] as HandleDir[] as dir (dir)}
                    <div
                      class="handle handle-{dir}"
                      role="slider"
                      tabindex="-1"
                      aria-label="Resize {dir}"
                      aria-valuenow={Math.round(rect.width)}
                      onpointerdown={(e) => beginDrag(e, rect, dir)}
                    ></div>
                  {/each}
                {/if}
              </div>
            {/each}
          </div>
        </div>
      </div>
    </div>

    <aside class="phone-inspector" aria-label="Phone layout settings">
      <div class="tray-header">
        <Text role="body-strong">Phone layout</Text>
        <Text role="label" shade="muted">
          {GRID_COLS}×180 grid ({CELL_W}×{CELL_H} px) · Height {canvasHeight} px
        </Text>
      </div>
      <div class="inspector-body">
        <div class="inspector-section">
          <Checkbox bind:checked={showGrid} label="Show gridlines" />
          <Checkbox bind:checked={snapEnabled} label="Snap to grid" />
          <PropertyRow label="Zoom ({zoomPercent}%)">
            <Slider min={60} max={160} step={10} bind:value={zoomPercent} />
          </PropertyRow>
        </div>

        {#if selectedRect}
          {@const selVis = visualByName(selectedRect.name)}
          <div class="inspector-section">
            <Text role="body-strong">{visualLabel(selVis, selectedRect.name)}</Text>
            <div class="geom-grid">
              <PropertyRow label="X">
                <NumberField
                  value={Math.round(selectedRect.x)}
                  min={0}
                  max={PHONE_WIDTH}
                  disabled={!canEdit}
                  onchange={(v) => updateSelectedField('x', Number(v))}
                />
              </PropertyRow>
              <PropertyRow label="Y">
                <NumberField
                  value={Math.round(selectedRect.y)}
                  min={0}
                  max={3600}
                  disabled={!canEdit}
                  onchange={(v) => updateSelectedField('y', Number(v))}
                />
              </PropertyRow>
              <PropertyRow label="Width">
                <NumberField
                  value={Math.round(selectedRect.width)}
                  min={MIN_SIZE}
                  max={PHONE_WIDTH}
                  disabled={!canEdit}
                  onchange={(v) => updateSelectedField('width', Number(v))}
                />
              </PropertyRow>
              <PropertyRow label="Height">
                <NumberField
                  value={Math.round(selectedRect.height)}
                  min={MIN_SIZE}
                  max={3600}
                  disabled={!canEdit}
                  onchange={(v) => updateSelectedField('height', Number(v))}
                />
              </PropertyRow>
              <PropertyRow label="Layer (z)">
                <NumberField
                  value={Math.round(selectedRect.z)}
                  disabled={!canEdit}
                  onchange={(v) => updateSelectedField('z', Number(v))}
                />
              </PropertyRow>
            </div>
            <div class="inspector-actions">
              <Button size="sm" variant="subtle" disabled={!canEdit} onclick={bringToFront}>
                Bring to front
              </Button>
              <Button size="sm" variant="subtle" disabled={!canEdit} onclick={sendToBack}>
                Send to back
              </Button>
              <Button
                size="sm"
                variant="subtle"
                disabled={!canEdit}
                onclick={() => selectedRect && removeVisual(selectedRect.name)}
              >
                Remove from phone
              </Button>
            </div>
          </div>
        {:else}
          <div class="inspector-section">
            <Text role="label" shade="muted">Select a visual on the phone canvas to edit position, size, and layer.</Text>
          </div>
        {/if}
      </div>
    </aside>
  </div>
</div>

{#if confirmDialog === 'auto'}
  <Dialog title="Auto-create mobile layout?" onclose={() => (confirmDialog = null)}>
    <Text role="body">
      Replacing the current phone layout will remove existing mobile placements and generate a new automatic layout from the desktop page.
    </Text>
    {#snippet footer()}
      <DialogFooter>
        <Button variant="subtle" onclick={() => (confirmDialog = null)}>Cancel</Button>
        <Button variant="primary" onclick={executeAutoCreate}>Replace layout</Button>
      </DialogFooter>
    {/snippet}
  </Dialog>
{:else if confirmDialog === 'clear'}
  <Dialog title="Clear phone layout?" onclose={() => (confirmDialog = null)}>
    <Text role="body">
      This will remove all {placed.length} placed visuals from the phone layout on this page. Desktop visuals are not affected.
    </Text>
    {#snippet footer()}
      <DialogFooter>
        <Button variant="subtle" onclick={() => (confirmDialog = null)}>Cancel</Button>
        <Button variant="primary" onclick={executeClear}>Clear layout</Button>
      </DialogFooter>
    {/snippet}
  </Dialog>
{/if}

<style>
  .mobile-editor {
    display: flex;
    flex-direction: column;
    height: 100%;
    width: 100%;
    background: var(--dc-surface-canvas);
    overflow: hidden;
  }

  .mobile-toolbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--dc-space-gap-section);
    padding: var(--dc-space-pad-control) var(--dc-space-pad-regular);
    background: var(--dc-surface-panel);
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-border);
  }

  .toolbar-title,
  .toolbar-actions {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-item);
  }

  .mobile-workspace {
    flex: 1;
    display: grid;
    grid-template-columns: minmax(var(--dc-size-popup-min), 1fr) minmax(0, 2fr) minmax(var(--dc-size-popup-min), 1fr);
    gap: var(--dc-space-pad-regular);
    padding: var(--dc-space-pad-regular);
    overflow: hidden;
    min-height: 0;
  }

  .phone-stage {
    display: flex;
    justify-content: center;
    align-items: flex-start;
    overflow: auto;
    min-height: 0;
  }

  .phone-bezel {
    background: var(--dc-surface-inverse);
    border-radius: var(--dc-radius-window);
    padding: var(--dc-space-pad-roomy) var(--dc-space-pad-regular);
    box-shadow: var(--dc-shadow-popup);
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--dc-space-gap-item);
  }

  .phone-notch {
    width: var(--dc-space-pad-roomy);
    height: var(--dc-space-gap-tight);
    border-radius: var(--dc-radius-pill);
    background: var(--dc-surface-sunken);
  }

  .phone-viewport {
    overflow-y: auto;
    overflow-x: hidden;
    border-radius: var(--dc-radius-panel);
    background: var(--dc-surface-panel);
  }

  .phone-screen {
    position: relative;
    background: var(--dc-surface-panel);
    overflow: hidden;
    user-select: none;
  }

  .grid-overlay {
    position: absolute;
    inset: 0;
    pointer-events: none;
    opacity: 0.45;
  }

  .fold-line {
    position: absolute;
    left: 0;
    right: 0;
    border-top: var(--dc-stroke-thin) dashed var(--dc-accent-border);
    pointer-events: none;
    z-index: var(--dc-layer-sticky);
  }

  .fold-label {
    position: absolute;
    right: var(--dc-space-gap-tight);
    top: var(--dc-stroke-thin);
    font-size: var(--dc-type-caption-size);
    color: var(--dc-text-muted);
    background: var(--dc-surface-panel);
    padding: 0 var(--dc-space-gap-tight);
  }

  .svg-preview {
    position: absolute;
    inset: 0;
    pointer-events: none;
  }

  .svg-preview :global(svg) {
    display: block;
    width: 100%;
    height: auto;
  }

  .empty-phone {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    text-align: center;
    padding: var(--dc-space-pad-roomy);
    gap: var(--dc-space-gap-tight);
    z-index: var(--dc-layer-sticky);
  }

  .placed-box {
    position: absolute;
    border: var(--dc-stroke-thin) solid var(--dc-accent-border);
    background: var(--dc-accent-soft);
    cursor: grab;
    box-sizing: border-box;
  }

  .placed-box.selected {
    border: var(--dc-stroke-focus) solid var(--dc-accent-solid);
  }

  .box-chrome {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: var(--dc-space-gap-tight);
    background: var(--dc-surface-panel);
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-border);
    font-size: var(--dc-type-caption-size);
  }

  .box-title {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-weight: var(--dc-type-body-strong-weight);
  }

  .handle {
    position: absolute;
    width: var(--dc-space-gap-item);
    height: var(--dc-space-gap-item);
    background: var(--dc-surface-panel);
    border: var(--dc-stroke-focus) solid var(--dc-accent-solid);
    border-radius: var(--dc-radius-control);
  }

  .handle-nw { top: 0; left: 0; cursor: nwse-resize; }
  .handle-n  { top: 0; left: 50%; transform: translateX(-50%); cursor: ns-resize; }
  .handle-ne { top: 0; right: 0; cursor: nesw-resize; }
  .handle-e  { top: 50%; right: 0; transform: translateY(-50%); cursor: ew-resize; }
  .handle-se { bottom: 0; right: 0; cursor: nwse-resize; }
  .handle-s  { bottom: 0; left: 50%; transform: translateX(-50%); cursor: ns-resize; }
  .handle-sw { bottom: 0; left: 0; cursor: nesw-resize; }
  .handle-w  { top: 50%; left: 0; transform: translateY(-50%); cursor: ew-resize; }

  .unplaced-tray,
  .phone-inspector {
    min-width: 0;
    background: var(--dc-surface-panel);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-panel);
    display: flex;
    flex-direction: column;
    max-height: 100%;
    overflow: hidden;
  }

  .tray-header {
    padding: var(--dc-space-pad-regular);
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-border);
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
  }

  .tray-list,
  .inspector-body {
    padding: var(--dc-space-pad-control);
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
  }

  .tray-draggable {
    display: flex;
    flex-direction: column;
  }

  .tray-empty {
    padding: var(--dc-space-pad-regular) var(--dc-space-pad-control);
    text-align: center;
  }

  .tray-item-row {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-item);
    text-align: left;
    width: 100%;
  }

  .tray-meta {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }

  .inspector-section {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-item);
    padding: var(--dc-space-pad-control) 0;
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-border);
  }

  .geom-grid {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
  }

  .inspector-actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--dc-space-gap-tight);
  }
</style>
