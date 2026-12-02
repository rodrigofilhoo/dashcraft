<script lang="ts">
  import type { Snippet } from 'svelte'
  import Icon, { type IconName } from '../primitives/Icon.svelte'
  import IconButton from '../controls/IconButton.svelte'
  import Text from '../primitives/Text.svelte'

  export type NoticeTone = 'neutral' | 'good' | 'warn' | 'bad' | 'info'

  const DEFAULT_ICONS: Record<NoticeTone, IconName> = {
    neutral: 'info',
    good: 'check',
    warn: 'warning',
    bad: 'error',
    info: 'info',
  }

  let {
    tone = 'info',
    title,
    icon,
    dismissible = false,
    ondismiss,
    actions,
    children,
  }: {
    tone?: NoticeTone
    title?: string
    icon?: IconName
    dismissible?: boolean
    ondismiss?: () => void
    actions?: Snippet
    children: Snippet
  } = $props()

  const resolvedIcon = $derived(icon ?? DEFAULT_ICONS[tone])
</script>

<div class="dc-notice" role={tone === 'bad' ? 'alert' : 'status'} data-tone={tone}>
  <span class="dc-notice-icon" aria-hidden="true">
    <Icon name={resolvedIcon} size="md" />
  </span>
  <div class="dc-notice-content">
    {#if title}
      <Text role="body-strong" as="p">{title}</Text>
    {/if}
    <div class="dc-notice-body">
      {@render children()}
    </div>
  </div>
  {#if actions}
    <div class="dc-notice-actions">{@render actions()}</div>
  {/if}
  {#if dismissible && ondismiss}
    <IconButton icon="close" label="Dismiss" size="sm" onclick={ondismiss} />
  {/if}
</div>

<style>
  .dc-notice {
    display: flex;
    align-items: flex-start;
    gap: var(--dc-space-gap-item);
    padding: var(--dc-space-pad-regular);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-surface);
    background-color: var(--dc-surface-raised);
    color: var(--dc-text-normal);
    font-family: var(--dc-type-body-family);
    font-size: var(--dc-type-body-size);
    line-height: var(--dc-type-body-line);
  }

  .dc-notice[data-tone='good'] {
    background-color: var(--dc-status-good-bg);
    border-color: var(--dc-status-good-border);
    color: var(--dc-status-good-fg);
  }

  .dc-notice[data-tone='warn'] {
    background-color: var(--dc-status-warn-bg);
    border-color: var(--dc-status-warn-border);
    color: var(--dc-status-warn-fg);
  }

  .dc-notice[data-tone='bad'] {
    background-color: var(--dc-status-bad-bg);
    border-color: var(--dc-status-bad-border);
    color: var(--dc-status-bad-fg);
  }

  .dc-notice[data-tone='info'] {
    background-color: var(--dc-status-info-bg);
    border-color: var(--dc-status-info-border);
    color: var(--dc-status-info-fg);
  }

  .dc-notice-icon {
    display: inline-flex;
    flex: none;
    padding-top: var(--dc-space-gap-tight);
  }

  .dc-notice-content {
    flex: 1 1 auto;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
  }

  .dc-notice-body {
    color: var(--dc-text-normal);
  }

  .dc-notice-actions {
    display: inline-flex;
    align-items: center;
    gap: var(--dc-space-gap-inline);
    flex: none;
  }
</style>
