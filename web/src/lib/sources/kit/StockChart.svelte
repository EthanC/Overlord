<!-- The chart of a stock card (`StockCard.svelte`): the day's prices as one line over a faint
     fill, in the colour of the way the day went. It is shadcn-svelte's Chart (`ui/chart`, which
     draws with LayerChart): an area chart with no axes, grid, legend or tooltip, since the
     card's figures say what it shows. Drawn for the eye alone (`aria-hidden`), and still. This
     component is a chunk of its own, loaded with the first chart (`stock-chart.svelte.ts`). -->
<script lang="ts">
	import { AreaChart } from 'layerchart';

	import * as Chart from '#lib/components/ui/chart/index.ts';
	import { cn } from '#lib/utils.ts';
	import type { StockTone } from './stock';

	interface Props {
		/** The prices, oldest first and evenly apart: two at least. */
		points: readonly number[];
		tone: StockTone;
		class?: string;
	}

	let { points, tone, class: className }: Props = $props();

	/** The chart's height, in pixels: `h-9`. */
	const HEIGHT = 36;
	/** Room above and below the line, so its stroke is not cut at the day's high and low. */
	const PADDING = { top: 2, bottom: 2, left: 0, right: 0 };

	/** The colour of the line and its fill: a role, so it follows the theme. */
	const COLOR: Record<StockTone, string> = {
		up: 'var(--success)',
		down: 'var(--destructive)',
		flat: 'var(--muted-foreground)'
	};

	const config = { price: { label: 'Price' } } satisfies Chart.ChartConfig;

	// The prices go to the chart with their series, not as its `data`: LayerChart writes the
	// props it has no use for on its element, and `data` there would be a long attribute.
	const series = $derived([
		{
			key: 'price',
			color: 'var(--color-price)',
			data: points.map((price, index) => ({ index, price }))
		}
	]);
	/** From the day's low to its high: a price chart has no zero to stand on. */
	const domain = $derived.by((): [number, number] => {
		let low = Infinity;
		let high = -Infinity;
		for (const price of points) {
			if (price < low) low = price;
			if (price > high) high = price;
		}
		// A day without a move is a line through the middle.
		return low === high ? [low - 1, high + 1] : [low, high];
	});

	// The chart is told its size, which a ResizeObserver reports (`bind:clientWidth`), so that
	// it need not read the layout as it mounts (see "Performance" in AGENTS.md).
	let width = $state(0);
</script>

<Chart.Container
	{config}
	class={cn('aspect-auto h-9 w-full', className)}
	style="--color-price: {COLOR[tone]}"
	aria-hidden="true"
>
	<div class="size-full" bind:clientWidth={width}>
		{#if width > 0}
			<AreaChart
				x="index"
				y="price"
				xDomain={[0, points.length - 1]}
				yDomain={domain}
				yBaseline={null}
				yNice={false}
				{series}
				{width}
				height={HEIGHT}
				padding={PADDING}
				axis={false}
				grid={false}
				rule={false}
				legend={false}
				highlight={false}
				tooltipContext={false}
				pointerEvents={false}
				props={{ area: { fillOpacity: 0.12, line: { class: 'stroke-[1.5]' } } }}
			/>
		{/if}
	</div>
</Chart.Container>
