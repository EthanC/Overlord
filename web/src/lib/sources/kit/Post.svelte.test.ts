import Heart from '@lucide/svelte/icons/heart';
import { flushSync, mount, unmount, type ComponentProps, type Snippet } from 'svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';

import type { Dashboard, FeedItem } from '#lib/api/types.ts';
import * as Tooltip from '#lib/components/ui/tooltip/index.ts';
import { DashboardStore, setDashboard } from '#lib/dashboard/store.svelte.ts';
import { termMatcher } from './match';
import Post from './Post.svelte';
import type { PostFields } from './post';
import { mediaViewer } from './viewer.svelte.ts';

const POST: PostFields = {
	author: { name: 'rust belt city girl', handle: 'rust', url: 'https://example.com/@rust' },
	url: 'https://example.com/posts/1',
	body: 'Oh, Rust is open-source.',
	quote: {
		author: { name: 'Grace Loop', handle: 'open_source' },
		text: 'Nothing to mark here, but open source there.',
		url: 'https://example.com/posts/2',
		quote: {
			author: { name: 'Lin Ker', handle: 'linker' },
			text: 'Rust first.',
			url: 'https://example.com/posts/3',
			// As deep as posts show: this one is left out.
			quote: { author: { name: 'Mo Dem' }, text: 'Never shown' }
		}
	}
};

/** A post in Japanese quoting one in German, each with its translation. */
const TRANSLATED: PostFields = {
	author: { name: 'Ada Byte', handle: 'adabyte' },
	body: 'こんにちは、世界',
	translation: { text: 'Hello, world', source_language: 'ja' },
	quote: {
		author: { name: 'Grace Loop' },
		text: 'Guten Morgen',
		translation: { text: 'Good morning', source_language: 'de' }
	}
};

const ITEM: FeedItem = {
	id: 1,
	external_id: '1',
	published_at: '2026-12-01T12:00:00Z',
	payload: {}
};

let app: Record<string, unknown> | undefined;

/** A dashboard that shows posts' translations at first, or (`translate` off) their texts. */
function dashboardThat(translate: boolean): DashboardStore {
	const dashboard = new DashboardStore();
	dashboard.dashboard = { id: 'd1', translate_posts: translate } as Dashboard;
	return dashboard;
}

/**
 * Shows `POST` (or `more`'s post), inside the tooltip provider the layout gives every post,
 * and on `dashboard` when there is one.
 */
function show(
	highlight: ComponentProps<typeof Post>['highlight'],
	more: Partial<ComponentProps<typeof Post>> = {},
	dashboard?: DashboardStore
) {
	const props: ComponentProps<typeof Post> = { item: ITEM, post: POST, highlight, ...more };
	const children = ((anchor: never) => {
		// As the page does for all it renders.
		if (dashboard) setDashboard(dashboard);
		Post(anchor, props);
	}) as unknown as Snippet;
	app = mount(Tooltip.Provider, { target: document.body, props: { children } });
	flushSync();
}

const marks = () => [...document.querySelectorAll('mark')].map((mark) => mark.textContent);
const profileLinks = () =>
	[...document.querySelectorAll('a[href="https://example.com/@rust"]')].map((link) =>
		link.textContent?.replace(/\s+/g, ' ').trim()
	);

/** Where the "Open quoted post" button of `quote`'s own author line leads. */
const openLinks = (quote: Element) =>
	[...quote.querySelectorAll(':scope > div a[aria-label="Open quoted post"]')].map((link) =>
		link.getAttribute('href')
	);

/** The buttons that switch a post between its translation and its text, by their names. */
const swaps = () =>
	[...document.querySelectorAll('button')].filter((button) =>
		/^Show (original|translation)$/.test(button.getAttribute('aria-label') ?? '')
	);
const named = () => swaps().map((button) => button.getAttribute('aria-label'));
/** The pencils of a post that was edited. */
const pencils = () => [...document.querySelectorAll('a[aria-label="Edited, open edit history"]')];
/** The trash cans of a post that was deleted. */
const trashCans = () => [...document.querySelectorAll('[role="img"][aria-label="Deleted"]')];
const said = () => document.body.textContent ?? '';
/** The classes of the post's own element, which hold how far it stands from its neighbours. */
const padding = () => (document.querySelector('[data-post-link]') as HTMLElement).className;
/** The names of the links to post 2. */
const postLinks = () =>
	[...document.querySelectorAll('a[href="https://example.com/posts/2"]')].map((link) =>
		link.getAttribute('aria-label')
	);

afterEach(async () => {
	if (app) await unmount(app);
	app = undefined;
	mediaViewer.close();
	vi.restoreAllMocks();
	document.body.innerHTML = '';
});

describe('Post', () => {
	it('marks nothing without a matcher', () => {
		show(undefined);
		expect(marks()).toEqual([]);
		expect(profileLinks()).toEqual(['rust belt city girl', '@rust']);
	});

	it("marks what the search found in the author's name and handle, the text and the quoted post", () => {
		show(termMatcher(['rust', 'open source', 'grace']));
		expect(marks()).toEqual([
			// The author's name and handle.
			'rust',
			'rust',
			// The text.
			'Rust',
			'open-source',
			// The quoted post's author's name and handle, whose words an underscore joins, then
			// its text.
			'Grace',
			'open_source',
			'open source',
			// The post that one quotes.
			'Rust'
		]);
		// The text reads as it did: no space comes or goes at the edge of a mark.
		expect(profileLinks()).toEqual(['rust belt city girl', '@rust']);
		expect(document.body.textContent).toContain('Oh, Rust is open-source.');
	});

	it('shows the post its quoted post quotes inside that one, and no post inside it', () => {
		show(undefined);
		const quotes = [...document.querySelectorAll('article')];
		expect(quotes.map((quote) => quote.getAttribute('aria-label'))).toEqual([
			'Quoted post by Grace Loop',
			'Quoted post by Lin Ker'
		]);
		const [card, nested] = quotes as [HTMLElement, HTMLElement];
		expect(card.contains(nested)).toBe(true);
		expect(nested.textContent).toContain('Rust first.');
		expect(document.body.textContent).not.toContain('Never shown');
		// Each opens its own post.
		expect(openLinks(card)).toEqual(['https://example.com/posts/2']);
		expect(openLinks(nested)).toEqual(['https://example.com/posts/3']);
	});

	it('shows a translation in place of the text it is of, with nothing under it', () => {
		show(undefined, { post: TRANSLATED });
		expect(said()).toContain('Hello, world');
		expect(said()).not.toContain('こんにちは、世界');
		// The quoted post has its own.
		const quote = document.querySelector('article') as HTMLElement;
		expect(quote.textContent).toContain('Good morning');
		expect(quote.textContent).not.toContain('Guten Morgen');
		// What they were translated from is the button's tooltip to tell (`translateHint`).
		expect(said()).not.toContain('Translated');
		// One button switches the post, and it is not in the quoted post.
		expect(named()).toEqual(['Show original']);
		expect(quote.contains(swaps()[0]!)).toBe(false);
		// The text is marked as English while it is.
		expect(document.querySelector('[lang]')?.getAttribute('lang')).toBe('en');
	});

	it('switches the post and its quoted post to the texts as written, and back', () => {
		show(undefined, { post: TRANSLATED });
		swaps()[0]!.click();
		flushSync();
		expect(said()).toContain('こんにちは、世界');
		expect(said()).toContain('Guten Morgen');
		expect(said()).not.toContain('Hello, world');
		expect(said()).not.toContain('Good morning');
		expect(document.querySelector('[lang]')?.getAttribute('lang')).toBe('ja');
		expect(named()).toEqual(['Show translation']);

		swaps()[0]!.click();
		flushSync();
		expect(said()).toContain('Hello, world');
		expect(said()).toContain('Good morning');
		expect(document.querySelector('[lang]')?.getAttribute('lang')).toBe('en');
		expect(named()).toEqual(['Show original']);
	});

	it('shows the texts as written, without the button, where the dashboard translates none', () => {
		const dashboard = dashboardThat(false);
		show(undefined, { post: TRANSLATED }, dashboard);
		expect(said()).toContain('こんにちは、世界');
		expect(said()).toContain('Guten Morgen');
		expect(said()).not.toContain('Hello, world');
		expect(named()).toEqual([]);

		dashboard.dashboard = { ...dashboard.dashboard!, translate_posts: true };
		flushSync();
		expect(said()).toContain('Hello, world');
		expect(named()).toEqual(['Show original']);

		// Turning the setting off and on again leaves no post switched.
		swaps()[0]!.click();
		flushSync();
		expect(said()).toContain('こんにちは、世界');
		dashboard.dashboard = { ...dashboard.dashboard!, translate_posts: false };
		flushSync();
		expect(named()).toEqual([]);
		dashboard.dashboard = { ...dashboard.dashboard!, translate_posts: true };
		flushSync();
		expect(said()).toContain('Hello, world');
	});

	it('shows what is disclosed about the post and its quoted post, each in its own', () => {
		show(undefined, {
			post: {
				...POST,
				disclosures: [{ label: 'Made with AI', kind: 'ai' }],
				quote: { ...POST.quote!, disclosures: [{ label: 'Paid partnership', kind: 'paid' }] }
			}
		});
		const lists = [...document.querySelectorAll('ul[aria-label="Disclosures"]')];
		expect(lists.map((list) => list.textContent?.trim())).toEqual([
			'Made with AI',
			'Paid partnership'
		]);
		expect(lists.map((list) => list.closest('article') !== null)).toEqual([false, true]);
	});

	it('names who is tagged in the media of the post and of its quoted post, each in its own', () => {
		show(undefined, {
			post: {
				...POST,
				tagged: [
					{ name: 'GREY FIVE NINE', handle: 'G59RECORDS', url: 'https://x.com/G59RECORDS' },
					{ name: 'Grace' }
				],
				quote: { ...POST.quote!, tagged: [{ name: 'Ada' }] }
			}
		});
		const lists = [...document.querySelectorAll('ul[aria-label="Tagged in media"]')];
		const texts = lists.map((list) => list.textContent?.replace(/\s+/g, ' ').trim());
		expect(texts).toEqual(['GREY FIVE NINE, Grace', 'Ada']);
		expect(lists.map((list) => list.closest('article') !== null)).toEqual([false, true]);
		const links = [...lists[0]!.querySelectorAll('a')];
		expect(links.map((link) => link.href)).toEqual(['https://x.com/G59RECORDS']);
	});

	it('names nobody for a post without tags', () => {
		show(undefined);
		expect(document.querySelector('[aria-label="Tagged in media"]')).toBeNull();
	});

	it('shows no disclosures for a post without any', () => {
		show(undefined);
		expect(document.querySelector('[aria-label="Disclosures"]')).toBeNull();
	});

	it('has the button for the translation of a quoted post alone', () => {
		const { translation: _, ...untranslated } = TRANSLATED;
		show(undefined, { post: untranslated });
		expect(said()).toContain('こんにちは、世界');
		expect(said()).toContain('Good morning');
		expect(named()).toEqual(['Show original']);
		swaps()[0]!.click();
		flushSync();
		expect(said()).toContain('Guten Morgen');
	});

	it('has no button on a post that came with no translation', () => {
		show(undefined);
		expect(swaps()).toEqual([]);
		expect(document.querySelector('[lang]')).toBeNull();
	});

	it('has no button on such a post where the dashboard translates none either', () => {
		show(undefined, {}, dashboardThat(false));
		expect(swaps()).toEqual([]);
	});

	it('shows the asset a post names as a stock card, its name a link to its page', () => {
		const stock = {
			symbol: 'lmna',
			name: 'Lumina Robotics',
			url: 'https://example.com/stocks/LMNA'
		};
		show(undefined, { post: { ...POST, stock } });
		const link = document.querySelector('a[href="https://example.com/stocks/LMNA"]');
		expect(link?.textContent?.trim()).toBe('Lumina Robotics');
		const card = link?.closest('[data-slot="item"]');
		expect(card?.textContent?.replace(/\s+/g, ' ').trim()).toBe('L Lumina Robotics LMNA');
		// Without a logo, the symbol's first character stands in (first in the text above), which
		// opens nothing; nothing tells its price.
		expect(card?.querySelector('[data-slot="item-media"]')?.textContent?.trim()).toBe('L');
		expect(card?.querySelector('button')).toBeNull();
		expect(card?.querySelector('[data-slot="skeleton"]')).toBeNull();
	});

	it("opens a stock card's logo in the media viewer, not the asset's page or the post", () => {
		const opened = vi.spyOn(window, 'open').mockReturnValue(null);
		const url = 'https://example.com/stocks/LMNA';
		const logo = 'https://example.com/logos/LMNA.png';
		const stock = { symbol: 'LMNA', name: 'Lumina Robotics', url, logo: { url: logo } };
		show(undefined, { post: { ...POST, stock } });
		const button = document.querySelector<HTMLElement>(
			'[aria-label="View logo of Lumina Robotics"]'
		)!;
		button.click();
		expect(mediaViewer.open).toBe(true);
		expect(mediaViewer.media).toEqual([
			{ type: 'image', url: logo, alt: 'Logo of Lumina Robotics' }
		]);
		expect(opened).not.toHaveBeenCalled();
		// Anywhere else on the card opens the asset's page, and only that.
		button
			.closest('[data-slot="item"]')!
			.querySelector<HTMLElement>('[data-slot="item-content"]')!
			.click();
		expect(opened.mock.calls.map(([page]) => page)).toEqual([url]);
	});

	it("has no button for a stock card's logo that fails to load", () => {
		const stock = { symbol: 'LMNA', logo: { url: 'https://example.com/logos/LMNA.png' } };
		show(undefined, { post: { ...POST, stock } });
		const media = document.querySelector('[data-slot="item-media"]')!;
		media.querySelector('img')!.dispatchEvent(new Event('error'));
		flushSync();
		expect(media.querySelector('button')).toBeNull();
		expect(media.textContent?.trim()).toBe('L');
	});

	it('shows no stock card where the widget turned them off', () => {
		const stock = {
			symbol: 'LMNA',
			name: 'Lumina Robotics',
			url: 'https://example.com/stocks/LMNA'
		};
		show(undefined, { post: { ...POST, stock }, stocks: false });
		expect(document.querySelector('a[href="https://example.com/stocks/LMNA"]')).toBeNull();
		expect(said()).not.toContain('Lumina Robotics');
	});

	it.each([
		[0, '0 replies'],
		[1, '1 reply'],
		[2, '2 replies']
	])('names a count of %i as "%s"', (value, name) => {
		const metrics = [{ icon: Heart, value, label: 'replies', singular: 'reply' }];
		show(undefined, { metrics });
		expect(document.querySelector(`[aria-label="${name}"]`)).not.toBeNull();
	});

	describe('in a thread', () => {
		const REPLY: PostFields = {
			...TRANSLATED,
			url: 'https://example.com/posts/2',
			reply: { to: [{ name: 'Ada Byte', handle: 'adabyte' }], url: 'https://example.com/posts/1' }
		};
		const LIKES = [{ icon: Heart, value: 3, label: 'likes', singular: 'like' }];

		it('shows a post of its own with its author line and whom it replies to', () => {
			show(undefined, { post: REPLY, metrics: LIKES });
			expect(said()).toContain('Replying to');
			expect(said()).toContain('@adabyte');
			expect(padding()).toContain('pt-3');
			expect(padding()).toContain('pb-3');
		});

		it('leaves the first post as it is, but closer to the post that follows it', () => {
			show(undefined, { post: REPLY, metrics: LIKES, thread: 'start' });
			// It may answer a post that is not shown before it.
			expect(said()).toContain('Replying to');
			expect(said()).toContain('@adabyte');
			expect(padding()).toContain('pt-3');
			expect(padding()).toContain('pb-1.5');
		});

		it.each(['middle', 'end'] as const)(
			'shows a post that follows another (%s) without its author line',
			(thread) => {
				show(undefined, { post: REPLY, metrics: LIKES, thread });
				expect(said()).not.toContain('Replying to');
				expect(said()).not.toContain('@adabyte');
				expect(document.querySelector('[aria-label="View Ada Byte\'s avatar"]')).toBeNull();
				// Its author is still named, to a screen reader alone.
				expect(document.querySelector('.sr-only')?.textContent).toBe('Ada Byte');
				// Its text, its counts, the link to it and its translation button are its own.
				expect(said()).toContain('Hello, world');
				expect(document.querySelector('[aria-label="3 likes"]')).not.toBeNull();
				expect(postLinks()).toHaveLength(1);
				expect(postLinks()[0]).toMatch(/^Open post, /);
				expect(named()).toEqual(['Show original']);
				expect(padding()).toContain('pt-1.5');
				expect(padding()).toContain(thread === 'middle' ? 'pb-1.5' : 'pb-3');
			}
		);

		it('keeps the link to a post that follows another where it has no counts', () => {
			show(undefined, { post: REPLY, thread: 'end' });
			expect(postLinks()).toHaveLength(1);
			swaps()[0]!.click();
			flushSync();
			expect(said()).toContain('こんにちは、世界');
		});
	});

	describe('that was edited', () => {
		const EDITED: PostFields = {
			...TRANSLATED,
			url: 'https://example.com/posts/2',
			edit_history: 'https://example.com/posts/2/history'
		};

		it('has a pencil that links to its edit history, before its translation button', () => {
			show(undefined, { post: EDITED });
			expect(pencils().map((link) => link.getAttribute('href'))).toEqual([
				'https://example.com/posts/2/history'
			]);
			expect(pencils()[0]!.nextElementSibling).toBe(swaps()[0]);
		});

		it('has it where the post follows another of its thread, too', () => {
			show(undefined, { post: EDITED, thread: 'end' });
			expect(pencils()).toHaveLength(1);
		});

		it('is the only kind of post with one', () => {
			show(undefined, { post: TRANSLATED });
			expect(pencils()).toEqual([]);
		});
	});

	describe('that was deleted', () => {
		const DELETED: PostFields = {
			...TRANSLATED,
			url: 'https://example.com/posts/2',
			edit_history: 'https://example.com/posts/2/history',
			deleted: true
		};

		it('has a red border and a trash can, before its pencil', () => {
			show(undefined, { post: DELETED });
			expect(padding()).toContain('border-destructive');
			expect(trashCans()).toHaveLength(1);
			expect(trashCans()[0]!.nextElementSibling).toBe(pencils()[0]);
			expect(said()).toContain('Hello, world');
		});

		it('has them where the post follows another of its thread, too', () => {
			show(undefined, { post: DELETED, thread: 'end' });
			expect(padding()).toContain('border-destructive');
			expect(trashCans()).toHaveLength(1);
		});

		it('is the only kind of post with them', () => {
			show(undefined, { post: { ...DELETED, deleted: undefined } });
			expect(padding()).not.toContain('border-destructive');
			expect(trashCans()).toEqual([]);
		});
	});

	it('marks what the search found in whichever text shows', () => {
		show(termMatcher(['world', '世界']), { post: TRANSLATED });
		expect(marks()).toEqual(['world']);
		swaps()[0]!.click();
		flushSync();
		expect(marks()).toEqual(['世界']);
	});
});
