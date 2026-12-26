<!--
	A widget's settings, shown by `WidgetFrame` in place of the widget's body: the
	widget type's own settings and, for feed widgets, the source, its configuration and the
	switches it gives the widget ("Display": the source's `options`, kept in the widget's
	settings). Edits are kept locally until Save; Cancel discards them. (The title and icon are
	changed in the frame's header.) Loaded on demand, see `WidgetHost.svelte`.
-->
<script lang="ts">
	import { untrack } from 'svelte';

	import { api, errorMessage } from '#lib/api/client.ts';
	import type { ConfigBudget as Budget, ConfigCheck, Widget } from '#lib/api/types.ts';
	import ConfigBudget from '#lib/components/ConfigBudget.svelte';
	import ConfigForm from '#lib/components/ConfigForm.svelte';
	import Field from '#lib/components/Field.svelte';
	import SimpleSelect from '#lib/components/SimpleSelect.svelte';
	import { Button } from '#lib/components/ui/button/index.ts';
	import { Label } from '#lib/components/ui/label/index.ts';
	import { ScrollArea } from '#lib/components/ui/scroll-area/index.ts';
	import { Switch } from '#lib/components/ui/switch/index.ts';
	import { getDashboard } from '#lib/dashboard/store.svelte.ts';
	import {
		initialValues,
		missingRequired,
		overBudget,
		rangeProblems,
		toConfig,
		type ConfigValues
	} from '#lib/sources/config.ts';
	import { sourceOptions } from '#lib/sources/options.ts';
	import { getSourceDefinition } from '#lib/sources/registry.ts';
	import { acceptsSource, getWidgetDefinition, resolveSettings, startingSource } from './registry';

	interface Props {
		widget: Widget;
		/** Closes the panel, after saving or to discard the edits. */
		onclose: () => void;
	}

	let { widget, onclose }: Props = $props();

	const uid = $props.id();
	const dashboard = getDashboard();
	const definition = $derived(getWidgetDefinition(widget.kind));

	// Editable copies, initialised once from the widget being edited. A feed widget without a
	// source it can use starts on its type's starting source, so one is always chosen (and
	// saved).
	const initial = untrack(() => widget);
	const initialDefinition = getWidgetDefinition(initial.kind);
	const current = dashboard.source(initial.feed?.source);
	const keepsSource = current !== undefined && acceptsSource(initialDefinition, current);
	let settings = $state(resolveSettings(initialDefinition, initial));
	let sourceId = $state(
		keepsSource
			? current.id
			: (startingSource(initialDefinition, dashboard.sources)?.id ?? initial.feed?.source ?? '')
	);
	let values = $state<ConfigValues>(
		initialValues(
			dashboard.source(untrack(() => sourceId))?.fields ?? [],
			keepsSource ? initial.feed?.config : undefined
		)
	);
	let error = $state<string | null>(null);
	let saving = $state(false);

	const source = $derived(dashboard.source(sourceId));
	// The sources this widget type takes.
	const sourceChoices = $derived(
		dashboard.sources
			.filter((s) => acceptsSource(definition, s))
			.map((s) => ({ value: s.id, label: s.name }))
	);
	// The switches the chosen source gives the widget, and how the settings being edited have
	// them. They say how the widget shows the feed, so they are settings, not the feed's config.
	const displayOptions = $derived(
		definition?.usesFeed && source ? getSourceDefinition(source.id).options : []
	);
	const displayValues = $derived(sourceOptions(displayOptions, settings));
	const editable = $derived(
		definition !== undefined && (definition.settingsComponent !== undefined || definition.usesFeed)
	);

	// The server's word on the config as it is edited: what it uses of the source's limit
	// (the length of an X search) and whether it would be accepted. Saving checks again.
	let check = $state<ConfigCheck | null>(null);
	/** The last budget known, kept while a field cannot be read and the server has none. */
	let lastBudget = $state<Budget | null>(null);
	/** The search text while it is being edited; `null` shows the one the fields make. */
	let draft = $state<string | null>(null);

	function setCheck(next: ConfigCheck | null) {
		check = next;
		if (next?.budget) lastBudget = next.budget;
	}
	const checked = $derived(
		definition?.usesFeed && source && source.fields.length > 0
			? JSON.stringify({ source: source.id, config: toConfig(source.fields, values) })
			: null
	);
	$effect(() => {
		// While the text is edited, its own checks (`parseText`) carry the budget.
		if (checked === null || draft !== null) {
			if (checked === null) setCheck(null);
			return;
		}
		const { source: id, config } = JSON.parse(checked);
		const controller = new AbortController();
		const timer = setTimeout(async () => {
			try {
				setCheck(await api.checkSourceConfig(id, { config }, controller.signal));
			} catch {
				// Keep the last answer: the count is a hint, and saving validates again.
			}
		}, 200);
		return () => {
			clearTimeout(timer);
			controller.abort();
		};
	});
	const budget = $derived(check?.budget ?? lastBudget);
	const over = $derived(overBudget(budget));
	/** A field the server cannot read (it has no count then), shown before saving. */
	const fieldError = $derived(check && !check.budget ? check.error : null);
	/** The first number below its floor (a maximum under its minimum); the form shows it. */
	const rangeProblem = $derived(source ? (rangeProblems(source.fields, values)[0] ?? null) : null);

	// Editing the search text sets the fields from it, debounced: the server reads the
	// text back into the config (`text` in the check), and the form shows the result.
	let parseTimer: ReturnType<typeof setTimeout> | undefined;
	let parseController: AbortController | undefined;
	let parsing: Promise<void> | null = null;

	function editText(text: string) {
		draft = text;
		clearTimeout(parseTimer);
		parseTimer = setTimeout(parseText, 250);
	}

	function parseText(): Promise<void> {
		clearTimeout(parseTimer);
		const meta = source;
		if (draft === null || !meta) return parsing ?? Promise.resolve();
		parseController?.abort();
		const controller = (parseController = new AbortController());
		const text = draft;
		const run = api
			.checkSourceConfig(
				meta.id,
				{ config: toConfig(meta.fields, values), text },
				controller.signal
			)
			.then((result) => {
				if (controller.signal.aborted || sourceId !== meta.id) return;
				if (result.config) values = initialValues(meta.fields, result.config);
				setCheck(result);
			})
			.catch(() => {
				// Aborted by a newer edit, or the server is unreachable: saving checks again.
			})
			.finally(() => {
				if (parsing === run) parsing = null;
			});
		parsing = run;
		return run;
	}

	/** Ends editing the text: the fields take its last state, and it shows theirs. */
	async function finishText() {
		if (draft === null) return;
		await parseText();
		draft = null;
	}

	$effect(() => () => {
		clearTimeout(parseTimer);
		parseController?.abort();
	});

	function changeSource(id: string) {
		if (id === sourceId) return;
		sourceId = id;
		draft = null;
		setCheck(null);
		lastBudget = null;
		const meta = dashboard.source(id);
		values = initialValues(
			meta?.fields ?? [],
			id === widget.feed?.source ? widget.feed.config : undefined
		);
	}

	async function submit(event: SubmitEvent) {
		event.preventDefault();
		if (saving || !editable) return;
		await finishText();
		if (over > 0) return;
		const problem = source
			? (missingRequired(source.fields, values) ?? rangeProblem?.message ?? null)
			: null;
		if (problem) {
			error = problem;
			return;
		}
		saving = true;
		error = null;
		try {
			await dashboard.updateWidget(widget.id, {
				settings: $state.snapshot(settings) as Widget['settings'],
				// Identical configs map to the same feed server-side, so resending is harmless.
				feed:
					definition?.usesFeed && source
						? { source: source.id, config: toConfig(source.fields, values) }
						: undefined
			});
			onclose();
		} catch (e) {
			error = errorMessage(e);
		} finally {
			saving = false;
		}
	}
</script>

<form class="flex h-full flex-col" onsubmit={submit} novalidate>
	<ScrollArea class="min-h-0 flex-1">
		<div class="flex flex-col gap-6 p-4">
			{#if definition?.settingsComponent}
				{const SettingsComponent = $derived(definition.settingsComponent)}
				<section class="flex flex-col gap-4">
					<SettingsComponent bind:settings />
				</section>
			{/if}

			{#if definition?.usesFeed}
				<section class="flex flex-col gap-4 not-first:border-t not-first:pt-5">
					<h3 class="type-title">Data source</h3>
					<Field id="{uid}-source" label="Source">
						<SimpleSelect
							id="{uid}-source"
							options={sourceChoices}
							bind:value={() => sourceId, changeSource}
							placeholder="Choose a source"
						/>
					</Field>
					{#if source}
						{#key source.id}
							<ConfigForm fields={source.fields} bind:values idPrefix="{uid}-config" />
						{/key}
						{#if budget}
							<ConfigBudget {budget} {draft} onedit={editText} ondone={finishText} />
						{/if}
						{#if fieldError && !rangeProblem}
							<p class="text-xs text-destructive">{fieldError}</p>
						{/if}
					{:else if sourceId}
						<p class="text-destructive">The source “{sourceId}” is not available on this server.</p>
					{/if}
				</section>
			{/if}

			{#if displayOptions.length > 0}
				<section class="flex flex-col gap-4 border-t pt-5">
					<h3 class="type-title">Display</h3>
					{#each displayOptions as option (option.key)}
						{const id = $derived(`${uid}-option-${option.key}`)}
						<div class="flex items-start justify-between gap-4">
							<div class="flex flex-col gap-0.5">
								<Label for={id}>{option.label}</Label>
								{#if option.help}
									<p id="{id}-help" class="text-xs text-muted-foreground">{option.help}</p>
								{/if}
							</div>
							<Switch
								{id}
								aria-describedby={option.help ? `${id}-help` : undefined}
								bind:checked={() => displayValues[option.key], (on) => (settings[option.key] = on)}
							/>
						</div>
					{/each}
				</section>
			{/if}

			{#if !editable}
				<p class="text-muted-foreground">This widget has no settings.</p>
			{/if}

			{#if error}
				<p role="alert" class="rounded-md bg-destructive/10 px-3 py-2 text-destructive">{error}</p>
			{/if}
		</div>
	</ScrollArea>

	<div class="flex shrink-0 flex-wrap justify-end gap-2 border-t p-2">
		{#if editable}
			<Button variant="outline" size="sm" onclick={onclose}>Cancel</Button>
			<Button type="submit" size="sm" disabled={saving || over > 0 || rangeProblem !== null}>
				{saving ? 'Saving…' : 'Save'}
			</Button>
		{:else}
			<Button variant="outline" size="sm" onclick={onclose}>Close</Button>
		{/if}
	</div>
</form>
