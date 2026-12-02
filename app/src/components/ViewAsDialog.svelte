<script lang="ts">
  import { untrack } from 'svelte'
  import { Badge, Button, Checkbox, Dialog, Icon, Notice, Stack, Text, TextField, Tooltip } from '../lib/craft'
  import * as backend from '../lib/backend'
  import type { SecurityRole, ViewAsResult, ViewAsState } from '../lib/backend'
  import { plural } from '../lib/format'

  // Modeling → View as: Power BI Desktop's "View as roles" dialog. Check roles (a row is visible
  // if any checked role allows it) and / or "Other user" (what USERPRINCIPALNAME() returns, for
  // dynamic roles), then OK applies them to every query of the document (`security.viewAs`).
  // A role filter that cannot be evaluated is reported here and the previous view stays.
  let {
    roles,
    current,
    onclose,
    onapplied,
  }: {
    roles: SecurityRole[]
    /** The view in effect: its roles and user start checked. */
    current: ViewAsState
    onclose: () => void
    onapplied: (result: ViewAsResult) => void
  } = $props()

  const same = (a: string, b: string) => a.localeCompare(b, undefined, { sensitivity: 'accent' }) === 0

  // The dialog edits a copy of the view in effect when it opened.
  const initial = untrack(() => ({
    roles: roles.filter((r) => current.roles.some((n) => same(n, r.name))).map((r) => r.name),
    userName: current.userName ?? '',
  }))
  let checked = $state<string[]>(initial.roles)
  let otherUser = $state(initial.userName !== '')
  let userName = $state(initial.userName)
  let applying = $state(false)
  let error = $state<string | null>(null)
  let userInput = $state<ReturnType<typeof TextField> | null>(null)

  const dynamicChecked = $derived(roles.filter((r) => r.dynamic && checked.includes(r.name)))
  const needsUser = $derived(otherUser && userName.trim() === '')

  function toggle(name: string, on: boolean) {
    checked = on ? [...checked.filter((n) => n !== name), name] : checked.filter((n) => n !== name)
    error = null
  }

  function toggleOther(on: boolean) {
    otherUser = on
    error = null
    if (on) queueMicrotask(() => userInput?.focus())
  }

  /** `Table: filter` lines of a role (its tooltip and summary). */
  function filters(role: SecurityRole): string[] {
    return role.tablePermissions.map((p) => `${p.table}: ${p.filterExpression?.trim() || '(no row filter)'}`)
  }

  async function apply() {
    if (applying || needsUser) return
    applying = true
    error = null
    // Model order, as Desktop lists them.
    const selected = roles.filter((r) => checked.includes(r.name)).map((r) => r.name)
    const result = await backend.viewAs(selected, otherUser ? userName : null)
    applying = false
    if (result.ok) onapplied(result.value)
    else error = result.error
  }

  function keydown(event: KeyboardEvent) {
    if (event.key === 'Enter') {
      event.preventDefault()
      void apply()
    }
  }
</script>

<Dialog title="View as roles" width={520} {onclose}>
  <Stack gap="item">
    <Text as="p" role="label" shade="muted">
      See the report and the data as members of the checked roles would: each role's DAX row filters apply to every
      visual, table and measure (a row is visible if any checked role allows it). Nothing is saved to the file.
    </Text>
    <ul class="roles" aria-label="Roles">
      {#each roles as role, i (i)}
        {@const lines = filters(role)}
        <li>
          <div class="role-header" title={[role.description ?? '', ...lines].filter(Boolean).join('\n')}>
            <Checkbox
              checked={checked.includes(role.name)}
              onchange={(on) => toggle(role.name, on)}
              disabled={applying}
            >
              <span class="role-label">
                <Text role="body-strong">{role.name}</Text>
                {#if role.dynamic}
                  <Tooltip text="A filter uses USERPRINCIPALNAME(), USERNAME(), USEROBJECTID() or CUSTOMDATA(): check Other user and enter a user name">
                    <Badge size="sm" variant="outline">
                      <Icon name="viewAs" size="sm" /> per user
                    </Badge>
                  </Tooltip>
                {/if}
                {#if role.members != null}
                  <Text role="label" shade="muted">{plural(role.members, 'member')}</Text>
                {/if}
              </span>
            </Checkbox>
          </div>
          {#if role.description}
            <p class="detail"><Text role="label" shade="muted">{role.description}</Text></p>
          {/if}
          {#each lines as line, j (j)}
            <p class="filter" title={line}>
              <Text role="mono" shade="muted" truncate>{line}</Text>
            </p>
          {/each}
        </li>
      {/each}
    </ul>
    <div class="other">
      <Checkbox checked={otherUser} onchange={toggleOther} disabled={applying} label="Other user" />
      <div class="user-field">
        <TextField
          bind:this={userInput}
          bind:value={userName}
          oninput={() => (error = null)}
          onkeydown={keydown}
          disabled={!otherUser || applying}
          placeholder="someone@contoso.com"
          ariaLabel="Other user: user principal name"
          spellcheck={false}
        />
      </div>
    </div>
    <Text as="p" role="label" shade="muted">
      Other user is what <code>USERPRINCIPALNAME()</code> and <code>USERNAME()</code> return, for roles that filter by user.
    </Text>
    {#if dynamicChecked.length > 0 && !otherUser}
      <Notice tone="warn">
        {dynamicChecked.map((r) => r.name).join(', ')}
        {dynamicChecked.length === 1 ? 'filters' : 'filter'} by user: without Other user no user matches.
      </Notice>
    {/if}
    {#if error}
      <Notice tone="bad">{error}</Notice>
    {/if}
  </Stack>
  {#snippet footer()}
    <Tooltip text="Enter the other user" disabled={!needsUser}>
      <Button variant="primary" onclick={() => void apply()} disabled={applying || needsUser} loading={applying}>
        {applying ? 'Applying…' : 'OK'}
      </Button>
    </Tooltip>
    <Button onclick={onclose}>Cancel</Button>
  {/snippet}
</Dialog>

<style>
  .roles {
    --dc-const-roles-max-h: 320px; /* const: altura máxima da lista de perfis RLS */
    max-height: var(--dc-const-roles-max-h);
    margin: 0;
    padding: var(--dc-space-gap-inline) 0;
    overflow: auto;
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    background-color: var(--dc-surface-panel);
    list-style: none;
  }

  .roles li {
    padding: var(--dc-space-gap-inline) var(--dc-space-pad-segment) var(--dc-space-pad-control);
  }

  .roles li + li {
    border-top: var(--dc-stroke-thin) solid var(--dc-line-border);
  }

  .role-header {
    display: flex;
    align-items: center;
    min-width: 0;
  }

  .role-label {
    display: inline-flex;
    align-items: center;
    flex-wrap: wrap;
    gap: var(--dc-space-gap-item);
    overflow-wrap: anywhere;
  }

  .detail,
  .filter {
    margin: var(--dc-space-gap-tight) 0 0 var(--dc-size-page-margin);
  }

  .filter {
    overflow: hidden;
  }

  .other {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-section);
    margin-top: var(--dc-space-gap-inline);
  }

  .user-field {
    flex: 1;
    min-width: 0;
  }
</style>
