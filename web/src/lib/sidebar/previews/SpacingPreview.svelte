<!-- Four widgets on a 16:9 dashboard, apart (and inset from its edges) by the margin. -->
<script lang="ts">
	import type { WidgetMargin } from '#lib/api/types.ts';
	import { WIDGET_MARGIN_PX } from '#lib/grid/constants.ts';

	let { margin }: { margin: WidgetMargin } = $props();

	const W = 48;
	const H = 27;
	/** 0, 4, 8 and 12 px become gaps of 0, 2, 4 and 6 units. */
	const gap = $derived(WIDGET_MARGIN_PX[margin] / 2);
	const w = $derived((W - 3 * gap) / 2);
	const h = $derived((H - 3 * gap) / 2);
</script>

<svg viewBox="-1 -1 {W + 2} {H + 2}" class="h-full max-w-full" stroke="currentColor">
	<rect width={W} height={H} rx="1.5" fill="currentColor" fill-opacity="0.08" stroke="none" />
	{#each [0, 1] as row (row)}
		{#each [0, 1] as column (column)}
			<rect
				x={gap + column * (w + gap)}
				y={gap + row * (h + gap)}
				width={w}
				height={h}
				rx="1"
				fill="currentColor"
				fill-opacity="0.3"
				vector-effect="non-scaling-stroke"
			/>
		{/each}
	{/each}
</svg>
