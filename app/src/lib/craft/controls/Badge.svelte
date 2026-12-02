<script lang="ts">
  import type { Snippet } from 'svelte'

  export type BadgeTone = 'neutral' | 'good' | 'warn' | 'bad' | 'info' | 'accent'
  export type BadgeVariant = 'soft' | 'solid' | 'outline'

  let {
    tone = 'neutral',
    variant = 'soft',
    size = 'md',
    children,
  }: {
    tone?: BadgeTone
    variant?: BadgeVariant
    size?: 'sm' | 'md'
    children: Snippet
  } = $props()
</script>

<span class="dc-badge" data-tone={tone} data-variant={variant} data-size={size}>
  {@render children()}
</span>

<style>
  .dc-badge {
    display: inline-flex;
    align-items: center;
    gap: var(--dc-space-gap-tight);
    padding: 0 var(--dc-space-pad-chip);
    border: var(--dc-stroke-thin) solid transparent;
    border-radius: var(--dc-radius-pill);
    font-family: var(--dc-type-caption-family);
    font-size: var(--dc-type-caption-size);
    line-height: var(--dc-type-caption-line);
    font-weight: var(--dc-type-body-strong-weight);
    white-space: nowrap;
  }

  .dc-badge[data-size='md'] {
    padding: var(--dc-space-gap-tight) var(--dc-space-pad-control);
    font-family: var(--dc-type-label-family);
    font-size: var(--dc-type-label-size);
    line-height: var(--dc-type-label-line);
  }

  .dc-badge[data-tone='neutral'][data-variant='soft'] {
    background-color: var(--dc-surface-control);
    color: var(--dc-text-muted);
  }

  .dc-badge[data-tone='neutral'][data-variant='solid'] {
    background-color: var(--dc-surface-inverse);
    color: var(--dc-text-on-inverse);
  }

  .dc-badge[data-tone='neutral'][data-variant='outline'] {
    border-color: var(--dc-line-control-edge);
    color: var(--dc-text-muted);
  }

  .dc-badge[data-tone='accent'][data-variant='soft'] {
    background-color: var(--dc-accent-soft);
    color: var(--dc-accent-on-soft);
  }

  .dc-badge[data-tone='accent'][data-variant='solid'] {
    background-color: var(--dc-accent-strong);
    color: var(--dc-text-on-strong);
  }

  .dc-badge[data-tone='accent'][data-variant='outline'] {
    border-color: var(--dc-accent-border);
    color: var(--dc-accent-text);
  }

  .dc-badge[data-tone='good'][data-variant='soft'] {
    background-color: var(--dc-status-good-bg);
    border-color: var(--dc-status-good-border);
    color: var(--dc-status-good-fg);
  }

  .dc-badge[data-tone='good'][data-variant='solid'] {
    background-color: var(--dc-status-good-solid);
    color: var(--dc-text-on-status);
  }

  .dc-badge[data-tone='good'][data-variant='outline'] {
    border-color: var(--dc-status-good-border);
    color: var(--dc-status-good-fg);
  }

  .dc-badge[data-tone='warn'][data-variant='soft'] {
    background-color: var(--dc-status-warn-bg);
    border-color: var(--dc-status-warn-border);
    color: var(--dc-status-warn-fg);
  }

  .dc-badge[data-tone='warn'][data-variant='solid'] {
    background-color: var(--dc-status-warn-solid);
    color: var(--dc-text-on-status);
  }

  .dc-badge[data-tone='warn'][data-variant='outline'] {
    border-color: var(--dc-status-warn-border);
    color: var(--dc-status-warn-fg);
  }

  .dc-badge[data-tone='bad'][data-variant='soft'] {
    background-color: var(--dc-status-bad-bg);
    border-color: var(--dc-status-bad-border);
    color: var(--dc-status-bad-fg);
  }

  .dc-badge[data-tone='bad'][data-variant='solid'] {
    background-color: var(--dc-status-bad-solid);
    color: var(--dc-text-on-status);
  }

  .dc-badge[data-tone='bad'][data-variant='outline'] {
    border-color: var(--dc-status-bad-border);
    color: var(--dc-status-bad-fg);
  }

  .dc-badge[data-tone='info'][data-variant='soft'] {
    background-color: var(--dc-status-info-bg);
    border-color: var(--dc-status-info-border);
    color: var(--dc-status-info-fg);
  }

  .dc-badge[data-tone='info'][data-variant='solid'] {
    background-color: var(--dc-status-info-solid);
    color: var(--dc-text-on-status);
  }

  .dc-badge[data-tone='info'][data-variant='outline'] {
    border-color: var(--dc-status-info-border);
    color: var(--dc-status-info-fg);
  }
</style>
