import { flushSync, mount, unmount, type Snippet } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import * as Tooltip from '#lib/components/ui/tooltip/index.ts';
import { VideoPlayer } from './video.svelte.ts';
import VideoControls from './VideoControls.svelte';

let app: Record<string, unknown> | undefined;

/** Shows the controls of a player made with `options`, which drives no `<video>`. */
function show(options: ConstructorParameters<typeof VideoPlayer>[0]) {
	const player = new VideoPlayer(options);
	// The buttons' tooltips need their provider, as the layout gives it. A snippet, like a component,
	// is a function of the node it renders before.
	const children = ((anchor: never) =>
		void VideoControls(anchor, { player })) as unknown as Snippet;
	app = mount(Tooltip.Provider, { target: document.body, props: { children } });
	flushSync();
	return player;
}

const button = (name: string) =>
	[...document.querySelectorAll('button')].find((b) => b.getAttribute('aria-label') === name);

function click(name: string) {
	button(name)!.click();
	flushSync();
}

beforeEach(() => {
	class Observer {
		observe() {}
		unobserve() {}
		disconnect() {}
	}
	vi.stubGlobal('ResizeObserver', Observer);
});

afterEach(async () => {
	if (app) await unmount(app);
	app = undefined;
	document.body.innerHTML = '';
	vi.unstubAllGlobals();
});

describe('VideoControls', () => {
	it('skips 15 seconds a press, within the video', () => {
		const player = show({ duration: 40 });
		click('Skip forward 15 seconds');
		expect(player.currentTime).toBe(15);
		click('Skip forward 15 seconds');
		expect(player.currentTime).toBe(30);
		click('Skip forward 15 seconds');
		expect(player.currentTime).toBe(40);
		click('Skip back 15 seconds');
		expect(player.currentTime).toBe(25);
		click('Skip back 15 seconds');
		click('Skip back 15 seconds');
		expect(player.currentTime).toBe(0);
	});

	it('waits for the length before it skips', () => {
		show({});
		expect(button('Skip back 15 seconds')!.disabled).toBe(true);
		expect(button('Skip forward 15 seconds')!.disabled).toBe(true);
	});

	it('has nowhere to skip to in a live video', () => {
		show({ live: true });
		expect(button('Play')).toBeDefined();
		expect(button('Skip back 15 seconds')).toBeUndefined();
		expect(button('Skip forward 15 seconds')).toBeUndefined();
	});
});
