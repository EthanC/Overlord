import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { ApiError } from '#lib/api/client.ts';
import type { FeedProfile } from '#lib/api/types.ts';
import {
	MAX_PROFILES_KEPT,
	PROFILE_FRESH_MS,
	PROFILE_MAX_WAIT_MS,
	PROFILE_RETRY_MS,
	Profiles
} from './profiles.svelte.ts';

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

describe('Profiles', () => {
	it('asks once for an account until its answer has grown old', async () => {
		const server = fetcher(profile('Ada Byte'));
		const profiles = new Profiles(server.fetch);
		const known = profiles.look(ADA);
		expect(known.pending).toBe(true);
		// While the first request is under way, too.
		expect(profiles.look(ADA)).toBe(known);
		await settle();
		expect(known.pending).toBe(false);
		expect(known.profile?.user.name).toBe('Ada Byte');
		profiles.look(ADA);
		expect(server.asked).toEqual([ADA]);

		server.answer = profile('Ada B.');
		vi.setSystemTime(PROFILE_FRESH_MS);
		// The older answer shows while the new one is awaited.
		expect(profiles.look(ADA).profile?.user.name).toBe('Ada Byte');
		expect(known.pending).toBe(false);
		await settle();
		expect(known.profile?.user.name).toBe('Ada B.');
		expect(server.asked).toHaveLength(2);
	});

	it('says an account is unavailable, whatever was known of it', async () => {
		const server = fetcher(profile('Ada Byte'));
		const profiles = new Profiles(server.fetch);
		const known = profiles.look(ADA);
		await settle();
		server.answer = new ApiError(404, 'not_found', 'Profile not found');
		vi.setSystemTime(PROFILE_FRESH_MS);
		profiles.look(ADA);
		await settle();
		expect(known.profile).toBeUndefined();
		expect(known.trouble).toEqual({ kind: 'unavailable' });
		// An answer like another: not asked again at once.
		profiles.look(ADA);
		expect(server.asked).toHaveLength(2);
	});

	it('waits as long as a rate limit lasts, and says when it ends', async () => {
		const server = fetcher(limited(60_000));
		const profiles = new Profiles(server.fetch);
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
		expect(known.profile?.user.name).toBe('Ada Byte');
		expect(known.trouble).toBeUndefined();
	});

	it('puts a request off for no longer than a quarter of an hour', async () => {
		const server = fetcher(limited(PROFILE_MAX_WAIT_MS * 10));
		const profiles = new Profiles(server.fetch);
		profiles.look(ADA);
		await settle();
		vi.setSystemTime(PROFILE_MAX_WAIT_MS);
		profiles.look(ADA);
		expect(server.asked).toHaveLength(2);
	});

	it('tries again soon after a request that failed', async () => {
		for (const error of [new ApiError(0, 'network', 'Offline'), new Error('odd'), limited()]) {
			vi.setSystemTime(0);
			const server = fetcher(error);
			const profiles = new Profiles(server.fetch);
			const known = profiles.look(ADA);
			await settle();
			expect(known.trouble).toEqual({ kind: 'failed' });
			vi.setSystemTime(PROFILE_RETRY_MS - 1);
			profiles.look(ADA);
			expect(server.asked).toHaveLength(1);
			vi.setSystemTime(PROFILE_RETRY_MS);
			profiles.look(ADA);
			expect(server.asked).toHaveLength(2);
			await settle();
		}
	});

	it('keeps showing an older answer when asking again fails', async () => {
		const server = fetcher(profile('Ada Byte'));
		const profiles = new Profiles(server.fetch);
		const known = profiles.look(ADA);
		await settle();
		server.answer = limited(60_000);
		vi.setSystemTime(PROFILE_FRESH_MS);
		profiles.look(ADA);
		await settle();
		expect(known.profile?.user.name).toBe('Ada Byte');
		expect(known.trouble).toBeUndefined();
	});

	it('takes an answer that names nobody for a failure', async () => {
		const known = new Profiles(fetcher({}).fetch).look(ADA);
		await settle();
		expect(known.trouble).toEqual({ kind: 'failed' });
	});

	it('forgets the account looked at longest ago', async () => {
		const server = fetcher(profile('Ada Byte'));
		const profiles = new Profiles(server.fetch);
		const first = profiles.look('/profiles/demo/a0');
		const second = profiles.look('/profiles/demo/a1');
		for (let n = 2; n < MAX_PROFILES_KEPT; n++) profiles.look(`/profiles/demo/a${n}`);
		await settle();
		expect(profiles.look('/profiles/demo/a0')).toBe(first);
		profiles.look('/profiles/demo/more');
		expect(profiles.look('/profiles/demo/a0')).toBe(first);
		expect(profiles.look('/profiles/demo/a1')).not.toBe(second);
	});
});
