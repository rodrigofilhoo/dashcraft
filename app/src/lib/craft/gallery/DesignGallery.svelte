<script lang="ts">
  import {
    appearance,
    resolved,
    setAppearance,
    resetAppearance,
    type ThemeMode,
    type ContrastMode,
    type DensityMode,
    type MotionMode,
  } from '../theme.svelte'
  import Surface from '../primitives/Surface.svelte'
  import Stack from '../primitives/Stack.svelte'
  import Row from '../primitives/Row.svelte'
  import Text from '../primitives/Text.svelte'
  import Divider from '../primitives/Divider.svelte'
  import Button from '../controls/Button.svelte'
  import Badge from '../controls/Badge.svelte'
  import Select from '../controls/Select.svelte'
  import List from '../composites/List.svelte'
  import ListRow from '../composites/ListRow.svelte'
  import Section from '../composites/Section.svelte'

  import PrimitivesStory from './stories/PrimitivesStory.svelte'
  import ButtonsStory from './stories/ButtonsStory.svelte'
  import FieldsStory from './stories/FieldsStory.svelte'
  import SelectionStory from './stories/SelectionStory.svelte'
  import PopupsStory from './stories/PopupsStory.svelte'
  import TabsListsStory from './stories/TabsListsStory.svelte'
  import FeedbackStory from './stories/FeedbackStory.svelte'
  import ShellStory from './stories/ShellStory.svelte'
  import DataCodeStory from './stories/DataCodeStory.svelte'

  type StoryId =
    | 'all'
    | 'primitives'
    | 'buttons'
    | 'fields'
    | 'selection'
    | 'popups'
    | 'tabs-lists'
    | 'feedback'
    | 'shell'
    | 'data-code'

  const STORIES: ReadonlyArray<{ id: StoryId; label: string }> = [
    { id: 'all', label: 'All stories' },
    { id: 'primitives', label: 'Primitives & tokens' },
    { id: 'buttons', label: 'Buttons' },
    { id: 'fields', label: 'Fields' },
    { id: 'selection', label: 'Selection & indicators' },
    { id: 'popups', label: 'Popups, Menu & Tooltip' },
    { id: 'tabs-lists', label: 'Tabs, Lists & Tree' },
    { id: 'feedback', label: 'Dialog, Notice & Toast' },
    { id: 'shell', label: 'Desktop Shell' },
    { id: 'data-code', label: 'Data & Code' },
  ]

  let activeStory = $state<StoryId>('all')

  const show = (id: Exclude<StoryId, 'all'>) => activeStory === 'all' || activeStory === id
</script>

<div class="dc-gallery-shell">
  <Surface level="chrome" border>
    <div class="dc-gallery-bar">
      <Row gap="item" justify="between" wrap>
        <Row gap="item">
          <Text role="heading" as="h1">DashCraft Design Gallery</Text>
          <Badge tone="accent" variant="soft">
            {resolved.theme} · {resolved.contrast} · {resolved.density} · {resolved.motion}
          </Badge>
        </Row>
        <Row gap="item" wrap>
          <Select
            ariaLabel="Theme mode"
            size="sm"
            value={appearance.mode}
            options={[
              { value: 'light', label: 'Light' },
              { value: 'dark', label: 'Dark' },
              { value: 'system', label: 'System theme' },
            ]}
            onchange={(v) => setAppearance({ mode: v as ThemeMode })}
          />
          <Select
            ariaLabel="Contrast"
            size="sm"
            value={appearance.contrast}
            options={[
              { value: 'standard', label: 'Standard contrast' },
              { value: 'high', label: 'High contrast' },
              { value: 'system', label: 'System contrast' },
            ]}
            onchange={(v) => setAppearance({ contrast: v as ContrastMode })}
          />
          <Select
            ariaLabel="Density"
            size="sm"
            value={appearance.density}
            options={[
              { value: 'compact', label: 'Compact' },
              { value: 'comfortable', label: 'Comfortable' },
            ]}
            onchange={(v) => setAppearance({ density: v as DensityMode })}
          />
          <Select
            ariaLabel="Motion"
            size="sm"
            value={appearance.motion}
            options={[
              { value: 'system', label: 'System motion' },
              { value: 'full', label: 'Full motion' },
              { value: 'reduced', label: 'Reduced motion' },
            ]}
            onchange={(v) => setAppearance({ motion: v as MotionMode })}
          />
          <Button size="sm" variant="subtle" onclick={resetAppearance}>Reset</Button>
        </Row>
      </Row>
    </div>
  </Surface>

  <div class="dc-gallery-main">
    <aside class="dc-gallery-nav">
      <Surface level="panel" pad="control">
        <List ariaLabel="Stories">
          {#each STORIES as story (story.id)}
            <ListRow selected={activeStory === story.id} onclick={() => (activeStory = story.id)}>
              {story.label}
            </ListRow>
          {/each}
        </List>
      </Surface>
    </aside>

    <main class="dc-gallery-content">
      <Stack gap="section" pad="roomy">
        {#if show('primitives')}
          <Section title="Primitives &amp; Tokens" description="Surface, Text, Icon, Divider, Stack, Row, Spacer, VisuallyHidden">
            <PrimitivesStory />
          </Section>
          <Divider />
        {/if}

        {#if show('buttons')}
          <Section title="Buttons" description="Button, IconButton, ToggleButton, SplitButton, Link">
            <ButtonsStory />
          </Section>
          <Divider />
        {/if}

        {#if show('fields')}
          <Section title="Fields" description="TextField, TextArea, NumberField, SearchField, FieldRow, PropertyRow">
            <FieldsStory />
          </Section>
          <Divider />
        {/if}

        {#if show('selection')}
          <Section title="Selection &amp; Indicators" description="Select, ComboBox, Checkbox, Radio, Switch, Slider, Badge, Kbd, Progress, Spinner">
            <SelectionStory />
          </Section>
          <Divider />
        {/if}

        {#if show('popups')}
          <Section title="Popups, Menu &amp; Tooltip" description="Popover, Menu, MenuItem, MenuSeparator, MenuBar, Tooltip">
            <PopupsStory />
          </Section>
          <Divider />
        {/if}

        {#if show('tabs-lists')}
          <Section title="Tabs, Lists &amp; Tree" description="TabStrip, Tab, List, ListRow, TreeRow, Disclosure, Section, EmptyState">
            <TabsListsStory />
          </Section>
          <Divider />
        {/if}

        {#if show('feedback')}
          <Section title="Dialog, Notice &amp; Toast" description="Dialog, DialogFooter, Notice, Toast, ToastStack, NotificationBar">
            <FeedbackStory />
          </Section>
          <Divider />
        {/if}

        {#if show('shell')}
          <Section title="Desktop Shell Patterns" description="TitleBar, CaptionButton, Ribbon, ViewRail, PaneFrame, PaneStrip, DocumentTabs, StatusBar, Splitter, Toolbar">
            <ShellStory />
          </Section>
          <Divider />
        {/if}

        {#if show('data-code')}
          <Section title="Data &amp; Code Surfaces" description="CodeSurface, DataTableHeader, DataTableCell">
            <DataCodeStory />
          </Section>
        {/if}
      </Stack>
    </main>
  </div>
</div>

<style>
  .dc-gallery-shell {
    display: flex;
    flex-direction: column;
    height: 100%;
    background-color: var(--dc-surface-background);
    color: var(--dc-text-normal);
  }

  .dc-gallery-bar {
    padding: var(--dc-space-pad-regular) var(--dc-space-pad-roomy);
  }

  .dc-gallery-main {
    display: flex;
    flex: 1 1 auto;
    min-height: 0;
  }

  .dc-gallery-nav {
    flex: none;
    width: var(--dc-size-float-width);
    border-right: var(--dc-stroke-thin) solid var(--dc-line-border);
    background-color: var(--dc-surface-panel);
    overflow: auto;
  }

  .dc-gallery-content {
    flex: 1 1 auto;
    min-width: 0;
    overflow: auto;
  }
</style>
