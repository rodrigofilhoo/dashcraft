<script lang="ts">
  import { Badge, Button, Icon, Text, TextField } from '../../lib/craft'
  import type { VisualDto } from '../../lib/bindings'

  export interface VisualCalcEntry {
    name: string
    expression: string
    formatString?: string | null
    hidden?: boolean
  }

  const VISUAL_CALC_FNS = [
    'RUNNINGSUM([Field])',
    'MOVINGAVERAGE([Field], 3)',
    'PREVIOUS([Field])',
    'NEXT([Field])',
    'FIRST([Field])',
    'LAST([Field])',
    'COLLAPSE([Field])',
    'COLLAPSEALL([Field])',
    'EXPAND([Field])',
    'EXPANDALL([Field])',
    'LOOKUP([Field], [Category], "Value")',
  ]

  let {
    visual,
    calculations = [],
    onsave,
    onclose,
  }: {
    visual: VisualDto
    calculations?: VisualCalcEntry[]
    onsave: (calculations: VisualCalcEntry[]) => void
    onclose: () => void
  } = $props()

  let items = $state<VisualCalcEntry[]>([])
  let draftName = $state('Calculation')
  let draftExpr = $state('')
  let editingIndex = $state<number | null>(null)

  $effect(() => {
    items = calculations.map((c) => ({ ...c }))
    editingIndex = null
    const defaultField = visual.fields[0]?.displayName ?? 'Field'
    draftName = `Calculation ${calculations.length + 1}`
    draftExpr = `RUNNINGSUM([${defaultField}])`
  })

  function applyDraft() {
    const name = draftName.trim()
    const expression = draftExpr.trim()
    if (!name || !expression) return
    const next = [...items]
    if (editingIndex !== null && next[editingIndex]) {
      next[editingIndex] = { ...next[editingIndex], name, expression }
    } else {
      next.push({ name, expression })
    }
    items = next
    editingIndex = null
    onsave(next)
  }

  function removeAt(idx: number) {
    const next = items.filter((_, i) => i !== idx)
    items = next
    if (editingIndex === idx) editingIndex = null
    onsave(next)
  }

  function editAt(idx: number) {
    const item = items[idx]
    if (!item) return
    editingIndex = idx
    draftName = item.name
    draftExpr = item.expression
  }

  function insertTemplate(tmpl: string) {
    const firstField = visual.fields[0]?.displayName
    draftExpr = firstField ? tmpl.replace('[Field]', `[${firstField}]`) : tmpl
  }
</script>

<div class="vcalc-bar" role="region" aria-label="Visual calculation editor">
  <div class="vcalc-head">
    <div class="vcalc-title">
      <Icon name="newMeasure" size="sm" />
      <Text role="body-strong">Visual calculations — {visual.title || visual.visualType}</Text>
      <Badge tone="accent">{items.length}</Badge>
    </div>
    <Button size="sm" variant="subtle" onclick={onclose}>Close</Button>
  </div>

  <div class="vcalc-form">
    <TextField
      ariaLabel="Calculation name"
      size="sm"
      value={draftName}
      placeholder="Name"
      oninput={(e) => (draftName = e.currentTarget.value)}
    />
    <div class="expr-wrap">
      <TextField
        ariaLabel="Visual calculation DAX expression"
        size="sm"
        value={draftExpr}
        placeholder="e.g. RUNNINGSUM([Sales])"
        oninput={(e) => (draftExpr = e.currentTarget.value)}
      />
    </div>
    <Button size="sm" variant="primary" onclick={applyDraft}>
      {editingIndex !== null ? 'Update' : 'Add'}
    </Button>
  </div>

  <div class="vcalc-chips">
    <Text role="label" shade="muted">Functions:</Text>
    {#each VISUAL_CALC_FNS as fn (fn)}
      <button type="button" class="chip" onclick={() => insertTemplate(fn)}>
        {fn.split('(')[0]}
      </button>
    {/each}
  </div>

  {#if items.length > 0}
    <div class="vcalc-list">
      {#each items as item, idx (`${item.name}-${idx}`)}
        <div class="vcalc-item">
          <button type="button" class="vcalc-item-btn" onclick={() => editAt(idx)}>
            <Text role="body-strong">{item.name}</Text>
            <Text role="mono" shade="muted">= {item.expression}</Text>
          </button>
          <Button size="sm" variant="subtle" onclick={() => removeAt(idx)}>Remove</Button>
        </div>
      {/each}
    </div>
  {/if}
</div>

<style>
  .vcalc-bar {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-2);
    padding: var(--dc-space-2) var(--dc-space-3);
    border-bottom: var(--dc-border-w) solid var(--dc-border-subtle);
    background: var(--dc-surface-elevated);
  }
  .vcalc-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .vcalc-title {
    display: flex;
    align-items: center;
    gap: var(--dc-space-2);
  }
  .vcalc-form {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 2fr) auto;
    gap: var(--dc-space-2);
    align-items: center;
  }
  .expr-wrap {
    min-width: 0;
  }
  .vcalc-chips {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--dc-space-1);
  }
  .chip {
    padding: var(--dc-space-0-5) var(--dc-space-2);
    border-radius: var(--dc-radius-sm);
    border: var(--dc-border-w) solid var(--dc-border-subtle);
    background: var(--dc-surface-base);
    color: var(--dc-text-secondary);
    font-size: var(--dc-font-size-xs);
    font-family: var(--dc-font-mono);
    cursor: pointer;
  }
  .chip:hover {
    background: var(--dc-surface-hover);
    color: var(--dc-text-primary);
  }
  .vcalc-list {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-1);
  }
  .vcalc-item {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--dc-space-2);
    padding: var(--dc-space-1) var(--dc-space-2);
    border-radius: var(--dc-radius-sm);
    background: var(--dc-surface-base);
    border: var(--dc-border-w) solid var(--dc-border-subtle);
  }
  .vcalc-item-btn {
    display: flex;
    align-items: center;
    gap: var(--dc-space-2);
    border: none;
    background: transparent;
    cursor: pointer;
    color: inherit;
    text-align: left;
  }
</style>
