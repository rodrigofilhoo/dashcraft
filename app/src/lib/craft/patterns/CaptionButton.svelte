<script lang="ts">
  import Icon, { type IconName } from '../primitives/Icon.svelte'

  export type CaptionKind = 'minimize' | 'maximize' | 'restore' | 'close'

  const KIND_ICONS: Record<CaptionKind, IconName> = {
    minimize: 'subtract',
    maximize: 'fitPage',
    restore: 'copy',
    close: 'close',
  }

  let {
    kind,
    label,
    disabled = false,
    onclick,
  }: {
    kind: CaptionKind
    label: string
    disabled?: boolean
    onclick?: (event: MouseEvent) => void
  } = $props()
</script>

<button
  type="button"
  class="dc-caption-btn dc-focus-ring"
  data-kind={kind}
  aria-label={label}
  {disabled}
  {onclick}
>
  <Icon name={KIND_ICONS[kind]} size="glyph-md" />
</button>

<style>
  .dc-caption-btn {
    display: inline-grid;
    place-items: center;
    flex: none;
    width: var(--dc-size-bar-title);
    height: var(--dc-size-bar-title);
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--dc-text-muted);
    cursor: pointer;
    transition-property: background-color, color;
    transition-duration: var(--dc-motion-hover);
    transition-timing-function: var(--dc-motion-hover-ease);
  }

  .dc-caption-btn:hover:not(:disabled) {
    background-color: var(--dc-caption-disc);
    color: var(--dc-text-normal);
  }

  .dc-caption-btn:active:not(:disabled) {
    background-color: var(--dc-state-pressed);
    color: var(--dc-caption-pressed);
  }

  .dc-caption-btn[data-kind='close']:hover:not(:disabled) {
    background-color: var(--dc-caption-close-hover);
    color: var(--dc-caption-close-text);
  }

  .dc-caption-btn[data-kind='close']:active:not(:disabled) {
    background-color: var(--dc-caption-close-pressed);
    color: var(--dc-caption-close-text);
  }

  .dc-caption-btn:disabled {
    color: var(--dc-caption-inactive);
    cursor: default;
  }
</style>
