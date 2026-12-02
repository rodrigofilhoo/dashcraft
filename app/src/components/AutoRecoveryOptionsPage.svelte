<script lang="ts">
  import { onMount } from 'svelte'
  import { Checkbox, Notice, Section, Stack, Text } from '../lib/craft'
  import { autoRecovery, setAutoRecovery, type AutoRecoveryDto } from '../lib/backend'

  // Options → Auto recovery (Global): whether unsaved edits are kept so they can be restored after
  // DashCraft stops unexpectedly. Desktop saves a recovery copy every few minutes; DashCraft
  // journals each edit as it happens (`doc.recovery.*`), so there is no interval to choose.
  let current = $state.raw<AutoRecoveryDto | null>(null)
  let busy = $state(false)
  let error = $state<string | null>(null)

  onMount(() => {
    void (async () => {
      const got = await autoRecovery()
      if (got.ok) current = got.value
      else error = got.error
    })()
  })

  async function toggle(next: boolean) {
    busy = true
    error = null
    const set = await setAutoRecovery(next)
    busy = false
    if (set.ok) current = set.value
    else error = set.error
  }
</script>

<div class="recovery-page" aria-busy={busy}>
  <Stack gap="section">
    <Text as="h2" role="heading">Auto recovery</Text>
    {#if error}
      <Notice tone="bad">{error}</Notice>
    {/if}
    <Checkbox
      checked={current?.enabled ?? false}
      disabled={busy || !current?.available}
      onchange={(next) => void toggle(next)}
    >
      <Stack gap="tight">
        <Text role="body-strong">Keep unsaved edits for recovery</Text>
        <Text role="body" shade="muted">
          Every edit is recorded as you make it. If DashCraft stops before you save, it offers to restore the edits the
          next time it starts. Turning this off deletes the recovery files of open documents.
        </Text>
      </Stack>
    </Checkbox>
    <Section title="Recovery file location">
      {#if current?.location}
        <p class="location-line"><code class="location">{current.location}</code></p>
        <Text as="p" role="label" shade="muted">
          In your user data folder, never next to your projects. Recovery files are deleted when you save, reload or
          close a document.
        </Text>
      {:else if current}
        <Text as="p" role="body" shade="muted">
          There is no user data folder on this computer, so Auto recovery is unavailable.
        </Text>
      {/if}
    </Section>
  </Stack>
</div>

<style>
  .recovery-page {
    --dc-const-options-page-max-w: 760px; /* const: largura de leitura das páginas de opções */
    max-width: var(--dc-const-options-page-max-w);
  }

  .location-line {
    margin: 0;
  }

  .location {
    word-break: break-all;
  }
</style>
