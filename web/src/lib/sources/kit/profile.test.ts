import { describe, expect, it } from 'vitest';

import type { FeedProfile, JsonValue } from '#lib/api/types.ts';
import {
	feedProfile,
	isNamed,
	MAX_BIO,
	MAX_HANDLE,
	MAX_LOCATION,
	mentionedUser,
	profilePath
} from './profile';
import { feedText, plainText, spansText } from './rich-text';

const PROFILE: FeedProfile = {
	user: { name: 'Ada Byte', handle: 'adabyte', url: 'https://example.com/@adabyte' },
	banner: { url: 'https://example.com/banner.jpg', width: 1500, height: 500 },
	bio: [
		{ text: 'Counts from zero. With ' },
		{ text: '@graceloop', link: 'https://example.com/@graceloop' }
	],
	location: ' London,\n UK ',
	joined_at: '2019-03-04T10:00:00Z',
	following: 115,
	followers: 92_018_062,
	following_url: 'https://example.com/@adabyte/following',
	followers_url: 'https://example.com/@adabyte/followers'
} as FeedProfile;

describe('profilePath', () => {
	it('is the same for a handle in any case', () => {
		expect(profilePath('x', 'NASA')).toBe('/profiles/x/nasa');
		expect(profilePath('x', 'nasa')).toBe('/profiles/x/nasa');
		expect(profilePath('demo', 'lin.ker-2_a')).toBe('/profiles/demo/lin.ker-2_a');
	});

	it('is none without a resolver or for what can be no handle', () => {
		expect(profilePath('', 'nasa')).toBeUndefined();
		expect(profilePath(undefined, 'nasa')).toBeUndefined();
		expect(profilePath('../x', 'nasa')).toBeUndefined();
		for (const handle of [undefined, '', '..', '.a', '-a', 'a/b', 'a b', 'é', '@nasa']) {
			expect(profilePath('x', handle)).toBeUndefined();
		}
		expect(profilePath('x', 'a'.repeat(MAX_HANDLE))).toBeDefined();
		expect(profilePath('x', 'a'.repeat(MAX_HANDLE + 1))).toBeUndefined();
	});
});

describe('mentionedUser', () => {
	it('knows the handle and the link of a mention alone', () => {
		const [block] = feedText([{ text: '@NASA', link: 'https://x.com/NASA' }]);
		const span = block?.type === 'paragraph' ? block.spans[0]! : undefined;
		const user = mentionedUser(span!);
		expect(user).toMatchObject({ handle: 'NASA', url: 'https://x.com/NASA' });
		expect(isNamed(user!)).toBe(false);
	});

	it('is nobody for another span', () => {
		expect(mentionedUser({ link: 'https://x.com/NASA' })).toBeUndefined();
	});
});

describe('feedProfile', () => {
	it('reads what a profile tells', () => {
		const profile = feedProfile(PROFILE)!;
		expect(profile).toMatchObject({
			user: { name: 'Ada Byte', handle: 'adabyte', url: 'https://example.com/@adabyte' },
			banner: 'https://example.com/banner.jpg',
			location: [{ text: 'London, UK' }],
			joinedAt: '2019-03-04T10:00:00Z',
			following: 115,
			followers: 92_018_062,
			followingUrl: 'https://example.com/@adabyte/following',
			followersUrl: 'https://example.com/@adabyte/followers'
		});
		expect(isNamed(profile.user)).toBe(true);
	});

	it('leaves out what is missing, unsafe or malformed', () => {
		expect(feedProfile({ user: { name: 'Ada Byte' } } as FeedProfile)).toEqual({
			user: { name: 'Ada Byte', hue: expect.any(Number) },
			bio: []
		});
		expect(
			feedProfile({
				user: { name: 'Ada Byte' },
				banner: { url: 'javascript:alert(1)' },
				location: '  ',
				joined_at: 'long ago',
				following: -1,
				followers: 1.5,
				following_url: 'javascript:alert(1)',
				followers_url: '/followers'
			})
		).toEqual({ user: { name: 'Ada Byte', hue: expect.any(Number) }, bio: [] });
		for (const value of [undefined, null, 'ada', [], {}, { user: {} }] as JsonValue[]) {
			expect(feedProfile(value)).toBeUndefined();
		}
	});

	it('keeps a count of none', () => {
		const profile = feedProfile({ ...PROFILE, following: 0, followers: 0 });
		expect(profile).toMatchObject({ following: 0, followers: 0 });
	});

	it('cuts a long bio and a long location short', () => {
		const profile = feedProfile({ ...PROFILE, bio: 'a'.repeat(9000), location: 'b'.repeat(900) })!;
		expect(plainText(profile.bio)).toHaveLength(MAX_BIO);
		expect(spansText(profile.location!)).toHaveLength(MAX_LOCATION);
	});

	it('links the email address in a location', () => {
		const location = [{ text: 'me@example.com', link: 'mailto:me@example.com' }];
		expect(feedProfile({ ...PROFILE, location })!.location).toEqual(location);
	});
});
