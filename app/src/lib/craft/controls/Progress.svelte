<script lang="ts">
  let {
    value,
    max = 100,
    tone = 'accent',
    ariaLabel = 'Progress',
  }: {
    value?: number
    max?: number
    tone?: 'accent' | 'good' | 'warn' | 'bad'
    ariaLabel?: string
  } = $props()

  const indeterminate = $derived(value === undefined)
  const pct = $derived(
    value === undefined ? 0 : Math.max(0, Math.min(100, (value / Math.max(1, max)) * 100)),
  )
</script>

<div
  class="dc-progress"
  role="progressbar"
  aria-label={ariaLabel}
  aria-valuemin={0}
  aria-valuemax={max}
  aria-valuenow={indeterminate ? undefined : value}
  data-tone={tone}
  data-indeterminate={indeterminate ? 'true' : undefined}
>
  <div class="dc-progress-fill" style:width={indeterminate ? undefined : `${pct}%`}></div>
</div>

<style>
  .dc-progress {
    position: relative;
    width: 100%;
    height: var(--dc-size-groove);
    border-radius: var(--dc-radius-pill);
    background-color: var(--dc-surface-control);
    overflow: hidden;
  }

  .dc-progress-fill {
    height: 100%;
    border-radius: var(--dc-radius-pill);
    background-color: var(--dc-accent-strong);
    transition-property: width;
    transition-duration: var(--dc-motion-move);
    transition-timing-function: var(--dc-motion-move-ease);
  }

  .dc-progress[data-tone='good'] .dc-progress-fill {
    background-color: var(--dc-status-good-solid);
  }

  .dc-progress[data-tone='warn'] .dc-progress-fill {
    background-color: var(--dc-status-warn-solid);
  }

  .dc-progress[data-tone='bad'] .dc-progress-fill {
    background-color: var(--dc-status-bad-solid);
  }

  .dc-progress[data-indeterminate='true'] .dc-progress-fill {
    position: absolute;
    inset-block: 0;
    width: 35%;
    animation: dc-progress-slide calc(var(--dc-motion-open) * 8) var(--dc-ease-standard) infinite;
  }

  @keyframes dc-progress-slide {
    from {
      transform: translateX(-100%);
    }
    to {
      transform: translateX(300%);
    }
  }

  :global(:root[data-motion='reduced']) .dc-progress[data-indeterminate='true'] .dc-progress-fill {
    animation: none;
    left: 0;
    width: 50%;
  }

  @media (prefers-reduced-motion: reduce) {
    :global(:root:not([data-motion='full'])) .dc-progress[data-indeterminate='true'] .dc-progress-fill {
      animation: none;
      left: 0;
      width: 50%;
    }
  }
</style>
