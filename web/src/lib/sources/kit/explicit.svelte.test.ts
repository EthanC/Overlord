import { flushSync } from 'svelte';
import { describe, expect, it } from 'vitest';

import type { FeedMedia } from '#lib/api/types.ts';
import { concealed, hideable, MAX_REVEALED, RevealedMedia, veilRadius } from './explicit.svelte.ts';

const image = (name: string, explicit = true): FeedMedia => ({
	type: 'image',
	url: `https://example.com/${name}.jpg`,
	...(explicit ? { explicit } : {})
});

describe('concealed', () => {
	it('hides explicit media until it is revealed', () => {
		const revealed = new RevealedMedia();
		const item = image('a');
		expect(concealed(item, true, revealed)).toBe(true);
		revealed.reveal(item.url);
		expect(concealed(item, true, revealed)).toBe(false);
	});

	it('hides again what was revealed, where it was hidden', () => {
		const widget = new RevealedMedia();
		const [here, there] = [widget.of(1), widget.of(2)];
		const [item, other] = [image('a'), image('b')];
		here.reveal(item.url);
		here.reveal(other.url);
		there.reveal(item.url);
		here.hide(item.url);
		expect(concealed(item, true, here)).toBe(true);
		expect(concealed(other, true, here)).toBe(false);
		expect(concealed(item, true, there)).toBe(false);
		// Hidden already, or never revealed: nothing changes. It can be revealed once more.
		here.hide(item.url);
		here.reveal(item.url);
		expect(concealed(item, true, here)).toBe(false);
	});

	it('hides each item on its own', () => {
		const revealed = new RevealedMedia();
		const [first, second] = [image('a'), image('b')];
		revealed.reveal(first.url);
		expect(concealed(first, true, revealed)).toBe(false);
		expect(concealed(second, true, revealed)).toBe(true);
	});

	it('keeps what one widget revealed hidden in another showing the same media', () => {
		const [here, there] = [new RevealedMedia(), new RevealedMedia()];
		const item = image('a');
		here.reveal(item.url);
		expect(concealed(item, true, here)).toBe(false);
		expect(concealed(item, true, there)).toBe(true);
	});

	it('hides nothing that is not explicit', () => {
		const revealed = new RevealedMedia();
		expect(concealed(image('a', false), true, revealed)).toBe(false);
		expect(concealed({ type: 'video', url: '/a.mp4' }, true, revealed)).toBe(false);
		expect(concealed({ type: 'video', url: '/a.mp4', explicit: true }, true, revealed)).toBe(true);
	});

	it('hides nothing while the dashboard blurs none', () => {
		const revealed = new RevealedMedia();
		const item = image('a');
		expect(concealed(item, false, revealed)).toBe(false);
		// Blurring again hides what nobody revealed.
		expect(concealed(item, true, revealed)).toBe(true);
	});

	it('never hides sound alone: there is no picture to blur', () => {
		const room: FeedMedia = { type: 'video', url: '/a.mp4', audio: true, explicit: true };
		expect(concealed(room, true, new RevealedMedia())).toBe(false);
	});
});

describe('RevealedMedia', () => {
	it('holds what was revealed, and nothing when made anew, as a page load makes it', () => {
		const revealed = new RevealedMedia();
		revealed.reveal('/a.jpg');
		revealed.reveal('/a.jpg');
		expect(revealed.has('/a.jpg')).toBe(true);
		expect(revealed.has('/b.jpg')).toBe(false);
		expect(new RevealedMedia().has('/a.jpg')).toBe(false);
	});

	it('reveals in one item alone what another item shows too', () => {
		const widget = new RevealedMedia();
		const [first, second] = [widget.of(1), widget.of(2)];
		first.reveal('/a.jpg');
		expect(first.has('/a.jpg')).toBe(true);
		expect(second.has('/a.jpg')).toBe(false);
		expect(widget.has('/a.jpg')).toBe(false);
		// The same item, asked for again (its row rendered anew), still has it.
		expect(widget.of(1).has('/a.jpg')).toBe(true);
		// Another widget's item of the same id has not.
		expect(new RevealedMedia().of(1).has('/a.jpg')).toBe(false);
		// An id never runs into a URL.
		widget.of(1).reveal('2/b.jpg');
		expect(widget.of(12).has('/b.jpg')).toBe(false);
	});

	it(`remembers at most ${MAX_REVEALED}, forgetting the oldest`, () => {
		const revealed = new RevealedMedia();
		for (let i = 0; i <= MAX_REVEALED; i++) revealed.reveal(`/${i}.jpg`);
		expect(revealed.has('/0.jpg')).toBe(false);
		expect(revealed.has('/1.jpg')).toBe(true);
		expect(revealed.has(`/${MAX_REVEALED}.jpg`)).toBe(true);
	});

	it('is read reactively: revealing shows the item where it is drawn', () => {
		const revealed = new RevealedMedia();
		const item = image('a');
		let seen: boolean | undefined;
		const stop = $effect.root(() => {
			$effect(() => {
				seen = concealed(item, true, revealed);
			});
		});
		flushSync();
		expect(seen).toBe(true);
		revealed.reveal(item.url);
		flushSync();
		expect(seen).toBe(false);
		stop();
	});
});

describe('veilRadius', () => {
	it('is a share of the shorter side, the same as a tile gets in CSS', () => {
		expect(veilRadius({ width: 1600, height: 900 })).toBe(72);
		expect(veilRadius({ width: 400, height: 1200 })).toBe(32);
		expect(veilRadius({ width: 4, height: 4 })).toBe(1);
	});
});

describe('hideable', () => {
	it('is what shows only because it was revealed', () => {
		const revealed = new RevealedMedia();
		const item = image('a');
		expect(hideable(item, true, revealed)).toBe(false);
		revealed.reveal(item.url);
		expect(hideable(item, true, revealed)).toBe(true);
		// The dashboard blurs none: hiding it would change nothing.
		expect(hideable(item, false, revealed)).toBe(false);
	});

	it('is nothing that is never blurred', () => {
		const revealed = new RevealedMedia();
		const room: FeedMedia = { type: 'video', url: '/a.mp4', audio: true, explicit: true };
		const plain = image('b', false);
		revealed.reveal(room.url);
		revealed.reveal(plain.url);
		expect(hideable(room, true, revealed)).toBe(false);
		expect(hideable(plain, true, revealed)).toBe(false);
	});
});
