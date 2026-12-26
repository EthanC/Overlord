import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { ApiError } from '#lib/api/client.ts';
import type { FeedProfile } from '#lib/api/types.ts';
import {
	Answers,
	FRESH_MS,
	MAX_KEPT,
	MAX_WAIT_MS,
	RETRY_MS,
	troubleLine
} from './answers.svelte.ts';
import { feedProfile } from './profile';

const ADA = '/profiles/demo/adabyte';
const profile = (name: string) => ({ user: { name, handle: 'adabyte' } }) as FeedProfile;
const limited = (ms?: number) => new ApiError(503, 'unavailable', 'Limited', ms);

/** A fetcher that answers with whatever `answer` holds, and counts the asking. */
function fetcher(answer: unknown) {
	const asked: string[] = [];
	const server = {
		answer,
		asked,
		fetch: async (path: string): Promise<FeedProfile> => {
			asked.push(path);
			if (server.answer instanceof Error) throw server.answer;
			return server.answer as FeedProfile;
		}
	};
	return server;
}

beforeEach(() => vi.useFakeTimers({ now: 0 }));
afterEach(() => vi.useRealTimers());

/** Lets the requests under way answer. */
const settle = () => vi.advanceTimersByTimeAsync(0);

/** Answers read as profiles are: any other kind's are kept alike. */
const answers = ({ fetch }: ReturnType<typeof fetcher>) => new Answers(fetch, feedProfile);

describe('Answers', () => {
	it('asks once for an account until its answer has grown old', async () => {
		const server = fetcher(profile('Ada Byte'));
		const profiles = answers(server);
		const known = profiles.look(ADA);
		expect(known.pending).toBe(true);
		// While the first request is under way, too.
		expect(profiles.look(ADA)).toBe(known);
		await settle();
		expect(known.pending).toBe(false);
		expect(known.value?.user.name).toBe('Ada Byte');
		profiles.look(ADA);
		expect(server.asked).toEqual([ADA]);

		server.answer = profile('Ada B.');
		vi.setSystemTime(FRESH_MS);
		// The older answer shows while the new one is awaited.
		expect(profiles.look(ADA).value?.user.name).toBe('Ada Byte');
		expect(known.pending).toBe(false);
		await settle();
		expect(known.value?.user.name).toBe('Ada B.');
		expect(server.asked).toHaveLength(2);
	});

	it('says an account is unavailable, whatever was known of it', async () => {
		const server = fetcher(profile('Ada Byte'));
		const profiles = answers(server);
		const known = profiles.look(ADA);
		await settle();
		server.answer = new ApiError(404, 'not_found', 'Profile not found');
		vi.setSystemTime(FRESH_MS);
		profiles.look(ADA);
		await settle();
		expect(known.value).toBeUndefined();
		expect(known.trouble).toEqual({ kind: 'unavailable' });
		// An answer like another: not asked again at once.
		profiles.look(ADA);
		expect(server.asked).toHaveLength(2);
	});

	it('waits as long as a rate limit lasts, and says when it ends', async () => {
		const server = fetcher(limited(60_000));
		const profiles = answers(server);
		const known = profiles.look(ADA);
		await settle();
		expect(known.trouble).toEqual({ kind: 'limited', until: 60_000 });
		vi.setSystemTime(59_999);
		profiles.look(ADA);
		expect(server.asked).toHaveLength(1);

		server.answer = profile('Ada Byte');
		vi.setSystemTime(60_000);
		expect(profiles.look(ADA).pending).toBe(true);
		await settle();
		expect(known.value?.user.name).toBe('Ada Byte');
		expect(known.trouble).toBeUndefined();
	});

	it('puts a request off for no longer than a quarter of an hour', async () => {
		const server = fetcher(limited(MAX_WAIT_MS * 10));
		const profiles = answers(server);
		profiles.look(ADA);
		await settle();
		vi.setSystemTime(MAX_WAIT_MS);
		profiles.look(ADA);
		expect(server.asked).toHaveLength(2);
	});

	it('tries again soon after a request that failed', async () => {
		for (const error of [new ApiError(0, 'network', 'Offline'), new Error('odd'), limited()]) {
			vi.setSystemTime(0);
			const server = fetcher(error);
			const profiles = answers(server);
			const known = profiles.look(ADA);
			await settle();
			expect(known.trouble).toEqual({ kind: 'failed' });
			vi.setSystemTime(RETRY_MS - 1);
			profiles.look(ADA);
			expect(server.asked).toHaveLength(1);
			vi.setSystemTime(RETRY_MS);
			profiles.look(ADA);
			expect(server.asked).toHaveLength(2);
			await settle();
		}
	});

	it('keeps showing an older answer when asking again fails', async () => {
		const server = fetcher(profile('Ada Byte'));
		const profiles = answers(server);
		const known = profiles.look(ADA);
		await settle();
		server.answer = limited(60_000);
		vi.setSystemTime(FRESH_MS);
		profiles.look(ADA);
		await settle();
		expect(known.value?.user.name).toBe('Ada Byte');
		expect(known.trouble).toBeUndefined();
	});

	it('takes an answer that names nobody for a failure', async () => {
		const known = answers(fetcher({})).look(ADA);
		await settle();
		expect(known.trouble).toEqual({ kind: 'failed' });
	});

	it('forgets the account looked at longest ago', async () => {
		const server = fetcher(profile('Ada Byte'));
		const profiles = answers(server);
		const first = profiles.look('/profiles/demo/a0');
		const second = profiles.look('/profiles/demo/a1');
		for (let n = 2; n < MAX_KEPT; n++) profiles.look(`/profiles/demo/a${n}`);
		await settle();
		expect(profiles.look('/profiles/demo/a0')).toBe(first);
		profiles.look('/profiles/demo/more');
		expect(profiles.look('/profiles/demo/a0')).toBe(first);
		expect(profiles.look('/profiles/demo/a1')).not.toBe(second);
	});

	it('says why there is none in the words of what is missing', () => {
		const words = { unavailable: 'Post unavailable.', failed: 'Failed.' };
		expect(troubleLine({ kind: 'unavailable' }, words)).toBe('Post unavailable.');
		expect(troubleLine({ kind: 'failed' }, words)).toBe('Failed.');
		expect(troubleLine({ kind: 'limited', until: 60_000 }, words)).toMatch(
			/^Encountered a rate-limit\. Expected to reset at .+\.$/
		);
	});
});
