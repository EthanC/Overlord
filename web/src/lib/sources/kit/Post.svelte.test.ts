import { flushSync, mount, unmount, type ComponentProps, type Snippet } from 'svelte';
import { afterEach, describe, expect, it } from 'vitest';

import type { FeedItem } from '#lib/api/types.ts';
import * as Tooltip from '#lib/components/ui/tooltip/index.ts';
import { termMatcher } from './match';
import Post from './Post.svelte';
import type { PostFields } from './post';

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

const ITEM: FeedItem = {
	id: 1,
	external_id: '1',
	published_at: '2026-12-01T12:00:00Z',
	payload: {}
};

let app: Record<string, unknown> | undefined;

/** Shows `POST`, inside the tooltip provider the layout gives every post. */
function show(highlight: ComponentProps<typeof Post>['highlight']) {
	const props: ComponentProps<typeof Post> = { item: ITEM, post: POST, highlight };
	const children = ((anchor: never) => void Post(anchor, props)) as unknown as Snippet;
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

afterEach(async () => {
	if (app) await unmount(app);
	app = undefined;
	document.body.innerHTML = '';
});

describe('Post', () => {
	it('marks nothing without a matcher', () => {
		show(undefined);
		expect(marks()).toEqual([]);
		expect(profileLinks()).toEqual(['rust belt city girl @rust']);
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
			// The quoted post's author, then its text; `@open_source` is another word.
			'Grace',
			'open source',
			// The post that one quotes.
			'Rust'
		]);
		// The text reads as it did: no space comes or goes at the edge of a mark.
		expect(profileLinks()).toEqual(['rust belt city girl @rust']);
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
});
