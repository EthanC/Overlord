import { flushSync, mount, unmount } from 'svelte';
import { afterEach, describe, expect, it } from 'vitest';

import type { ShownSpan } from './rich-text';
import RichSpans from './RichSpans.svelte';

let app: Record<string, unknown> | undefined;

function show(spans: ShownSpan[]) {
	app = mount(RichSpans, { target: document.body, props: { spans } });
	flushSync();
}

afterEach(async () => {
	if (app) await unmount(app);
	app = undefined;
	document.body.innerHTML = '';
});

const link = 'https://example.com/hashtag';
const picture = () => document.querySelector('img');

describe('RichSpans', () => {
	it('shows the picture of a hashtag inside its link, held to its last character', () => {
		show([
			{ text: 'Go ' },
			{ text: '#GoVols', link, icon: { url: 'https://example.com/1.png' } },
			{ text: ' go' }
		]);
		expect(document.body.textContent).toBe('Go #GoVols go');
		expect(picture()?.closest('a')?.textContent).toBe('#GoVols');
		expect(picture()?.alt).toBe('');
		expect(picture()?.parentElement?.textContent).toBe('s');
		expect(picture()?.parentElement?.className).toContain('whitespace-nowrap');
	});

	it('keeps the text whole when it is marked', () => {
		const icon = { url: 'https://example.com/2.png' };
		show([{ text: '#Vols', link, icon, match: true }]);
		expect([...document.querySelectorAll('mark')].map((mark) => mark.textContent)).toEqual([
			'#Vol',
			's'
		]);
		expect(document.body.textContent).toBe('#Vols');
	});

	it('shows it until its end', () => {
		const url = 'https://example.com/3.png';
		show([{ text: '#Now', link, icon: { url, until: Date.now() + 60_000 } }]);
		expect(picture()).not.toBeNull();
	});

	it('shows none past its end', () => {
		const url = 'https://example.com/4.png';
		show([{ text: '#Then', link, icon: { url, until: Date.now() - 1 } }]);
		expect(picture()).toBeNull();
		expect(document.body.textContent).toBe('#Then');
	});

	it('shows none that failed to load', () => {
		show([{ text: '#Gone', link, icon: { url: 'https://example.com/5.png' } }]);
		picture()?.dispatchEvent(new Event('error'));
		flushSync();
		expect(picture()).toBeNull();
		expect(document.body.textContent).toBe('#Gone');
	});
});
