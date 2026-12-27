import { describe, expect, it } from 'vitest';

import type { GitHubActivity } from '#lib/api/bindings/GitHubActivity.ts';
import type { FeedItem, JsonValue } from '#lib/api/types.ts';
import { linkTo, shownActivity, starsTogether } from './activity';

const STAR: GitHubActivity = {
	author: {
		name: '',
		handle: 'ada-byte',
		avatar: 'https://avatars.example.com/u/7',
		url: 'https://github.com/ada-byte'
	},
	action: 'starred',
	url: 'https://github.com/engines/loom',
	summary: 'starred engines/loom',
	repository: {
		name: 'engines/loom',
		url: 'https://github.com/engines/loom',
		description: 'Weaves\nthreads.',
		language: { name: 'Rust', color: '#dea584' },
		stars: 1200,
		avatar: 'https://avatars.example.com/u/9',
		organization: true
	}
};

/** An item with `payload`, published `minutes` after the others. */
const item = (payload: unknown, minutes = 0): FeedItem => ({
	id: 1,
	external_id: '1',
	published_at: new Date(Date.UTC(2026, 11, 20) + minutes * 60_000).toISOString(),
	payload: payload as JsonValue
});

/** What a payload's `subject` shows. */
const subject = (given: unknown) => shownActivity({ ...STAR, subject: given }).subject;

describe('shownActivity', () => {
	it('reads a star', () => {
		const shown = shownActivity(STAR);
		expect(shown.author.name).toBe('ada-byte');
		expect(shown.done).toBe('Starred a repository');
		expect(shown.url).toBe('https://github.com/engines/loom');
		expect(shown.subject).toBeUndefined();
		expect(shown.repository).toEqual({
			name: 'engines/loom',
			url: 'https://github.com/engines/loom',
			description: 'Weaves threads.',
			language: { name: 'Rust', color: '#dea584' },
			stars: 1200,
			avatar: 'https://avatars.example.com/u/9',
			organization: true
		});
	});

	it('reads what an issue and a release are', () => {
		expect(subject({ title: ' Threads  tangle ', number: 12 })).toEqual({
			title: 'Threads tangle',
			number: 12
		});
		expect(subject({ title: 'v2' })).toEqual({ title: 'v2' });
		expect(subject({ number: 12 })).toBeUndefined();
	});

	it('drops what is unsafe', () => {
		const repository = {
			name: 'engines/loom',
			url: 'javascript:alert(1)',
			language: { name: 'Rust', color: 'red;background:url(https://example.com)' },
			stars: -1,
			avatar: 'javascript:alert(1)'
		};
		const shown = shownActivity({ ...STAR, url: 'javascript:alert(1)', repository });
		expect(shown.url).toBeUndefined();
		expect(shown.repository).toEqual({
			name: 'engines/loom',
			language: { name: 'Rust' },
			organization: false
		});
	});

	it('takes anything', () => {
		for (const odd of [null, 'text', [], {}, { action: 'toString', repository: { name: ' ' } }]) {
			const shown = shownActivity(odd);
			expect(shown.author.name).toBe('Unknown');
			expect(shown.done).toBe('Was active');
			expect(shown.repository).toBeUndefined();
		}
	});
});

describe('linkTo', () => {
	it('names what the link of each thing done is to', () => {
		const to = (action: unknown) => linkTo(item({ ...STAR, action }));
		for (const action of ['starred', 'created', 'forked']) expect(to(action)).toBe('repository');
		expect(to('released')).toBe('release');
		expect(to('issue_closed')).toBe('issue');
		expect(to('pull_request_merged')).toBe('pull request');
		expect(to('danced')).toBe('repository');
		expect(linkTo(item(null))).toBe('repository');
	});
});

describe('starsTogether', () => {
	it("takes one person's stars, at most a day apart", () => {
		const shouting = { ...STAR, author: { name: '', handle: 'Ada-Byte' } };
		expect(starsTogether(item(STAR, 5), item(shouting))).toBe(true);
		expect(starsTogether(item(STAR, 24 * 60), item(STAR))).toBe(true);
		expect(starsTogether(item(STAR, 24 * 60 + 1), item(STAR))).toBe(false);
	});

	it("refuses another person's, and anything that is no star", () => {
		const grace = { ...STAR, author: { name: '', handle: 'grace' } };
		expect(starsTogether(item(grace), item(STAR))).toBe(false);
		const created = { ...STAR, action: 'created' };
		expect(starsTogether(item(created), item(created))).toBe(false);
		const nobody = { ...STAR, author: { name: 'Ada' } };
		expect(starsTogether(item(nobody), item(nobody))).toBe(false);
		expect(starsTogether(item(null), item(null))).toBe(false);
	});
});
