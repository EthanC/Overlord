import Rss from '@lucide/svelte/icons/rss';

import { defineWidget } from '../types';
import type { NotifyMode } from '#lib/notifications/mode.ts';
import FeedWidget from './FeedWidget.svelte';
import NotifyButton from './NotifyButton.svelte';

// The arrival animation is a dashboard setting (`Dashboard.animate_arrivals`). `notify` is set
// by the header's notification button (`NotifyButton`) and announces new items (`FeedWidget`).
export default defineWidget<{ notify?: NotifyMode }>({
	kind: 'feed',
	name: 'Feed',
	description: 'A live column of items from a data source.',
	icon: Rss,
	// One slot wide (`CELLS_PER_SLOT`): 4, 5 or 8 side by side fill a 1080p, 1440p or 2160p
	// screen.
	defaultSize: { w: 12, h: 16 },
	// Half a slot, about 240 px: 8, 10 or 16 side by side fill those screens, with none cut
	// off and no room left over. The width must divide a slot for that (`minSize`). 6 rows
	// high stacks 4.
	minSize: { w: 6, h: 6 },
	usesFeed: true,
	defaultSource: 'demo',
	defaultSettings: {},
	component: FeedWidget,
	headerAction: NotifyButton
});
