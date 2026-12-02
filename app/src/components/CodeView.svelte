<script lang="ts">
  import { Button, Spacer, Text, Tooltip } from '../lib/craft'
  import type { CodeLanguage } from '../lib/bindings'

  // Read-only code view: monospace text with line numbers. No editor (Monaco) yet, to keep the
  // bundle small. Line numbers are CSS counters, so copying the text never includes them.
  let {
    text,
    language,
    label,
    compact = false,
    languageLabel,
  }: { text: string; language: CodeLanguage; label?: string; compact?: boolean; languageLabel?: string } = $props()

  const LANGUAGE_LABELS: Record<CodeLanguage, string> = { dax: 'DAX', m: 'M', json: 'JSON', text: 'Text' }

  const lines = $derived(text.replace(/\r\n?/g, '\n').split('\n'))
  const gutter = $derived(`${String(lines.length).length + 1}ch`)
  let copied = $state(false)

  async function copy() {
    try {
      await navigator.clipboard.writeText(text)
      copied = true
      setTimeout(() => (copied = false), 1200)
    } catch {
      copied = false
    }
  }
</script>

<figure class="code-view" class:compact>
  <figcaption>
    <span class="lang"><Text role="caption" tone="accent">{languageLabel ?? LANGUAGE_LABELS[language]}</Text></span>
    {#if label}
      <span class="label"><Text role="caption" truncate>{label}</Text></span>
    {/if}
    <Spacer />
    <Text role="caption" shade="muted">{lines.length} {lines.length === 1 ? 'line' : 'lines'}</Text>
    <Tooltip text="Copy to clipboard">
      <Button size="sm" onclick={copy}>{copied ? 'Copied' : 'Copy'}</Button>
    </Tooltip>
  </figcaption>
  <pre style:--gutter={gutter}><code>{#each lines as line, i (i)}<span class="line">{line}</span>{/each}</code></pre>
</figure>

<style>
  .code-view {
    display: flex;
    flex-direction: column;
    min-height: 0;
    margin: 0;
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-sm);
    background-color: var(--dc-surface-sunken);
  }

  figcaption {
    display: flex;
    align-items: center;
    gap: var(--dc-space-gap-item);
    padding: var(--dc-space-gap-tight) var(--dc-space-pad-control) var(--dc-space-gap-tight) var(--dc-space-pad-regular);
    border-bottom: var(--dc-stroke-thin) solid var(--dc-line-border);
    background-color: var(--dc-surface-chrome);
  }

  .lang {
    font-weight: var(--dc-type-body-strong-weight);
  }

  .label {
    min-width: 0;
    overflow: hidden;
  }

  pre {
    flex: 1;
    min-height: 0;
    margin: 0;
    padding: var(--dc-space-pad-control) 0;
    overflow: auto;
    counter-reset: line;
    font-family: var(--dc-type-mono-family);
    font-size: var(--dc-type-mono-size);
    line-height: var(--dc-type-mono-line);
    tab-size: 4;
  }

  .compact pre {
    --dc-const-code-compact-h: 320px; /* const: altura máxima do bloco de código compacto */
    max-height: var(--dc-const-code-compact-h);
  }

  code {
    display: block;
    width: max-content;
    min-width: 100%;
  }

  .line {
    display: block;
    padding-right: var(--dc-space-pad-segment);
    white-space: pre;
  }

  .line::before {
    counter-increment: line;
    content: counter(line);
    display: inline-block;
    box-sizing: content-box;
    width: var(--gutter);
    margin-right: var(--dc-space-pad-segment);
    padding: 0 var(--dc-space-pad-control) 0 var(--dc-space-pad-chip);
    border-right: var(--dc-stroke-thin) solid var(--dc-line-border);
    text-align: right;
    color: var(--dc-text-faint);
    user-select: none;
    -webkit-user-select: none;
  }
</style>
