import { describe, expect, it } from 'vitest';

import {
	feedPoll,
	formatVotes,
	MAX_POLL_EMOJI,
	MAX_POLL_LABEL,
	MAX_POLL_OPTIONS,
	payloadPoll,
	pollTiming
} from './poll';

describe('feedPoll', () => {
	it('reads a full poll, with shares of the total', () => {
		expect(
			feedPoll({
				options: [
					{ label: ' Tabs ', emoji: '➡️', votes: 30 },
					{ label: 'Spaces', votes: 10 }
				],
				total_votes: 40,
				ends_at: '2026-12-14T12:00:00Z'
			})
		).toEqual({
			options: [
				{ label: 'Tabs', emoji: '➡️', votes: 30, share: 0.75, percent: 75, leading: true },
				{ label: 'Spaces', votes: 10, share: 0.25, percent: 25, leading: false }
			],
			total: 40,
			endsAt: '2026-12-14T12:00:00Z'
		});
	});

	it('takes shares of the voters, which may add up to more than 100%', () => {
		const poll = feedPoll({
			options: [
				{ label: 'A', votes: 8 },
				{ label: 'B', votes: 6 }
			],
			total_votes: 10
		});
		expect(poll?.options.map((option) => option.percent)).toEqual([80, 60]);
	});

	it('takes shares of the votes added up without a usable total', () => {
		const options = [
			{ label: 'A', votes: 1 },
			{ label: 'B', votes: 3 }
		];
		for (const total_votes of [undefined, 0, 2, -5, Number.NaN]) {
			const poll = feedPoll({ options, total_votes } as never);
			expect(poll?.options.map((option) => option.share)).toEqual([0.25, 0.75]);
		}
		expect(feedPoll({ options, total_votes: 2 })?.total).toBe(2);
	});

	it('rounds percentages and leads with every tied option', () => {
		const poll = feedPoll({
			options: [
				{ label: 'A', votes: 1 },
				{ label: 'B', votes: 1 },
				{ label: 'C', votes: 1 }
			]
		});
		expect(poll?.options.map((option) => [option.percent, option.leading])).toEqual([
			[33, true],
			[33, true],
			[33, true]
		]);
	});

	it('leads with nothing and fills no bar without votes', () => {
		expect(
			feedPoll({
				options: [
					{ label: 'A', votes: 0 },
					{ label: 'B', votes: 0 }
				]
			})?.options
		).toEqual([
			{ label: 'A', votes: 0, share: 0, percent: 0, leading: false },
			{ label: 'B', votes: 0, share: 0, percent: 0, leading: false }
		]);
		expect(feedPoll({ options: [{ label: 'A' }, { label: 'B' }] })?.options).toEqual([
			{ label: 'A', leading: false },
			{ label: 'B', leading: false }
		]);
	});

	it('names an option without label or emoji by its place', () => {
		expect(
			feedPoll({ options: [{ emoji: '🚀' }, { label: '  ' }, {}] })?.options.map(
				({ label, emoji }) => ({ label, emoji })
			)
		).toEqual([
			{ label: undefined, emoji: '🚀' },
			{ label: 'Option 2', emoji: undefined },
			{ label: 'Option 3', emoji: undefined }
		]);
	});

	it('cuts labels and emoji short and drops options past the limit', () => {
		const poll = feedPoll({
			options: Array.from({ length: MAX_POLL_OPTIONS + 3 }, () => ({
				label: `a\n${'b'.repeat(MAX_POLL_LABEL)}`,
				emoji: '😀'.repeat(MAX_POLL_EMOJI + 1)
			}))
		});
		expect(poll?.options).toHaveLength(MAX_POLL_OPTIONS);
		const first = poll!.options[0]!;
		expect(Array.from(first.label!)).toHaveLength(MAX_POLL_LABEL);
		expect(first.label!.startsWith('a b')).toBe(true);
		expect(first.label!.endsWith('…')).toBe(true);
		expect(Array.from(first.emoji!)).toHaveLength(MAX_POLL_EMOJI);
	});

	it('ignores invalid counts and end times', () => {
		expect(
			feedPoll({
				options: [
					{ label: 'A', votes: -1 },
					{ label: 'B', votes: '3' },
					{ label: 'C', votes: 2.7 }
				],
				total_votes: 'many',
				ends_at: 'soon'
			} as never)
		).toEqual({
			options: [
				{ label: 'A', leading: false },
				{ label: 'B', leading: false },
				{ label: 'C', votes: 2, share: 1, percent: 100, leading: true }
			]
		});
	});

	it("reads the options' pictures, in order, for the media viewer", () => {
		const poll = feedPoll({
			options: [
				{ label: 'Cover A', image: { url: 'https://example.com/a.jpg', width: 600, height: 400 } },
				{ label: 'Neither' },
				{ emoji: '🚀', image: { url: '/demo/b.gif', alt: ' A rocket ', animated: true } },
				{ image: { url: 'data:image/png;base64,AAAA' } }
			]
		});
		expect(poll?.options.map((option) => option.imageIndex)).toEqual([0, undefined, 1, 2]);
		// A picture without a description is described by its option.
		expect(poll?.images).toEqual([
			{ type: 'image', url: 'https://example.com/a.jpg', width: 600, height: 400, alt: 'Cover A' },
			{ type: 'image', url: '/demo/b.gif', alt: 'A rocket', animated: true },
			{ type: 'image', url: 'data:image/png;base64,AAAA', alt: 'Option 4' }
		]);
	});

	it("never blurs an option's picture: `explicit` is a gallery's", () => {
		const poll = feedPoll({
			options: [{ label: 'A', image: { url: 'https://example.com/a.jpg', explicit: true } }]
		});
		expect(poll?.images).toEqual([{ type: 'image', url: 'https://example.com/a.jpg', alt: 'A' }]);
	});

	it('shows no picture that is unsafe or malformed', () => {
		const poll = feedPoll({
			options: [
				{ label: 'A', image: { url: 'javascript:alert(1)' } },
				{ label: 'B', image: { url: 'data:text/html,<p>hi</p>' } },
				{ label: 'C', image: 'https://example.com/c.jpg' },
				{ label: 'D', image: { src: 'https://example.com/d.jpg' } },
				{ label: 'E', image: null }
			]
		} as never);
		expect(poll?.images).toBeUndefined();
		expect(poll?.options.every((option) => option.imageIndex === undefined)).toBe(true);
	});

	it('takes a picture for an image whatever it says it is', () => {
		const poll = feedPoll({
			options: [{ label: 'A', image: { type: 'video', url: 'https://example.com/a.mp4' } }]
		} as never);
		expect(poll?.images).toEqual([{ type: 'image', url: 'https://example.com/a.mp4', alt: 'A' }]);
	});

	it('is none without options', () => {
		for (const value of [
			undefined,
			null,
			'poll',
			[],
			{},
			{ options: [] },
			{ options: 'A' },
			{ options: ['A', 1, null] }
		]) {
			expect(feedPoll(value as never)).toBeUndefined();
		}
	});
});

describe('payloadPoll', () => {
	it("reads a payload's poll field", () => {
		expect(payloadPoll({ poll: { options: [{ label: 'A' }] } })?.options).toEqual([
			{ label: 'A', leading: false }
		]);
		expect(payloadPoll({ body: 'text' })).toBeUndefined();
		expect(payloadPoll('text')).toBeUndefined();
	});
});

describe('pollTiming', () => {
	const now = Date.parse('2026-12-13T12:00:00Z');

	it('says when voting ends or ended', () => {
		expect(pollTiming('2026-12-13T15:00:00Z', now)).toEqual({
			ended: false,
			text: 'Ends in 3 hours'
		});
		expect(pollTiming('2026-12-11T12:00:00Z', now)).toEqual({
			ended: true,
			text: 'Ended 2 days ago'
		});
	});

	it('rounds the last minute', () => {
		expect(pollTiming('2026-12-13T12:00:30Z', now)).toEqual({
			ended: false,
			text: 'Ends in less than a minute'
		});
		expect(pollTiming('2026-12-13T12:00:00Z', now)).toEqual({ ended: true, text: 'Just ended' });
	});
});

describe('formatVotes', () => {
	it('counts votes', () => {
		expect(formatVotes(1)).toBe('1 vote');
		expect(formatVotes(0)).toBe('0 votes');
		expect(formatVotes(1234)).toBe(`${(1234).toLocaleString()} votes`);
	});
});
