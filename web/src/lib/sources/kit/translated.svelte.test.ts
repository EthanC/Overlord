import { describe, expect, it } from 'vitest';

import { MAX_SWITCHED, ShownTranslations } from './translated.svelte.ts';

describe('ShownTranslations', () => {
	it('shows every post its translation, unless posts are not translated', () => {
		expect(new ShownTranslations().shows(1)).toBe(true);
		expect(new ShownTranslations(() => true).shows(1)).toBe(true);
		expect(new ShownTranslations(() => false).shows(1)).toBe(false);
	});

	it('switches one post to its other text, and back', () => {
		const shown = new ShownTranslations();
		shown.toggle(1);
		expect(shown.shows(1)).toBe(false);
		// Another post is left as it was.
		expect(shown.shows(2)).toBe(true);
		shown.toggle(1);
		expect(shown.shows(1)).toBe(true);
	});

	it('offers no choice where posts are not translated', () => {
		const shown = new ShownTranslations(() => false);
		expect(shown.offered).toBe(false);
		shown.toggle('a');
		expect(shown.shows('a')).toBe(false);
		expect(new ShownTranslations().of('a').offered).toBe(true);
	});

	it('forgets what was switched once posts are not translated', () => {
		let on = true;
		const shown = new ShownTranslations(() => on);
		shown.toggle(1);
		// Settling while they are keeps it switched.
		shown.settle();
		expect(shown.shows(1)).toBe(false);

		on = false;
		shown.settle();
		expect(shown.shows(1)).toBe(false);
		expect(shown.shows(2)).toBe(false);
		on = true;
		expect(shown.shows(1)).toBe(true);
	});

	it('gives one post its own switch', () => {
		const shown = new ShownTranslations();
		const post = shown.of(7);
		expect(post.shown).toBe(true);
		post.toggle();
		expect(post.shown).toBe(false);
		expect(shown.shows(7)).toBe(false);
		expect(shown.of(8).shown).toBe(true);
	});

	it('keeps a widget apart from another showing the same post', () => {
		const [here, there] = [new ShownTranslations(), new ShownTranslations()];
		here.toggle(1);
		expect(here.shows(1)).toBe(false);
		expect(there.shows(1)).toBe(true);
	});

	it('forgets the oldest switch past its limit', () => {
		const shown = new ShownTranslations();
		for (let item = 0; item <= MAX_SWITCHED; item++) shown.toggle(item);
		expect(shown.shows(0)).toBe(true);
		expect(shown.shows(1)).toBe(false);
		expect(shown.shows(MAX_SWITCHED)).toBe(false);
	});
});
