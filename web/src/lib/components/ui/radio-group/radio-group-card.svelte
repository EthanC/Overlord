<!--
	Overlord: a radio drawn as a selectable card around any content (a picture of the option
	and its label), for choices that are easier to see than to name. shadcn's `Item` is only
	the dot.
-->
<script lang="ts">
	import { RadioGroup as RadioGroupPrimitive } from 'bits-ui';
	import type { Snippet } from 'svelte';
	import { cn, type WithoutChildrenOrChild } from '#lib/utils.ts';

	let {
		ref = $bindable(null),
		class: className,
		children,
		...restProps
	}: WithoutChildrenOrChild<RadioGroupPrimitive.ItemProps> & { children?: Snippet } = $props();
</script>

<RadioGroupPrimitive.Item
	bind:ref
	data-slot="radio-group-card"
	class={cn(
		'group/radio-card flex min-w-0 flex-col items-center gap-1.5 rounded-md border border-border px-0.5 py-1.5 text-[0.6875rem] text-muted-foreground transition-colors outline-none hover:bg-accent hover:text-foreground focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/50 disabled:cursor-not-allowed disabled:opacity-50 data-checked:border-primary data-checked:text-foreground data-checked:inset-ring-1 data-checked:inset-ring-primary',
		className
	)}
	{...restProps}
>
	{@render children?.()}
</RadioGroupPrimitive.Item>
