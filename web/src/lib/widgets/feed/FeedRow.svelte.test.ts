import { flushSync, mount, unmount, type Component, type ComponentProps } from 'svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';

import type { Feed, FeedItem } from '#lib/api/types.ts';
import { useRowView, type RowView } from '#lib/sources/kit/row-view.ts';
import FeedRow from './FeedRow.svelte';
import { Proximity } from './proximity';

/** The observers made, by how far beyond the viewport each looks. */
const observers = new Map<string, (entries: object[]) => void>();
vi.stubGlobal(
	'IntersectionObserver',
	class {
		constructor(callback: (entries: object[]) => void, { rootMargin }: { rootMargin: string }) {
			observers.set(rootMargin, callback);
		}
		observe() {}
		unobserve() {}
		disconnect() {}
	}
);

let app: Record<string, unknown> | undefined;
/** What the post in the row is told, each time its content is rendered. */
let views: RowView[] = [];

function show(eager: boolean) {
	views = [];
	const item = { id: 1, payload: {} } as FeedItem;
	const Post = (() => void views.push(useRowView())) as unknown as Component;
	const props: ComponentProps<typeof FeedRow> = {
		item,
		feed: {} as Feed,
		options: {},
		renderer: Post as never,
		proximity: new Proximity(document.body),
		eager,
		nativeAnchoring: true
	};
	app = mount(FeedRow, { target: document.body, props });
	flushSync();
	const row = document.body.querySelector('div')!;
	const report = (margin: string, isIntersecting: boolean) => {
		observers.get(margin)?.([{ target: row, isIntersecting, boundingClientRect: { height: 200 } }]);
		flushSync();
	};
	return {
		row,
		near: (is: boolean) => report('150% 0px', is),
		inView: (is: boolean) => report('25% 0px', is),
		transparent: () => row.classList.contains('opacity-0')
	};
}

afterEach(async () => {
	if (app) await unmount(app);
	app = undefined;
	document.body.replaceChildren();
});

describe('FeedRow', () => {
	it('renders a row near the view and draws it once it is in view', () => {
		const { near, inView, transparent } = show(false);
		expect(views).toHaveLength(0);
		near(true);
		expect(views).toHaveLength(1);
		expect(transparent()).toBe(true);
		expect(views[0]?.drawn).toBe(false);
		inView(true);
		expect(transparent()).toBe(false);
		expect(views[0]?.drawn).toBe(true);
		inView(false);
		expect(transparent()).toBe(true);
		expect(views[0]?.drawn).toBe(false);
	});

	it('draws a row that starts in view at once', () => {
		const { inView, transparent } = show(true);
		expect(transparent()).toBe(false);
		// Below the fold after all.
		inView(false);
		expect(transparent()).toBe(true);
	});

	it('keeps what it knows of a post whose content comes and goes', () => {
		const { row, near } = show(true);
		views[0]!.seen = true;
		near(false);
		expect(row.style.height).toBe('200px');
		near(true);
		expect(views).toHaveLength(2);
		expect(views[1]?.seen).toBe(true);
	});
});
