<script lang="ts">
  import Toast, { type ToastItem } from './Toast.svelte'

  let {
    toasts,
    ondismiss,
  }: {
    toasts: readonly ToastItem[]
    ondismiss: (id: number) => void
  } = $props()
</script>

<div class="dc-toast-stack" aria-live="assertive">
  {#each toasts as t (t.id)}
    <Toast kind={t.kind} message={t.message} ondismiss={() => ondismiss(t.id)} />
  {/each}
</div>

<style>
  .dc-toast-stack {
    position: fixed;
    right: var(--dc-space-inset-screen);
    bottom: calc(var(--dc-layout-statusbar) + var(--dc-space-gap-section));
    z-index: var(--dc-layer-toast);
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-item);
    max-width: min(var(--dc-size-dialog-wrap), calc(100vw - var(--dc-size-window-cascade)));
    pointer-events: none;
  }
</style>
