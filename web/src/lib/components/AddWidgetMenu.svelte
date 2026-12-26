<!--
	Adds a widget from a menu of the widget types. Picking one adds it at once with its default
	settings; a feed widget starts on its type's `defaultSource` (else the first source that
	needs no configuration) with that source's default configuration. The widget's own settings
	panel changes them later. A feed widget type shows disabled when no source can be added
	with its defaults.

	Opens at once beside `anchor` (the cells picked on the grid), or from `trigger`.
	`onclose` runs once it has closed, so the caller can unmount it.
-->
<script lang="ts">
	import { untrack, type Snippet } from 'svelte';

	import { errorMessage } from '#lib/api/client.ts';
	import type { GridLayout, JsonValue, SourceMeta } from '#lib/api/types.ts';
	import { getDashboard } from '#lib/dashboard/store.svelte.ts';
	import { initialValues, toConfig } from '#lib/sources/config.ts';
	import { toasts } from '#lib/toasts.ts';
	import { startingSource, widgetDefinitions } from '#lib/widgets/registry.ts';
	import type { WidgetDefinition } from '#lib/widgets/types.ts';
	import * as DropdownMenu from './ui/dropdown-menu/index.ts';

	interface Props {
		/** Element the menu opens beside; it opens as soon as it mounts. */
		anchor?: HTMLElement;
		/** Renders the button that opens the menu, when there is no `anchor`. */
		trigger?: Snippet<[Record<string, unknown>]>;
		/** Cells picked for the new widget, when added from the grid. */
		area?: GridLayout;
		/** Columns the widget may reach from the left, so it does not widen the dashboard. */
		columns?: number;
		onclose?: () => void;
	}

	let { anchor, trigger, area, columns, onclose }: Props = $props();

	const dashboard = getDashboard();

	// Captured once: the menu opens either way it is meant to and stays mounted until closed.
	let open = $state(untrack(() => anchor !== undefined));

	async function add(definition: WidgetDefinition, source?: SourceMeta) {
		try {
			await dashboard.addWidget({
				kind: definition.kind,
				settings: { ...definition.defaultSettings } as JsonValue,
				feed: source
					? { source: source.id, config: toConfig(source.fields, initialValues(source.fields)) }
					: undefined,
				size: definition.defaultSize,
				minSize: definition.minSize,
				area,
				columns
			});
		} catch (error) {
			toasts.error(`Could not add the widget: ${errorMessage(error)}`);
		}
	}
</script>

<DropdownMenu.Root
	bind:open
	onOpenChangeComplete={(isOpen) => {
		if (!isOpen) onclose?.();
	}}
>
	{#if trigger}
		<DropdownMenu.Trigger>
			{#snippet child({ props })}
				{@render trigger(props)}
			{/snippet}
		</DropdownMenu.Trigger>
	{/if}
	<DropdownMenu.Content
		customAnchor={anchor}
		side={anchor ? 'right' : 'bottom'}
		align={anchor ? 'start' : 'center'}
		class="w-72"
	>
		<DropdownMenu.Label>Add widget</DropdownMenu.Label>
		{#each widgetDefinitions as definition (definition.kind)}
			{const source = $derived(startingSource(definition, dashboard.sources))}
			{const unavailable = $derived(definition.usesFeed && !source)}
			{const Icon = $derived(definition.icon)}
			<DropdownMenu.Item
				class="cursor-pointer"
				disabled={unavailable}
				onSelect={() => void add(definition, source)}
			>
				<Icon class="mt-0.5 self-start text-muted-foreground" aria-hidden="true" />
				<span class="flex min-w-0 flex-col">
					<span>{definition.name}</span>
					<span class="text-xs text-muted-foreground group-focus/dropdown-menu-item:text-inherit">
						{unavailable
							? 'No data source can be added without configuration.'
							: definition.description}
					</span>
				</span>
			</DropdownMenu.Item>
		{/each}
	</DropdownMenu.Content>
</DropdownMenu.Root>
