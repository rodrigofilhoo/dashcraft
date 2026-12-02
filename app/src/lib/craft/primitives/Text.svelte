<script lang="ts">
  import type { Snippet } from 'svelte'

  export type TextRole =
    | 'caption'
    | 'label'
    | 'body'
    | 'body-strong'
    | 'title'
    | 'heading'
    | 'body-large'
    | 'mono'
    | 'display'
  export type TextShade = 'normal' | 'muted' | 'faint' | 'disabled'
  export type TextTone = 'default' | 'good' | 'warn' | 'bad' | 'info' | 'accent'

  let {
    role = 'body',
    shade = 'normal',
    tone = 'default',
    as = 'span',
    truncate = false,
    italic = false,
    forId,
    children,
  }: {
    role?: TextRole
    shade?: TextShade
    tone?: TextTone
    as?: 'span' | 'p' | 'div' | 'h1' | 'h2' | 'h3' | 'h4' | 'label' | 'code' | 'strong'
    truncate?: boolean
    italic?: boolean
    forId?: string
    children: Snippet
  } = $props()
</script>

<svelte:element
  this={as}
  class="dc-text"
  for={as === 'label' ? forId : undefined}
  data-role={role}
  data-shade={shade}
  data-tone={tone}
  data-truncate={truncate ? 'true' : undefined}
  data-italic={italic ? 'true' : undefined}
>
  {@render children()}
</svelte:element>

<style>
  .dc-text {
    margin: 0;
  }

  .dc-text[data-role='caption'] {
    font-family: var(--dc-type-caption-family);
    font-size: var(--dc-type-caption-size);
    line-height: var(--dc-type-caption-line);
    font-weight: var(--dc-type-caption-weight);
  }

  .dc-text[data-role='label'] {
    font-family: var(--dc-type-label-family);
    font-size: var(--dc-type-label-size);
    line-height: var(--dc-type-label-line);
    font-weight: var(--dc-type-label-weight);
  }

  .dc-text[data-role='body'] {
    font-family: var(--dc-type-body-family);
    font-size: var(--dc-type-body-size);
    line-height: var(--dc-type-body-line);
    font-weight: var(--dc-type-body-weight);
  }

  .dc-text[data-role='body-strong'] {
    font-family: var(--dc-type-body-strong-family);
    font-size: var(--dc-type-body-strong-size);
    line-height: var(--dc-type-body-strong-line);
    font-weight: var(--dc-type-body-strong-weight);
  }

  .dc-text[data-role='title'] {
    font-family: var(--dc-type-title-family);
    font-size: var(--dc-type-title-size);
    line-height: var(--dc-type-title-line);
    font-weight: var(--dc-type-title-weight);
  }

  .dc-text[data-role='heading'] {
    font-family: var(--dc-type-heading-family);
    font-size: var(--dc-type-heading-size);
    line-height: var(--dc-type-heading-line);
    font-weight: var(--dc-type-heading-weight);
  }

  .dc-text[data-role='body-large'] {
    font-family: var(--dc-type-body-large-family);
    font-size: var(--dc-type-body-large-size);
    line-height: var(--dc-type-body-large-line);
    font-weight: var(--dc-type-body-large-weight);
  }

  .dc-text[data-role='mono'] {
    font-family: var(--dc-type-mono-family);
    font-size: var(--dc-type-mono-size);
    line-height: var(--dc-type-mono-line);
    font-weight: var(--dc-type-mono-weight);
  }

  .dc-text[data-role='display'] {
    font-family: var(--dc-type-display-family);
    font-size: var(--dc-type-display-size);
    line-height: var(--dc-type-display-line);
    font-weight: var(--dc-type-display-weight);
  }

  .dc-text[data-shade='normal'] {
    color: var(--dc-text-normal);
  }

  .dc-text[data-shade='muted'] {
    color: var(--dc-text-muted);
  }

  .dc-text[data-shade='faint'] {
    color: var(--dc-text-faint);
  }

  .dc-text[data-shade='disabled'] {
    color: var(--dc-text-disabled);
  }

  .dc-text[data-tone='good'] {
    color: var(--dc-status-good-fg);
  }

  .dc-text[data-tone='warn'] {
    color: var(--dc-status-warn-fg);
  }

  .dc-text[data-tone='bad'] {
    color: var(--dc-status-bad-fg);
  }

  .dc-text[data-tone='info'] {
    color: var(--dc-status-info-fg);
  }

  .dc-text[data-tone='accent'] {
    color: var(--dc-accent-text);
  }

  .dc-text[data-truncate='true'] {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .dc-text[data-italic='true'] {
    font-style: italic;
  }
</style>
