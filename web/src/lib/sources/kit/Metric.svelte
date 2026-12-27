<!--
	An interaction count with an icon (replies, reposts, likes, ...); a change of it rolls. One
	whose source gave it an animation plays that over the icon (`MetricAnimation.svelte`).
-->
<script lang="ts">
	import SimpleTooltip from '#lib/components/SimpleTooltip.svelte';
	import { formatNumber } from '#lib/time.svelte.ts';
	import type { IconComponent } from '#lib/widgets/types.ts';
	import type { ShownAnimation } from './metric-animation';
	import MetricAnimation from './MetricAnimation.svelte';
	import RollingCount from './RollingCount.svelte';

	interface Props {
		icon: IconComponent;
		value: number;
		/** What is counted, in the plural: "replies". */
		label: string;
		/** The same for a count of one: "reply". */
		singular: string;
		/** Played over the icon when the post is first seen, the count changes or it is pointed at. */
		animation?: ShownAnimation;
	}

	let { icon: Icon, value, label, singular, animation }: Props = $props();

	const said = $derived(`${formatNumber(value)} ${value === 1 ? singular : label}`);
</script>

{#snippet metric(playing: boolean)}
	<SimpleTooltip content={said} tabindex={-1}>
		{#snippet child({ props: { type: _button, ...props } })}
			<!-- `type` is meant for a <button> trigger; this element has none. -->
			<span {...props} class="inline-flex items-center gap-1 text-dim-foreground type-figure">
				<Icon
					class={['size-3.5 text-muted-foreground', playing && 'opacity-0']}
					aria-hidden="true"
				/>
				<!-- Over the animation, which reaches past the icon. -->
				<span class={animation && 'relative'} aria-label={said}><RollingCount {value} /></span>
			</span>
		{/snippet}
	</SimpleTooltip>
{/snippet}

<!-- Outside the tooltip, which renders its trigger anew when it is first pointed at. -->
{#if animation}
	<MetricAnimation {animation} {value} children={metric} />
{:else}
	{@render metric(false)}
{/if}
