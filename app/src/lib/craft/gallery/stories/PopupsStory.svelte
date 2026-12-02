<script lang="ts">
  import Stack from '../../primitives/Stack.svelte'
  import Row from '../../primitives/Row.svelte'
  import Text from '../../primitives/Text.svelte'
  import Button from '../../controls/Button.svelte'
  import Popover from '../../patterns/Popover.svelte'
  import Menu, { type MenuEntry } from '../../composites/Menu.svelte'
  import MenuBar from '../../composites/MenuBar.svelte'
  import Tooltip from '../../composites/Tooltip.svelte'

  let menuAnchor = $state<HTMLElement | { x: number; y: number } | null>(null)
  let popAnchor = $state<HTMLElement | null>(null)
  let popOpen = $state(false)

  const menuItems: MenuEntry[] = [
    { label: 'Rename', icon: 'format', shortcut: 'F2', onclick: () => {} },
    { label: 'Duplicate', icon: 'copy', shortcut: 'Ctrl+D', onclick: () => {} },
    { separator: true, label: '' },
    { label: 'Checked item', checked: true, onclick: () => {} },
    {
      label: 'More actions',
      icon: 'more',
      submenu: [
        { label: 'Export JSON', icon: 'export', onclick: () => {} },
        { label: 'Disabled action', enabled: false },
      ],
    },
    { separator: true, label: '' },
    { label: 'Delete', icon: 'close', onclick: () => {} },
  ]
</script>

<Stack gap="section">
  <Stack gap="stack">
    <Text role="heading" as="h3">MenuBar, Menu, Popover &amp; Tooltip</Text>
    <MenuBar>
      <Button variant="subtle" size="sm" onclick={(e) => (menuAnchor = e.currentTarget as HTMLElement)}>
        File menu
      </Button>
      <Tooltip text="Opens a contextual popover anchored to this button">
        <Button
          variant="subtle"
          size="sm"
          onclick={(e) => {
            popAnchor = e.currentTarget as HTMLElement
            popOpen = !popOpen
          }}
        >
          Toggle Popover
        </Button>
      </Tooltip>
    </MenuBar>

    <Row gap="item">
      <Tooltip text="Keyboard shortcut Ctrl+S">
        <Button variant="secondary" icon="save">Hover or focus for Tooltip</Button>
      </Tooltip>
      <Button
        variant="secondary"
        onclick={(e) => {
          menuAnchor = { x: e.clientX, y: e.clientY }
        }}
      >
        Context menu at cursor
      </Button>
    </Row>
  </Stack>
</Stack>

{#if menuAnchor}
  <Menu items={menuItems} anchor={menuAnchor} onclose={() => (menuAnchor = null)} />
{/if}

<Popover open={popOpen} anchor={popAnchor} pad="regular" ondismiss={() => (popOpen = false)}>
  <Stack gap="row">
    <Text role="title">Popover content</Text>
    <Text role="body" shade="muted">Dismisses on Esc or outside click.</Text>
  </Stack>
</Popover>
