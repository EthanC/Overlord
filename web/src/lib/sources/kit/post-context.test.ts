import { describe, expect, it } from 'vitest';

import {
	contextOthers,
	contextTarget,
	feedReply,
	feedRepost,
	hueFor,
	postContexts,
	type ShownPostContext
} from './post-context';

describe('feedReply', () => {
	it('reads a full reply', () => {
		expect(
			feedReply({
				to: [
					{
						name: 'Ada Byte',
						handle: 'adabyte',
						avatar: 'https://example.com/ada.png',
						avatar_hue: 40
					}
				],
				url: 'https://example.com/posts/1'
			})
		).toEqual({
			kind: 'reply',
			people: [
				{ name: 'Ada Byte', handle: 'adabyte', avatar: 'https://example.com/ada.png', hue: 40 }
			],
			url: 'https://example.com/posts/1'
		});
	});

	it('derives a stable hue and falls back between name and handle', () => {
		const reply = feedReply({ to: [{ name: ' Ada ' }, { handle: '@grace' }] });
		expect(reply?.people).toEqual([
			{ name: 'Ada', hue: hueFor('Ada') },
			{ name: 'grace', nameless: true, handle: 'grace', hue: hueFor('grace') }
		]);
		expect(hueFor('grace')).toBe(hueFor('grace'));
		expect(hueFor('grace')).toBeGreaterThanOrEqual(0);
		expect(hueFor('grace')).toBeLessThan(360);
		expect(feedReply({ to: [{ name: 'A', avatar_hue: 400 }] })?.people[0].hue).toBe(40);
	});

	it('skips people without a name or handle', () => {
		expect(feedReply({ to: [{}, { name: ' ' }, 'ada', { name: 'Ada' }] })?.people).toEqual([
			{ name: 'Ada', hue: hueFor('Ada') }
		]);
	});

	it('drops unsafe links and avatars', () => {
		const reply = feedReply({
			to: [{ name: 'Ada', avatar: 'javascript:alert(1)' }],
			url: 'javascript:alert(1)'
		});
		expect(reply).toEqual({ kind: 'reply', people: [{ name: 'Ada', hue: hueFor('Ada') }] });
		expect(feedReply({ to: [{ name: 'Ada' }], url: '/posts/1' })?.url).toBeUndefined();
		expect(feedReply({ to: [{ name: 'Ada', avatar: '/a.png' }] })?.people[0].avatar).toBe('/a.png');
	});

	it('reads badges and leaves them out when none can be shown', () => {
		const people = feedReply({
			to: [
				{ name: 'Ada', badges: [{ label: 'Verified', icon: 'check', tone: 'info' }] },
				{ name: 'Grace', badges: [{ label: ' ' }] }
			]
		})?.people;
		expect(people?.[0].badges).toEqual([{ label: 'Verified', icon: 'check', tone: 'info' }]);
		expect(people?.[1]).toEqual({ name: 'Grace', hue: hueFor('Grace') });
	});

	it('keeps an http(s) profile link and drops others', () => {
		const people = feedReply({
			to: [
				{ name: 'Ada', url: ' https://example.com/@ada ' },
				{ name: 'Grace', url: 'javascript:alert(1)' },
				{ name: 'Linus', url: '/@linus' }
			]
		})?.people;
		expect(people?.map((user) => user.url)).toEqual([
			'https://example.com/@ada',
			undefined,
			undefined
		]);
	});

	it('is no reply without anyone', () => {
		for (const value of [undefined, null, 'x', [], {}, { to: [] }, { to: {} }, { to: [{}] }])
			expect(feedReply(value as never)).toBeUndefined();
	});
});

describe('feedRepost', () => {
	it('reads the people from `by`', () => {
		expect(
			feedRepost({ by: [{ name: 'Grace', handle: 'grace' }], url: 'https://example.com/g' })
		).toEqual({
			kind: 'repost',
			people: [{ name: 'Grace', handle: 'grace', hue: hueFor('grace') }],
			url: 'https://example.com/g'
		});
		expect(feedRepost({ to: [{ name: 'Grace' }] } as never)).toBeUndefined();
	});
});

describe('postContexts', () => {
	it('reads the repost, then the reply, of an object payload', () => {
		const lines = postContexts({
			body: 'Hi',
			reply: { to: [{ name: 'Ada' }] },
			repost: { by: [{ name: 'Grace' }] }
		});
		expect(lines.map((line) => line.kind)).toEqual(['repost', 'reply']);
		expect(postContexts({ body: 'Hi', reply: { to: [{ name: 'Ada' }] } })).toHaveLength(1);
		expect(postContexts({ body: 'Hi', repost: { by: [] } })).toEqual([]);
		expect(postContexts(['reply'])).toEqual([]);
		expect(postContexts(undefined)).toEqual([]);
	});
});

/** A reply to `count` people, the second without a handle and the third without a name. */
const reply = (count: number): ShownPostContext =>
	feedReply({
		to: Array.from({ length: count }, (_, i) =>
			i === 1
				? { name: 'No Handle' }
				: i === 2
					? { name: '', handle: 'noname' }
					: { name: `User ${i}`, handle: `user${i}` }
		)
	})!;

describe('wording', () => {
	it('names a person by name, else by handle', () => {
		expect(contextTarget(reply(1).people[0])).toBe('User 0');
		expect(contextTarget(reply(2).people[1]!)).toBe('No Handle');
		expect(contextTarget(reply(3).people[2]!)).toBe('@noname');
	});

	it('names a person by a name that is their handle too', () => {
		const people = feedReply({ to: [{ name: 'GTANet', handle: 'GTANet' }] })!.people;
		expect(contextTarget(people[0])).toBe('GTANet');
	});

	it('counts the others', () => {
		expect(contextOthers(reply(1))).toBe('');
		expect(contextOthers(reply(2))).toBe('and 1 other');
		expect(contextOthers(reply(4))).toBe('and 3 others');
	});
});
