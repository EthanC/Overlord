import House from '@lucide/svelte/icons/house';

import type { XPost } from '#lib/api/bindings/XPost.ts';
import { POST_ROW_HEIGHT } from '../kit/row';
import { STOCK_CARDS } from '../kit/stock-option';
import { defineSource } from '../types';
import XItem from '../x/XItem.svelte';

export default defineSource<XPost>({
	id: 'x_home',
	icon: House,
	item: XItem,
	rowHeight: POST_ROW_HEIGHT,
	options: [STOCK_CARDS],
	threads: true,
	profiles: 'x',
	posts: 'x'
});
