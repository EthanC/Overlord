<!--
	The content of one feed row, rendered only while the row is near the list's viewport
	(see `proximity.ts`). Away from it, an empty box as tall as the row last was (or as the
	list's rows are on average, before it has rendered) keeps its place, so the scroll height
	and the reading position stay put. Rows nobody can reach soon cost no components,
	tooltips or clock updates.

	A row that is near the viewport and not in it is there to be scrolled or tabbed to, at its
	height, and is not drawn: the browser paints nothing of an element that is fully transparent.
	Its content is told (`provideRowView`), so nothing in it moves meanwhile. `content-visibility:
	auto` would not do: Chromium keeps drawing such a row as far out as a row stays rendered.
-->
<script lang="ts">
	import { tick, untrack } from 'svelte';

	import type { Feed, FeedItem } from '#lib/api/types.ts';
	import { provideRevealedOf } from '#lib/sources/kit/explicit.svelte.ts';
	import { provideRowView } from '#lib/sources/kit/row-view.ts';
	import type { ThreadPlace } from '#lib/sources/kit/thread.ts';
	import { provideTranslationOf } from '#lib/sources/kit/translated.svelte.ts';
	import type { SourceDefinition, SourceOptions } from '#lib/sources/types.ts';
	import { DEFAULT_ROW_ESTIMATE, type Proximity } from './proximity';

	interface Props {
		item: FeedItem;
		/** The feed the item is of; the widget has one while it has items. */
		feed: Feed | null;
		/** The source's options as the widget has them, passed on to the renderer. */
		options: SourceOptions;
		/** The source's item renderer. */
		renderer: SourceDefinition['item'];
		/** Where the item stands in a thread or a group the list shows as one; in none without it. */
		thread?: ThreadPlace;
		/** How many items the group has that this one is the first of. */
		count?: number;
		proximity: Proximity | null;
		/** Render at once, before the first report (the row is probably in view). Read once. */
		eager: boolean;
		/** Whether the browser keeps the reading position when rows above it change height. */
		nativeAnchoring: boolean;
	}

	let {
		item,
		feed,
		options,
		renderer: Item,
		thread,
		count,
		proximity,
		eager,
		nativeAnchoring
	}: Props = $props();

	// Explicit media revealed in this item is revealed in this item alone (a row is one item's:
	// the list is keyed by id). Set here, since the content below comes and goes.
	provideRevealedOf(untrack(() => item.id));
	// Likewise which text the item shows, its translation or the text as written.
	provideTranslationOf(untrack(() => item.id));

	// After the first render the observer decides, not `eager`.
	let near = $state(untrack(() => eager));
	/** The row's height when it was last rendered. */
	let height = $state<number | undefined>();
	/** Whether the row is in view, or about to be. */
	let drawn = $state(untrack(() => eager));

	// What its content is told: a post in a row that is not drawn moves nothing.
	provideRowView(() => drawn);

	/** Whether removing the row's content would take the reader's focus or text selection. */
	function inUse(element: HTMLElement): boolean {
		if (element.contains(document.activeElement)) return true;
		const selection = document.getSelection();
		return !!selection && !selection.isCollapsed && selection.containsNode(element, true);
	}

	function watch(element: HTMLElement) {
		const list = proximity;
		if (!list) return;
		const stopDrawn = list.observeDrawn(element, (entry) => (drawn = entry.isIntersecting));
		const stopNear = list.observe(element, (entry) => {
			if (!entry.isIntersecting) {
				if (!near || inUse(element)) return;
				height = entry.boundingClientRect.height;
				list.measured(height);
				near = false;
			} else if (near) {
				list.measured(entry.boundingClientRect.height);
			} else {
				near = true;
				// Above the viewport the row's real height replaces the placeholder's. Browsers
				// with scroll anchoring keep the reading position; elsewhere, shift it by the change.
				if (nativeAnchoring) return;
				const root = list.root;
				if (entry.boundingClientRect.bottom > root.getBoundingClientRect().top) return;
				const before = element.offsetHeight;
				void tick().then(() => {
					root.scrollTop += element.offsetHeight - before;
				});
			}
		});
		return () => {
			stopDrawn();
			stopNear();
		};
	}
</script>

<div
	class={drawn ? undefined : 'opacity-0'}
	style:height={near ? undefined : `${height ?? proximity?.estimate ?? DEFAULT_ROW_ESTIMATE}px`}
	{@attach watch}
>
	{#if near && feed}
		<Item {item} payload={item.payload} {feed} {options} {thread} {count} />
	{/if}
</div>
