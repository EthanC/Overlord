import { flushSync, mount, tick, unmount, type ComponentProps, type Snippet } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import * as Tooltip from '#lib/components/ui/tooltip/index.ts';
import Gallery from './Gallery.svelte';
import { mediaViewer } from './viewer.svelte.ts';

let app: Record<string, unknown> | undefined;

/** Shows a gallery of `media`, inside the tooltip provider the layout gives it. */
function show(media: ComponentProps<typeof Gallery>['media']) {
	const children = ((anchor: never) => void Gallery(anchor, { media })) as unknown as Snippet;
	app = mount(Tooltip.Provider, { target: document.body, props: { children } });
	flushSync();
}

const button = (name: string) =>
	[...document.querySelectorAll('button')].find((b) => b.getAttribute('aria-label') === name);
const names = () =>
	[...document.querySelectorAll('button')].map((b) => b.getAttribute('aria-label'));

function click(name: string) {
	button(name)!.click();
	flushSync();
}

const image = (name: string, explicit = true) => ({
	type: 'image' as const,
	url: `https://example.com/${name}.jpg`,
	...(explicit ? { explicit } : {})
});

beforeEach(() => {
	class Observer {
		observe() {}
		unobserve() {}
		disconnect() {}
	}
	vi.stubGlobal('IntersectionObserver', Observer);
	vi.stubGlobal('ResizeObserver', Observer);
	vi.spyOn(HTMLMediaElement.prototype, 'pause').mockImplementation(() => {});
});

afterEach(async () => {
	if (app) await unmount(app);
	app = undefined;
	document.body.innerHTML = '';
	mediaViewer.close();
	vi.restoreAllMocks();
	vi.unstubAllGlobals();
});

describe('explicit media', () => {
	it('has a button that hides a revealed picture again', () => {
		show([image('a'), image('b'), image('c', false)]);
		const hidden = ['Reveal explicit image 1 of 3', 'Reveal explicit image 2 of 3', 'Image 3 of 3'];
		expect(names()).toEqual(hidden);

		click('Reveal explicit image 1 of 3');
		expect(names()).toEqual([
			'Image 1 of 3',
			'Hide explicit image 1 of 3',
			'Reveal explicit image 2 of 3',
			'Image 3 of 3'
		]);

		click('Hide explicit image 1 of 3');
		expect(names()).toEqual(hidden);
		expect(document.querySelectorAll('img.explicit-veil')).toHaveLength(2);
		expect(mediaViewer.open).toBe(false);
	});

	it('does the same for a video', () => {
		show([{ type: 'video', url: '/clip.mp4', poster: '/clip.webp', explicit: true }]);
		expect(names()).toEqual(['Reveal explicit video']);
		click('Reveal explicit video');
		expect(names()).toEqual(['Play Video', 'Hide explicit video']);
		click('Hide explicit video');
		expect(names()).toEqual(['Reveal explicit video']);
		expect(document.querySelector('video')!.classList.contains('explicit-veil')).toBe(true);
	});

	it.each([
		{ by: 'the keyboard', visible: true },
		{ by: 'a click', visible: false }
	])('leaves the focus of $by where it belongs', async ({ visible }) => {
		show([image('a')]);
		click('Reveal explicit image');
		// Focused first, a button is rendered anew by its tooltip, which focuses it again.
		button('Hide explicit image')!.focus();
		await tick();
		const hide = button('Hide explicit image')!;
		expect(document.activeElement).toBe(hide);
		const matches = hide.matches.bind(hide);
		vi.spyOn(hide, 'matches').mockImplementation((selector: string) =>
			selector === ':focus-visible' ? visible : matches(selector)
		);
		hide.click();
		await tick();
		await tick();
		expect(names()).toEqual(['Reveal explicit image']);
		expect(document.activeElement).toBe(visible ? button('Reveal explicit image') : document.body);
	});
});
