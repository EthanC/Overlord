import { describe, expect, it } from 'vitest';

import type { FeedItem } from '#lib/api/types.ts';
import { APP_ICON, arrivalSummary, itemLine, MAX_BODY, notificationTitle } from './summary';

const item = (id: number, payload: FeedItem['payload']): FeedItem => ({
	id,
	external_id: `e${id}`,
	published_at: '2026-01-01T00:00:00Z',
	payload
});

describe('notificationTitle', () => {
	it('names the dashboard and the widget', () => {
		expect(notificationTitle('Home', 'X Search')).toBe('Home · X Search');
	});

	it('leaves out an empty name', () => {
		expect(notificationTitle(undefined, 'X Search')).toBe('X Search');
		expect(notificationTitle('  ', 'X Search')).toBe('X Search');
	});
});

describe('itemLine', () => {
	it('names the author before the text, on one line', () => {
		const line = itemLine(item(1, { author: { name: 'Ada Byte' }, body: 'Hello\n  world' }));
		expect(line).toBe('Ada Byte: Hello world');
	});

	it('reads formatted text', () => {
		const body: FeedItem['payload'] = [
			{ type: 'paragraph', spans: [{ text: 'Read ' }, { text: 'this', bold: true }] }
		];
		expect(itemLine(item(1, { body }))).toBe('Read this');
	});

	it('falls back to the media, then to a generic line', () => {
		const media = [{ type: 'image', url: 'https://example.com/a.png' }];
		expect(itemLine(item(1, { author: { handle: 'ada' }, media }))).toBe('ada: Shared media');
		expect(itemLine(item(1, 42))).toBe('New item');
	});
});

describe('arrivalSummary', () => {
	it('describes one item with its author’s http(s) avatar', () => {
		const summary = arrivalSummary('My feed', [
			item(1, { author: { name: 'Ada', avatar: 'https://example.com/a.png' }, text: 'Hi' })
		]);
		expect(summary).toEqual({
			title: 'My feed',
			body: 'Ada: Hi',
			icon: 'https://example.com/a.png'
		});
	});

	it('counts several items, with Overlord’s icon in place of a data: avatar', () => {
		const summary = arrivalSummary('My feed', [
			item(2, { author: { name: 'Ada', avatar: 'data:image/svg+xml,<svg/>' }, text: 'Newest' }),
			item(1, { text: 'Older' })
		]);
		expect(summary).toEqual({
			title: 'My feed',
			body: '2 new items\nAda: Newest',
			icon: APP_ICON
		});
	});

	it('shows Overlord’s icon for an item without an author', () => {
		expect(arrivalSummary('My feed', [item(1, { text: 'Hi' })]).icon).toBe('/app-icon-192.png');
	});

	it('cuts a long body with an ellipsis', () => {
		const { body } = arrivalSummary('t', [item(1, { text: 'x'.repeat(500) })]);
		expect([...body]).toHaveLength(MAX_BODY);
		expect(body.endsWith('…')).toBe(true);
	});
});
