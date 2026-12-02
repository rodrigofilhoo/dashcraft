<script lang="ts">
  export type SpacerSize = 'tight' | 'inline' | 'row' | 'stack' | 'item' | 'section' | 'flex'

  let { size = 'flex' }: { size?: SpacerSize } = $props()
</script>

<span class="dc-spacer" data-size={size} aria-hidden="true"></span>

<style>
  .dc-spacer {
    display: block;
    flex: none;
  }

  .dc-spacer[data-size='flex'] {
    flex: 1 1 auto;
  }

  .dc-spacer[data-size='tight'] {
    width: var(--dc-space-gap-tight);
    height: var(--dc-space-gap-tight);
  }

  .dc-spacer[data-size='inline'] {
    width: var(--dc-space-gap-inline);
    height: var(--dc-space-gap-inline);
  }

  .dc-spacer[data-size='row'] {
    width: var(--dc-space-gap-row);
    height: var(--dc-space-gap-row);
  }

  .dc-spacer[data-size='stack'] {
    width: var(--dc-space-gap-stack);
    height: var(--dc-space-gap-stack);
  }

  .dc-spacer[data-size='item'] {
    width: var(--dc-space-gap-item);
    height: var(--dc-space-gap-item);
  }

  .dc-spacer[data-size='section'] {
    width: var(--dc-space-gap-section);
    height: var(--dc-space-gap-section);
  }
</style>
