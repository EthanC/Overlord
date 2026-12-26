import Search from '@lucide/svelte/icons/search';

import type { XPost } from '#lib/api/bindings/XPost.ts';
import { POST_ROW_HEIGHT } from '../kit/row';
import { STOCK_CARDS } from '../kit/stock-option';
import { defineSource } from '../types';
import XItem from '../x/XItem.svelte';

// Every X source shows its posts with `x/XItem.svelte`, which marks what the search found in
// them when the widget's `highlight_matches` is on.
export default defineSource<XPost>({
	id: 'x_search',
	icon: Search,
	item: XItem,
	rowHeight: POST_ROW_HEIGHT,
	options: [
		{
			key: 'highlight_matches',
			label: 'Highlight matching text',
			help: "Marks the search's words in each post.",
			default: false
		},
		STOCK_CARDS
	],
	threads: true,
	profiles: 'x',
	posts: 'x'
});
