<script lang="ts">
  import Icon from '../primitives/Icon.svelte'
  import IconButton from './IconButton.svelte'
  import TextField from './TextField.svelte'

  let {
    value = $bindable(''),
    placeholder = 'Search',
    size = 'md',
    disabled = false,
    id,
    role,
    ariaLabel = 'Search',
    ariaExpanded,
    ariaControls,
    onclear,
    oninput,
    onkeydown,
    onfocus,
    onblur,
  }: {
    value?: string
    placeholder?: string
    size?: 'sm' | 'md'
    disabled?: boolean
    id?: string
    role?: string
    ariaLabel?: string
    ariaExpanded?: boolean
    ariaControls?: string
    onclear?: () => void
    oninput?: (event: Event & { currentTarget: HTMLInputElement }) => void
    onkeydown?: (event: KeyboardEvent & { currentTarget: HTMLInputElement }) => void
    onfocus?: (event: FocusEvent & { currentTarget: HTMLInputElement }) => void
    onblur?: (event: FocusEvent & { currentTarget: HTMLInputElement }) => void
  } = $props()

  let field = $state<ReturnType<typeof TextField> | null>(null)

  export function focus() {
    field?.focus()
  }

  export function blur() {
    field?.blur()
  }

  function clear() {
    value = ''
    onclear?.()
  }

  function handleKeydown(event: KeyboardEvent & { currentTarget: HTMLInputElement }) {
    if (event.key === 'Escape' && value.length > 0) {
      event.preventDefault()
      event.stopPropagation()
      clear()
      return
    }
    onkeydown?.(event)
  }
</script>

<TextField
  bind:this={field}
  {id}
  bind:value
  {placeholder}
  {size}
  {disabled}
  {role}
  {ariaLabel}
  {ariaExpanded}
  {ariaControls}
  {oninput}
  onkeydown={handleKeydown}
  {onfocus}
  {onblur}
>
  {#snippet leading()}
    <Icon name="search" size="sm" />
  {/snippet}
  {#snippet trailing()}
    {#if value.length > 0 && !disabled}
      <IconButton icon="close" label="Clear search" size="sm" iconSize="glyph-sm" onclick={clear} />
    {/if}
  {/snippet}
</TextField>
