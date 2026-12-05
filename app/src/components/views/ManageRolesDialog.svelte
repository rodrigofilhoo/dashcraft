<script lang="ts">
  import {
    Button,
    Dialog,
    DialogFooter,
    FieldRow,
    IconButton,
    ListRow,
    Notice,
    Select,
    Stack,
    Text,
    TextField,
  } from '../../lib/craft'
  import type { ModelTreeDto } from '../../lib/bindings'
  import { ops, type SecurityRoleOut } from '../../lib/ops'

  let {
    docId,
    tree,
    onclose,
    onchanged,
  }: {
    docId: string
    tree: ModelTreeDto
    onclose: () => void
    onchanged: () => Promise<void>
  } = $props()

  const tables = $derived(tree.tables.filter((t) => t.kind !== 'calculationGroup'))
  let roles = $state<SecurityRoleOut[]>([])
  let selectedRoleName = $state<string | null>(null)
  let editName = $state('')
  let editModelPerm = $state('read')
  let selectedTable = $state('')
  let tableFilters = $state<Record<string, string>>({})
  let tableOls = $state<Record<string, string>>({})

  let loading = $state(true)
  let saving = $state(false)
  let creating = $state(false)
  let error = $state<string | null>(null)

  async function loadRoles() {
    loading = true
    error = null
    const res = await ops.securityRoles({ docId })
    loading = false
    if (!res.ok) {
      error = res.error
      return
    }
    roles = res.value.roles
    if (!selectedRoleName && roles.length > 0) {
      selectRole(roles[0])
    } else if (selectedRoleName) {
      const found = roles.find((r) => r.name === selectedRoleName)
      if (found) selectRole(found)
    }
  }

  function selectRole(r: SecurityRoleOut) {
    creating = false
    selectedRoleName = r.name
    editName = r.name
    editModelPerm = r.modelPermission ?? 'read'
    const filters: Record<string, string> = {}
    for (const tp of r.tablePermissions) {
      if (tp.filterExpression) filters[tp.table] = tp.filterExpression
    }
    tableFilters = filters
    tableOls = {}
    if (!selectedTable && tables.length > 0) selectedTable = tables[0].name
  }

  function startCreate() {
    creating = true
    selectedRoleName = null
    editName = `Role ${roles.length + 1}`
    editModelPerm = 'read'
    tableFilters = {}
    tableOls = {}
    if (!selectedTable && tables.length > 0) selectedTable = tables[0].name
  }

  async function saveRole() {
    const trimmed = editName.trim()
    if (!trimmed) {
      error = 'Role name cannot be empty.'
      return
    }
    saving = true
    error = null
    try {
      const tablePermissions = tables
        .map((t) => {
          const filterExpression = (tableFilters[t.name] ?? '').trim() || null
          const metadataPermission = tableOls[t.name] && tableOls[t.name] !== 'default' ? tableOls[t.name] : null
          if (!filterExpression && !metadataPermission) return null
          return {
            table: t.name,
            filterExpression,
            metadataPermission,
          }
        })
        .filter((x): x is NonNullable<typeof x> => x !== null)

      if (creating) {
        const res = await ops.securityRoleCreate({
          docId,
          name: trimmed,
          modelPermission: editModelPerm,
          tablePermissions,
        })
        if (!res.ok) {
          error = res.error
          return
        }
        creating = false
        selectedRoleName = trimmed
      } else if (selectedRoleName) {
        const res = await ops.securityRoleUpdate({
          docId,
          role: selectedRoleName,
          name: trimmed,
          modelPermission: editModelPerm,
          tablePermissions,
        })
        if (!res.ok) {
          error = res.error
          return
        }
        selectedRoleName = trimmed
      }
      await loadRoles()
      await onchanged()
    } finally {
      saving = false
    }
  }

  async function deleteRole(name: string) {
    saving = true
    error = null
    try {
      const res = await ops.securityRoleDelete({ docId, role: name })
      if (!res.ok) {
        error = res.error
        return
      }
      if (selectedRoleName === name) selectedRoleName = null
      await loadRoles()
      await onchanged()
    } finally {
      saving = false
    }
  }

  $effect(() => {
    void loadRoles()
  })
</script>

<Dialog title="Manage roles" width={660} {onclose}>
  <Stack gap="item">
    {#if error}
      <Notice tone="bad">{error}</Notice>
    {/if}

    <div class="roles-grid">
      <div class="roles-col">
        <div class="col-header">
          <Text role="body-strong">Roles</Text>
          <Button variant="secondary" size="sm" icon="add" disabled={saving} onclick={startCreate}>Create</Button>
        </div>
        <div class="list-box" role="list" aria-label="Security roles">
          {#if loading}
            <Text role="body" shade="muted">Loading…</Text>
          {:else}
            {#each roles as r (r.name)}
              <ListRow selected={!creating && selectedRoleName === r.name} onclick={() => selectRole(r)}>
                <div class="role-item">
                  <span>{r.name}</span>
                  <IconButton icon="close" label={`Delete ${r.name}`} size="sm" disabled={saving} onclick={(e) => { e.stopPropagation(); void deleteRole(r.name) }} />
                </div>
              </ListRow>
            {:else}
              <Text role="body" shade="muted">No roles yet. Click Create.</Text>
            {/each}
          {/if}
        </div>
      </div>

      <div class="editor-col">
        {#if creating || selectedRoleName}
          <Stack gap="stack">
            <FieldRow label="Role name">
              <TextField bind:value={editName} ariaLabel="Role name" />
            </FieldRow>
            <FieldRow label="Model permission">
              <Select
                ariaLabel="Model permission"
                value={editModelPerm}
                options={[
                  { value: 'read', label: 'Read' },
                  { value: 'readRefresh', label: 'Read and refresh' },
                  { value: 'administrator', label: 'Administrator' },
                  { value: 'none', label: 'None' },
                ]}
                onchange={(v) => (editModelPerm = v)}
              />
            </FieldRow>
            <FieldRow label="Table">
              <Select
                ariaLabel="Table for RLS/OLS"
                value={selectedTable}
                options={tables.map((t) => ({ value: t.name, label: t.name }))}
                onchange={(v) => (selectedTable = v)}
              />
            </FieldRow>
            {#if selectedTable}
              <FieldRow label="DAX filter expression">
                <!-- design: allow(primitive/bypass, editor multilinha de expressão DAX de filtro RLS) -->
                <textarea
                  class="dc-textarea"
                  rows="4"
                  aria-label="Table filter DAX expression"
                  placeholder='e.g. [Region] = "West"'
                  value={tableFilters[selectedTable] ?? ''}
                  oninput={(e) => {
                    tableFilters = { ...tableFilters, [selectedTable]: (e.currentTarget as HTMLTextAreaElement).value }
                  }}
                ></textarea>
              </FieldRow>
              <FieldRow label="Table OLS">
                <Select
                  ariaLabel="Object-level security"
                  value={tableOls[selectedTable] ?? 'default'}
                  options={[
                    { value: 'default', label: 'Default (inherit)' },
                    { value: 'read', label: 'Read' },
                    { value: 'none', label: 'None (hidden)' },
                  ]}
                  onchange={(v) => (tableOls = { ...tableOls, [selectedTable]: v })}
                />
              </FieldRow>
            {/if}
          </Stack>
        {:else}
          <Text role="body" shade="muted">Select a role to edit its DAX row filters, or click Create.</Text>
        {/if}
      </div>
    </div>
  </Stack>

  {#snippet footer()}
    <DialogFooter>
      <Button variant="secondary" disabled={saving} onclick={onclose}>Close</Button>
      {#if creating || selectedRoleName}
        <Button variant="primary" disabled={saving} onclick={saveRole}>{saving ? 'Saving…' : 'Save role'}</Button>
      {/if}
    </DialogFooter>
  {/snippet}
</Dialog>

<style>
  .roles-grid {
    --dc-const-roles-left-w: 200px; /* const: largura da coluna de papéis */
    display: grid;
    grid-template-columns: var(--dc-const-roles-left-w) minmax(0, 1fr);
    gap: var(--dc-space-gap-section);
  }
  .roles-col,
  .editor-col {
    display: flex;
    flex-direction: column;
    gap: var(--dc-space-gap-stack);
  }
  .col-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .list-box {
    --dc-const-roles-list-h: 260px; /* const: altura da lista de papéis */
    max-height: var(--dc-const-roles-list-h);
    overflow-y: auto;
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    padding: var(--dc-space-pad-chip);
  }
  .role-item {
    display: flex;
    align-items: center;
    justify-content: space-between;
    width: 100%;
  }
  .dc-textarea {
    width: 100%;
    padding: var(--dc-space-pad-regular);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    background: var(--dc-surface-sunken);
    color: var(--dc-text-normal);
    font-family: var(--dc-type-mono-family);
    font-size: var(--dc-type-body-size);
    resize: vertical;
  }
</style>
