import { describe, expect, it } from 'vitest';

import { feedLinkPreview } from './link-preview';
import { feedNote } from './note';
import { feedPoll } from './poll';
import { postTranslations, shownPost, UNKNOWN_AUTHOR, type PostFields } from './post';
import { feedQuote } from './quote';
import { feedText } from './rich-text';
import { feedTranslation } from './translation';

const AUTHOR = { name: 'Ada Byte', handle: 'adabyte', avatar_hue: 40 };

describe('shownPost', () => {
	it('reads every part of a post', () => {
		const post: PostFields = {
			author: {
				...AUTHOR,
				avatar: 'https://example.com/ada.png',
				url: 'https://example.com/@adabyte',
				badges: [{ label: 'Verified', icon: 'check', tone: 'info' }]
			},
			url: 'https://example.com/posts/1',
			edit_history: 'https://example.com/posts/1/history',
			deleted: true,
			repost: { by: [{ name: 'Grace Loop' }] },
			reply: { to: [{ name: 'Linus Core' }] },
			body: 'Hallo',
			translation: { text: 'Hello', source_language: 'de' },
			media: [{ type: 'image', url: 'https://example.com/a.png' }],
			tagged: [{ name: 'Grace', handle: 'grace' }],
			disclosures: [{ label: 'Made with AI', kind: 'ai' }],
			poll: { options: [{ label: 'Tabs', votes: 3 }, { label: 'Spaces' }] },
			stock: { symbol: 'LMNA', name: 'Lumina Robotics', quotes: 'demo' },
			link_preview: { url: 'https://example.com/article', title: 'An article' },
			quote: { author: { name: 'Grace Loop' }, text: 'Quoted' },
			note: { text: 'Context', tone: 'info' }
		};
		const shown = shownPost(post);

		expect(shown.author).toMatchObject({
			name: 'Ada Byte',
			handle: 'adabyte',
			hue: 40,
			avatar: 'https://example.com/ada.png',
			url: 'https://example.com/@adabyte'
		});
		expect(shown.author.badges).toHaveLength(1);
		expect(shown.url).toBe('https://example.com/posts/1');
		expect(shown.editHistory).toBe('https://example.com/posts/1/history');
		expect(shown.deleted).toBe(true);
		expect(shown.contexts.map((context) => context.kind)).toEqual(['repost', 'reply']);
		expect(shown.body).toEqual(feedText('Hallo'));
		expect(shown.translation).toEqual(feedTranslation(post.translation));
		expect(shown.translation?.language).toBe('German');
		expect(shown.media).toHaveLength(1);
		expect(shown.tagged.map((user) => user.name)).toEqual(['Grace']);
		expect(shown.disclosures).toEqual([{ label: 'Made with AI', kind: 'ai' }]);
		expect(shown.poll).toEqual(feedPoll(post.poll));
		expect(shown.stock).toEqual({ symbol: 'LMNA', name: 'Lumina Robotics', quotes: 'demo' });
		expect(shown.linkPreview).toEqual(feedLinkPreview(post.link_preview));
		expect(shown.quote).toEqual(feedQuote(post.quote));
		expect(shown.note).toEqual(feedNote(post.note));
		for (const part of [shown.poll, shown.linkPreview, shown.quote, shown.note]) {
			expect(part).toBeDefined();
		}
	});

	it('shows only the author of a post with nothing else', () => {
		expect(shownPost({ author: AUTHOR })).toEqual({
			author: { name: 'Ada Byte', handle: 'adabyte', hue: 40 },
			url: undefined,
			editHistory: undefined,
			deleted: false,
			contexts: [],
			body: [],
			translation: undefined,
			media: [],
			tagged: [],
			disclosures: [],
			poll: undefined,
			linkPreview: undefined,
			quote: undefined,
			note: undefined
		});
	});

	it('shows a translation only of a text, and only one with text', () => {
		const translation = { text: 'Hello', source_language: 'de' };
		// A post without a body has nothing a translation could stand in for.
		expect(shownPost({ author: AUTHOR, translation }).translation).toBeUndefined();
		expect(shownPost({ author: AUTHOR, body: '  ', translation }).translation).toBeUndefined();
		for (const odd of [{ text: ' ' }, 'Hello', null, 7]) {
			const post = { author: AUTHOR, body: 'Hallo', translation: odd } as unknown as PostFields;
			expect(shownPost(post).translation).toBeUndefined();
		}
		expect(shownPost({ author: AUTHOR, body: 'Hallo', translation }).translation).toBeDefined();
	});
	it('reads an author type of a source with a `FeedUser`’s fields', () => {
		// The demo's: a required handle and hue.
		const author: { name: string; handle: string; avatar_hue: number; avatar?: string } = {
			name: 'Grace Loop',
			handle: '@grace',
			avatar_hue: 400
		};
		expect(shownPost({ author }).author).toEqual({ name: 'Grace Loop', handle: 'grace', hue: 40 });
	});

	it('names an author without a name or handle', () => {
		expect(shownPost({ author: { name: '  ' } }).author).toBe(UNKNOWN_AUTHOR);
		expect(shownPost({} as unknown as PostFields).author).toBe(UNKNOWN_AUTHOR);
	});

	it('drops what is unsafe or malformed', () => {
		const shown = shownPost({
			author: { ...AUTHOR, avatar: 'javascript:alert(1)', url: 'ftp://example.com/ada' },
			url: 'javascript:alert(1)',
			edit_history: 'javascript:alert(1)',
			media: [{ type: 'image', url: 'javascript:alert(1)' }],
			link_preview: { url: 'javascript:alert(1)', title: 'An article' },
			poll: { options: [] },
			stock: { symbol: 'not a symbol', name: 'Nothing' },
			note: { text: '   ', tone: 'info' },
			reply: { to: [] }
		});
		expect(shown.author).toEqual({ name: 'Ada Byte', handle: 'adabyte', hue: 40 });
		expect(shown.url).toBeUndefined();
		expect(shown.editHistory).toBeUndefined();
		expect(shown.media).toEqual([]);
		expect(shown.linkPreview).toBeUndefined();
		expect(shown.poll).toBeUndefined();
		expect(shown.stock).toBeUndefined();
		expect(shown.note).toBeUndefined();
		expect(shown.contexts).toEqual([]);
	});
});

/** The languages of the translations a post quoting `quote` came with. */
const quoting = (quote: PostFields['quote']) =>
	postTranslations(shownPost({ author: AUTHOR, body: 'Hi', quote })).map(({ code }) => code);

describe('postTranslations', () => {
	const translation = { text: 'Hello', source_language: 'de' };

	it("has the translation of the post's own text", () => {
		const post = shownPost({ author: AUTHOR, body: 'Hallo', translation });
		expect(postTranslations(post)).toEqual([post.translation]);
		expect(postTranslations(shownPost({ author: AUTHOR, body: 'Hello' }))).toEqual([]);
		// One that stands in for no text is none.
		expect(postTranslations(shownPost({ author: AUTHOR, translation }))).toEqual([]);
	});

	it('has those of its quoted post and of the post inside that, after its own', () => {
		const author = { name: 'Grace Loop' };
		const inner = {
			author,
			text: 'こんにちは',
			translation: { text: 'Hello', source_language: 'ja' }
		};
		expect(quoting({ author, text: 'Hallo', translation })).toEqual(['de']);
		expect(quoting({ author, text: 'Hello' })).toEqual([]);
		expect(quoting({ author, text: 'Hello', quote: inner })).toEqual(['ja']);
		expect(quoting({ author, text: 'Hallo', translation, quote: inner })).toEqual(['de', 'ja']);
		expect(quoting({ unavailable: 'deleted' })).toEqual([]);
		const post = shownPost({
			author: AUTHOR,
			body: 'Hola',
			translation: { text: 'Hello', source_language: 'es' },
			quote: { author, text: 'Hallo', translation }
		});
		expect(postTranslations(post).map(({ code }) => code)).toEqual(['es', 'de']);
	});
});
