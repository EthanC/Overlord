import { flushSync, mount, tick, unmount, type ComponentProps, type Snippet } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { ApiError } from '#lib/api/client.ts';
import type { FeedItem, FeedProfile } from '#lib/api/types.ts';
import * as Tooltip from '#lib/components/ui/tooltip/index.ts';
import Post from './Post.svelte';
import type { PostFields } from './post';
import type { ShownUser } from './post-context';
import {
	CLOSE_DELAY_MS,
	OPEN_DELAY_MS,
	profilePreview,
	ProfilePreviewState,
	provideProfiles
} from './profile-preview.svelte.ts';
import ProfilePreview from './ProfilePreview.svelte';
import { Profiles } from './profiles.svelte.ts';

const ADA: ShownUser = { name: 'Ada Byte', handle: 'adabyte', hue: 1 };
const GRACE: ShownUser = { name: 'Grace Loop', handle: 'graceloop', hue: 2 };

beforeEach(() => vi.useFakeTimers({ now: 0 }));
afterEach(() => {
	vi.useRealTimers();
	document.body.replaceChildren();
});

const send = (target: Element, type: string, init: PointerEventInit = {}) =>
	target.dispatchEvent(new PointerEvent(type, { bubbles: true, pointerType: 'mouse', ...init }));

/** The pointer comes onto `name` and moves on it. */
function point(name: Element) {
	send(name, 'pointerenter', { bubbles: false });
	send(name, 'pointermove');
}
const leave = (name: Element) => send(name, 'pointerleave', { bubbles: false });

describe('ProfilePreviewState', () => {
	const asked: string[] = [];
	let preview: ProfilePreviewState;

	beforeEach(() => {
		asked.length = 0;
		preview = new ProfilePreviewState(
			new Profiles(async (path) => {
				asked.push(path);
				return { user: { name: 'Told' } } as FeedProfile;
			})
		);
	});

	/** A link naming `person`, as a post shows one, and what takes it away again. */
	function name(person: ShownUser | null = ADA, resolver: string | undefined = 'demo') {
		const link = document.createElement('a');
		link.href = 'https://example.com/';
		document.body.append(link);
		const attachment = preview.on(
			() => person ?? undefined,
			() => resolver
		);
		return { link, remove: attachment(link) as () => void };
	}

	it('opens once the pointer has been on a name for a while, and only then asks', () => {
		const { link } = name();
		point(link);
		vi.advanceTimersByTime(OPEN_DELAY_MS - 1);
		expect(preview.open).toBe(false);
		expect(asked).toEqual([]);
		// Moving on it does not put it off.
		send(link, 'pointermove');
		vi.advanceTimersByTime(1);
		expect(preview.open).toBe(true);
		expect(preview.shown).toMatchObject({ anchor: link, person: ADA });
		expect(asked).toEqual(['/profiles/demo/adabyte']);
	});

	it('asks nothing for a name passed over', () => {
		const { link } = name();
		point(link);
		vi.advanceTimersByTime(OPEN_DELAY_MS - 1);
		leave(link);
		vi.advanceTimersByTime(OPEN_DELAY_MS * 2);
		expect(preview.open).toBe(false);
		expect(asked).toEqual([]);
	});

	it('opens nothing for a name that comes under a still pointer', () => {
		const { link } = name();
		send(link, 'pointerenter', { bubbles: false });
		vi.advanceTimersByTime(OPEN_DELAY_MS * 4);
		expect(preview.open).toBe(false);
	});

	it('opens nothing for a touch, or for a drag across the name', () => {
		const { link } = name();
		send(link, 'pointermove', { pointerType: 'touch' });
		send(link, 'pointermove', { buttons: 1 });
		vi.advanceTimersByTime(OPEN_DELAY_MS);
		expect(preview.open).toBe(false);
	});

	it('opens nothing where nobody is named, or nothing tells of them', () => {
		for (const { link } of [name(null), name({ name: 'Mo Dem', hue: 3 }), name(ADA, '')]) {
			point(link);
			vi.advanceTimersByTime(OPEN_DELAY_MS);
			expect(preview.open).toBe(false);
		}
	});

	it('leaves the badges beside a name to their tooltips', () => {
		const { link } = name();
		link.innerHTML = '<span>Ada Byte</span><span data-badges><img alt="Verified" /></span>';
		const badge = link.querySelector('img')!;
		send(link, 'pointerenter', { bubbles: false });
		send(badge, 'pointermove');
		vi.advanceTimersByTime(OPEN_DELAY_MS);
		expect(preview.open).toBe(false);
		// On the way from the name to the handle, the card stays.
		send(link.firstElementChild!, 'pointermove');
		vi.advanceTimersByTime(OPEN_DELAY_MS);
		send(badge, 'pointermove');
		vi.advanceTimersByTime(CLOSE_DELAY_MS - 1);
		send(link.firstElementChild!, 'pointermove');
		vi.advanceTimersByTime(CLOSE_DELAY_MS);
		expect(preview.open).toBe(true);
	});

	it('stays while the pointer crosses to the card, and closes once it has left both', () => {
		const { link } = name();
		point(link);
		vi.advanceTimersByTime(OPEN_DELAY_MS);
		leave(link);
		vi.advanceTimersByTime(CLOSE_DELAY_MS - 1);
		preview.hold();
		vi.advanceTimersByTime(60_000);
		expect(preview.open).toBe(true);
		preview.release();
		vi.advanceTimersByTime(CLOSE_DELAY_MS);
		expect(preview.open).toBe(false);
		// What it showed stays until it has faded out.
		expect(preview.shown?.person).toBe(ADA);
		preview.closed();
		expect(preview.shown).toBeUndefined();
	});

	it('moves on to the next name', () => {
		const ada = name();
		const grace = name(GRACE);
		point(ada.link);
		vi.advanceTimersByTime(OPEN_DELAY_MS);
		leave(ada.link);
		point(grace.link);
		// The first card's end does not call off the second.
		vi.advanceTimersByTime(CLOSE_DELAY_MS);
		expect(preview.open).toBe(false);
		vi.advanceTimersByTime(OPEN_DELAY_MS - CLOSE_DELAY_MS);
		expect(preview.open).toBe(true);
		expect(preview.shown?.person).toBe(GRACE);
	});

	it('stays closed once dismissed, until the name is come to again', () => {
		const { link } = name();
		point(link);
		vi.advanceTimersByTime(OPEN_DELAY_MS);
		preview.dismiss();
		expect(preview.open).toBe(false);
		send(link, 'pointermove');
		vi.advanceTimersByTime(OPEN_DELAY_MS);
		expect(preview.open).toBe(false);
		leave(link);
		point(link);
		vi.advanceTimersByTime(OPEN_DELAY_MS);
		expect(preview.open).toBe(true);
	});

	it('gives way to a press of the link, before it opens and after', () => {
		const { link } = name();
		point(link);
		send(link, 'pointerdown');
		send(link, 'pointermove');
		vi.advanceTimersByTime(OPEN_DELAY_MS);
		expect(preview.open).toBe(false);
		leave(link);
		point(link);
		vi.advanceTimersByTime(OPEN_DELAY_MS);
		send(link, 'pointerdown');
		expect(preview.open).toBe(false);
	});

	it('opens for the keyboard, not for a click that brings the focus', () => {
		const { link } = name();
		const matches = vi.spyOn(link, 'matches').mockReturnValue(false);
		link.dispatchEvent(new FocusEvent('focus'));
		vi.advanceTimersByTime(OPEN_DELAY_MS);
		expect(preview.open).toBe(false);
		matches.mockReturnValue(true);
		link.dispatchEvent(new FocusEvent('focus'));
		vi.advanceTimersByTime(OPEN_DELAY_MS);
		expect(preview.open).toBe(true);
		link.dispatchEvent(new FocusEvent('blur'));
		vi.advanceTimersByTime(CLOSE_DELAY_MS);
		expect(preview.open).toBe(false);
	});

	it('goes with its name', () => {
		const { link, remove } = name();
		point(link);
		vi.advanceTimersByTime(OPEN_DELAY_MS);
		remove();
		expect(preview.open).toBe(false);
		// One about to open, too; and nothing is listened to any more.
		const other = name(GRACE);
		point(other.link);
		other.remove();
		point(link);
		vi.advanceTimersByTime(OPEN_DELAY_MS);
		expect(preview.open).toBe(false);
		expect(asked).toEqual(['/profiles/demo/adabyte']);
	});
});

/** The name in the page that reads `name`. */
const link = (name: string) =>
	[...document.querySelectorAll<HTMLElement>('a, span')].findLast(
		(node) => node.textContent?.replace(/\s+/g, ' ').trim() === name
	)!;
const card = () => document.querySelector<HTMLElement>('[data-slot="hover-card-content"]');
/** What the card says, without what is there for the eye alone (an avatar's initials). */
function text(): string | undefined {
	const said = card()?.cloneNode(true) as HTMLElement | undefined;
	for (const node of said?.querySelectorAll('[aria-hidden="true"]') ?? []) node.remove();
	return said?.textContent?.replace(/\s+/g, ' ').trim();
}

/** Rests the pointer on `name`; the answer is still under way. */
async function rest(name: Element) {
	// An account asked about by an earlier test would still be known.
	vi.setSystemTime(Date.now() + 60 * 60_000);
	point(name);
	vi.advanceTimersByTime(OPEN_DELAY_MS);
	flushSync();
	await tick();
}
const answered = async () => {
	await vi.advanceTimersByTimeAsync(0);
	flushSync();
};

describe('ProfilePreview', () => {
	const POST: PostFields = {
		author: {
			name: 'Ada Byte',
			handle: 'adabyte',
			url: 'https://example.com/@adabyte',
			badges: [{ label: 'Verified', icon: 'check', tone: 'info' }]
		},
		body: [
			{ text: 'With ' },
			{ text: '@graceloop', link: 'https://example.com/@graceloop' },
			{ text: ' and ' },
			{ text: '@home', link: 'https://example.com/elsewhere' }
		],
		reply: { to: [{ name: 'Lin Ker', handle: 'linker' }] },
		tagged: [{ name: 'Mo Dem', handle: 'modem' }],
		media: [{ type: 'image', url: 'https://example.com/a.png', width: 4, height: 3 }],
		quote: { author: { name: 'Null Pointer', handle: 'npointer' }, text: 'Quoted.' }
	} as PostFields;
	const ITEM: FeedItem = {
		id: 1,
		external_id: '1',
		published_at: '2026-12-01T12:00:00Z',
		payload: {}
	};
	const TOLD = {
		user: { name: 'Grace Loop', handle: 'graceloop', url: 'https://example.com/@graceloop' },
		banner: { url: 'https://example.com/banner.png' },
		bio: [{ text: 'Knows ' }, { text: '@adabyte', link: 'https://example.com/@adabyte' }],
		location: 'Kernel space',
		joined_at: '2019-03-14T12:00:00Z',
		following: 1200,
		followers: 1
	} as unknown as FeedProfile;

	let apps: Record<string, unknown>[] = [];
	let answer: FeedProfile | Error = TOLD;
	/** What the card's name is watched with, and how it is told that the name is out of sight. */
	let sight: ((entries: { isIntersecting: boolean }[]) => void) | undefined;

	beforeEach(() => {
		answer = TOLD;
		vi.stubGlobal(
			'IntersectionObserver',
			class {
				constructor(callback: typeof sight) {
					sight = callback;
				}
				observe() {}
				disconnect() {}
			}
		);
		vi.stubGlobal('fetch', async () => {
			if (answer instanceof ApiError) {
				const headers = answer.retryAfterMs
					? { 'Retry-After': String(answer.retryAfterMs / 1000) }
					: undefined;
				return Response.json(
					{ error: { code: answer.code, message: answer.message } },
					{ status: answer.status, headers }
				);
			}
			return Response.json(answer);
		});
	});
	afterEach(async () => {
		profilePreview.close();
		profilePreview.closed();
		for (const app of apps) await unmount(app);
		apps = [];
		vi.unstubAllGlobals();
	});

	/** A post in a feed whose source tells profiles, and the page's card. */
	function show(post: PostFields = POST, resolver = 'demo') {
		const props: ComponentProps<typeof Post> = { item: ITEM, post };
		const parts = [
			(anchor: never) => {
				provideProfiles(() => resolver);
				Post(anchor, props);
			},
			// Outside the feed, as on the page.
			(anchor: never) => void ProfilePreview(anchor, {})
		];
		apps = parts.map((part) =>
			mount(Tooltip.Provider, {
				target: document.body,
				props: { children: part as unknown as Snippet }
			})
		);
		flushSync();
	}

	it('shows what a mention tells, then the profile', async () => {
		show();
		const mention = link('@graceloop');
		await rest(mention);
		expect(text()).toBe('@graceloop');
		expect(card()?.querySelectorAll('[data-slot="skeleton"]').length).toBeGreaterThan(0);
		await answered();
		expect(card()?.querySelectorAll('[data-slot="skeleton"]')).toHaveLength(0);
		expect(text()).toBe(
			'Grace Loop @graceloop Knows @adabyte Kernel space Joined March 2019 1.2K Following 1 Follower'
		);
		expect(card()?.querySelector('img')?.src).toBe('https://example.com/banner.png');
		// It describes the name, which stays a link like any other.
		const details = document.getElementById(mention.getAttribute('aria-describedby') ?? '');
		expect(details?.textContent).toContain('Joined March 2019');
		expect(mention.getAttribute('role')).toBeNull();
		expect(mention.getAttribute('aria-expanded')).toBeNull();
	});

	it('shows what the post tells of its author at once, and keeps it when the lookup fails', async () => {
		answer = new ApiError(404, 'not_found', 'Profile not found');
		show();
		await rest(document.querySelector('a[href="https://example.com/@adabyte"]')!);
		expect(text()).toBe('Ada Byte @adabyte');
		expect(card()?.querySelector('[aria-label="Verified"]')).not.toBeNull();
		await answered();
		expect(text()).toBe('Ada Byte @adabyte Profile unavailable.');
	});

	it('says when a rate limit ends, and that a request failed', async () => {
		answer = new ApiError(503, 'unavailable', 'Limited', 90_000);
		show();
		await rest(link('Lin Ker'));
		await answered();
		expect(text()).toMatch(
			/^Lin Ker @linker Encountered a rate-limit\. Expected to reset at .+\.$/
		);
		leave(link('Lin Ker'));
		answer = new ApiError(500, 'internal', 'Odd');
		await rest(link('Mo Dem'));
		await answered();
		expect(text()).toBe('Mo Dem @modem The profile could not be loaded.');
	});

	it('previews a quoted author, and no link that only looks like a mention', async () => {
		show();
		await rest(link('@home'));
		expect(card()).toBeNull();
		leave(link('@home'));
		await rest(link('@npointer').parentElement!);
		expect(text()).toContain('Null Pointer');
	});

	it('previews nobody from inside the card, and closes when its name goes out of sight', async () => {
		show();
		await rest(link('@graceloop'));
		await answered();
		const inner = [...card()!.querySelectorAll('a')].find((a) => a.textContent === '@adabyte')!;
		point(inner);
		vi.advanceTimersByTime(OPEN_DELAY_MS);
		expect(profilePreview.shown?.person.handle).toBe('graceloop');
		sight?.([{ isIntersecting: false }]);
		expect(profilePreview.open).toBe(false);
	});

	it('closes on Escape', async () => {
		show();
		await rest(link('@graceloop'));
		document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
		vi.advanceTimersByTime(1);
		expect(profilePreview.open).toBe(false);
	});

	it('previews nothing for a source that tells no profiles', async () => {
		show(POST, '');
		await rest(link('@graceloop'));
		expect(card()).toBeNull();
	});

	it('keeps the card open while the post under it is updated', async () => {
		const post = $state({ ...POST });
		show(post);
		await rest(link('@graceloop'));
		const { anchor } = profilePreview.shown!;
		// A feed emits a post again with every new count: all of it is read anew.
		post.author = { ...(POST.author as object) } as PostFields['author'];
		post.body = structuredClone(POST.body);
		flushSync();
		expect(anchor.isConnected).toBe(true);
		expect(profilePreview.open).toBe(true);
	});
});
