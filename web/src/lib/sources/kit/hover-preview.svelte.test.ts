import { flushSync, mount, tick, unmount, type ComponentProps, type Snippet } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { ApiError } from '#lib/api/client.ts';
import type { FeedItem, FeedPost, FeedProfile } from '#lib/api/types.ts';
import * as Tooltip from '#lib/components/ui/tooltip/index.ts';
import { Answers } from './answers.svelte.ts';
import {
	CLOSE_DELAY_MS,
	hoverPreview,
	HoverPreviewState,
	OPEN_DELAY_MS
} from './hover-preview.svelte.ts';
import Post from './Post.svelte';
import type { PostFields } from './post';
import type { ShownUser } from './post-context';
import { providePosts } from './post-preview.svelte.ts';
import PostPreview from './PostPreview.svelte';
import { feedProfile } from './profile';
import { profileSubject, provideProfiles } from './profile-preview.svelte.ts';
import ProfilePreview from './ProfilePreview.svelte';
import { mediaViewer } from './viewer.svelte.ts';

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

describe('HoverPreviewState', () => {
	const asked: string[] = [];
	let preview: HoverPreviewState;
	let profiles: Answers<FeedProfile, ReturnType<typeof feedProfile> & {}>;

	beforeEach(() => {
		asked.length = 0;
		preview = new HoverPreviewState();
		profiles = new Answers(async (path) => {
			asked.push(path);
			return { user: { name: 'Told' } } as FeedProfile;
		}, feedProfile);
	});

	/** A link naming `person`, as a post shows one, and what takes it away again. */
	function name(person: ShownUser | null = ADA, resolver: string | undefined = 'demo') {
		const link = document.createElement('a');
		link.href = 'https://example.com/';
		document.body.append(link);
		const attachment = preview.on(() => profileSubject(person ?? undefined, resolver, profiles));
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
		expect(preview.shown).toMatchObject({ person: ADA });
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
		expect(preview.shown).toMatchObject({ person: GRACE });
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

	it('stays while the pointer is on the card, whatever the focus does', () => {
		const { link } = name();
		vi.spyOn(link, 'matches').mockReturnValue(true);
		link.dispatchEvent(new FocusEvent('focus'));
		vi.advanceTimersByTime(OPEN_DELAY_MS);
		preview.hold();
		// A press in the card takes the focus off the name.
		link.dispatchEvent(new FocusEvent('blur'));
		vi.advanceTimersByTime(CLOSE_DELAY_MS * 2);
		expect(preview.open).toBe(true);
		preview.release();
		vi.advanceTimersByTime(CLOSE_DELAY_MS);
		expect(preview.open).toBe(false);
	});

	/** A line naming `person`, both with a preview of their own. */
	function line(person: ShownUser = ADA, resolver = 'demo') {
		const words = document.createElement('span');
		const { link } = name(person, resolver);
		words.append('Replying to ', link, ' and 2 others');
		document.body.append(words);
		preview.on(() => profileSubject(GRACE, 'demo', profiles))(words);
		return { words, link };
	}
	const previewed = () => {
		const { shown, open } = preview;
		return open && shown?.kind === 'profile' ? shown.person : undefined;
	};

	it('gives a name in a line to the name, and the rest of the line to the line', () => {
		const { words, link } = line();
		point(words);
		vi.advanceTimersByTime(OPEN_DELAY_MS);
		expect(previewed()).toBe(GRACE);
		// On to the name: the line's card goes, and the name's comes.
		point(link);
		vi.advanceTimersByTime(CLOSE_DELAY_MS);
		expect(preview.open).toBe(false);
		vi.advanceTimersByTime(OPEN_DELAY_MS - CLOSE_DELAY_MS);
		expect(previewed()).toBe(ADA);
		// And back.
		leave(link);
		send(words, 'pointermove');
		vi.advanceTimersByTime(OPEN_DELAY_MS);
		expect(previewed()).toBe(GRACE);
	});

	it('dismisses the card of what was pressed alone', () => {
		const { words, link } = line();
		point(link);
		send(link, 'pointerdown');
		send(link, 'pointermove');
		vi.advanceTimersByTime(OPEN_DELAY_MS);
		expect(preview.open).toBe(false);
		leave(link);
		send(words, 'pointermove');
		vi.advanceTimersByTime(OPEN_DELAY_MS);
		expect(previewed()).toBe(GRACE);
	});

	it('leaves a name without a preview to its line', () => {
		const { link } = line({ name: 'Mo Dem', hue: 3 });
		point(link);
		vi.advanceTimersByTime(OPEN_DELAY_MS);
		expect(previewed()).toBe(GRACE);
	});

	it('opens for the keyboard alone where it says so, beside what it names', () => {
		const words = document.createElement('span');
		const button = document.createElement('a');
		document.body.append(words, button);
		preview.on(() => profileSubject(ADA, 'demo', profiles), {
			anchor: () => words,
			keyboard: true
		})(button);
		point(button);
		vi.advanceTimersByTime(OPEN_DELAY_MS);
		expect(preview.open).toBe(false);
		vi.spyOn(button, 'matches').mockReturnValue(true);
		button.dispatchEvent(new FocusEvent('focus'));
		vi.advanceTimersByTime(OPEN_DELAY_MS);
		expect(preview.shown).toMatchObject({ trigger: button, anchor: words });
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

const ITEM: FeedItem = {
	id: 1,
	external_id: '1',
	published_at: '2026-12-01T12:00:00Z',
	payload: {}
};

let apps: Record<string, unknown>[] = [];
/** What the server answers with, and what it was asked. */
let answer: FeedProfile | FeedPost | Error;
let asked: string[] = [];
/** What the card's name is watched with, and how it is told that the name is out of sight. */
let sight: ((entries: { isIntersecting: boolean }[]) => void) | undefined;

function stubPage() {
	asked = [];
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
	vi.stubGlobal(
		'ResizeObserver',
		class {
			observe() {}
			unobserve() {}
			disconnect() {}
		}
	);
	vi.stubGlobal('fetch', async (url: string) => {
		asked.push(url);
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
}
async function clearPage() {
	mediaViewer.close();
	hoverPreview.close();
	hoverPreview.closed();
	for (const app of apps) await unmount(app);
	apps = [];
	vi.unstubAllGlobals();
}

/** A post in a feed whose source tells profiles and posts, and the page's card. */
function show(post: PostFields, resolver = 'demo') {
	const props: ComponentProps<typeof Post> = { item: ITEM, post };
	const parts = [
		(anchor: never) => {
			provideProfiles(() => resolver);
			providePosts(() => resolver);
			Post(anchor, props);
		},
		// Outside the feed, as on the page.
		(anchor: never) => void ProfilePreview(anchor, {}),
		(anchor: never) => void PostPreview(anchor, {})
	];
	apps = parts.map((part) =>
		mount(Tooltip.Provider, {
			target: document.body,
			props: { children: part as unknown as Snippet }
		})
	);
	flushSync();
}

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
	const TOLD = {
		user: { name: 'Grace Loop', handle: 'graceloop', url: 'https://example.com/@graceloop' },
		banner: { url: 'https://example.com/banner.png' },
		bio: [{ text: 'Knows ' }, { text: '@adabyte', link: 'https://example.com/@adabyte' }],
		location: 'Kernel space',
		joined_at: '2019-03-14T12:00:00Z',
		following: 1200,
		followers: 1
	} as unknown as FeedProfile;

	beforeEach(() => {
		answer = TOLD;
		stubPage();
	});
	afterEach(clearPage);

	it('shows what a mention tells, then the profile', async () => {
		show(POST);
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
		show(POST);
		await rest(document.querySelector('a[href="https://example.com/@adabyte"]')!);
		expect(text()).toBe('Ada Byte @adabyte');
		expect(card()?.querySelector('[aria-label="Verified"]')).not.toBeNull();
		await answered();
		expect(text()).toBe('Ada Byte @adabyte Profile unavailable.');
	});

	it('says when a rate limit ends, and that a request failed', async () => {
		answer = new ApiError(503, 'unavailable', 'Limited', 90_000);
		show(POST);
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
		show(POST);
		await rest(link('@home'));
		expect(card()).toBeNull();
		leave(link('@home'));
		await rest(link('@npointer'));
		expect(text()).toContain('Null Pointer');
	});

	it('previews the organization at its badge, and leaves the others their tooltips', async () => {
		answer = new ApiError(404, 'not_found', 'Profile not found');
		const labs = {
			label: 'Example Labs',
			image: 'https://example.com/labs.png',
			handle: 'examplelabs',
			url: 'https://example.com/@examplelabs'
		};
		const post = $state({
			...POST,
			author: { ...(POST.author as object), badges: [{ label: 'Staff', icon: 'shield' }, labs] }
		} as PostFields);
		show(post);
		const badge = document.querySelector('img[alt="Example Labs"]')!.closest('a')!;
		// A link to the organization, in none to the author.
		expect(badge.getAttribute('href')).toBe('https://example.com/@examplelabs');
		expect(badge.parentElement!.closest('a')).toBeNull();
		const author = link('Ada Byte');
		await rest(badge);
		expect(hoverPreview.shown).toMatchObject({ kind: 'profile', trigger: badge });
		expect(asked).toEqual(['/api/v1/profiles/demo/examplelabs']);
		expect(text()).toBe('Example Labs @examplelabs');
		expect(document.querySelector('[data-slot="tooltip-content"]')).toBeNull();
		// The post being emitted again leaves the card open.
		post.author = structuredClone($state.snapshot(post.author));
		flushSync();
		expect(badge.isConnected && hoverPreview.open).toBe(true);
		leave(badge);
		// On to the author's name beside it.
		await rest(author);
		expect(hoverPreview.shown).toMatchObject({ person: { handle: 'adabyte' } });
		leave(author);
		vi.advanceTimersByTime(CLOSE_DELAY_MS);
		await rest(document.querySelector('[aria-label="Staff"]')!);
		expect(hoverPreview.open).toBe(false);
	});

	it('previews nobody from inside the card, and closes when its name goes out of sight', async () => {
		show(POST);
		await rest(link('@graceloop'));
		await answered();
		const inner = [...card()!.querySelectorAll('a')].find((a) => a.textContent === '@adabyte')!;
		point(inner);
		vi.advanceTimersByTime(OPEN_DELAY_MS);
		expect(hoverPreview.shown).toMatchObject({ person: { handle: 'graceloop' } });
		sight?.([{ isIntersecting: false }]);
		expect(hoverPreview.open).toBe(false);
	});

	it('closes on Escape', async () => {
		show(POST);
		await rest(link('@graceloop'));
		document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
		vi.advanceTimersByTime(1);
		expect(hoverPreview.open).toBe(false);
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
		const { anchor } = hoverPreview.shown!;
		// A feed emits a post again with every new count: all of it is read anew.
		post.author = { ...(POST.author as object) } as PostFields['author'];
		post.body = structuredClone(POST.body);
		flushSync();
		expect(anchor.isConnected).toBe(true);
		expect(hoverPreview.open).toBe(true);
	});
});

/** The line above the post: all that a hover fills. */
const line = () => document.querySelector<HTMLElement>('[data-slot="item"]')!;
const button = () => document.querySelector<HTMLElement>('a[aria-label="Open parent post"]')!;
const skeletons = () => card()?.querySelectorAll('[data-slot="skeleton"]').length;

/** Takes the pointer off the line for `ms`. */
function leaveFor(ms: number) {
	leave(line());
	vi.advanceTimersByTime(ms);
	flushSync();
}

describe('PostPreview', () => {
	const URL = 'https://example.com/@graceloop/posts/7';
	const REPLY: PostFields = {
		author: { name: 'Ada Byte', handle: 'adabyte' },
		body: 'Agreed.',
		reply: {
			to: [
				{ name: 'Grace Loop', handle: 'graceloop', url: 'https://example.com/@graceloop' },
				{ name: 'Lin Ker', handle: 'linker' },
				{ name: 'Mo Dem', handle: 'modem' }
			],
			url: URL
		}
	} as PostFields;
	const PARENT = {
		author: {
			name: 'Grace Loop',
			handle: 'graceloop',
			url: 'https://example.com/@graceloop',
			badges: [{ label: 'Verified', icon: 'check', tone: 'info' }]
		},
		published_at: '2026-12-01T12:00:00Z',
		body: 'Tabs or spaces?',
		url: URL
	} as unknown as FeedPost;
	const MEDIA = [{ type: 'image', url: 'https://example.com/a.png', width: 4, height: 3 }];

	let today = Date.parse('2026-12-01T12:00:00Z');

	beforeEach(() => {
		// A day for each test: what an earlier one was answered has grown old.
		today += 24 * 60 * 60_000;
		vi.setSystemTime(today);
		answer = PARENT;
		stubPage();
	});
	afterEach(clearPage);

	it('shows whom the line names at once, then the post', async () => {
		show(REPLY);
		await rest(line());
		expect(text()).toBe('Grace Loop @graceloop');
		expect(skeletons()).toBeGreaterThan(0);
		expect(asked).toEqual([`/api/v1/posts/demo?url=${encodeURIComponent(URL)}&translate=true`]);
		await answered();
		expect(skeletons()).toBe(0);
		expect(text()).toMatch(/^Grace Loop @graceloop \S+ Tabs or spaces\?$/);
		expect(card()?.querySelector('[aria-label="Verified"]')).not.toBeNull();
		expect(card()?.querySelector('time')?.getAttribute('datetime')).toBe(PARENT.published_at);
	});

	it('shows its media and its poll, and nothing else of it', async () => {
		answer = {
			...PARENT,
			media: MEDIA,
			poll: {
				options: [
					{ label: 'Tabs', votes: 3 },
					{ label: 'Spaces', votes: 1 }
				]
			},
			quote: { author: { name: 'Null Pointer' }, text: 'Quoted.' },
			metrics: { likes: 77 }
		} as unknown as FeedPost;
		show(REPLY);
		await rest(line());
		await answered();
		expect(card()?.querySelector('[role="group"] img')?.getAttribute('src')).toBe(MEDIA[0]!.url);
		expect(card()?.querySelector('[aria-label="Poll results"]')?.textContent).toContain('75%');
		expect(text()).not.toContain('Quoted.');
		expect(text()).not.toContain('77');
	});

	it('opens anywhere on the line, its avatars and button too', async () => {
		show(REPLY);
		for (const part of ['[data-slot="item-media"]', '[data-slot="item-title"]', 'svg']) {
			await rest(line().querySelector(part)!);
			expect(hoverPreview.shown).toMatchObject({ kind: 'post', trigger: line(), anchor: line() });
			expect(hoverPreview.open).toBe(true);
			leaveFor(CLOSE_DELAY_MS);
			expect(hoverPreview.open).toBe(false);
		}
		// A press on the button opens the post, and no card after it.
		await rest(line());
		for (const type of ['pointerdown', 'click']) send(button(), type);
		send(button(), 'pointermove');
		vi.advanceTimersByTime(OPEN_DELAY_MS);
		expect(hoverPreview.open).toBe(false);
	});

	it('leaves the name in the line to the profile', async () => {
		answer = { user: { name: 'Grace Loop', handle: 'graceloop' } } as FeedProfile;
		show(REPLY);
		await rest(link('Grace Loop'));
		expect(hoverPreview.shown?.kind).toBe('profile');
		expect(document.querySelectorAll('[data-slot="hover-card-content"]')).toHaveLength(1);
		expect(asked).toEqual(['/api/v1/profiles/demo/graceloop']);
	});

	it('opens for the keyboard at the button, beside its line', async () => {
		show(REPLY);
		vi.spyOn(HTMLElement.prototype, 'matches').mockReturnValue(true);
		button().focus();
		// Its tooltip renders it anew, and focuses it again.
		await tick();
		await tick();
		vi.advanceTimersByTime(OPEN_DELAY_MS);
		vi.restoreAllMocks();
		flushSync();
		expect(hoverPreview.shown).toMatchObject({ kind: 'post', trigger: button(), anchor: line() });
		await answered();
		const described = button().getAttribute('aria-describedby')!.split(' ');
		const said = described.map((id) => document.getElementById(id)?.textContent ?? '').join(' ');
		expect(said).toContain('Grace Loop');
		expect(said).toContain('Tabs or spaces?');
	});

	it('says in one line why there is none to show', async () => {
		answer = new ApiError(404, 'not_found', 'Post not found');
		show(REPLY);
		await rest(line());
		await answered();
		expect(text()).toBe('Grace Loop @graceloop Post unavailable.');
		leaveFor(CLOSE_DELAY_MS);
		answer = new ApiError(500, 'internal', 'Odd');
		await rest(line());
		await answered();
		expect(text()).toBe('Grace Loop @graceloop The post could not be loaded.');
		leaveFor(CLOSE_DELAY_MS);
		answer = new ApiError(503, 'unavailable', 'Limited', 90_000);
		await rest(line());
		await answered();
		expect(text()).toMatch(/Encountered a rate-limit\. Expected to reset at .+\.$/);
		leaveFor(CLOSE_DELAY_MS);
		// All it had to show was a card, say.
		answer = { ...PARENT, body: undefined } as FeedPost;
		await rest(line());
		await answered();
		expect(text()).toMatch(/No text, media or poll\.$/);
	});

	it('opens the post when it is clicked, and closes for the media viewer', async () => {
		const opened = vi.spyOn(window, 'open').mockReturnValue(null);
		answer = { ...PARENT, media: MEDIA } as unknown as FeedPost;
		show(REPLY);
		await rest(line());
		await answered();
		card()!.querySelector('p')!.click();
		expect(opened).toHaveBeenCalledExactlyOnceWith(URL, '_blank', 'noopener,noreferrer');
		card()!.querySelector<HTMLElement>('[role="group"] button')!.click();
		flushSync();
		expect(mediaViewer).toMatchObject({ open: true, postUrl: URL });
		expect(hoverPreview.open).toBe(false);
		expect(opened).toHaveBeenCalledOnce();
	});

	it('previews nothing without a link, a source that tells posts, or for a repost', async () => {
		show({ ...REPLY, reply: { to: REPLY.reply!.to } });
		await rest(line());
		await clearPage();
		stubPage();
		show(REPLY, '');
		await rest(line());
		await clearPage();
		stubPage();
		show({ ...REPLY, reply: undefined, repost: { by: REPLY.reply!.to, url: URL } });
		await rest(line());
		expect(card()).toBeNull();
		expect(asked).toEqual([]);
	});
});
