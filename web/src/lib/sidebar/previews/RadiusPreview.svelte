<!-- A widget's top-left corner, its edge turned with the level's radius. -->
<script lang="ts">
	import type { WidgetRadius } from '#lib/api/types.ts';

	let { radius }: { radius: WidgetRadius } = $props();

	/** Roughly in proportion to the real radii (0, 8, 14 and 18 px). */
	const RADIUS: Record<WidgetRadius, number> = { none: 0, small: 7, medium: 13, large: 19 };

	const X = 12;
	const Y = 5;
	const W = 48;
	const H = 30;
	const r = $derived(RADIUS[radius]);
	const edge = $derived(
		`M ${X} ${H} V ${Y + r}${r ? ` A ${r} ${r} 0 0 1 ${X + r} ${Y}` : ''} H ${W}`
	);
</script>

<svg viewBox="0 0 {W} {H}" class="h-full max-w-full" fill="none" stroke="currentColor">
	<path d="{edge} V {H} Z" fill="currentColor" fill-opacity="0.15" stroke="none" />
	<path d={edge} stroke-width="2" stroke-linecap="round" vector-effect="non-scaling-stroke" />
</svg>
