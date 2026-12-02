<script lang="ts">
  import type { Snippet } from 'svelte'
  import Icon, { type IconName } from '../primitives/Icon.svelte'
  import Text from '../primitives/Text.svelte'

  let {
    icon,
    title,
    description,
    action,
  }: {
    icon?: IconName
    title: string
    description?: string
    action?: Snippet
  } = $props()
</script>

<div class="dc-empty-state">
  {#if icon}
    <span class="dc-empty-icon" aria-hidden="true">
      <Icon name={icon} size="lg" />
    </span>
  {/if}
  <Text role="body-strong" shade="muted" as="p">{title}</Text>
  {#if description}
    <Text role="label" shade="faint" as="p">{description}</Text>
  {/if}
  {#if action}
    <div class="dc-empty-action">{@render action()}</div>
  {/if}
</div>

<style>
  .dc-empty-state {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: var(--dc-space-gap-row);
    padding: var(--dc-space-pad-roomy) var(--dc-space-pad-regular);
    text-align: center;
  }

  .dc-empty-icon {
    color: var(--dc-text-faint);
  }

  .dc-empty-action {
    margin-top: var(--dc-space-gap-inline);
  }
</style>
