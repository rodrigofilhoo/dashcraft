<script lang="ts">
  let {
    orientation = 'horizontal',
    inset = false,
  }: {
    orientation?: 'horizontal' | 'vertical'
    inset?: boolean
  } = $props()
</script>

<div
  class="dc-divider"
  role="separator"
  aria-orientation={orientation}
  data-orientation={orientation}
  data-inset={inset ? 'true' : undefined}
></div>

<style>
  .dc-divider {
    flex: none;
    background-color: var(--dc-line-divider);
  }

  .dc-divider[data-orientation='horizontal'] {
    width: 100%;
    height: var(--dc-stroke-thin);
  }

  .dc-divider[data-orientation='horizontal'][data-inset='true'] {
    width: calc(100% - var(--dc-space-pad-regular) * 2);
    margin-inline: var(--dc-space-pad-regular);
  }

  .dc-divider[data-orientation='vertical'] {
    width: var(--dc-stroke-thin);
    align-self: stretch;
    min-height: var(--dc-size-icon-md);
  }

  .dc-divider[data-orientation='vertical'][data-inset='true'] {
    margin-block: var(--dc-space-gap-inline);
  }
</style>
