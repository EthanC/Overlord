import Heart from '@lucide/svelte/icons/heart';
import { flushSync, mount, unmount, type Component, type ComponentProps } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { Dashboard } from '#lib/api/types.ts';
import * as Tooltip from '#lib/components/ui/tooltip/index.ts';
import { DashboardStore, setDashboard } from '#lib/dashboard/store.svelte.ts';
import Metric from './Metric.svelte';
import { MAX_PLAYING } from './metric-animation';
import { provideRowView } from './row-view';

/** An animation being played: its events, and whether it was taken down. */
interface Performance {
	listeners: Map<string, () => void>;
	played: boolean;
	destroyed: boolean;
}

const stage = vi.hoisted(() => ({ performances: [] as Performance[], reduced: false }));

vi.mock('lottie-web/build/player/lottie_light_canvas', () => ({
	default: {
		loadAnimation: () => {
			const performance: Performance = { listeners: new Map(), played: false, destroyed: false };
			stage.performances.push(performance);
			return {
				addEventListener: (name: string, listener: () => void) =>
					performance.listeners.set(name, listener),
				play: () => (performance.played = true),
				destroy: () => (performance.destroyed = true)
			};
		}
	}
}));

vi.mock('svelte/motion', () => ({
	prefersReducedMotion: {
		get current() {
			return stage.reduced;
		}
	}
}));

const FILE = { fr: 60, ip: 0, op: 60, w: 132, h: 132, layers: [{}] };

let apps: Record<string, unknown>[] = [];
let fades: { onfinish: (() => void) | null }[] = [];
let report: ((entries: { target: Element; intersectionRatio: number }[]) => void) | undefined;
let asked: string[] = [];
let files = 0;
const animate = Element.prototype.animate;

vi.stubGlobal(
	'IntersectionObserver',
	class {
		constructor(callback: typeof report) {
			report = callback;
		}
		observe() {}
		unobserve() {}
		disconnect() {}
	}
);

/** Lets what was loaded arrive, and the page take it in. */
async function settle() {
	await vi.waitFor(() => undefined);
	for (let i = 0; i < 10; i++) await Promise.resolve();
	await new Promise((resolve) => setTimeout(resolve));
	flushSync();
}

type Props = ComponentProps<typeof Metric>;

/** Shows a count with an animation, on a dashboard that animates new items or not. */
function show({
	animates = true,
	until,
	url
}: { animates?: boolean; until?: number; url?: string } = {}) {
	const dashboard = new DashboardStore();
	dashboard.dashboard = { id: 'd1', animate_arrivals: animates, arrival_ms: 300 } as Dashboard;
	const target = document.body.appendChild(document.createElement('div'));
	const animation = { url: url ?? `/like-${files++}.json`, until };
	const props = $state<Props>({
		icon: Heart,
		value: 5,
		label: 'likes',
		singular: 'like',
		animation
	});
	const Shown = ((anchor: never, own: never) => {
		setDashboard(dashboard);
		provideRowView(() => true);
		return Tooltip.Provider(anchor, {
			children: ((inner: never) => Metric(inner, own)) as never
		} as never);
	}) as unknown as Component<Props>;
	apps.push(mount(Shown, { target, props }));
	flushSync();
	const metric = target.querySelector<HTMLElement>('.relative')!;
	return {
		target,
		metric,
		change(value: number) {
			props.value = value;
			flushSync();
		},
		see(inView: boolean) {
			report?.([{ target: metric, intersectionRatio: inView ? 1 : 0 }]);
		},
		/** What the browser says of a mouse, or a finger, that moved so many pixels to `x`. */
		point(
			type: 'pointerenter' | 'pointermove' | 'pointerleave',
			{ moved = 0, x = 0, pointerType = 'mouse' } = {}
		) {
			const event = new Event(type, { bubbles: type === 'pointermove' });
			const at = { movementX: moved, movementY: 0, clientX: x, clientY: 0 };
			metric.dispatchEvent(Object.assign(event, at, { pointerType }));
		},
		hidden: () => target.querySelector('svg')?.classList.contains('opacity-0')
	};
}

const performed = () => stage.performances.length;

/** Plays the newest animation to its end, fade and all. */
function finish(performance = stage.performances.at(-1)!) {
	performance.listeners.get('DOMLoaded')?.();
	performance.listeners.get('complete')?.();
	flushSync();
	fades.at(-1)?.onfinish?.();
	flushSync();
}

beforeEach(() => {
	stage.performances = [];
	stage.reduced = false;
	fades = [];
	asked = [];
	vi.stubGlobal('fetch', (url: string) => {
		asked.push(url);
		return Promise.resolve(new Response(JSON.stringify(FILE)));
	});
	Element.prototype.animate = (() => {
		const fade = { onfinish: null, cancel: () => {} };
		fades.push(fade);
		return fade;
	}) as never;
});

afterEach(async () => {
	for (const app of apps) await unmount(app);
	apps = [];
	document.body.replaceChildren();
	Element.prototype.animate = animate;
});

describe('a count with an animation', () => {
	it('plays over the icon when first seen, then leaves it as it was', async () => {
		const likes = show();
		await settle();
		// Not in view: nothing is even loaded.
		expect(asked).toEqual([]);
		likes.see(true);
		await settle();
		expect(performed()).toBe(1);
		expect(likes.hidden()).toBe(false);
		const [performance] = stage.performances;
		performance!.listeners.get('DOMLoaded')?.();
		flushSync();
		expect(performance!.played).toBe(true);
		expect(likes.hidden()).toBe(true);
		performance!.listeners.get('complete')?.();
		flushSync();
		// The icon is back under the last frame as it fades.
		expect(likes.hidden()).toBe(false);
		expect(performance!.destroyed).toBe(false);
		fades[0]?.onfinish?.();
		flushSync();
		expect(performance!.destroyed).toBe(true);

		// Seen again, it has appeared before.
		likes.see(false);
		likes.see(true);
		await settle();
		expect(performed()).toBe(1);
	});

	it('plays when the count changes either way, while it is in view', async () => {
		const likes = show();
		likes.see(true);
		await settle();
		// A change during it does not start it over.
		likes.change(6);
		await settle();
		expect(performed()).toBe(1);
		finish();
		likes.change(7);
		await settle();
		expect(performed()).toBe(2);
		finish();
		likes.change(4);
		await settle();
		expect(performed()).toBe(3);
		finish();
		likes.see(false);
		likes.change(9);
		await settle();
		expect(performed()).toBe(3);
		// One file, asked for once.
		expect(asked).toHaveLength(1);
	});

	it('stops when the post goes out of view, loading or playing', async () => {
		const likes = show();
		likes.see(true);
		// Gone before its file came.
		likes.see(false);
		await settle();
		expect(performed()).toBe(0);
		// So it has yet to appear.
		likes.see(true);
		await settle();
		const [performance] = stage.performances;
		performance!.listeners.get('DOMLoaded')?.();
		flushSync();
		expect(likes.hidden()).toBe(true);
		likes.see(false);
		flushSync();
		expect(performance!.destroyed).toBe(true);
		expect(likes.hidden()).toBe(false);
		// It has appeared; a change plays it as ever once it is back.
		likes.see(true);
		await settle();
		expect(performed()).toBe(1);
		likes.change(7);
		await settle();
		expect(performed()).toBe(2);
	});

	it('plays when the mouse comes to it, once a visit', async () => {
		const likes = show({ animates: false });
		likes.see(true);
		likes.change(6);
		await settle();
		// The dashboard animates nothing by itself.
		expect(performed()).toBe(0);
		likes.point('pointermove', { moved: 9, x: 40 });
		likes.point('pointerleave');
		// It slid in under a still pointer; the tooltip's own move goes no distance.
		likes.point('pointerenter', { x: 40 });
		likes.point('pointermove');
		await settle();
		expect(performed()).toBe(0);
		likes.point('pointermove', { moved: 2, x: 42 });
		await settle();
		expect(performed()).toBe(1);
		finish();
		likes.point('pointermove', { moved: 2, x: 44 });
		await settle();
		expect(performed()).toBe(1);
		likes.point('pointerleave');
		// Come in one jump, whose move the tooltip's new trigger never passes on.
		likes.point('pointerenter', { x: 50 });
		await settle();
		expect(performed()).toBe(2);
		finish();
		likes.point('pointermove', { moved: 6, x: 50 });
		await settle();
		expect(performed()).toBe(2);
		likes.point('pointerleave');
		likes.point('pointerenter', { x: 60, pointerType: 'touch' });
		likes.point('pointermove', { moved: 3, x: 63, pointerType: 'touch' });
		await settle();
		expect(performed()).toBe(2);
	});

	it('never plays under reduced motion or past its end', async () => {
		stage.reduced = true;
		const reduced = show();
		const ended = show({ until: Date.now() - 1000 });
		for (const likes of [reduced, ended]) {
			likes.see(true);
			likes.change(6);
			likes.point('pointerenter');
			likes.point('pointermove', { moved: 2, x: 5 });
			await settle();
			stage.reduced = false;
		}
		expect(performed()).toBe(0);
		expect(asked).toEqual([]);
	});

	it('leaves the icon alone when the file cannot be had, and asks no more', async () => {
		vi.stubGlobal('fetch', (url: string) => {
			asked.push(url);
			return Promise.resolve(new Response('gone', { status: 404 }));
		});
		const likes = show();
		likes.see(true);
		await settle();
		likes.change(6);
		await settle();
		expect(performed()).toBe(0);
		expect(asked).toHaveLength(1);
		expect(likes.hidden()).toBe(false);
	});

	it('has the posts past the limit wait, while they are in view', async () => {
		const url = '/shared.json';
		const posts = Array.from({ length: MAX_PLAYING + 3 }, () => show({ url }));
		for (const post of posts) post.see(true);
		await settle();
		expect(performed()).toBe(MAX_PLAYING);
		// The first to wait is scrolled away: the next takes the place.
		posts[MAX_PLAYING]!.see(false);
		finish(stage.performances[0]);
		await settle();
		expect(performed()).toBe(MAX_PLAYING + 1);
		// A post that goes away gives its place back.
		await unmount(apps[1]!);
		apps.splice(1, 1);
		await settle();
		expect(performed()).toBe(MAX_PLAYING + 2);
		// The one scrolled away has not appeared yet.
		finish(stage.performances[2]);
		posts[MAX_PLAYING]!.see(true);
		await settle();
		expect(performed()).toBe(MAX_PLAYING + 3);
	});
});

describe('a count without one', () => {
	it('is as it was', () => {
		const target = document.body.appendChild(document.createElement('div'));
		const Plain = ((anchor: never, own: never) =>
			Tooltip.Provider(anchor, {
				children: ((inner: never) => Metric(inner, own)) as never
			} as never)) as unknown as Component<Props>;
		const props = { icon: Heart, value: 1, label: 'likes', singular: 'like' };
		apps.push(mount(Plain, { target, props }));
		flushSync();
		expect(target.querySelector('.relative')).toBeNull();
		expect(target.querySelector('[aria-label="1 like"]')?.textContent).toBe('1');
	});
});
