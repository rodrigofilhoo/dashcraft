<script lang="ts">
  import Stack from '../../primitives/Stack.svelte'
  import Row from '../../primitives/Row.svelte'
  import Text from '../../primitives/Text.svelte'
  import Button from '../../controls/Button.svelte'
  import IconButton from '../../controls/IconButton.svelte'
  import ToggleButton from '../../controls/ToggleButton.svelte'
  import SplitButton from '../../controls/SplitButton.svelte'
  import Link from '../../controls/Link.svelte'

  let toggled = $state(true)
</script>

<Stack gap="section">
  <Stack gap="stack">
    <Text role="heading" as="h3">Button variants &amp; states</Text>
    <Row gap="item" wrap>
      <Button variant="primary" icon="save">Primary</Button>
      <Button variant="secondary">Secondary</Button>
      <Button variant="subtle" icon="settings">Subtle</Button>
      <Button variant="danger" icon="close">Danger</Button>
      <Button variant="primary" loading>Loading</Button>
      <Button variant="secondary" disabled>Disabled</Button>
      <Button variant="primary" size="sm">Small</Button>
    </Row>
  </Stack>

  <Stack gap="stack">
    <Text role="heading" as="h3">IconButton, ToggleButton, SplitButton, Link</Text>
    <Row gap="item" wrap>
      <IconButton icon="refresh" label="Refresh" variant="secondary" />
      <IconButton icon="settings" label="Settings" variant="subtle" />
      <IconButton icon="close" label="Close" variant="danger" size="sm" />
      <IconButton icon="save" label="Save" disabled />
      <ToggleButton bind:pressed={toggled} icon="filter">Filter ({toggled ? 'on' : 'off'})</ToggleButton>
      <SplitButton variant="primary" icon="play">Run</SplitButton>
      <SplitButton variant="secondary">Export</SplitButton>
      <Link href="#story">Learn more</Link>
      <Link disabled>Disabled link</Link>
    </Row>
  </Stack>
</Stack>
