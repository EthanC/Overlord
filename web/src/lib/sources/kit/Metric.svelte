<!-- An interaction count with an icon (replies, reposts, likes, ...). -->
<script lang="ts">
	import SimpleTooltip from '#lib/components/SimpleTooltip.svelte';
	import { formatCount } from '#lib/time.svelte.ts';
	import type { IconComponent } from '#lib/widgets/types.ts';

	interface Props {
		icon: IconComponent;
		value: number;
		/** What is counted, in the plural: "replies". */
		label: string;
		/** The same for a count of one: "reply". */
		singular: string;
	}

	let { icon: Icon, value, label, singular }: Props = $props();

	const said = $derived(`${value} ${value === 1 ? singular : label}`);
</script>

<SimpleTooltip content={said} tabindex={-1}>
	{#snippet child({ props: { type: _button, ...props } })}
		<!-- `type` is meant for a <button> trigger; this element has none. -->
		<span {...props} class="inline-flex items-center gap-1 text-dim-foreground type-figure">
			<Icon class="size-3.5 text-muted-foreground" aria-hidden="true" />
			<span aria-label={said}>{formatCount(value)}</span>
		</span>
	{/snippet}
</SimpleTooltip>
