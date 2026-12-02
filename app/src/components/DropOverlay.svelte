<script lang="ts">
  import { Stack, Surface, Text } from '../lib/craft'

  let { active }: { active: boolean } = $props()
</script>

{#if active}
  <div class="drop-overlay" aria-hidden="true">
    <Surface level="raised" elevation="floating" radius="surface" pad="roomy" border>
      <Stack gap="inline" align="center">
        <Text role="heading" as="strong">Drop to open</Text>
        <Text role="body" shade="muted">PBIX, PBIT, PBIP, BIM, TMDL file or a PBIP / TMDL folder</Text>
      </Stack>
    </Surface>
  </div>
{/if}

<style>
  .drop-overlay {
    position: fixed;
    inset: 0;
    z-index: var(--dc-layer-overlay);
    display: grid;
    place-items: center;
    background-color: var(--dc-surface-scrim);
    border: var(--dc-stroke-heavy) dashed var(--dc-brand-yellow-text);
    pointer-events: none;
  }
</style>
