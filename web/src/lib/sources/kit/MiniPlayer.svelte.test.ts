import { flushSync, mount, tick, unmount, type Snippet } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { FeedMedia } from '#lib/api/types.ts';
import * as Tooltip from '#lib/components/ui/tooltip/index.ts';
import { RevealedMedia } from './explicit.svelte.ts';
import { BAR_HEIGHT, DEFAULT_BOX } from './mini-geometry';
import { miniPlayer } from './mini-player.svelte.ts';
import MiniPlayer from './MiniPlayer.svelte';
import { mediaViewer } from './viewer.svelte.ts';

const POST = 'https://example.com/posts/1';
const still: FeedMedia = { type: 'image', url: 'https://example.com/a.jpg' };
const gif: FeedMedia = { type: 'image', url: 'https://example.com/b.gif' };
const clip: FeedMedia = {
	type: 'video',
	url: 'https://example.com/clip.mp4',
	duration: 60,
	width: 1920,
	height: 1080
};
const space: FeedMedia = { type: 'video', url: '/api/v1/media/x/28_1', stream: true, audio: true };

let app: Record<string, unknown> | undefined;
/** The videos playing: jsdom plays none, so `play` and `pause` only send their events. */
const playing = new Set<HTMLMediaElement>();

const region = () => document.querySelector<HTMLElement>('[role="region"]')!;
const video = () => document.querySelector('video')!;
const button = (name: string) =>
	[...document.querySelectorAll<HTMLElement>('button, a')].find(
		(b) => b.getAttribute('aria-label') === name
	);

function click(name: string) {
	button(name)!.click();
	flushSync();
}

/** Where the player is: its size and the place its transform puts it at. */
function box() {
	const { width, height, transform } = region().style;
	const [x, y] = /translate3d\(([-\d.]+)px, ([-\d.]+)px/.exec(transform)!.slice(1).map(Number);
	return { x, y, width: parseFloat(width), height: parseFloat(height) };
}

function pointer(type: string, x: number, y: number, target: Element = region()) {
	const event = new MouseEvent(type, { bubbles: true, clientX: x, clientY: y, button: 0 });
	Object.assign(event, { pointerId: 1, isPrimary: true, pointerType: 'mouse' });
	target.dispatchEvent(event);
	flushSync();
}

function key(name: string, init: KeyboardEventInit = {}, target: Element = region()) {
	target.dispatchEvent(new KeyboardEvent('keydown', { key: name, bubbles: true, ...init }));
	flushSync();
}

/** Mounts the mini player, as the page does while it is open. */
function render() {
	// The controls' tooltips need their provider, as the layout gives it.
	const children = ((anchor: never) => void MiniPlayer(anchor, {})) as unknown as Snippet;
	app = mount(Tooltip.Provider, { target: document.body, props: { children } });
	flushSync();
}

beforeEach(() => {
	localStorage.clear();
	miniPlayer.box = DEFAULT_BOX;
	Object.assign(window, { innerWidth: 1600, innerHeight: 900 });
	// The seek slider watches its size.
	class Observer {
		observe() {}
		unobserve() {}
		disconnect() {}
	}
	vi.stubGlobal('ResizeObserver', Observer);
	// The controls fade in and out.
	Element.prototype.animate = () => ({ cancel() {}, finished: Promise.resolve() }) as never;
	Element.prototype.setPointerCapture = () => {};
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
});

afterEach(async () => {
	if (app) await unmount(app);
	app = undefined;
	document.body.innerHTML = '';
	miniPlayer.close();
	mediaViewer.close();
	playing.clear();
	vi.restoreAllMocks();
	vi.unstubAllGlobals();
	delete (Element.prototype as Partial<Element>).animate;
	delete (Element.prototype as Partial<Element>).setPointerCapture;
});

describe('MiniPlayer', () => {
	it('plays a video where it was, at the bottom right of the window', () => {
		miniPlayer.show([still, clip], 1, { time: 12, postUrl: POST });
		render();
		expect(video().getAttribute('src')).toBe(clip.url);
		expect(playing.has(video())).toBe(true);
		expect(miniPlayer.player!.currentTime).toBe(12);
		expect(box()).toEqual({ x: 1224, y: 681.5, width: 360, height: 202.5 });
		expect(region().getAttribute('aria-label')).toBe('Mini player');
	});

	it('plays and pauses on a click, and shows its controls while paused', () => {
		miniPlayer.show([clip], 0);
		render();
		expect(button('Pause')).toBeUndefined();
		pointer('pointerdown', 1300, 700);
		pointer('pointerup', 1300, 700);
		expect(playing.has(video())).toBe(false);
		expect(button('Play')).toBeDefined();
		expect(button('Open in viewer')).toBeDefined();
		click('Play');
		expect(playing.has(video())).toBe(true);
	});

	it('is dragged anywhere in the window, and stays by the corner it is left at', () => {
		miniPlayer.show([clip], 0);
		render();
		pointer('pointerdown', 1300, 700);
		// A press that hardly moves is a click still.
		pointer('pointermove', 1302, 701);
		expect(box().x).toBe(1224);
		pointer('pointermove', 300, 100);
		expect(box()).toMatchObject({ x: 224, y: 81.5 });
		// Not past the window's edge.
		pointer('pointermove', -500, -500);
		expect(box()).toMatchObject({ x: 0, y: 0 });
		pointer('pointermove', 316, 124);
		pointer('pointerup', 316, 124);
		expect(miniPlayer.box).toEqual({ corner: 'tl', dx: 240, dy: 106, size: 360 });
		expect(JSON.parse(localStorage.getItem('overlord:mini-player')!)).toEqual(miniPlayer.box);
		// It was moved, not clicked.
		expect(playing.has(video())).toBe(true);
	});

	it('is resized by a corner, its shape kept', () => {
		miniPlayer.show([clip], 0);
		render();
		const corner = document.querySelector('[data-handle="tl"]')!;
		pointer('pointerdown', 1224, 682, corner);
		pointer('pointermove', 1104, 682);
		expect(box()).toEqual({ x: 1104, y: 614, width: 480, height: 270 });
		pointer('pointerup', 1104, 682);
		expect(miniPlayer.box).toEqual({ corner: 'br', dx: 16, dy: 16, size: 480 });
		expect(playing.has(video())).toBe(true);
	});

	it('calls a drag off on Escape, and closes on the next', () => {
		miniPlayer.show([clip], 0);
		render();
		pointer('pointerdown', 1300, 700);
		pointer('pointermove', 300, 100);
		key('Escape');
		expect(box()).toMatchObject({ x: 1224, y: 681.5 });
		expect(miniPlayer.open).toBe(true);
		expect(miniPlayer.box).toEqual(DEFAULT_BOX);
		key('Escape');
		expect(miniPlayer.open).toBe(false);
	});

	it('takes the keys the viewer does, and moves and resizes by the keyboard', () => {
		miniPlayer.show([clip], 0);
		render();
		key('k');
		expect(playing.has(video())).toBe(false);
		key(' ');
		expect(playing.has(video())).toBe(true);
		key('l');
		key('l');
		expect(miniPlayer.player!.currentTime).toBe(10);
		key('j');
		expect(miniPlayer.player!.currentTime).toBe(5);

		key('ArrowLeft', { altKey: true });
		key('ArrowUp', { altKey: true });
		expect(miniPlayer.box).toEqual({ corner: 'br', dx: 32, dy: 32, size: 360 });
		key('ArrowUp', { altKey: true, shiftKey: true });
		expect(miniPlayer.box).toEqual({ corner: 'br', dx: 32, dy: 32, size: 376 });
		key('ArrowLeft', { altKey: true, shiftKey: true });
		expect(miniPlayer.box.size).toBe(360);
	});

	it('hands its item back to the viewer where it is', () => {
		const revealed = new RevealedMedia();
		miniPlayer.show([still, clip], 1, { time: 12, rate: 1.5, postUrl: POST, revealed });
		render();
		miniPlayer.player!.seek(30);
		key('k');
		click('Open in viewer');
		expect(miniPlayer.open).toBe(false);
		expect(document.querySelector('[role="region"]')).toBeNull();
		expect(mediaViewer.open).toBe(true);
		expect(mediaViewer.media).toEqual([still, clip]);
		expect(mediaViewer.index).toBe(1);
		expect(mediaViewer.postUrl).toBe(POST);
		expect(mediaViewer.revealed).toBe(revealed);
		expect(mediaViewer.rate).toBe(1.5);
		expect(mediaViewer.takeStart(1)).toMatchObject({ time: 30, paused: true });
	});

	it('takes the keyboard when the viewer hands it an item, and not otherwise', async () => {
		miniPlayer.show([clip], 0);
		render();
		expect(document.activeElement).not.toBe(region());
		// Another item, handed over while it is open.
		miniPlayer.show([gif], 0, { focus: true });
		flushSync();
		expect(document.activeElement).toBe(region());
		expect(miniPlayer.summoned).toBe(false);
		await unmount(app!);
		miniPlayer.close();
		// And one that opens it.
		miniPlayer.show([clip], 0, { focus: true });
		render();
		expect(document.activeElement).toBe(region());
	});

	it('closes', () => {
		miniPlayer.show([clip], 0);
		render();
		key('k');
		click('Close');
		expect(miniPlayer.open).toBe(false);
		expect(document.querySelector('video')).toBeNull();
	});

	it('plays sound alone in a bar, with a link to its post and no way to the viewer', () => {
		miniPlayer.show([space], 0, { postUrl: POST });
		render();
		expect(video().classList.contains('hidden')).toBe(true);
		expect(playing.has(video())).toBe(true);
		expect(box()).toMatchObject({ width: 360, height: BAR_HEIGHT });
		// Its controls show while it plays too.
		expect(button('Pause')).toBeDefined();
		expect(button('Open post')!.getAttribute('href')).toBe(POST);
		expect(button('Open in viewer')).toBeUndefined();
		// A click on the bar moves it, and plays or pauses nothing.
		pointer('pointerdown', 1300, 860);
		pointer('pointerup', 1300, 860);
		expect(playing.has(video())).toBe(true);
		click('Pause');
		expect(playing.has(video())).toBe(false);
	});

	it('plays and pauses an animated image', () => {
		miniPlayer.show([gif], 0);
		render();
		expect(document.querySelector('img')!.getAttribute('src')).toBe(gif.url);
		expect(document.querySelector('video')).toBeNull();
		key('k');
		expect(miniPlayer.animating).toBe(false);
		expect(document.body.textContent).toContain('GIF');
		click('Play');
		expect(miniPlayer.animating).toBe(true);
	});

	it('says that an item failed, and still closes', async () => {
		miniPlayer.show([clip], 0);
		render();
		video().dispatchEvent(new Event('error'));
		flushSync();
		await tick();
		expect(document.body.textContent).toContain('The video could not be played.');
		expect(button('Open in viewer')).toBeUndefined();
		click('Close');
		expect(miniPlayer.open).toBe(false);
	});

	it('follows the window: it stays by its corner, and inside', () => {
		miniPlayer.show([clip], 0);
		render();
		Object.assign(window, { innerWidth: 1000, innerHeight: 600 });
		window.dispatchEvent(new Event('resize'));
		flushSync();
		expect(box()).toEqual({ x: 624, y: 381.5, width: 360, height: 202.5 });
	});
});
