// The switch a source whose posts may name assets gives every widget showing it: whether such
// a post shows its stock card (`StockCard.svelte`). Its renderer passes `options.stock_cards`
// to `Post` as `stocks`.

import type { SourceOption } from '../types';

export const STOCK_CARDS: SourceOption = {
	key: 'stock_cards',
	label: 'Show stock cards',
	help: "Shows the price and the day's chart of a stock a post names.",
	default: true
};
