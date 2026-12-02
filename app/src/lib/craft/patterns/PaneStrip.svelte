<script lang="ts">
  import Icon, { type IconName } from '../primitives/Icon.svelte'
  import IconButton from '../controls/IconButton.svelte'
  import Tooltip from '../composites/Tooltip.svelte'
  import Text from '../primitives/Text.svelte'

  let {
    title,
    icon,
    side = 'right',
    onexpand,
  }: {
    title: string
    icon?: IconName
    side?: 'left' | 'right'
    onexpand: () => void
  } = $props()
</script>

<section class="dc-pane-strip" data-side={side} aria-label={`${title} (collapsed)`}>
  <Tooltip text={`Expand ${title}`}>
    <IconButton
      icon={side === 'right' ? 'chevronDoubleLeft' : 'chevronDoubleRight'}
      label={`Expand ${title}`}
      size="sm"
      onclick={onexpand}
    />
  </Tooltip>
  <button type="button" class="dc-strip-vertical dc-focus-ring" aria-label={`Expand ${title}`} onclick={onexpand}>
    {#if icon}
      <span class="dc-strip-icon" aria-hidden="true">
        <Icon name={icon} size="md" />
      </span>
    {/if}
    <span class="dc-strip-label">
      <Text role="title" as="span">{title}</Text>
    </span>
  </button>
</section>

<style>
  .dc-pane-strip {
    display: flex;
    flex: none;
    flex-direction: column;
    align-items: center;
    gap: var(--dc-space-gap-stack);
    width: var(--dc-layout-pane-strip);
    padding-top: var(--dc-space-pad-regular);
    background-color: var(--dc-surface-raised);
    color: var(--dc-text-normal);
  }

  .dc-pane-strip[data-side='right'] {
    border-left: var(--dc-stroke-thin) solid var(--dc-line-border);
  }

  .dc-pane-strip[data-side='left'] {
    border-right: var(--dc-stroke-thin) solid var(--dc-line-border);
  }

  .dc-strip-vertical {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--dc-space-gap-item);
    padding: var(--dc-space-pad-control) var(--dc-space-gap-tight);
    border: 0;
    border-radius: var(--dc-radius-control);
    background: transparent;
    color: var(--dc-text-normal);
    cursor: pointer;
  }

  .dc-strip-vertical:hover {
    background-color: var(--dc-state-hover);
  }

  .dc-strip-icon {
    display: inline-flex;
    transform: rotate(90deg);
    color: var(--dc-text-muted);
  }

  .dc-strip-label {
    writing-mode: vertical-rl;
  }
</style>
