import { flushSync, mount, tick, unmount, type ComponentProps, type Snippet } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import * as Tooltip from '#lib/components/ui/tooltip/index.ts';
import GalleryVideo from './GalleryVideo.svelte';

const MINUTE = 60_000;

let app: Record<string, unknown>;
let onexpand: ReturnType<typeof vi.fn<(time: number) => void>>;
/** The videos playing: jsdom plays none, so `play` and `pause` only send their events. */
const playing = new Set<HTMLMediaElement>();

const video = () => document.querySelector('video')!;
const button = (name: string) =>
	[...document.querySelectorAll('button')].find((b) => b.getAttribute('aria-label') === name);

function click(name: string) {
	button(name)!.click();
	flushSync();
}

function pass(ms: number) {
	vi.advanceTimersByTime(ms);
	flushSync();
}

beforeEach(() => {
	vi.useFakeTimers();
	class Observer {
		observe() {}
		unobserve() {}
		disconnect() {}
	}
	vi.stubGlobal('IntersectionObserver', Observer);
	vi.stubGlobal('ResizeObserver', Observer);
	// The bar fades in and out.
	Element.prototype.animate = () => ({ cancel() {}, finished: Promise.resolve() }) as never;
	const media = HTMLMediaElement.prototype;
	vi.spyOn(media, 'paused', 'get').mockImplementation(function (this: HTMLMediaElement) {
		return !playing.has(this);
	});
	vi.spyOn(media, 'play').mockImplementation(async function (this: HTMLMediaElement) {
		playing.add(this);
		this.dispatchEvent(new Event('play'));
	});
	vi.spyOn(media, 'pause').mockImplementation(function (this: HTMLMediaElement) {
		playing.delete(this);
		this.dispatchEvent(new Event('pause'));
	});
	onexpand = vi.fn<(time: number) => void>();
	const props: ComponentProps<typeof GalleryVideo> = {
		video: { url: '/clip.mp4', poster: '/clip.webp', duration: 10 },
		label: 'Video',
		tooltip: '',
		column: 'auto',
		row: 'auto',
		onexpand
	};
	// The bar's tooltips need their provider, as the layout gives it. A snippet, like a component,
	// is a function of the node it renders before.
	const children = ((anchor: never) => void GalleryVideo(anchor, props)) as unknown as Snippet;
	app = mount(Tooltip.Provider, { target: document.body, props: { children } });
	flushSync();
});

afterEach(async () => {
	await unmount(app);
	document.body.innerHTML = '';
	playing.clear();
	vi.restoreAllMocks();
	vi.unstubAllGlobals();
	vi.useRealTimers();
	delete (Element.prototype as Partial<Element>).animate;
});

describe('GalleryVideo', () => {
	it('stops a video left paused for five minutes', () => {
		const first = video();
		click('Play Video');
		first.currentTime = 4;
		first.pause();
		flushSync();

		pass(5 * MINUTE - 1);
		expect(video()).toBe(first);
		expect(button('Open Video in viewer')).toBeDefined();

		pass(1);
		expect(video()).not.toBe(first);
		expect(video().currentTime).toBe(0);
		expect(button('Open Video in viewer')).toBeUndefined();
		expect(document.body.textContent).toContain('0:10');

		// A click plays it again, from the start, rather than opening the viewer.
		click('Play Video');
		expect(playing.has(video())).toBe(true);
		expect(onexpand).not.toHaveBeenCalled();
	});

	it('counts each pause anew and never stops a playing video', () => {
		const first = video();
		click('Play Video');
		pass(10 * MINUTE);
		first.pause();
		flushSync();
		pass(4 * MINUTE);
		void first.play();
		flushSync();
		pass(10 * MINUTE);
		first.pause();
		flushSync();
		pass(4 * MINUTE);
		expect(video()).toBe(first);
		pass(MINUTE);
		expect(video()).not.toBe(first);
	});

	it('leaves a video that has not played alone', () => {
		const first = video();
		pass(10 * MINUTE);
		expect(video()).toBe(first);
	});

	it.each([
		{ by: 'the keyboard', visible: true },
		{ by: 'a click', visible: false }
	])('takes the focus $by left in the bar out of it', async ({ visible }) => {
		click('Play Video');
		// Focused first, a button is rendered anew by its tooltip, which focuses it again.
		button('Open Video in viewer')!.focus();
		await tick();
		button('Pause')!.focus();
		await tick();
		click('Pause');
		const toggle = button('Play')!;
		expect(document.activeElement).toBe(toggle);
		const matches = toggle.matches.bind(toggle);
		vi.spyOn(toggle, 'matches').mockImplementation((selector: string) =>
			selector === ':focus-visible' ? visible : matches(selector)
		);

		pass(5 * MINUTE);
		expect(document.activeElement).toBe(visible ? button('Play Video') : document.body);
	});
});
