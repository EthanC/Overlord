import House from '@lucide/svelte/icons/house';

import type { XPost } from '#lib/api/bindings/XPost.ts';
import { POST_ROW_HEIGHT } from '../kit/row';
import { defineSource } from '../types';
import XItem from '../x/XItem.svelte';

// Every X source shows its posts with `x/XItem.svelte`.
export default defineSource<XPost>({
	id: 'x_home',
	icon: House,
	item: XItem,
	rowHeight: POST_ROW_HEIGHT
});
