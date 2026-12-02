<script lang="ts">
  import Surface from '../../primitives/Surface.svelte'
  import Text from '../../primitives/Text.svelte'
  import Icon from '../../primitives/Icon.svelte'
  import Divider from '../../primitives/Divider.svelte'
  import Stack from '../../primitives/Stack.svelte'
  import Row from '../../primitives/Row.svelte'
  import Spacer from '../../primitives/Spacer.svelte'
  import VisuallyHidden from '../../primitives/VisuallyHidden.svelte'
</script>

<Stack gap="section">
  <Stack gap="stack">
    <Text role="heading" as="h3">Surface levels &amp; radii</Text>
    <Row gap="item" wrap>
      {#each ['background', 'panel', 'chrome', 'raised', 'sunken', 'canvas'] as const as level}
        <Surface {level} radius="surface" pad="regular" border>
          <Text role="label">{level}</Text>
        </Surface>
      {/each}
    </Row>
  </Stack>

  <Divider />

  <Stack gap="stack">
    <Text role="heading" as="h3">Typography roles &amp; tones</Text>
    <Stack gap="row">
      <Text role="display">Display</Text>
      <Text role="heading">Heading</Text>
      <Text role="title">Title</Text>
      <Text role="body-large">Body large</Text>
      <Text role="body-strong">Body strong</Text>
      <Text role="body">Body default</Text>
      <Text role="label">Label</Text>
      <Text role="caption" shade="muted">Caption muted</Text>
      <Text role="mono">SUM(Sales[Amount])</Text>
    </Stack>
    <Row gap="item" wrap>
      <Text tone="default">Default</Text>
      <Text tone="accent">Accent</Text>
      <Text tone="good">Good</Text>
      <Text tone="warn">Warn</Text>
      <Text tone="bad">Bad</Text>
      <Text tone="info">Info</Text>
      <Text shade="disabled">Disabled</Text>
    </Row>
  </Stack>

  <Divider />

  <Stack gap="stack">
    <Text role="heading" as="h3">Icons, Spacer &amp; VisuallyHidden</Text>
    <Row gap="item">
      <Icon name="save" size="sm" />
      <Icon name="save" size="md" />
      <Icon name="save" size="lg" />
      <Icon name="vColumn" size="lg" />
      <Spacer size="section" />
      <Text role="caption" shade="faint">
        Screen-reader only text follows
        <VisuallyHidden>Hidden accessible label</VisuallyHidden>
      </Text>
    </Row>
  </Stack>
</Stack>
