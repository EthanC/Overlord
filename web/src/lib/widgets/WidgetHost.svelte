<!-- Resolves a widget's type and source, then renders it inside its frame. -->
<script lang="ts" module>
	/** The settings panel loads on demand; the page prefetches it when idle. */
	export const loadWidgetSettings = () => import('./WidgetSettings.svelte');
</script>

<script lang="ts">
	import Puzzle from '@lucide/svelte/icons/puzzle';

	import { realtime } from '#lib/api/realtime.svelte.ts';
	import type { SourceMeta, UpdateWidget, Widget } from '#lib/api/types.ts';
	import { Spinner } from '#lib/components/ui/spinner/index.ts';
	import { provideRevealed } from '#lib/sources/kit/explicit.svelte.ts';
	import { provideTranslations } from '#lib/sources/kit/translated.svelte.ts';
	import { getSourceDefinition } from '#lib/sources/registry.ts';
	import { lightStatus } from './light';
	import { getWidgetDefinition, resolveSettings } from './registry';
	import Report from './Report.svelte';
	import { provideWidgetStatus } from './status.svelte';
	import WidgetFrame from './WidgetFrame.svelte';

	interface Props {
		widget: Widget;
		source: SourceMeta | undefined;
		draggable: boolean;
		/** Turns off renaming, icon picking and the settings and remove buttons. */
		locked: boolean;
		onremove: (widget: Widget) => void;
		/** Saves a change made in the frame (title, icon). */
		onupdate: (widget: Widget, patch: UpdateWidget) => Promise<void>;
	}

	let { widget, source, draggable, locked, onremove, onupdate }: Props = $props();

	const definition = $derived(getWidgetDefinition(widget.kind));
	const settings = $derived(resolveSettings(definition, widget));
	const defaultTitle = $derived(source?.name || definition?.name || widget.kind);
	const title = $derived(widget.title || defaultTitle);
	const defaultIcon = $derived(
		widget.feed ? getSourceDefinition(widget.feed.source).icon : (definition?.icon ?? Puzzle)
	);

	/** The status of the widget's feed, as its body reports it: the frame's live light shows it. */
	const status = provideWidgetStatus();
	// Explicit media revealed in this widget is revealed in this widget alone.
	provideRevealed();
	// A post switched between its translation and its text here is switched here alone.
	provideTranslations();

	/** Whether the settings panel replaces the widget's body. */
	let configuring = $state(false);
</script>

{#snippet headerAction()}
	{#if definition?.headerAction}
		{const Action = $derived(definition.headerAction)}
		<Action
			{widget}
			{settings}
			{title}
			onsettings={(next) => onupdate(widget, { settings: next as Widget['settings'] })}
		/>
	{/if}
{/snippet}

{#snippet settingsPanel()}
	{#await loadWidgetSettings()}
		<div class="flex h-full items-center justify-center">
			<Spinner class="size-5 text-muted-foreground" />
		</div>
	{:then { default: WidgetSettings }}
		<WidgetSettings {widget} onclose={() => (configuring = false)} />
	{/await}
{/snippet}

<WidgetFrame
	{title}
	{defaultTitle}
	iconName={widget.icon}
	{defaultIcon}
	{draggable}
	{locked}
	live={widget.feed ? lightStatus(status.current, realtime.state === 'open') : undefined}
	arrivals={status.arrivals}
	jumpToTop={status.jumpToTop}
	settings={definition ? settingsPanel : undefined}
	actions={definition?.headerAction ? headerAction : undefined}
	bind:settingsOpen={configuring}
	onremove={() => onremove(widget)}
	onrename={(title) => onupdate(widget, { title })}
	onicon={(icon) => onupdate(widget, { icon })}
>
	{#if definition}
		{const Component = $derived(definition.component)}
		{#key widget.feed?.id}
			<Component {widget} {settings} {source} />
		{/key}
	{:else}
		<Report>Unknown widget type “{widget.kind}”.</Report>
	{/if}
</WidgetFrame>
