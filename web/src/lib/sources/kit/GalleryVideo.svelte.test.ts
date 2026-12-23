import { flushSync, mount, tick, unmount, type ComponentProps, type Snippet } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import * as Tooltip from '#lib/components/ui/tooltip/index.ts';
import GalleryVideo from './GalleryVideo.svelte';
import { miniPlayer } from './mini-player.svelte.ts';

const MINUTE = 60_000;

let app: Record<string, unknown> | undefined;
let onexpand: ReturnType<typeof vi.fn<(time: number) => void>>;
type Props = ComponentProps<typeof GalleryVideo>;

/** Shows the tile of `video` in place of the one shown. */
async function show(video: Props['video'], rest: Partial<Props> = {}) {
	if (app) await unmount(app);
	document.body.innerHTML = '';
	playing.clear();
	const props: Props = {
		video,
		label: 'Video',
		tooltip: '',
		column: 'auto',
		row: 'auto',
		onexpand,
		...rest
	};
	// The controls' tooltips need their provider, as the layout gives it. A snippet, like a component,
	// is a function of the node it renders before.
	const children = ((anchor: never) => void GalleryVideo(anchor, props)) as unknown as Snippet;
	app = mount(Tooltip.Provider, { target: document.body, props: { children } });
	flushSync();
}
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

beforeEach(async () => {
	vi.useFakeTimers();
	class Observer {
		observe() {}
		unobserve() {}
		disconnect() {}
	}
	vi.stubGlobal('IntersectionObserver', Observer);
	vi.stubGlobal('ResizeObserver', Observer);
	// The controls fade in and out.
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
	await show({ url: '/clip.mp4', poster: '/clip.webp', duration: 10 });
});

afterEach(async () => {
	if (app) await unmount(app);
	app = undefined;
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
	])('takes the focus $by left in the controls out of them', async ({ visible }) => {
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

	it('keeps its controls while a control is rendered anew by its tooltip', async () => {
		click('Play Video');
		button('Open Video in viewer')!.focus();
		await tick();
		button('Pause')!.focus();
		await tick();
		// A browser takes the focus from the button that goes, and tells: it goes nowhere. The
		// new one has it by the time anything else runs.
		const toggle = button('Pause')!;
		toggle.dispatchEvent(new FocusEvent('focusout', { bubbles: true, relatedTarget: null }));
		flushSync();
		pass(0);
		expect(button('Pause')).toBe(toggle);
		expect(shown(toggle)).toBe(true);

		// Focus that has left the tile takes the controls with it.
		toggle.blur();
		pass(0);
		expect(shown(button('Pause'))).toBe(false);
	});

	it('shows its controls as two pieces, with the tile between them', async () => {
		click('Play Video');
		button('Open Video in viewer')!.focus();
		await tick();
		const toggle = button('Pause')!;
		const time = [...document.querySelectorAll('span')].find(
			(span) => span.textContent?.trim() === '0:00 / 0:10'
		)!;
		// Neither holds the other, and only the button's piece takes the pointer: a click between
		// them, or on the time, is the tile's.
		const controls = time.parentElement!;
		expect([...controls.children]).toEqual([toggle.closest('.pointer-events-auto'), time]);
		expect(controls.classList.contains('pointer-events-none')).toBe(true);
	});

	it('shows no time without one to tell', async () => {
		await show({ url: '/clip.mp4' });
		click('Play Video');
		button('Open Video in viewer')!.focus();
		await tick();
		const piece = button('Pause')!.closest('.pointer-events-auto')!;
		expect(piece.parentElement!.children).toHaveLength(1);
	});
});

/**
 * Whether a control is there to use: not gone, and not on its way out (what fades out is made
 * inert meanwhile; jsdom keeps that as a property, with no attribute to select by).
 */
function shown(control: HTMLElement | undefined) {
	for (let node = control ?? null; node; node = node.parentElement) if (node.inert) return false;
	return !!control;
}

/** What the page shows, as text. */
const text = () => document.body.textContent?.replace(/\s+/g, ' ').trim();
/** Whether the browser says it plays HLS by itself. */
const native = (plays: boolean) =>
	vi.spyOn(HTMLMediaElement.prototype, 'canPlayType').mockReturnValue(plays ? 'maybe' : '');

describe('a stream', () => {
	const STREAM = '/api/v1/media/x/28_1';
	const POST = 'https://x.com/i/broadcasts/1';

	it('loads nothing before it is played, poster or not', async () => {
		native(true);
		await show({ url: STREAM, stream: true });
		expect(video().preload).toBe('none');
		await show({ url: '/clip.mp4' });
		expect(video().preload).toBe('metadata');
	});

	it('says "Live" in place of a length, then how many watch', async () => {
		native(true);
		await show({ url: STREAM, stream: true, live: true, views: 31172 }, { postUrl: POST });
		expect(text()).toBe('Live 31.2K watching');
		// It plays here, and then opens in the viewer.
		click('Play Video');
		expect(playing.has(video())).toBe(true);
		click('Open Video in viewer');
		expect(onexpand).toHaveBeenCalledOnce();

		await show({ url: STREAM, stream: true, duration: 8387, views: 38627 });
		expect(text()).toBe('2:19:47 38.6K views');
		// Once it has played, what is left of it, and no count.
		click('Play Video');
		video().pause();
		flushSync();
		expect(text()).toBe('2:19:47');
	});

	it('shows a count alone when that is all it knows', async () => {
		native(true);
		await show({ url: STREAM, stream: true, views: 5 });
		expect(text()).toBe('5 views');
	});

	it('opens its post where the browser plays no stream by itself', async () => {
		native(false);
		const open = vi.spyOn(window, 'open').mockReturnValue(null);
		await show({ url: STREAM, stream: true, live: true }, { postUrl: POST });
		click('Open Video in a new tab');
		expect(open).toHaveBeenCalledWith(POST, '_blank', 'noopener,noreferrer');
		expect(playing.size).toBe(0);
		expect(onexpand).not.toHaveBeenCalled();

		// Without a post to open, it is tried here. A file plays anywhere.
		await show({ url: STREAM, stream: true });
		expect(button('Play Video')).toBeDefined();
		await show({ url: '/clip.mp4' }, { postUrl: POST });
		expect(button('Play Video')).toBeDefined();
		expect(open).toHaveBeenCalledOnce();
	});

	it('opens its post once it has failed to play', async () => {
		native(true);
		const open = vi.spyOn(window, 'open').mockReturnValue(null);
		await show({ url: STREAM, stream: true }, { postUrl: POST });
		click('Play Video');
		video().dispatchEvent(new Event('error'));
		flushSync();
		click('Open Video in a new tab');
		expect(open).toHaveBeenCalledWith(POST, '_blank', 'noopener,noreferrer');

		// A file that fails has nowhere else to play.
		await show({ url: '/clip.mp4' }, { postUrl: POST });
		click('Play Video');
		video().dispatchEvent(new Event('error'));
		flushSync();
		expect(button('Open Video in viewer')?.disabled).toBe(true);
	});
});

/** Gives the mini player's video, which no component mounts here, its `<video>`. */
function mountMini() {
	const element = document.createElement('video');
	const detach = $effect.root(() => miniPlayer.player!.attach(element));
	flushSync();
	return { element, detach };
}

describe('sound alone', () => {
	const POST = 'https://example.com/posts/1';
	const talk = { url: '/talk.mp4', audio: true, duration: 3725, views: 1200 };

	afterEach(() => miniPlayer.close());

	it('plays in the mini player, never in its row nor in the viewer', async () => {
		await show(talk, { label: 'Audio', postUrl: POST });
		// No picture to show, and nothing here to play it.
		expect(document.querySelector('video')).toBeNull();
		expect(text()).toBe('1:02:05 1.2K listeners');
		click('Play Audio');
		expect(miniPlayer.open).toBe(true);
		expect(miniPlayer.item).toEqual({ type: 'video', ...talk });
		expect(miniPlayer.postUrl).toBe(POST);

		// The row shows the mini player's state, and its click plays and pauses that.
		const { element, detach } = mountMini();
		expect(playing.has(element)).toBe(true);
		expect(text()).toBe('0:00 / 1:02:05 1.2K listeners');
		const held = miniPlayer.player;
		click('Pause Audio');
		expect(playing.has(element)).toBe(false);
		click('Play Audio');
		expect(playing.has(element)).toBe(true);
		expect(miniPlayer.player).toBe(held);
		expect(onexpand).not.toHaveBeenCalled();
		expect(button('Open Audio in viewer')).toBeUndefined();

		// Closed, the row is as it was, and plays it anew.
		detach();
		miniPlayer.close();
		flushSync();
		expect(text()).toBe('1:02:05 1.2K listeners');
		expect(button('Play Audio')).toBeDefined();
	});

	it('goes on playing whatever becomes of its row', async () => {
		await show(talk, { label: 'Audio', postUrl: POST });
		click('Play Audio');
		const { element, detach } = mountMini();
		// Left paused elsewhere for long, a video stops; scrolled away, its row unmounts.
		pass(10 * MINUTE);
		await unmount(app!);
		app = undefined;
		expect(miniPlayer.open).toBe(true);
		expect(playing.has(element)).toBe(true);
		detach();
	});

	it('leaves the same file in another post alone', async () => {
		miniPlayer.show([{ type: 'video', ...talk }], 0, { postUrl: 'https://example.com/posts/2' });
		const { detach } = mountMini();
		await show(talk, { label: 'Audio', postUrl: POST });
		expect(text()).toBe('1:02:05 1.2K listeners');
		expect(button('Play Audio')).toBeDefined();
		detach();
	});

	it('says "Live" while it is', async () => {
		vi.spyOn(HTMLMediaElement.prototype, 'canPlayType').mockReturnValue('maybe');
		await show(
			{ url: '/api/v1/media/x/28_2', audio: true, stream: true, live: true, views: 12 },
			{
				label: 'Audio'
			}
		);
		expect(text()).toBe('Live 12 listening');
		click('Play Audio');
		const { detach } = mountMini();
		expect(text()).toBe('Live 12 listening');
		detach();
	});
});
