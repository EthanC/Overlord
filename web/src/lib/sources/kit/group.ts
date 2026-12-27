// Groups: items next to each other in a feed that a source has shown under one header, such as
// the stars one person gave one after another (`widgets/feed/FeedWidget.svelte`). Pure, so it is
// unit-tested.

import type { FeedItem } from '#lib/api/types.ts';
import { unthreaded, type ThreadOrder, type ThreadPlace } from './thread';

/** Whether `newer` and `older`, next to each other in a feed, belong under one header. */
export type Together = (newer: FeedItem, older: FeedItem) => boolean;

/**
 * `items` (newest first) with their groups found: each a run of items next to each other of
 * which every two neighbours belong `together`. Unlike a thread, a group stays newest first: its
 * newest item is its `start`, whose row shows the header and is told how many there are.
 */
export function groupOrder(items: readonly FeedItem[], together: Together): ThreadOrder {
	const places = new Map<number, ThreadPlace>();
	const counts = new Map<number, number>();
	for (let first = 0; first < items.length; first++) {
		let last = first;
		while (last + 1 < items.length && together(items[last]!, items[last + 1]!)) last++;
		if (last === first) continue;
		for (let index = first; index <= last; index++) {
			places.set(items[index]!.id, index === first ? 'start' : index === last ? 'end' : 'middle');
		}
		counts.set(items[first]!.id, last - first + 1);
		first = last;
	}
	return places.size > 0 ? { items, places, counts } : unthreaded(items);
}
