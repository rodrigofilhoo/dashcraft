<script module lang="ts">
  export interface ToastItem {
    id: number
    kind: 'error' | 'warning' | 'info' | 'good'
    message: string
  }
</script>

<script lang="ts">
  import Icon, { type IconName } from '../primitives/Icon.svelte'
  import IconButton from '../controls/IconButton.svelte'

  let {
    kind = 'info',
    message,
    ondismiss,
  }: {
    kind?: ToastItem['kind']
    message: string
    ondismiss: () => void
  } = $props()

  const iconName: IconName = $derived(
    kind === 'good' ? 'check' : kind === 'warning' ? 'warning' : kind === 'error' ? 'error' : 'info',
  )
</script>

<div class="dc-toast" data-kind={kind} role={kind === 'error' ? 'alert' : 'status'}>
  <span class="dc-toast-icon" aria-hidden="true">
    <Icon name={iconName} size="md" />
  </span>
  <span class="dc-toast-text">{message}</span>
  <IconButton icon="close" label="Dismiss" size="sm" onclick={ondismiss} />
</div>

<style>
  .dc-toast {
    display: flex;
    align-items: flex-start;
    gap: var(--dc-space-gap-item);
    padding: var(--dc-space-pad-regular) var(--dc-space-pad-regular) var(--dc-space-pad-regular)
      var(--dc-space-pad-segment);
    border: var(--dc-stroke-thin) solid var(--dc-line-frame);
    border-left-width: var(--dc-stroke-heavy);
    border-radius: var(--dc-radius-surface);
    background-color: var(--dc-surface-raised);
    color: var(--dc-text-normal);
    box-shadow: var(--dc-shadow-popup);
    pointer-events: auto;
    font-family: var(--dc-type-body-family);
    font-size: var(--dc-type-body-size);
    line-height: var(--dc-type-body-line);
  }

  .dc-toast[data-kind='error'] {
    border-left-color: var(--dc-status-bad-solid);
  }

  .dc-toast[data-kind='error'] .dc-toast-icon {
    color: var(--dc-status-bad-fg);
  }

  .dc-toast[data-kind='warning'] {
    border-left-color: var(--dc-status-warn-solid);
  }

  .dc-toast[data-kind='warning'] .dc-toast-icon {
    color: var(--dc-status-warn-fg);
  }

  .dc-toast[data-kind='info'] {
    border-left-color: var(--dc-accent-strong);
  }

  .dc-toast[data-kind='info'] .dc-toast-icon {
    color: var(--dc-accent-text);
  }

  .dc-toast[data-kind='good'] {
    border-left-color: var(--dc-status-good-solid);
  }

  .dc-toast[data-kind='good'] .dc-toast-icon {
    color: var(--dc-status-good-fg);
  }

  .dc-toast-icon {
    display: inline-flex;
    flex: none;
    padding-top: var(--dc-space-gap-tight);
  }

  .dc-toast-text {
    flex: 1 1 auto;
    min-width: 0;
    overflow-wrap: anywhere;
  }
</style>
