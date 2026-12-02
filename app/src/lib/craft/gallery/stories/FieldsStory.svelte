<script lang="ts">
  import Stack from '../../primitives/Stack.svelte'
  import Text from '../../primitives/Text.svelte'
  import TextField from '../../controls/TextField.svelte'
  import TextArea from '../../controls/TextArea.svelte'
  import NumberField from '../../controls/NumberField.svelte'
  import SearchField from '../../controls/SearchField.svelte'
  import FieldRow from '../../composites/FieldRow.svelte'
  import PropertyRow from '../../composites/PropertyRow.svelte'

  let name = $state('Total Sales')
  let expr = $state('SUM(Sales[Amount])')
  let width = $state(240)
  let query = $state('')
</script>

<Stack gap="section">
  <Stack gap="stack">
    <Text role="heading" as="h3">Text, Search, Number &amp; TextArea</Text>
    <FieldRow label="Measure name" forId="story-tf-name" help="Display name in the model">
      <TextField id="story-tf-name" bind:value={name} placeholder="Enter name" />
    </FieldRow>
    <FieldRow label="Invalid field" forId="story-tf-err">
      <TextField id="story-tf-err" value="Bad!" invalid message="Invalid identifier" />
    </FieldRow>
    <FieldRow label="Disabled" forId="story-tf-dis">
      <TextField id="story-tf-dis" value="Read-only value" disabled />
    </FieldRow>
    <FieldRow label="Search" forId="story-sf">
      <SearchField id="story-sf" bind:value={query} placeholder="Filter fields..." />
    </FieldRow>
    <PropertyRow label="Width" forId="story-nf" hint="Arrow Up/Down steps by 10">
      <NumberField id="story-nf" bind:value={width} min={0} max={2000} step={10} unit="px" />
    </PropertyRow>
    <FieldRow label="DAX expression" forId="story-ta">
      <TextArea id="story-ta" bind:value={expr} mono rows={3} />
    </FieldRow>
  </Stack>
</Stack>
