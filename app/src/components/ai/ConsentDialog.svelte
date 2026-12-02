<script lang="ts">
  import { onMount } from 'svelte'
  import { Badge, Button, Dialog, Notice, Row, Spinner, Stack, Text, Tooltip } from '../../lib/craft'
  import { CAPABILITY_LABELS, EXPOSURE_LABELS, KIND_LABELS, placeOf, type ConsentNeeded } from '../../lib/ai'
  import { ops, type AiPreviewOut, type AiPreviewParams } from '../../lib/ops'

  // The consent dialog: shown when an AI request has no recorded consent. It previews the exact
  // request (`ai.preview`: endpoint, capability, kind of data and the JSON body, keys redacted)
  // and records the consent (`ai.consent.grant`) only when the person clicks "Allow and send".
  // Cancel, Esc and the backdrop decline: nothing is sent. While something else still blocks the
  // request (a missing API key), nothing can be allowed: the button only ever allows a request
  // that is then sent.
  let { need, preview, ondone }: { need: ConsentNeeded; preview: AiPreviewParams; ondone: (granted: boolean) => void } = $props()

  let loaded = $state.raw<AiPreviewOut | null>(null)
  let error = $state<string | null>(null)
  let granting = $state(false)

  const consent = $derived(loaded?.consent ?? null)
  const local = $derived(consent?.local ?? need.local)
  const host = $derived(consent?.endpointHost ?? need.endpointHost)
  const body = $derived(loaded ? JSON.stringify(loaded.request?.body ?? loaded.messages ?? null, null, 2) : '')
  // The missing consent is what this dialog is for; anything else still blocks the request.
  const otherBlockers = $derived((loaded?.blockers ?? []).filter((b) => !b.startsWith('consent required')))

  onMount(() => {
    void (async () => {
      const result = await ops.aiPreview(preview)
      if (result.ok) loaded = result.value
      else error = result.error
    })()
  })

  async function allow() {
    granting = true
    error = null
    const result = await ops.aiConsentGrant(need.grant)
    granting = false
    if (result.ok) ondone(true)
    else error = result.error
  }
</script>

<Dialog title="Allow this AI request?" width={760} onclose={() => ondone(false)}>
  <Stack gap="item">
    <Text as="p" role="body">
      DashCraft asks before anything is sent to an AI provider. This is <strong>exactly</strong> what “Allow and send” sends now; your choice is remembered for this provider, endpoint, feature and kind of data until you revoke it in Options → AI.
    </Text>

    <dl class="facts">
      <dt>Provider</dt>
      <dd>
        <strong>{need.provider}</strong>
        {#if loaded?.provider}<Text shade="muted"> · {KIND_LABELS[loaded.provider.kind]}{loaded.provider.model ? ` · ${loaded.provider.model}` : ''}</Text>{/if}
      </dd>
      <dt>Endpoint</dt>
      <dd class="endpoint">
        <code>{host}</code>
        <Badge size="sm" tone={local ? 'accent' : 'warn'}>{local ? 'local' : 'remote'}</Badge>
        <Text shade="muted">{placeOf(local)}</Text>
      </dd>
      <dt>Feature</dt>
      <dd>{CAPABILITY_LABELS[need.capability]} <Text shade="muted">({need.capability})</Text></dd>
      <dt>Data sent</dt>
      <dd>
        <strong>{need.exposure}</strong>: {loaded?.exposureDescription ?? EXPOSURE_LABELS[need.exposure]}
      </dd>
      {#if loaded}
        <dt>Size</dt>
        <dd>{loaded.inputChars.toLocaleString()} characters of prompt{loaded.request ? `, ${loaded.request.bodyBytes.toLocaleString()} bytes of JSON` : ''} <Text shade="muted">(prompt {loaded.promptVersion})</Text></dd>
      {/if}
    </dl>

    {#if error && !loaded}
      <Notice tone="bad">{error}</Notice>
    {:else if !loaded}
      <Row gap="inline" align="center">
        <Spinner size="sm" />
        <Text role="body" shade="muted">Building the preview…</Text>
      </Row>
    {:else}
      {#if otherBlockers.length > 0}
        <Notice tone="warn" title="It cannot be sent yet, so there is nothing to allow.">
          Fix this in Options → AI, then try again:
          <ul class="blockers">
            {#each otherBlockers as b (b)}<li>{b}</li>{/each}
          </ul>
        </Notice>
      {/if}
      {#if loaded.request}
        <Text as="h3" role="body-strong">Request</Text>
        <pre class="block request">{loaded.request.method} {loaded.request.url}
{#each loaded.request.headers as h (h.name)}{h.name}: {h.value}
{/each}</pre>
        <Text as="p" role="label" shade="muted">
          API keys are never shown: they appear as <code>[redacted]</code>. Apart from transport headers (host, length, compression), nothing else is sent.
        </Text>
      {/if}
      <Text as="h3" role="body-strong">Body (JSON)</Text>
      <pre class="block body" aria-label="Request body">{body}</pre>
      {#if error}
        <Notice tone="bad">{error}</Notice>
      {/if}
    {/if}
  </Stack>

  {#snippet footer()}
    <Button onclick={() => ondone(false)}>Cancel</Button>
    <Tooltip text={otherBlockers.length > 0 ? 'The request cannot be sent yet (see above)' : 'Record this consent and send the request'}>
      <Button
        variant="primary"
        onclick={() => void allow()}
        disabled={!loaded || granting || otherBlockers.length > 0}
        loading={granting}
      >
        {granting ? 'Allowing…' : 'Allow and send'}
      </Button>
    </Tooltip>
  {/snippet}
</Dialog>

<style>
  .facts {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: var(--dc-space-gap-inline) var(--dc-space-gap-section);
    margin: 0;
  }

  dt {
    color: var(--dc-text-muted);
  }

  dd {
    margin: 0;
    overflow-wrap: anywhere;
  }

  .endpoint {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: var(--dc-space-gap-inline);
  }

  .block {
    margin: 0;
    padding: var(--dc-space-pad-control) var(--dc-space-pad-regular);
    overflow: auto;
    border: var(--dc-stroke-thin) solid var(--dc-line-border);
    border-radius: var(--dc-radius-control);
    background-color: var(--dc-surface-sunken);
    font-family: var(--dc-type-mono-family);
    font-size: var(--dc-type-mono-size);
    line-height: var(--dc-type-mono-line);
    white-space: pre;
  }

  .request {
    --dc-const-consent-req-h: 120px; /* const: altura máxima dos cabeçalhos da requisição */
    max-height: var(--dc-const-consent-req-h);
  }

  .body {
    --dc-const-consent-body-h: 320px; /* const: altura máxima do corpo JSON */
    max-height: var(--dc-const-consent-body-h);
  }

  .blockers {
    margin: var(--dc-space-gap-inline) 0 0;
    padding-left: var(--dc-space-pad-roomy);
    overflow-wrap: anywhere;
  }
</style>
