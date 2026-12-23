// Loads the chart of stock cards (`StockChart.svelte`) on demand: it draws with LayerChart,
// which only a post that names an asset needs. Every card reads the same component, so they
// all draw as soon as it has loaded.

import type StockChart from './StockChart.svelte';

type ChartComponent = typeof StockChart;

let chart = $state.raw<ChartComponent>();
let loading: Promise<void> | undefined;

/** The chart component, once loaded; reading it loads nothing (`loadStockChart`). */
export function stockChart(): ChartComponent | undefined {
	return chart;
}

/**
 * Loads the chart component, once: for a card that has prices to draw. A load that failed is
 * tried again by the next card.
 */
export function loadStockChart(): Promise<void> {
	loading ??= import('./StockChart.svelte').then(
		(module) => {
			chart = module.default;
		},
		() => {
			loading = undefined;
		}
	);
	return loading;
}
