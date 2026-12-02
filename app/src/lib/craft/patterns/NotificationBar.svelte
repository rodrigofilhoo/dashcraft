<script lang="ts">
  import type { Snippet } from 'svelte'
  import Icon, { type IconName } from '../primitives/Icon.svelte'
  import IconButton from '../controls/IconButton.svelte'

  let {
    tone = 'warn',
    icon,
    message,
    ondismiss,
    actions,
    children,
  }: {
    tone?: 'warn' | 'info' | 'bad' | 'good'
    icon?: IconName
    message?: string
    ondismiss?: () => void
    actions?: Snippet
    children?: Snippet
  } = $props()

  const resolvedIcon: IconName = $derived(
    icon ?? (tone === 'warn' ? 'warning' : tone === 'bad' ? 'error' : tone === 'good' ? 'check' : 'info'),
  )
</script>

<div class="dc-notification-bar" role={tone === 'bad' ? 'alert' : 'status'} data-tone={tone}>
  <span class="dc-notif-icon" aria-hidden="true">
    <Icon name={resolvedIcon} size="md" />
  </span>
  <div class="dc-notif-message">
    {#if children}
      {@render children()}
    {:else if message}
      {message}
    {/if}
  </div>
  {#if actions}
    <div class="dc-notif-actions">{@render actions()}</div>
  {/if}
  {#if ondismiss}
    <IconButton icon="close" label="Dismiss" size="sm" onclick={ondismiss} />
  {/if}
</div>

<style>
  .dc-notification-bar {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-item);
    min-height: var(--dc-size-bar-options-narrow);
    padding: var(--dc-space-gap-tight) var(--dc-space-pad-regular);
    border-bottom: var(--dc-stroke-thin) solid var(--dc-status-warn-border);
    background-color: var(--dc-status-warn-bg);
    color: var(--dc-status-warn-fg);
    font-family: var(--dc-type-body-family);
    font-size: var(--dc-type-body-size);
    line-height: var(--dc-type-body-line);
  }

  .dc-notification-bar[data-tone='info'] {
    border-bottom-color: var(--dc-status-info-border);
    background-color: var(--dc-status-info-bg);
    color: var(--dc-status-info-fg);
  }

  .dc-notification-bar[data-tone='bad'] {
    border-bottom-color: var(--dc-status-bad-border);
    background-color: var(--dc-status-bad-bg);
    color: var(--dc-status-bad-fg);
  }

  .dc-notification-bar[data-tone='good'] {
    border-bottom-color: var(--dc-status-good-border);
    background-color: var(--dc-status-good-bg);
    color: var(--dc-status-good-fg);
  }

  .dc-notif-icon {
    display: inline-flex;
    flex: none;
  }

  .dc-notif-message {
    flex: 1 1 auto;
    min-width: 0;
    color: var(--dc-text-normal);
  }

  .dc-notif-actions {
    display: inline-flex;
    align-items: center;
    gap: var(--dc-space-gap-inline);
    flex: none;
  }
</style>
