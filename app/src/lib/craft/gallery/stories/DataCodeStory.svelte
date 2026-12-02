<script lang="ts">
  import Stack from '../../primitives/Stack.svelte'
  import Row from '../../primitives/Row.svelte'
  import Text from '../../primitives/Text.svelte'
  import CodeSurface from '../../patterns/CodeSurface.svelte'
  import DataTableHeader from '../../patterns/DataTableHeader.svelte'
  import DataTableCell from '../../patterns/DataTableCell.svelte'
</script>

<Stack gap="section">
  <Stack gap="stack">
    <Text role="heading" as="h3">CodeSurface &amp; DAX syntax tokens</Text>
    <CodeSurface lines={3}>
      <pre class="story-code"><span class="kw">EVALUATE</span>
<span class="fn">SUMMARIZECOLUMNS</span>( Sales[Region], <span class="str">"Total"</span>, <span class="ms">[Total Sales]</span> )
<span class="cmt">-- 2026 sample query (<span class="num">42</span>)</span></pre>
    </CodeSurface>
  </Stack>

  <Stack gap="stack">
    <Text role="heading" as="h3">DataTableHeader &amp; DataTableCell</Text>
    <div class="story-table" role="grid" aria-label="Sample data table">
      <Row gap="none">
        <DataTableHeader label="Region" sort="asc" selected width={140} />
        <DataTableHeader label="Orders" numeric width={100} />
        <DataTableHeader label="Revenue" numeric filtered width={120} />
      </Row>
      <Row gap="none">
        <DataTableCell width={140}>North</DataTableCell>
        <DataTableCell numeric width={100}>1,240</DataTableCell>
        <DataTableCell numeric width={120}>48,920.00</DataTableCell>
      </Row>
      <Row gap="none">
        <DataTableCell striped selected width={140}>South</DataTableCell>
        <DataTableCell striped numeric selected width={100}>980</DataTableCell>
        <DataTableCell striped nullish selected width={120}>(Blank)</DataTableCell>
      </Row>
    </div>
  </Stack>
</Stack>

<style>
  .story-code {
    margin: 0;
  }

  .kw {
    color: var(--dc-code-keyword);
  }

  .fn {
    color: var(--dc-code-function);
  }

  .str {
    color: var(--dc-code-string);
  }

  .num {
    color: var(--dc-code-number);
  }

  .cmt {
    color: var(--dc-code-comment);
  }

  .ms {
    color: var(--dc-code-measure);
  }

  .story-table {
    display: flex;
    flex-direction: column;
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    overflow: hidden;
    width: fit-content;
  }
</style>
