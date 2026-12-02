<script lang="ts">
  import { renderMarkdown } from '../../lib/markdown'

  // Markdown from an AI answer. `renderMarkdown` escapes every character of the text and emits
  // only its own fixed tags (no attributes from the input, links as plain text), so model text
  // such as `<script>` or `<img onerror>` is shown, never run (tests/markdown.test.ts).
  let { text }: { text: string } = $props()

  const html = $derived(renderMarkdown(text))
</script>

<!-- Fully escaped output of renderMarkdown (see above), never raw model text. -->
<!-- eslint-disable-next-line svelte/no-at-html-tags -->
<div class="markdown">{@html html}</div>

<style>
  .markdown {
    line-height: var(--dc-type-body-line);
    overflow-wrap: anywhere;
  }

  .markdown :global(p) {
    margin: 0 0 var(--dc-space-gap-item);
    white-space: pre-line;
  }

  .markdown :global(h3),
  .markdown :global(h4),
  .markdown :global(h5),
  .markdown :global(h6) {
    margin: var(--dc-space-gap-section) 0 var(--dc-space-gap-stack);
    font-family: var(--dc-type-title-family);
    font-size: var(--dc-type-title-size);
    line-height: var(--dc-type-title-line);
    font-weight: var(--dc-type-body-strong-weight);
  }

  .markdown :global(h3) {
    font-family: var(--dc-type-heading-family);
    font-size: var(--dc-type-heading-size);
    line-height: var(--dc-type-heading-line);
  }

  .markdown :global(h4) {
    font-family: var(--dc-type-title-family);
    font-size: var(--dc-type-title-size);
    line-height: var(--dc-type-title-line);
  }

  .markdown :global(ul),
  .markdown :global(ol) {
    margin: 0 0 var(--dc-space-gap-item);
    padding-left: var(--dc-space-pad-roomy);
  }

  .markdown :global(li) {
    margin: var(--dc-space-gap-tight) 0;
    white-space: pre-line;
  }

  .markdown :global(code) {
    padding: 0 var(--dc-space-gap-tight);
    border-radius: var(--dc-radius-control);
    background-color: var(--dc-surface-sunken);
    box-shadow: inset 0 0 0 var(--dc-stroke-thin) var(--dc-line-border);
  }

  .markdown :global(pre.md-code) {
    margin: 0 0 var(--dc-space-gap-item);
    padding: var(--dc-space-pad-control) var(--dc-space-pad-regular);
    overflow: auto;
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    background-color: var(--dc-surface-sunken);
  }

  .markdown :global(pre.md-code code) {
    padding: 0;
    background: none;
    box-shadow: none;
    white-space: pre;
  }

  .markdown :global(blockquote) {
    margin: 0 0 var(--dc-space-gap-item);
    padding: 0 0 0 var(--dc-space-pad-segment);
    border-left: var(--dc-stroke-heavy) solid var(--dc-line-control-edge);
    color: var(--dc-text-muted);
  }

  .markdown :global(hr) {
    margin: var(--dc-space-gap-item) 0;
    border: none;
    border-top: var(--dc-stroke-thin) solid var(--dc-line-border);
  }

  .markdown :global(table.md-table) {
    margin: 0 0 var(--dc-space-gap-item);
    border-collapse: collapse;
    font-family: var(--dc-type-label-family);
    font-size: var(--dc-type-label-size);
    line-height: var(--dc-type-label-line);
  }

  .markdown :global(table.md-table th),
  .markdown :global(table.md-table td) {
    padding: var(--dc-space-gap-tight) var(--dc-space-pad-control);
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    text-align: left;
    vertical-align: top;
  }

  .markdown :global(.md-url),
  .markdown :global(.md-image) {
    color: var(--dc-text-muted);
    font-family: var(--dc-type-label-family);
    font-size: var(--dc-type-label-size);
    line-height: var(--dc-type-label-line);
  }

  .markdown :global(.md-link) {
    text-decoration: underline dotted var(--dc-text-faint);
  }

  .markdown :global(.md-cut) {
    color: var(--dc-text-faint);
    font-style: italic;
  }
</style>
