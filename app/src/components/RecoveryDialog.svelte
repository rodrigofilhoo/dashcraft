<script lang="ts">
  import { Button, Dialog, Stack, Text, Tooltip } from '../lib/craft'
  import type { RecoveryJournal } from '../lib/backend'
  import { baseName, formatTimestamp, plural } from '../lib/format'

  // Document recovery: unsaved edits left by a session that ended without saving (DashCraft
  // stopped unexpectedly), as Power BI Desktop offers after a crash. Restore reopens the file
  // with the edits (still unsaved); Open saved opens the file as saved and, like Decide later,
  // keeps the edits to ask again next start; Discard deletes them.
  let {
    journals,
    pending,
    onrestore,
    onopensaved,
    ondiscard,
    onclose,
  }: {
    journals: RecoveryJournal[]
    /** The journal being restored or discarded. */
    pending: string | null
    onrestore: (id: string) => void
    onopensaved: (id: string) => void
    ondiscard: (id: string) => void
    onclose: () => void
  } = $props()

  const fileName = (path: string | null | undefined) => (path ? baseName(path) : 'Unknown file')

  function blocker(j: RecoveryJournal): string | null {
    if (j.problem) return j.problem
    if (!j.sourceExists) return 'The file is no longer at this path.'
    return null
  }
</script>

<Dialog title="Document recovery" width={620} {onclose}>
  <Stack gap="item">
    <Text as="p" role="body">
      DashCraft closed before these files were saved. Restore one to reopen it with its unsaved edits, then save it;
      Open saved opens the file as it was last saved and keeps the edits for the next start.
    </Text>
    <ul class="journals" aria-label="Recoverable files">
      {#each journals as j (j.recoveryId)}
        {@const problem = blocker(j)}
        {@const updated = formatTimestamp(j.updated)}
        <li>
          <div class="info">
            <Text as="strong" role="body-strong">{fileName(j.path)}</Text>
            <span class="path" title={j.path ?? ''}>
              <Text role="label" shade="muted" truncate>{j.path ?? ''}</Text>
            </span>
            <Text role="label" shade="normal">
              {plural(j.edits, 'unsaved edit')}{#if j.lastEdit}; last: {j.lastEdit}{/if}{#if updated}; {updated}{/if}
            </Text>
            {#if problem}
              <span role="note">
                <Text role="label" tone="bad">⚠ {problem}</Text>
              </span>
            {/if}
          </div>
          <div class="actions">
            <Button
              variant="primary"
              disabled={problem !== null || pending !== null}
              onclick={() => onrestore(j.recoveryId)}
              ariaLabel={`Restore ${fileName(j.path)}`}
            >
              Restore
            </Button>
            <Tooltip text="Open the file as it was last saved; the unsaved edits are offered again next start">
              <Button
                disabled={!j.path || !j.sourceExists || pending !== null}
                onclick={() => onopensaved(j.recoveryId)}
                ariaLabel={`Open saved ${fileName(j.path)}`}
              >
                Open saved
              </Button>
            </Tooltip>
            <Button
              disabled={pending !== null}
              onclick={() => ondiscard(j.recoveryId)}
              ariaLabel={`Discard the unsaved edits of ${fileName(j.path)}`}
            >
              Discard
            </Button>
          </div>
        </li>
      {/each}
    </ul>
  </Stack>
  {#snippet footer()}
    <Button onclick={onclose} disabled={pending !== null}>Decide later</Button>
  {/snippet}
</Dialog>

<style>
  .journals {
    --dc-const-journals-max-h: 360px; /* const: altura máxima da lista de arquivos recuperáveis */
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-item);
    max-height: var(--dc-const-journals-max-h);
    margin: 0;
    padding: 0;
    overflow: auto;
    list-style: none;
  }

  li {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-section);
    padding: var(--dc-space-pad-regular) var(--dc-space-pad-segment);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-surface);
    background-color: var(--dc-surface-panel);
  }

  .info {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
    gap: var(--dc-space-gap-tight);
  }

  .path {
    display: block;
    min-width: 0;
    overflow: hidden;
  }

  .actions {
    display: flex;
    flex: none;
    gap: var(--dc-space-gap-stack);
  }
</style>
