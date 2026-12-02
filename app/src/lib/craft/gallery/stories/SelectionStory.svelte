<script lang="ts">
  import Stack from '../../primitives/Stack.svelte'
  import Row from '../../primitives/Row.svelte'
  import Text from '../../primitives/Text.svelte'
  import Select from '../../controls/Select.svelte'
  import ComboBox from '../../controls/ComboBox.svelte'
  import Checkbox from '../../controls/Checkbox.svelte'
  import Radio from '../../controls/Radio.svelte'
  import RadioGroup from '../../controls/RadioGroup.svelte'
  import Switch from '../../controls/Switch.svelte'
  import Slider from '../../controls/Slider.svelte'
  import Badge from '../../controls/Badge.svelte'
  import Kbd from '../../controls/Kbd.svelte'
  import Progress from '../../controls/Progress.svelte'
  import Spinner from '../../controls/Spinner.svelte'

  let checkA = $state(true)
  let checkB = $state(false)
  let radioVal = $state('compact')
  let switchOn = $state(true)
  let sliderVal = $state(42)
  let selectVal = $state('sum')
  let comboVal = $state('Sales')

  const aggOptions = [
    { value: 'sum', label: 'Sum' },
    { value: 'avg', label: 'Average' },
    { value: 'count', label: 'Count' },
    { value: 'disabled', label: 'Median (unavailable)', disabled: true },
  ]
</script>

<Stack gap="section">
  <Stack gap="stack">
    <Text role="heading" as="h3">Checkboxes, Radios, Switch, Slider</Text>
    <Row gap="item" wrap>
      <Checkbox bind:checked={checkA}>Checked option</Checkbox>
      <Checkbox bind:checked={checkB} indeterminate>Mixed state</Checkbox>
      <Checkbox disabled>Disabled</Checkbox>
      <Switch bind:checked={switchOn}>Auto-refresh</Switch>
      <Switch disabled>Locked</Switch>
    </Row>
    <RadioGroup bind:value={radioVal} orientation="horizontal" ariaLabel="Density">
      <Radio value="compact">Compact</Radio>
      <Radio value="comfortable">Comfortable</Radio>
      <Radio value="other" disabled>Disabled</Radio>
    </RadioGroup>
    <Row gap="item">
      <Slider bind:value={sliderVal} min={0} max={100} ariaLabel="Zoom" />
      <Text role="mono">{sliderVal}%</Text>
    </Row>
  </Stack>

  <Stack gap="stack">
    <Text role="heading" as="h3">Select &amp; ComboBox</Text>
    <Row gap="item" wrap>
      <Select options={aggOptions} bind:value={selectVal} ariaLabel="Aggregation" />
      <ComboBox
        options={[
          { value: 'Sales', label: 'Sales' },
          { value: 'Product', label: 'Product' },
          { value: 'Customer', label: 'Customer' },
        ]}
        bind:value={comboVal}
        ariaLabel="Table"
      />
    </Row>
  </Stack>

  <Stack gap="stack">
    <Text role="heading" as="h3">Badge, Kbd, Progress, Spinner</Text>
    <Row gap="item" wrap>
      <Badge tone="neutral">Neutral</Badge>
      <Badge tone="accent" variant="solid">Accent</Badge>
      <Badge tone="good">Good</Badge>
      <Badge tone="warn">Warn</Badge>
      <Badge tone="bad">Error</Badge>
      <Badge tone="info" variant="outline">Info</Badge>
      <Kbd>Ctrl+S</Kbd>
      <Kbd>Esc</Kbd>
      <Spinner size="sm" />
      <Spinner size="md" />
    </Row>
    <Stack gap="row">
      <Progress value={65} />
      <Progress tone="good" value={100} />
      <Progress />
    </Stack>
  </Stack>
</Stack>
