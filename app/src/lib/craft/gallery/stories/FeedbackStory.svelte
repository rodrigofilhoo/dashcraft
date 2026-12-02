<script lang="ts">
  import Stack from '../../primitives/Stack.svelte'
  import Row from '../../primitives/Row.svelte'
  import Text from '../../primitives/Text.svelte'
  import Button from '../../controls/Button.svelte'
  import Notice from '../../composites/Notice.svelte'
  import Toast from '../../composites/Toast.svelte'
  import NotificationBar from '../../patterns/NotificationBar.svelte'
  import Dialog from '../../patterns/Dialog.svelte'
  import DialogFooter from '../../patterns/DialogFooter.svelte'

  let dialogOpen = $state(false)
</script>

<Stack gap="section">
  <Stack gap="stack">
    <Text role="heading" as="h3">NotificationBar</Text>
    <NotificationBar tone="warn" message="There are pending changes in your queries that haven't been applied." ondismiss={() => {}}>
      {#snippet actions()}
        <Button variant="primary" size="sm">Apply changes</Button>
      {/snippet}
    </NotificationBar>
  </Stack>

  <Stack gap="stack">
    <Text role="heading" as="h3">Notices</Text>
    <Notice tone="info" title="Information">Read-only mode active for PBIX files.</Notice>
    <Notice tone="good" title="Saved">Project saved to disk.</Notice>
    <Notice tone="warn" title="Warning">Calculated table needs refresh.</Notice>
    <Notice tone="bad" title="Error" dismissible ondismiss={() => {}}>DAX syntax error on line 3.</Notice>
  </Stack>

  <Stack gap="stack">
    <Text role="heading" as="h3">Toast &amp; Dialog</Text>
    <Toast kind="info" message="Refresh completed in 120 ms." ondismiss={() => {}} />
    <Row gap="item">
      <Button variant="primary" onclick={() => (dialogOpen = true)}>Open Dialog</Button>
    </Row>
  </Stack>
</Stack>

{#if dialogOpen}
  <Dialog title="Confirm action" size="wrap" draggableTitle onclose={() => (dialogOpen = false)}>
    <Text role="body" as="p">
      Apply the pending model edits? Focus stays trapped inside until you close with Esc or a button.
    </Text>
    {#snippet footer()}
      <DialogFooter>
        <Button variant="secondary" onclick={() => (dialogOpen = false)}>Cancel</Button>
        <Button variant="primary" onclick={() => (dialogOpen = false)}>Apply</Button>
      </DialogFooter>
    {/snippet}
  </Dialog>
{/if}
