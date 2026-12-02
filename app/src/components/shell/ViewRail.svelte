<script lang="ts">
  import { ViewRail as CraftViewRail, type ViewRailItem } from '../../lib/craft'
  import type { ViewId } from '../../lib/shell'

  // Left view switcher, in Desktop order: Report, Table, Model, DAX query, TMDL.
  let { active, onselect, disabled = [] }: { active: ViewId; onselect: (id: ViewId) => void; disabled?: ViewId[] } = $props()

  const VIEWS: Array<{ id: ViewId; label: string; hint: string; icon: ViewRailItem['icon']; badge?: string }> = [
    { id: 'report', label: 'Report view', hint: 'Report pages: canvas, filters, visualizations', icon: 'report' },
    { id: 'table', label: 'Table view', hint: 'The rows of a table (data grid)', icon: 'data' },
    { id: 'model', label: 'Model view', hint: 'Tables and relationships (diagram)', icon: 'model' },
    { id: 'dax', label: 'DAX query view', hint: 'Run DAX queries over the loaded data', icon: 'document', badge: 'DAX' },
    { id: 'tmdl', label: 'TMDL view', hint: 'The semantic model as TMDL script (read-only)', icon: 'document', badge: 'TMDL' },
  ]

  const items = $derived<ViewRailItem[]>(
    VIEWS.map((v) => ({
      id: v.id,
      label: v.label,
      hint: v.hint,
      icon: v.icon,
      badge: v.badge,
      disabled: disabled.includes(v.id),
    })),
  )
</script>

<CraftViewRail {items} {active} onselect={(id) => onselect(id as ViewId)} />
