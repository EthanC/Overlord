import { describe, expect, it } from 'vitest';

import {
	feedLinkPreview,
	LINK_IMAGE_ASPECT,
	linkImageAspect,
	MAX_LINK_DESCRIPTION,
	MAX_LINK_TITLE,
	payloadLinkPreview
} from './link-preview';

/** Whether `image` shows as animated in a preview. */
const animated = (image: object) =>
	feedLinkPreview({ url: 'https://example.com', image } as never)?.image?.animated;

describe('feedLinkPreview', () => {
	it('reads a full preview', () => {
		expect(
			feedLinkPreview({
				url: ' https://news.example.com/a ',
				title: ' A title ',
				description: 'About\n  the page.',
				site_name: 'Example News',
				image: { url: 'https://news.example.com/a.png', width: 1200, height: 600 }
			})
		).toEqual({
			url: 'https://news.example.com/a',
			site: 'Example News',
			title: 'A title',
			description: 'About the page.',
			image: { url: 'https://news.example.com/a.png', aspect: 2, animated: false }
		});
	});

	it("names the site by the link's host without one", () => {
		expect(feedLinkPreview({ url: 'https://www.example.com/a', title: 'A' })).toEqual({
			url: 'https://www.example.com/a',
			site: 'example.com',
			title: 'A'
		});
		expect(
			feedLinkPreview({ url: 'https://example.org/a', title: 'A', site_name: '  ' })?.site
		).toBe('example.org');
	});

	it('needs a title, a description or a picture', () => {
		expect(feedLinkPreview({ url: 'https://example.com', description: 'D' })?.description).toBe(
			'D'
		);
		expect(
			feedLinkPreview({ url: 'https://example.com', image: { url: '/demo/a.png' } })?.image?.url
		).toBe('/demo/a.png');
		for (const value of [
			{ url: 'https://example.com' },
			{ url: 'https://example.com', title: ' ', description: '' },
			{ url: 'https://example.com', image: { url: 'javascript:alert(1)' } },
			{ url: 'https://example.com', image: 'https://example.com/a.png' }
		])
			expect(feedLinkPreview(value as never)).toBeUndefined();
	});

	it('is no preview without an http(s) link', () => {
		for (const value of [
			undefined,
			null,
			'https://example.com',
			[],
			{},
			{ title: 'A' },
			{ url: 'javascript:alert(1)', title: 'A' },
			{ url: 'ftp://example.com/a', title: 'A' },
			{ url: 42, title: 'A' }
		])
			expect(feedLinkPreview(value as never)).toBeUndefined();
	});

	it('drops an unsafe picture but keeps the text', () => {
		expect(
			feedLinkPreview({ url: 'https://example.com', title: 'A', image: { url: 'file:///a.png' } })
		).toEqual({ url: 'https://example.com', site: 'example.com', title: 'A' });
	});

	it('marks animated pictures', () => {
		expect(animated({ url: 'https://example.com/a.gif' })).toBe(true);
		expect(animated({ url: 'https://example.com/a.webp', animated: true })).toBe(true);
		expect(animated({ url: 'https://example.com/a.gif', animated: false })).toBe(false);
		expect(animated({ url: 'https://example.com/a.jpg' })).toBe(false);
	});

	it('cuts long text short', () => {
		const preview = feedLinkPreview({
			url: 'https://example.com',
			title: 'a'.repeat(MAX_LINK_TITLE + 5),
			description: 'b'.repeat(MAX_LINK_DESCRIPTION + 5)
		});
		expect(Array.from(preview!.title!)).toHaveLength(MAX_LINK_TITLE);
		expect(preview!.title!.endsWith('…')).toBe(true);
		expect(Array.from(preview!.description!)).toHaveLength(MAX_LINK_DESCRIPTION);
	});
});

describe('linkImageAspect', () => {
	it("keeps the picture's own aspect within limits", () => {
		expect(linkImageAspect(1200, 600)).toBe(2);
		expect(linkImageAspect(400, 400)).toBe(4 / 3);
		expect(linkImageAspect(4000, 400)).toBe(3);
	});

	it('uses the usual preview aspect without a size', () => {
		expect(linkImageAspect(undefined, 600)).toBe(LINK_IMAGE_ASPECT);
		expect(linkImageAspect(0, 0)).toBe(LINK_IMAGE_ASPECT);
		expect(linkImageAspect('1200', '630')).toBe(LINK_IMAGE_ASPECT);
	});
});

describe('payloadLinkPreview', () => {
	it('reads the link_preview field', () => {
		expect(
			payloadLinkPreview({ link_preview: { url: 'https://example.com', title: 'A' } })?.title
		).toBe('A');
		expect(payloadLinkPreview({ title: 'A', url: 'https://example.com' })).toBeUndefined();
		expect(payloadLinkPreview(null)).toBeUndefined();
	});
});
