<script lang="ts">
  import { untrack } from 'svelte'
  import { Button, Dialog, Icon, Text, Tooltip } from '../../lib/craft'
  import AiOptionsPage from './AiOptionsPage.svelte'
  import AppearanceOptionsPage from '../AppearanceOptionsPage.svelte'
  import AutoRecoveryOptionsPage from '../AutoRecoveryOptionsPage.svelte'
  import { NOT_AVAILABLE } from '../../lib/shell'
  import type { AiStatusOut } from '../../lib/ops'

  // File → Options and settings → Options, as in Power BI Desktop: a dialog with the pages in a
  // left column (GLOBAL, CURRENT FILE). DashCraft has Appearance, Auto recovery (Global) and AI;
  // Desktop's other pages are listed disabled. Settings apply as soon as they are changed, so the
  // dialog has a single Close button.
  type Page = 'ai' | 'autoRecovery' | 'appearance'
  let {
    status,
    demo,
    page: initial = 'ai',
    onstatus,
    onclose,
  }: { status: AiStatusOut | null; demo: boolean; page?: Page; onstatus: (s: AiStatusOut) => void; onclose: () => void } = $props()

  let page = $state<Page>(untrack(() => initial))

  const GLOBAL = ['Data Load', 'Power Query Editor', 'DirectQuery', 'Security', 'Privacy', 'Regional settings', 'Diagnostics', 'Preview features']
  const CURRENT = ['Data Load', 'Regional settings', 'Privacy', 'Auto recovery', 'Report settings']
</script>

<Dialog title="Options" width={940} {onclose}>
  <div class="options">
    <nav class="pages" aria-label="Options pages">
      <div class="group-heading">
        <Text as="h3" role="caption" shade="muted">GLOBAL</Text>
      </div>
      {#each GLOBAL as name (name)}
        <Tooltip text={NOT_AVAILABLE} placement="right">
          <Button variant="subtle" size="sm" disabled>{name}</Button>
        </Tooltip>
      {/each}
      <Tooltip text="Theme, contrast, density and motion for the DashCraft shell" placement="right">
        <div class="nav-slot" class:active={page === 'appearance'}>
          <Button
            variant="subtle"
            size="sm"
            onclick={() => (page = 'appearance')}
          >
            <Icon name="themeGallery" size="sm" />
            Appearance
          </Button>
        </div>
      </Tooltip>
      <Tooltip text="Keep unsaved edits for recovery after a crash" placement="right">
        <div class="nav-slot" class:active={page === 'autoRecovery'}>
          <Button
            variant="subtle"
            size="sm"
            onclick={() => (page = 'autoRecovery')}
          >
            Auto recovery
          </Button>
        </div>
      </Tooltip>
      <Tooltip text="AI features (DashCraft): providers, keys, consents" placement="right">
        <div class="nav-slot" class:active={page === 'ai'}>
          <Button
            variant="subtle"
            size="sm"
            onclick={() => (page = 'ai')}
          >
            <Icon name="ai" size="sm" />
            AI
          </Button>
        </div>
      </Tooltip>
      <div class="group-heading">
        <Text as="h3" role="caption" shade="muted">CURRENT FILE</Text>
      </div>
      {#each CURRENT as name (name)}
        <Tooltip text={NOT_AVAILABLE} placement="right">
          <Button variant="subtle" size="sm" disabled>{name}</Button>
        </Tooltip>
      {/each}
    </nav>
    <div class="page">
      {#if page === 'ai'}
        <AiOptionsPage {status} {demo} {onstatus} />
      {:else if page === 'appearance'}
        <AppearanceOptionsPage />
      {:else}
        <AutoRecoveryOptionsPage />
      {/if}
    </div>
  </div>
  {#snippet footer()}
    <Button variant="primary" onclick={onclose}>Close</Button>
  {/snippet}
</Dialog>

<style>
  .options {
    --dc-const-options-h: 620px; /* const: altura máxima da janela de opções estilo Desktop */
    --dc-const-options-nav-w: 190px; /* const: largura da coluna de navegação de opções */
    display: flex;
    height: min(var(--dc-const-options-h), calc(100vh - var(--dc-size-window-cascade) * 9));
    margin: calc(var(--dc-space-pad-control) * -1) calc(var(--dc-space-pad-roomy) * -1) calc(var(--dc-space-pad-regular) * -1);
    border-top: var(--dc-stroke-thin) solid var(--dc-line-border);
  }

  .pages {
    display: flex;
    flex: none;
    flex-direction: column;
    gap: var(--dc-space-gap-tight);
    width: var(--dc-const-options-nav-w);
    padding: var(--dc-space-pad-regular) var(--dc-space-pad-control);
    overflow: auto;
    border-right: var(--dc-stroke-thin) solid var(--dc-line-border);
    background-color: var(--dc-surface-chrome);
  }

  .group-heading {
    margin: var(--dc-space-gap-stack) var(--dc-space-pad-control) var(--dc-space-gap-tight);
    text-transform: uppercase;
  }

  .pages :global(.dc-tooltip-trigger) {
    width: 100%;
  }

  .pages :global(.dc-button) {
    width: 100%;
    justify-content: flex-start;
    border-radius: var(--dc-radius-control);
    font-weight: var(--dc-type-body-weight);
  }

  .nav-slot.active :global(.dc-button) {
    background-color: var(--dc-surface-panel);
    box-shadow: inset var(--dc-stroke-heavy) 0 0 var(--dc-accent-strong);
    font-weight: var(--dc-type-body-strong-weight);
  }

  .page {
    flex: 1;
    min-width: 0;
    padding: var(--dc-space-gap-section) var(--dc-space-pad-roomy) var(--dc-space-pad-roomy);
    overflow: auto;
  }
</style>
