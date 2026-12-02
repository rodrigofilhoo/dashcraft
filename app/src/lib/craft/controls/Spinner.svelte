<script lang="ts">
  let {
    size = 'md',
    label = 'Loading',
  }: {
    size?: 'sm' | 'md' | 'lg'
    label?: string
  } = $props()
</script>

<span class="dc-spinner" data-size={size} role="status" aria-label={label}></span>

<style>
  .dc-spinner {
    display: inline-block;
    flex: none;
    width: var(--dc-size-icon-md);
    height: var(--dc-size-icon-md);
    border: var(--dc-stroke-medium) solid var(--dc-line-border);
    border-top-color: var(--dc-accent-strong);
    border-radius: var(--dc-radius-pill);
    animation: dc-spin calc(var(--dc-motion-open) * 5) linear infinite;
  }

  .dc-spinner[data-size='sm'] {
    width: var(--dc-size-icon-sm);
    height: var(--dc-size-icon-sm);
  }

  .dc-spinner[data-size='lg'] {
    width: var(--dc-size-icon-lg);
    height: var(--dc-size-icon-lg);
    border-width: var(--dc-stroke-thick);
  }

  @keyframes dc-spin {
    to {
      transform: rotate(360deg);
    }
  }

  :global(:root[data-motion='reduced']) .dc-spinner {
    animation: none;
    opacity: var(--dc-opacity-disabled);
  }

  @media (prefers-reduced-motion: reduce) {
    :global(:root:not([data-motion='full'])) .dc-spinner {
      animation: none;
      opacity: var(--dc-opacity-disabled);
    }
  }
</style>
