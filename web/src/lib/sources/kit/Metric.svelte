<!-- An interaction count with an icon (replies, reposts, likes, ...). -->
<script lang="ts">
	import SimpleTooltip from '#lib/components/SimpleTooltip.svelte';
	import { formatCount } from '#lib/time.svelte.ts';
	import type { IconComponent } from '#lib/widgets/types.ts';

	interface Props {
		icon: IconComponent;
		value: number;
		label: string;
	}

	let { icon: Icon, value, label }: Props = $props();
</script>

<SimpleTooltip content="{value} {label}" tabindex={-1}>
	{#snippet child({ props: { type: _button, ...props } })}
		<!-- `type` is meant for a <button> trigger; this element has none. -->
		<span {...props} class="inline-flex items-center gap-1 text-dim-foreground type-figure">
			<Icon class="size-3.5 text-muted-foreground" aria-hidden="true" />
			<span aria-label="{value} {label}">{formatCount(value)}</span>
		</span>
	{/snippet}
</SimpleTooltip>
