<!-- A single-value select over a list of options, built from shadcn's Select parts. -->
<script lang="ts">
	import * as Select from '#lib/components/ui/select/index.ts';

	interface Option {
		value: string;
		label: string;
	}

	interface Props {
		value: string;
		options: Option[];
		id?: string;
		placeholder?: string;
	}

	let { value = $bindable(), options, id, placeholder = 'Select…' }: Props = $props();

	const selectedLabel = $derived(options.find((o) => o.value === value)?.label);
</script>

<Select.Root type="single" bind:value items={options}>
	<Select.Trigger {id} class="w-full">
		<span data-slot="select-value">{selectedLabel ?? placeholder}</span>
	</Select.Trigger>
	<Select.Content>
		{#each options as option (option.value)}
			<Select.Item value={option.value} label={option.label} />
		{/each}
	</Select.Content>
</Select.Root>
