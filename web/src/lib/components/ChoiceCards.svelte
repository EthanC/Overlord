<!--
	A choice of one value from a few, shown as a row of cards (shadcn RadioGroup), each with a
	small picture of its option above its label. Name it with `aria-labelledby` (a `Field`
	with `group` gives its label the id `{id}-label`).
-->
<script lang="ts" generics="T extends string">
	import type { Snippet } from 'svelte';

	import * as RadioGroup from '#lib/components/ui/radio-group/index.ts';

	interface Option {
		value: T;
		label: string;
	}

	interface Props {
		value: T;
		options: Option[];
		/** The picture of an option, drawn in `currentColor` (primary once chosen). */
		preview: Snippet<[T]>;
		id?: string;
		'aria-labelledby'?: string;
		'aria-describedby'?: string;
	}

	let { value = $bindable(), options, preview, ...rest }: Props = $props();
</script>

<RadioGroup.Root
	{...rest}
	bind:value={() => value, (v) => (value = v as T)}
	class="gap-1.5"
	style="grid-template-columns: repeat({options.length}, minmax(0, 1fr))"
>
	{#each options as option (option.value)}
		<RadioGroup.Card value={option.value}>
			<span
				class="flex h-8 w-full items-center justify-center text-dim-foreground transition-colors group-hover/radio-card:text-muted-foreground group-data-checked/radio-card:text-primary"
				aria-hidden="true"
			>
				{@render preview(option.value)}
			</span>
			<span class="max-w-full truncate leading-tight">{option.label}</span>
		</RadioGroup.Card>
	{/each}
</RadioGroup.Root>
