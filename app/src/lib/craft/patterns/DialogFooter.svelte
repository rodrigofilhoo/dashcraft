<script lang="ts">
  import type { Snippet } from 'svelte'

  let {
    align = 'end',
    leading,
    children,
  }: {
    align?: 'start' | 'end' | 'between'
    leading?: Snippet
    children: Snippet
  } = $props()
</script>

<div class="dc-dialog-footer-row" data-align={align}>
  {#if leading}
    <div class="dc-dialog-footer-leading">{@render leading()}</div>
  {/if}
  <div class="dc-dialog-footer-actions">
    {@render children()}
  </div>
</div>

<style>
  .dc-dialog-footer-row {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: var(--dc-space-gap-item);
    width: 100%;
  }

  .dc-dialog-footer-row[data-align='start'] {
    justify-content: flex-start;
  }

  .dc-dialog-footer-row[data-align='between'] {
    justify-content: space-between;
  }

  .dc-dialog-footer-leading {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-inline);
  }

  .dc-dialog-footer-actions {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-item);
  }

  .dc-dialog-footer-actions :global(.dc-button) {
    min-width: var(--dc-size-dialog-button);
    height: var(--dc-size-dialog-button-height);
  }
</style>
