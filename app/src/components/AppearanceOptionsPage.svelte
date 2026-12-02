<script lang="ts">
  import {
    appearance,
    Badge,
    Button,
    Radio,
    RadioGroup,
    resetAppearance,
    resolved,
    Row,
    Section,
    setAppearance,
    Stack,
    Surface,
    Text,
    type ContrastMode,
    type DensityMode,
    type MotionMode,
    type ThemeMode,
  } from '../lib/craft'

  // Options → Appearance (Global): shell theme, contrast, density and motion.
  // Preferences apply immediately and are persisted locally (`dashcraft.appearance`).
</script>

<div class="appearance-page">
  <Stack gap="section">
    <Row gap="item" align="center" justify="between" wrap>
      <Text as="h2" role="heading">Appearance</Text>
      <Button size="sm" onclick={resetAppearance}>Reset to defaults</Button>
    </Row>

    <Text as="p" role="body" shade="muted">
      Choose the theme, contrast, density and motion for the DashCraft shell. Report pages keep Power BI’s fixed
      appearance. Changes apply immediately and are saved on this device.
    </Text>

    <Section title="Theme" description="Controls light or dark surfaces across toolbars, panes and dialogs.">
      <RadioGroup
        value={appearance.mode}
        onchange={(v) => setAppearance({ mode: v as ThemeMode })}
        ariaLabel="Theme"
      >
        <Radio value="light" label="Light" />
        <Radio value="dark" label="Dark" />
        <Radio value="system" label="Match system" />
      </RadioGroup>
    </Section>

    <Section title="Contrast" description="Strengthens text, borders and focus cues for higher legibility.">
      <RadioGroup
        value={appearance.contrast}
        onchange={(v) => setAppearance({ contrast: v as ContrastMode })}
        ariaLabel="Contrast"
      >
        <Radio value="standard" label="Standard" />
        <Radio value="high" label="High contrast" />
        <Radio value="system" label="Match system" />
      </RadioGroup>
    </Section>

    <Section title="Density" description="Adjusts control heights and spacing across the workspace.">
      <RadioGroup
        value={appearance.density}
        onchange={(v) => setAppearance({ density: v as DensityMode })}
        ariaLabel="Density"
      >
        <Radio value="compact" label="Compact — dense Power BI Desktop shell (default)" />
        <Radio value="comfortable" label="Comfortable — larger targets and spacing" />
      </RadioGroup>
    </Section>

    <Section title="Motion" description="Reduces or disables transitions and animated indicators.">
      <RadioGroup
        value={appearance.motion}
        onchange={(v) => setAppearance({ motion: v as MotionMode })}
        ariaLabel="Motion"
      >
        <Radio value="system" label="Match system" />
        <Radio value="full" label="Full" />
        <Radio value="reduced" label="Reduced" />
      </RadioGroup>
    </Section>

    <Surface level="chrome" radius="surface" pad="regular" border>
      <Row gap="item" align="center" wrap>
        <Text role="label" shade="muted">Active:</Text>
        <Badge size="sm" tone="neutral">{resolved.theme}</Badge>
        <Badge size="sm" tone="neutral">{resolved.contrast} contrast</Badge>
        <Badge size="sm" tone="neutral">{resolved.density}</Badge>
        <Badge size="sm" tone="neutral">{resolved.motion} motion</Badge>
      </Row>
    </Surface>
  </Stack>
</div>

<style>
  .appearance-page {
    --dc-const-options-page-max-w: 760px; /* const: largura de leitura das páginas de opções */
    max-width: var(--dc-const-options-page-max-w);
  }
</style>
