<!--
	Renders a source's configuration schema (`SourceMeta.fields`) as a form. Neighbouring
	fields with the same `group` form a collapsible section, headed by the group and how many
	of its fields are set; a section starts open when it holds a set field (the first one
	when none does).
-->
<script lang="ts">
	import ChevronRight from '@lucide/svelte/icons/chevron-right';
	import { untrack } from 'svelte';

	import type { ConfigField } from '#lib/api/types.ts';
	import {
		fieldRows,
		fieldSections,
		isSet,
		rangeProblems,
		sliderScale,
		type ConfigValues
	} from '#lib/sources/config.ts';
	import { cn } from '#lib/utils.ts';
	import DatePicker from './DatePicker.svelte';
	import Field from './Field.svelte';
	import SimpleSelect from './SimpleSelect.svelte';
	import TermsInput from './TermsInput.svelte';
	import * as Collapsible from './ui/collapsible/index.ts';
	import { Input } from './ui/input/index.ts';
	import { Label } from './ui/label/index.ts';
	import { Slider } from './ui/slider/index.ts';
	import { Switch } from './ui/switch/index.ts';
	import { Textarea } from './ui/textarea/index.ts';

	interface Props {
		fields: ConfigField[];
		values: ConfigValues;
		/** Prefix for element ids, unique per form. */
		idPrefix: string;
	}

	let { fields, values = $bindable(), idPrefix }: Props = $props();

	const sections = $derived(fieldSections(fields));

	// Number fields below the field they must be at least: both are marked invalid, and the
	// message shows under the line of the one below its floor.
	const problems = $derived(rangeProblems(fields, values));
	const problemId = (key: string) => `${idPrefix}-${key}-range`;
	const problemOf = (key: string) =>
		problems.find((problem) => problem.key === key || problem.other === key);
	const describedBy = (field: ConfigField) => {
		const ids = [
			field.help ? `${idPrefix}-${field.key}-help` : null,
			...[problemOf(field.key)].filter((p) => p !== undefined).map((p) => problemId(p.key))
		].filter((id) => id !== null);
		return ids.length > 0 ? ids.join(' ') : undefined;
	};
	const setCount = (group: ConfigField[]) =>
		group.filter((field) => isSet(field, values[field.key])).length;

	// Which sections are open, by group. Decided once, from the values the form starts with.
	let open = $state<Record<string, boolean>>(
		untrack(() => {
			const groups = fieldSections(fields).filter((section) => section.group !== null);
			const used = groups.filter((section) => setCount(section.fields) > 0);
			const start = used.length > 0 ? used : groups.slice(0, 1);
			return Object.fromEntries(start.map((section) => [section.group, true]));
		})
	);

	const text = (key: string) => {
		const value = values[key];
		return typeof value === 'string' ? value : '';
	};
	const placeholder = (field: ConfigField) =>
		field.input.type === 'text' || field.input.type === 'terms'
			? (field.input.placeholder ?? undefined)
			: undefined;
</script>

{#snippet control(field: ConfigField, sub = false)}
	{const id = $derived(`${idPrefix}-${field.key}`)}
	{#if field.input.type === 'boolean'}
		<div class="flex items-start justify-between gap-4">
			<div class="flex flex-col gap-0.5">
				<Label for={id}>{field.label}</Label>
				{#if field.help}
					<p id="{id}-help" class="text-xs text-muted-foreground">
						{field.help}
					</p>
				{/if}
			</div>
			<Switch
				{id}
				aria-describedby={field.help ? `${id}-help` : undefined}
				bind:checked={() => values[field.key] === true, (v) => (values[field.key] = v)}
			/>
		</div>
	{:else if field.input.type === 'number' && field.input.slider}
		{const input = $derived(field.input)}
		{const scale = $derived(sliderScale(input))}
		{const fallback = $derived(
			typeof field.default === 'number' ? field.default : (input.min ?? 0)
		)}
		{const current = $derived(
			typeof values[field.key] === 'number' ? (values[field.key] as number) : fallback
		)}
		<Field {id} label={field.label} help={field.help} required={field.required} {sub} group>
			<div class="flex items-center gap-3">
				<Slider
					type="single"
					min={scale.min}
					max={scale.max}
					step={scale.step}
					aria-labelledby="{id}-label"
					aria-describedby={field.help ? `${id}-help` : undefined}
					aria-valuetext={input.zero !== null ? scale.label(current) : undefined}
					bind:value={() => scale.position(current), (v) => (values[field.key] = scale.value(v))}
				/>
				<output class="w-12 shrink-0 text-right text-sm tabular-nums" for={id}>
					{scale.label(current)}
				</output>
			</div>
		</Field>
	{:else}
		<Field {id} label={field.label} help={field.help} required={field.required} {sub}>
			{#if field.input.type === 'select'}
				<SimpleSelect
					{id}
					options={field.input.options}
					bind:value={() => text(field.key), (v) => (values[field.key] = v)}
				/>
			{:else if field.input.type === 'number'}
				<Input
					{id}
					type="number"
					class={
						sub
							? '[appearance:textfield] px-2 [&::-webkit-inner-spin-button]:appearance-none [&::-webkit-outer-spin-button]:appearance-none'
							: undefined
					}
					min={field.input.min ?? undefined}
					max={field.input.max ?? undefined}
					step={field.input.step ?? 'any'}
					required={field.required}
					aria-invalid={problemOf(field.key) ? true : undefined}
					aria-describedby={describedBy(field)}
					bind:value={
						() => (typeof values[field.key] === 'number' ? values[field.key] : null),
						(v) => (values[field.key] = typeof v === 'number' ? v : null)
					}
				/>
			{:else if field.input.type === 'terms'}
				<TermsInput
					{id}
					label={field.label}
					join={field.input.join}
					prefix={field.input.prefix}
					placeholder={placeholder(field)}
					aria-describedby={field.help ? `${id}-help` : undefined}
					bind:value={() => text(field.key), (v) => (values[field.key] = v)}
				/>
			{:else if field.input.type === 'date'}
				<DatePicker
					{id}
					aria-describedby={field.help ? `${id}-help` : undefined}
					bind:value={() => text(field.key), (v) => (values[field.key] = v)}
				/>
			{:else if field.input.multiline}
				<Textarea
					{id}
					maxlength={field.input.max_length ?? undefined}
					placeholder={placeholder(field)}
					required={field.required}
					aria-describedby={field.help ? `${id}-help` : undefined}
					bind:value={() => text(field.key), (v) => (values[field.key] = v)}
				/>
			{:else}
				<Input
					{id}
					type="text"
					maxlength={field.input.max_length ?? undefined}
					placeholder={placeholder(field)}
					required={field.required}
					aria-describedby={field.help ? `${id}-help` : undefined}
					bind:value={() => text(field.key), (v) => (values[field.key] = v)}
				/>
			{/if}
		</Field>
	{/if}
{/snippet}

{#snippet rangeMessages(fields: ConfigField[])}
	{#each
		problems.filter((problem) =>
			fields.some((field) => field.key === problem.key)
		) as problem (problem.key)
	}
		<p id={problemId(problem.key)} role="alert" class="text-xs text-destructive">
			{problem.local}
		</p>
	{/each}
{/snippet}

<!-- A section's fields, line by line: fields sharing a `row` side by side under its heading. -->
{#snippet lines(fields: ConfigField[])}
	{#each fieldRows(fields) as line (line.fields[0]?.key)}
		{#if line.row === null}
			{#each line.fields as field (field.key)}
				{@render control(field)}
				{@render rangeMessages([field])}
			{/each}
		{:else}
			{const rowId = $derived(`${idPrefix}-${line.fields[0]?.key}-row`)}
			<div role="group" aria-labelledby={rowId} class="flex flex-col gap-2">
				<span id={rowId} class="text-sm leading-none font-medium">{line.row}</span>
				<div class="grid auto-cols-fr grid-flow-col gap-2">
					{#each line.fields as field (field.key)}
						{@render control(field, true)}
					{/each}
				</div>
				{@render rangeMessages(line.fields)}
			</div>
		{/if}
	{/each}
{/snippet}

<div class="flex flex-col gap-4">
	{#each sections as section (section.fields[0]?.key)}
		{#if section.group === null}
			{@render lines(section.fields)}
		{:else}
			{const group = $derived(section.group)}
			{const count = $derived(setCount(section.fields))}
			<Collapsible.Root
				class="rounded-md border border-border"
				bind:open={() => open[group] === true, (v) => (open[group] = v)}
			>
				<Collapsible.Trigger
					type="button"
					class="flex w-full items-center gap-2 rounded-md px-3 py-2 text-left text-sm font-medium outline-none hover:bg-accent focus-visible:ring-3 focus-visible:ring-ring/50"
				>
					<ChevronRight
						class={cn(
							'size-4 shrink-0 text-muted-foreground transition-transform motion-reduce:transition-none',
							open[group] && 'rotate-90'
						)}
						aria-hidden="true"
					/>
					<span class="min-w-0 flex-1 truncate">{group}</span>
					{#if count > 0}
						<span class="shrink-0 rounded-full bg-primary/10 px-2 py-0.5 text-xs text-primary">
							{count}<span class="sr-only">set</span>
						</span>
					{/if}
				</Collapsible.Trigger>
				<Collapsible.Content>
					<div class="flex flex-col gap-4 px-3 pt-2 pb-3">
						{@render lines(section.fields)}
					</div>
				</Collapsible.Content>
			</Collapsible.Root>
		{/if}
	{:else}
		<p class="text-muted-foreground">This source has no settings.</p>
	{/each}
</div>
