<!--
	A vertical, live-updating column of feed items. Rendering of each item is
	delegated to the source's renderer (`sources/<id>/`), and only rows near the
	viewport render it (`FeedRow`); the rest keep their place as empty boxes.

	New items always go in at the top. While the reader is scrolled away from the
	top they are inserted above the viewport without moving what is being read,
	and a "new items" pill counts the ones not yet scrolled into view. When the
	dashboard animates arrivals, items arriving while the reader is at the top slide in,
	and the first page cascades in from the top.

	A thread (posts one author wrote one after another, each a reply to the last:
	`kit/thread.ts`) of a source that has them merged shows as one post: its rows stand in the
	order they are read, oldest first, with no rule between them, and each row's renderer
	leaves out what the first one says (`kit/Post.svelte`). It stays a row a post, so
	everything here that is kept per row holds. A reply that goes on the newest thread
	therefore comes in at the thread's foot, under its earlier posts, not at the top.
	Likewise the items a source groups (`kit/group.ts`: one person's stars) show under one
	header, that of the newest; they stay newest first.

	New items pushed live are announced as the widget's `notify` setting asks (`notifier`).
-->
<script lang="ts">
	import ArrowUp from '@lucide/svelte/icons/arrow-up';
	import { tick, untrack } from 'svelte';
	import { cubicOut } from 'svelte/easing';
	import { on } from 'svelte/events';
	import { prefersReducedMotion } from 'svelte/motion';
	import { SvelteSet } from 'svelte/reactivity';
	import type { TransitionConfig } from 'svelte/transition';

	import { Button } from '#lib/components/ui/button/index.ts';
	import { ScrollArea } from '#lib/components/ui/scroll-area/index.ts';
	import { Spinner } from '#lib/components/ui/spinner/index.ts';
	import { arrivalDuration } from '#lib/dashboard/arrival.ts';
	import { getDashboard } from '#lib/dashboard/store.svelte.ts';
	import { feedStore } from '#lib/feeds/store.svelte.ts';
	import { getDeckPage, hasDeckPage } from '#lib/grid/deck.ts';
	import { GRID_ROWS } from '#lib/grid/screen.ts';
	import { notifyMode } from '#lib/notifications/mode.ts';
	import { notifier } from '#lib/notifications/notifier.svelte.ts';
	import { notificationTitle } from '#lib/notifications/summary.ts';
	import { unlockAudio } from '#lib/notifications/sound.ts';
	import { providePosts } from '#lib/sources/kit/post-preview.svelte.ts';
	import { provideProfiles } from '#lib/sources/kit/profile-preview.svelte.ts';
	import { sourceOptions } from '#lib/sources/options.ts';
	import { groupOrder } from '#lib/sources/kit/group.ts';
	import { continuesThread, threadGoesOn, threadOrder } from '#lib/sources/kit/thread.ts';
	import { getSourceDefinition } from '#lib/sources/registry.ts';
	import type { WidgetProps } from '../types';
	import LiveBody from '../LiveBody.svelte';
	import Report from '../Report.svelte';
	import { frameLighter, keepLive, reportJumpToTop } from '../status.svelte';
	import FeedRow from './FeedRow.svelte';
	import PostMenu from './PostMenu.svelte';
	import { Proximity } from './proximity';

	let { widget, settings, source }: WidgetProps = $props();

	const dashboard = getDashboard();
	/**
	 * In the phone's deck, whether the widget's page has been reached (`grid/deck.ts`): until
	 * then no row renders its item, since nobody sees it. Always on the desktop grid.
	 */
	const deckPage = hasDeckPage() ? getDeckPage() : null;
	const reached = $derived(deckPage?.reached ?? true);

	/** Scroll offset, in pixels, below which the reader counts as at the top. */
	const TOP_THRESHOLD = 4;
	/** Share of a new row that must be in view to count as seen. */
	const SEEN_RATIO = 0.25;
	/** Lower bound of a row's height, in pixels, for guessing how many rows fill a view. */
	const MIN_ROW_HEIGHT = 40;
	/** Longest gap, in ms, between the starts of consecutive rows of the first page. */
	const CASCADE_STEP_MS = 60;
	/** `cubicOut` as a CSS easing, for the animations made here rather than by Svelte. */
	const CUBIC_OUT = 'cubic-bezier(0.33, 1, 0.68, 1)';
	/**
	 * Most rows held still above a reply that comes in at the foot of a thread (the thread's
	 * earlier posts, since it is the newest thing in the feed). Further down, a row comes in
	 * without a slide.
	 */
	const MAX_HELD_ROWS = 30;

	const feed = $derived(widget.feed);
	// A store made while the page hydrates starts with the items the server rendered.
	const store = $derived(feed ? feedStore(feed.id, dashboard.feedSeed(feed.id)) : null);
	const renderer = $derived(getSourceDefinition(feed?.source ?? ''));
	/** The source's switches as this widget has them (its "Display" settings), for every row. */
	const options = $derived(sourceOptions(renderer.options, settings));
	// The names in its posts preview the profiles that the source's resolver tells, if it has one.
	provideProfiles(() => renderer.profiles);
	// And the lines above them the posts replied to, likewise.
	providePosts(() => renderer.posts);

	/**
	 * Ids of the rows the server rendered. They are on screen before the page runs, so they
	 * never cascade in: Svelte plays the list's intros on them as it hydrates them.
	 */
	const serverRows: ReadonlySet<number> = new Set(
		dashboard.initialRender ? untrack(() => store?.items.map((item) => item.id) ?? []) : []
	);

	// Keep the store live while this widget shows it; the frame's light shows the feed's state.
	keepLive(() => store);

	const notify = $derived(notifyMode(settings.notify));
	/** The notification's title: the dashboard's name and the widget's, as its header shows it. */
	const notifyTitle = $derived(
		notificationTitle(dashboard.dashboard?.name, widget.title || source?.name || 'Feed')
	);

	const lightFrame = frameLighter();

	// Announce new items while this widget shows the feed: its frame lights, and the notifier
	// chimes or shows a notification. Re-runs only when the store or the mode changes; the
	// title is read when items arrive.
	$effect(() => {
		const mode = notify;
		const current = store;
		if (!current || mode === 'off') return;
		if (mode === 'sound') unlockAudio();
		return current.onArrival((items) => {
			if (items.length === 0) return;
			lightFrame();
			notifier.report({
				feedId: current.feedId,
				mode,
				title: untrack(() => notifyTitle),
				items
			});
		});
	});

	/** The ScrollArea's viewport: the element that scrolls. */
	let scroller = $state<HTMLElement | null>(null);
	$effect(() => {
		scrolledDown = false;
		if (!scroller) return;
		// A list starts at the top. Reading its offset here would force a layout while the
		// page (or the list) is still being built.
		atTop = true;
		return on(scroller, 'scroll', onscroll, { passive: true });
	});
	/**
	 * Whether the reader is at the top of the list, kept up to date by `onscroll`. Rows
	 * read it as they mount: reading `scrollTop` there would force a layout per row.
	 */
	let atTop = true;
	/** `!atTop` for the frame, whose header jumps to the top. Rows must not read this one. */
	let scrolledDown = $state(false);
	reportJumpToTop(() => (scrolledDown ? showTop : null));
	let releaseHold: (() => void) | null = null;

	const items = $derived(store?.items ?? []);
	/**
	 * The items as the list shows them: newest first, each thread as it is read, where the
	 * source has its threads merged, with what it groups found. The item objects are the
	 * store's, so a row whose item is unchanged does not render again.
	 */
	const rows = $derived(renderer.threads ? threadOrder(items) : groupOrder(items, renderer.groups));
	/** Ids of items that arrived above the viewport and have not been scrolled into view. */
	const unseen = new SvelteSet<number>();

	/** Tracks which rows are near the viewport; only those render their content. */
	const proximity = $derived(scroller && reached ? new Proximity(scroller) : null);
	$effect(() => {
		const current = proximity;
		return () => current?.disconnect();
	});

	/**
	 * Whether a row renders before the first proximity report: at the top, the rows that
	 * can fill a view (so the first page and live arrivals show at once, and slide in at
	 * their real height). Elsewhere rows wait for the report, which comes before they can
	 * scroll into view.
	 *
	 * The server knows no window and measures no row: it renders the rows that fill the
	 * widget's share of the window's height as the browser last saved it
	 * (`dashboard.initialView`) if each is as short as the source's items get
	 * (`rowHeight`), and so does the browser while it hydrates them. Rows below render as soon
	 * as the page runs (`FeedRow`), so a window that has grown since only shows them a moment
	 * later.
	 */
	function startsNear(index: number): boolean {
		// Rows of a deck page not reached yet render once it is, when they are first observed.
		if (!reached) return false;
		if (dashboard.initialRender) {
			// In the phone's deck every widget is as tall as the window.
			const view = dashboard.initialView;
			const share = view.deck ? 1 : Math.min(1, widget.layout.h / GRID_ROWS);
			return index < Math.ceil((share * view.height) / renderer.rowHeight);
		}
		return atTop && index < Math.ceil(window.innerHeight / MIN_ROW_HEIGHT);
	}

	function scrolledToTop(): boolean {
		return !scroller || scroller.scrollTop < TOP_THRESHOLD;
	}

	function onscroll() {
		if (!store) return;
		const top = scrolledToTop();
		if (top === atTop) return;
		atTop = top;
		scrolledDown = !top;
		if (top) {
			// Everything above has been passed on the way up.
			releaseHold?.();
			releaseHold = null;
			unseen.clear();
			seenObserver?.disconnect();
			seenObserver = undefined;
		} else {
			// Keep the rows being read: the store must not trim them while we are down here.
			releaseHold = store.hold();
		}
	}

	function showTop() {
		scroller?.scrollTo({ top: 0, behavior: 'smooth' });
	}

	/** Loads older items when the end of the list comes into view. */
	function loadMoreSentinel(element: HTMLElement) {
		const observer = new IntersectionObserver(
			(entries) => {
				if (entries.some((e) => e.isIntersecting)) void store?.loadMore();
			},
			{ root: scroller, rootMargin: '600px 0px' }
		);
		observer.observe(element);
		return () => observer.disconnect();
	}

	$effect(() => () => {
		releaseHold?.();
		seenObserver?.disconnect();
	});

	// Browsers with scroll anchoring keep the reading position on their own when rows are
	// inserted above the viewport. Elsewhere, shift the scroll offset by what moved.
	const nativeAnchoring = typeof CSS !== 'undefined' && CSS.supports('overflow-anchor', 'auto');

	$effect.pre(() => {
		void items;
		if (nativeAnchoring) return;
		const root = untrack(() => scroller);
		if (!root || root.scrollTop < TOP_THRESHOLD) return;
		const top = root.getBoundingClientRect().top;
		const reference = Array.from(root.querySelectorAll<HTMLElement>('li[data-id]')).find(
			(row) => row.getBoundingClientRect().bottom > top
		);
		if (!reference) return;
		const before = reference.getBoundingClientRect().top;
		void tick().then(() => {
			if (reference.isConnected) {
				root.scrollTop += reference.getBoundingClientRect().top - before;
			}
		});
	});

	const arrivalMs = $derived(dashboard.animateArrivals ? arrivalDuration(dashboard.arrivalMs) : 0);

	/** Rows on screen since an earlier update (marked once the current update is done). */
	const settled = new WeakSet<Element>();
	/** Lists that have shown rows since an earlier update: rows added to them are not the first page. */
	const shownLists = new WeakSet<Element>();

	/**
	 * Whether `row` was inserted above rows already shown, i.e. it is a live arrival.
	 * The first page and older pages appended at the bottom have no settled row below.
	 */
	function insertedAbove(row: Element): boolean {
		let below = row.nextElementSibling;
		while (below && !settled.has(below)) below = below.nextElementSibling;
		return below !== null;
	}

	let seenObserver: IntersectionObserver | undefined;

	/** Counts `row` as new until enough of it has been scrolled into view. */
	function watchUntilSeen(row: HTMLElement, id: number) {
		seenObserver ??= new IntersectionObserver(
			(entries) => {
				for (const entry of entries) {
					if (!entry.isIntersecting) continue;
					const seen = entry.target as HTMLElement;
					seenObserver?.unobserve(seen);
					unseen.delete(Number(seen.dataset.id));
				}
			},
			{ root: scroller, threshold: SEEN_RATIO }
		);
		unseen.add(id);
		seenObserver.observe(row);
	}

	/** Per row: marks it settled, and tracks it as unseen when it arrived out of view. */
	function trackRow(row: HTMLElement) {
		const id = Number(row.dataset.id);
		untrack(() => {
			if (!atTop && insertedAbove(row)) watchUntilSeen(row, id);
		});
		const list = row.parentElement;
		queueMicrotask(() => {
			settled.add(row);
			if (list) shownLists.add(list);
		});
		return () => {
			seenObserver?.unobserve(row);
			unseen.delete(id);
		};
	}

	/**
	 * Slides in a live arrival while the reader is at the top, and cascades in the rows of
	 * the first page that fill a view; anything else appears at once. `threaded` is a row that
	 * follows another of its thread: it comes in under that one, not at the top.
	 */
	function arrive(
		row: HTMLElement,
		{ duration, index, threaded }: { duration: number; index: number; threaded: boolean }
	): TransitionConfig {
		if (duration <= 0 || prefersReducedMotion.current || !atTop) return { duration: 0 };
		if (row.parentElement && !shownLists.has(row.parentElement)) {
			// The first page: only the rows that can be in view, and only transform and
			// opacity, so the first load lays nothing out again. Rows the server rendered
			// were shown already.
			if (serverRows.has(Number(row.dataset.id)) || !startsNear(index)) return { duration: 0 };
			return {
				delay: index * Math.min(CASCADE_STEP_MS, duration / 5),
				duration,
				easing: cubicOut,
				css: (t, u) => `opacity: ${t}; transform: translateY(${-u * 0.5}rem);`
			};
		}
		if (!insertedAbove(row)) return { duration: 0 };
		// The row is in at its full height at once (it rendered its content, `startsNear`), so
		// the list is laid out once. The slide is the whole list starting that far up and
		// coming down: one transform, where growing the row would lay out and paint the list
		// on every frame. Added to the list's other slides, so arrivals during one stack.
		const height = row.offsetHeight;
		if (height > 0 && (!threaded || index <= MAX_HELD_ROWS)) {
			const timing = { duration, easing: CUBIC_OUT, composite: 'add' } as const;
			row.parentElement?.animate(
				[{ transform: `translateY(${-height}px)` }, { transform: 'translateY(0)' }],
				timing
			);
			if (threaded) {
				// The row came in under its thread's earlier posts, which it pushes nowhere: they
				// and the row itself (which fades in where it stands) take the opposite slide, so
				// only the rows below come down. Still one transform on the list, and one on each
				// of the few rows above.
				const held = [{ transform: `translateY(${height}px)` }, { transform: 'translateY(0)' }];
				for (let above: Element | null = row; above; above = above.previousElementSibling) {
					above.animate(held, timing);
				}
			}
		}
		return { duration, easing: cubicOut, css: (t) => `opacity: ${t};` };
	}
</script>

<LiveBody
	{store}
	empty={items.length === 0}
	emptyText="No items yet. New items appear here as soon as they arrive."
	class="relative"
>
	{#snippet children(live)}
		{#if unseen.size > 0}
			<div class="pointer-events-none absolute inset-x-0 top-2 z-10 flex justify-center">
				<Button size="sm" class="pointer-events-auto rounded-full shadow-lg" onclick={showTop}>
					<ArrowUp class="size-3.5" aria-hidden="true" />
					<span class="type-figure">{unseen.size} new {unseen.size === 1 ? 'item' : 'items'}</span>
				</Button>
			</div>
		{/if}

		<ScrollArea
			bind:viewportRef={scroller}
			class="min-h-0 flex-1"
			viewportClass="overscroll-contain"
			role="feed"
			aria-busy={live.loadingMore}
			aria-label={widget.title || 'Feed'}
		>
			<PostMenu {items} linkTo={renderer.linkTo}>
				{#snippet children({ props })}
					<ol {...props} class="outline-none">
						<!-- `|global` plays the intro when the list itself is created, too: the first page. -->
						{#each rows.items as item, index (item.id)}
							{const place = $derived(rows.places.get(item.id))}
							<!-- A rule under every row but the last, and none inside a thread or a group. -->
							<li
								class={[
									'hover:bg-accent/40',
									!threadGoesOn(place) && 'border-b border-border last:border-b-0'
								]}
								aria-posinset={index + 1}
								aria-setsize={live.hasMore ? -1 : items.length}
								data-id={item.id}
								in:arrive|global={{ duration: arrivalMs, index, threaded: continuesThread(place) }}
								{@attach trackRow}
							>
								<FeedRow
									{item}
									{feed}
									{options}
									renderer={renderer.item}
									thread={place}
									count={rows.counts?.get(item.id)}
									{proximity}
									eager={startsNear(index)}
									{nativeAnchoring}
								/>
							</li>
						{/each}
					</ol>
				{/snippet}
			</PostMenu>
			{#if live.hasMore && live.loadMoreError}
				<!-- No automatic retry: the sentinel would keep failing while in view. -->
				<Report tone="error">
					Could not load older items: {live.loadMoreError}
					{#snippet action()}
						<Button
							variant="outline"
							size="sm"
							disabled={live.loadingMore}
							onclick={() => live.loadMore()}
						>
							Retry
						</Button>
					{/snippet}
				</Report>
			{:else if live.hasMore}
				<!-- Mounted again after a retry; observing reports at once if it is still in view. -->
				<div class="flex justify-center py-4" {@attach loadMoreSentinel}>
					{#if live.loadingMore}<Spinner class="text-muted-foreground" />{/if}
				</div>
			{:else}
				<p class="py-4 text-center text-xs text-dim-foreground">You're all caught up.</p>
			{/if}
		</ScrollArea>
	{/snippet}
</LiveBody>
