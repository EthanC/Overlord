<!--
	The List widget's own settings: how many rows show. Its source and the source's
	configuration are edited below them (`WidgetSettings.svelte`).
-->
<script lang="ts">
	import { untrack } from 'svelte';

	import Field from '#lib/components/Field.svelte';
	import { Slider } from '#lib/components/ui/slider/index.ts';
	import type { WidgetSettingsProps } from '../types';
	import {
		limitPosition,
		listSettings,
		NO_LIMIT_POSITION,
		positionLimit,
		type ListSettings
	} from './list';

	let { settings = $bindable() }: WidgetSettingsProps<ListSettings> = $props();

	const uid = $props.id();

	// Whatever was stored, the form shows (and saves) a known limit.
	// Keys it no longer has (the row style and size, settings once) are dropped.
	untrack(() => {
		const known = listSettings(settings);
		for (const key of Object.keys(settings)) if (!(key in known)) delete settings[key];
		Object.assign(settings, known);
	});

	const limitText = $derived(settings.limit === null ? 'All' : String(settings.limit));
</script>

<Field
	id="{uid}-limit"
	label="Items shown"
	help="The first items of the list, up to this many. All the way right shows every item."
	group
>
	<div class="flex items-center gap-3">
		<Slider
			type="single"
			min={1}
			max={NO_LIMIT_POSITION}
			step={1}
			aria-labelledby="{uid}-limit-label"
			aria-describedby="{uid}-limit-help"
			aria-valuetext={limitText}
			bind:value={() => limitPosition(settings.limit), (v) => (settings.limit = positionLimit(v))}
		/>
		<output class="w-8 shrink-0 text-right text-sm tabular-nums">{limitText}</output>
	</div>
</Field>
