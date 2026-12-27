<script module lang="ts">
  export interface ImageResourceItem {
    name: string
    path?: string
    previewUrl?: string
  }
</script>

<script lang="ts">
  import { Button, IconButton, Notice, Select, Text, type SelectOption } from '../../lib/craft'
  import { ops } from '../../lib/ops'

  let {
    value = $bindable(''),
    resources = [],
    docId = null,
    report = null,
    size = 'sm',
    disabled = false,
    id,
    ariaLabel = 'Image resource',
    onchange,
    onupload,
  }: {
    value?: string
    resources?: readonly ImageResourceItem[]
    docId?: string | null
    report?: string | null
    size?: 'sm' | 'md'
    disabled?: boolean
    id?: string
    ariaLabel?: string
    onchange?: (value: string, resource?: ImageResourceItem) => void
    onupload?: (file: { name: string; dataBase64: string }) => Promise<ImageResourceItem | null>
  } = $props()

  let fileInputEl = $state<HTMLInputElement | null>(null)
  let uploading = $state(false)
  let errorMsg = $state<string | null>(null)
  let uploadedPreviews = $state<Record<string, string>>({})

  const resourceOptions = $derived.by((): SelectOption[] => {
    const opts: SelectOption[] = resources.map((r) => ({
      value: r.name,
      label: r.name,
    }))
    if (value && !opts.some((o) => o.value === value)) {
      opts.unshift({ value, label: value })
    }
    return opts
  })

  const selectedResource = $derived(resources.find((r) => r.name === value))
  const previewSrc = $derived(selectedResource?.previewUrl ?? uploadedPreviews[value] ?? null)

  function handleSelectChange(next: string) {
    errorMsg = null
    value = next
    const match = resources.find((r) => r.name === next)
    onchange?.(next, match)
  }

  function handleClear() {
    errorMsg = null
    value = ''
    onchange?.('', undefined)
  }

  function readFileAsDataUrl(file: File): Promise<string> {
    return new Promise((resolve, reject) => {
      const reader = new FileReader()
      reader.onload = () => resolve(String(reader.result ?? ''))
      reader.onerror = () => reject(new Error('Failed to read image file'))
      reader.readAsDataURL(file)
    })
  }

  async function handleFileSelected(event: Event & { currentTarget: HTMLInputElement }) {
    const file = event.currentTarget.files?.[0]
    event.currentTarget.value = ''
    if (!file) return

    uploading = true
    errorMsg = null
    try {
      const dataUrl = await readFileAsDataUrl(file)
      const commaIdx = dataUrl.indexOf(',')
      const dataBase64 = commaIdx >= 0 ? dataUrl.slice(commaIdx + 1) : dataUrl

      if (onupload) {
        const created = await onupload({ name: file.name, dataBase64 })
        if (created) {
          uploadedPreviews = { ...uploadedPreviews, [created.name]: created.previewUrl ?? dataUrl }
          value = created.name
          onchange?.(created.name, created)
        }
        return
      }

      if (!docId) {
        errorMsg = 'Open a report document to upload an image.'
        return
      }

      const res = await ops.reportResourceAddImage({
        docId,
        report: report ?? null,
        name: file.name,
        dataBase64,
      })

      if (!res.ok) {
        errorMsg = res.error
        return
      }

      const added: ImageResourceItem = {
        name: res.value.resourceName,
        path: res.value.resourcePath,
        previewUrl: dataUrl,
      }
      uploadedPreviews = { ...uploadedPreviews, [added.name]: dataUrl }
      value = added.name
      onchange?.(added.name, added)
    } catch (err) {
      errorMsg = err instanceof Error ? err.message : String(err)
    } finally {
      uploading = false
    }
  }
</script>

<div class="fmt-image-picker">
  <div class="fmt-image-row">
    <div class="fmt-image-select">
      <Select
        {id}
        options={resourceOptions}
        bind:value
        placeholder="Select image…"
        {size}
        disabled={disabled || uploading}
        {ariaLabel}
        onchange={handleSelectChange}
      />
    </div>
    <Button
      variant="secondary"
      size="sm"
      icon="importTheme"
      loading={uploading}
      disabled={disabled || uploading}
      ariaLabel="Upload image"
      onclick={() => fileInputEl?.click()}
    >
      Browse…
    </Button>
    {#if value}
      <IconButton
        icon="close"
        label="Clear image"
        disabled={disabled || uploading}
        onclick={handleClear}
      />
    {/if}
  </div>

  <!-- design: allow(primitive/bypass, hidden native file input for image upload) -->
  <input
    bind:this={fileInputEl}
    class="fmt-image-file-input"
    type="file"
    accept="image/*"
    tabindex="-1"
    aria-hidden="true"
    onchange={handleFileSelected}
  />

  {#if previewSrc}
    <div class="fmt-image-preview">
      <img src={previewSrc} alt={value || 'Selected image'} class="fmt-image-thumb" />
      <Text role="label" shade="muted">{value}</Text>
    </div>
  {/if}

  {#if errorMsg}
    <Notice tone="bad">{errorMsg}</Notice>
  {/if}
</div>

<style>
  .fmt-image-picker {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
    min-width: 0;
    width: 100%;
  }

  .fmt-image-row {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-tight);
    min-width: 0;
  }

  .fmt-image-select {
    flex: 1 1 auto;
    min-width: 0;
    display: flex;
  }

  .fmt-image-select :global(.dc-select) {
    width: 100%;
  }

  .fmt-image-file-input {
    display: none;
  }

  .fmt-image-preview {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-inline);
    padding: var(--dc-space-pad-chip);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    background-color: var(--dc-surface-sunken);
  }

  .fmt-image-thumb {
    width: var(--dc-size-thumb-card);
    height: var(--dc-size-thumb-card);
    object-fit: contain;
    border-radius: var(--dc-radius-sm);
  }
</style>
