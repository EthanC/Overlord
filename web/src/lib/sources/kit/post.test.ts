import { describe, expect, it } from 'vitest';

import { feedLinkPreview } from './link-preview';
import { feedNote } from './note';
import { feedPoll } from './poll';
import { shownPost, UNKNOWN_AUTHOR, type PostFields } from './post';
import { feedQuote } from './quote';
import { feedText } from './rich-text';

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
			repost: { by: [{ name: 'Grace Loop' }] },
			reply: { to: [{ name: 'Linus Core' }] },
			body: 'Hello',
			media: [{ type: 'image', url: 'https://example.com/a.png' }],
			poll: { options: [{ label: 'Tabs', votes: 3 }, { label: 'Spaces' }] },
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
		expect(shown.contexts.map((context) => context.kind)).toEqual(['repost', 'reply']);
		expect(shown.body).toEqual(feedText('Hello'));
		expect(shown.media).toHaveLength(1);
		expect(shown.poll).toEqual(feedPoll(post.poll));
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
			contexts: [],
			body: [],
			media: [],
			poll: undefined,
			linkPreview: undefined,
			quote: undefined,
			note: undefined
		});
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
			media: [{ type: 'image', url: 'javascript:alert(1)' }],
			link_preview: { url: 'javascript:alert(1)', title: 'An article' },
			poll: { options: [] },
			note: { text: '   ', tone: 'info' },
			reply: { to: [] }
		});
		expect(shown.author).toEqual({ name: 'Ada Byte', handle: 'adabyte', hue: 40 });
		expect(shown.url).toBeUndefined();
		expect(shown.media).toEqual([]);
		expect(shown.linkPreview).toBeUndefined();
		expect(shown.poll).toBeUndefined();
		expect(shown.note).toBeUndefined();
		expect(shown.contexts).toEqual([]);
	});
});
