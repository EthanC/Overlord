import Sparkles from '@lucide/svelte/icons/sparkles';

import type { DemoPost } from '#lib/api/bindings/DemoPost.ts';
import { POST_ROW_HEIGHT } from '../kit/row';
import { defineSource } from '../types';
import DemoItem from './DemoItem.svelte';

export default defineSource<DemoPost>({
	id: 'demo',
	icon: Sparkles,
	item: DemoItem,
	rowHeight: POST_ROW_HEIGHT
});
