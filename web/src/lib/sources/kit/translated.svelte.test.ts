import { describe, expect, it } from 'vitest';

import { MAX_SWITCHED, ShownTranslations } from './translated.svelte.ts';

describe('ShownTranslations', () => {
	it('shows every post its translation at first, unless told the other', () => {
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

	it('switches a post to its translation where posts show as written at first', () => {
		const shown = new ShownTranslations(() => false);
		shown.toggle('a');
		expect(shown.shows('a')).toBe(true);
		expect(shown.shows('b')).toBe(false);
		shown.toggle('a');
		expect(shown.shows('a')).toBe(false);
	});

	it('has every post follow the setting again once it changes', () => {
		let first = true;
		const shown = new ShownTranslations(() => first);
		shown.toggle(1);
		expect(shown.shows(1)).toBe(false);

		first = false;
		// Nothing is translated now: neither the post switched to its text, nor any other.
		expect(shown.shows(1)).toBe(false);
		expect(shown.shows(2)).toBe(false);

		// Nor is what was switched before back with the setting it was switched under.
		shown.toggle(2);
		expect(shown.shows(2)).toBe(true);
		first = true;
		expect(shown.shows(1)).toBe(true);
		expect(shown.shows(2)).toBe(true);
		shown.toggle(2);
		expect(shown.shows(1)).toBe(true);
		expect(shown.shows(2)).toBe(false);
	});

	it('does not bring back what was switched under a setting when that setting returns', () => {
		let first = false;
		const shown = new ShownTranslations(() => first);
		shown.toggle(1);
		expect(shown.shows(1)).toBe(true);

		first = true;
		shown.settle();
		first = false;
		shown.settle();
		expect(shown.shows(1)).toBe(false);

		// Settling under the setting a post was switched under keeps it switched.
		shown.toggle(1);
		shown.settle();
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
