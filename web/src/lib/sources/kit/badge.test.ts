import { describe, expect, it } from 'vitest';

import { feedBadge, feedBadges, MAX_BADGE_LABEL, MAX_BADGES } from './badge';

describe('feedBadge', () => {
	it('reads an icon badge', () => {
		expect(feedBadge({ label: 'Verified', icon: 'check', tone: 'info' })).toEqual({
			label: 'Verified',
			icon: 'check',
			tone: 'info'
		});
	});

	it('reads a tag, defaulting the tone to muted', () => {
		expect(feedBadge({ label: ' Bot ' })).toEqual({ label: 'Bot', tone: 'muted' });
		expect(feedBadge({ label: 'Bot', tone: 'loud' })).toEqual({ label: 'Bot', tone: 'muted' });
	});

	it('shows an unknown icon as a tag', () => {
		expect(feedBadge({ label: 'Staff', icon: 'rocket' } as never)).toEqual({
			label: 'Staff',
			tone: 'muted'
		});
	});

	it('keeps a safe picture beside the icon and drops an unsafe one', () => {
		expect(
			feedBadge({ label: 'Acme', icon: 'building', image: ' https://example.com/acme.png ' })
		).toEqual({
			label: 'Acme',
			icon: 'building',
			image: 'https://example.com/acme.png',
			tone: 'muted'
		});
		expect(feedBadge({ label: 'Acme', image: '/acme.svg' })?.image).toBe('/acme.svg');
		expect(feedBadge({ label: 'Acme', icon: 'building', image: 'javascript:alert(1)' })).toEqual({
			label: 'Acme',
			icon: 'building',
			tone: 'muted'
		});
	});

	it('reads the account it stands for, and no link without one', () => {
		const url = 'https://example.com/@acme';
		expect(feedBadge({ label: 'Acme', handle: ' @acme ', url })).toEqual({
			label: 'Acme',
			tone: 'muted',
			handle: 'acme',
			url
		});
		expect(feedBadge({ label: 'Acme', handle: 'acme', url: 'javascript:alert(1)' })).toEqual({
			label: 'Acme',
			tone: 'muted',
			handle: 'acme'
		});
		expect(feedBadge({ label: 'Acme', handle: ' ', url })).toEqual({
			label: 'Acme',
			tone: 'muted'
		});
	});

	it('cuts a long label short', () => {
		const label = feedBadge({ label: 'x'.repeat(MAX_BADGE_LABEL + 10) })?.label;
		expect(Array.from(label!)).toHaveLength(MAX_BADGE_LABEL);
		expect(label!.endsWith('…')).toBe(true);
	});

	it('is no badge without a label', () => {
		for (const value of [undefined, null, 'Verified', [], {}, { label: ' ' }, { icon: 'check' }])
			expect(feedBadge(value as never)).toBeUndefined();
	});
});

describe('feedBadges', () => {
	it('keeps the order, skips what cannot be shown and repeated labels', () => {
		expect(
			feedBadges([
				{ label: 'Verified', icon: 'check' },
				{},
				'x',
				{ label: 'Bot' },
				{ label: 'Bot' }
			])
		).toEqual([
			{ label: 'Verified', icon: 'check', tone: 'muted' },
			{ label: 'Bot', tone: 'muted' }
		]);
	});

	it(`shows at most ${MAX_BADGES}`, () => {
		const many = Array.from({ length: 10 }, (_, i) => ({ label: `Badge ${i}` }));
		expect(feedBadges(many).map((badge) => badge.label)).toEqual(
			many.slice(0, MAX_BADGES).map((badge) => badge.label)
		);
	});

	it('is empty for anything but a list', () => {
		for (const value of [undefined, null, 'x', {}, { label: 'Bot' }])
			expect(feedBadges(value)).toEqual([]);
	});
});
