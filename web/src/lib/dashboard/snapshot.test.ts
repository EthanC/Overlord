import { describe, expect, it, vi } from 'vitest';

import type { Api } from '#lib/api/client.ts';
import type { Dashboard, FeedItemsPage, FeedList, SourceMeta, Widget } from '#lib/api/types.ts';
import { loadSnapshot } from './snapshot';

const source = (id: string, output: 'feed' | 'list') => ({ id, output }) as SourceMeta;
const widget = (id: string, feed?: { id: string; source: string }) =>
	({ id, kind: feed ? 'feed' : 'clock', feed: feed ?? null }) as unknown as Widget;
const dashboard = { id: 'd1', name: 'Main' } as Dashboard;
const page: FeedItemsPage = { items: [], next_cursor: null };
const list: FeedList = { items: [], updated_at: null };

function fakeApi(widgets: Widget[], overrides: Partial<Api> = {}) {
	return {
		dashboards: vi.fn<Api['dashboards']>(async () => [dashboard]),
		dashboard: vi.fn<Api['dashboard']>(async () => ({ dashboard, widgets })),
		sources: vi.fn<Api['sources']>(async () => [
			source('demo', 'feed'),
			source('demo_list', 'list')
		]),
		feedItems: vi.fn<Api['feedItems']>(async () => page),
		feedList: vi.fn<Api['feedList']>(async () => list),
		...overrides
	} as unknown as Api & Record<string, ReturnType<typeof vi.fn>>;
}

describe('loadSnapshot', () => {
	it("loads the first dashboard and each shown feed's newest items or list, once", async () => {
		const api = fakeApi([
			widget('a', { id: 'f1', source: 'demo' }),
			widget('b', { id: 'f1', source: 'demo' }),
			widget('c', { id: 'l1', source: 'demo_list' }),
			widget('d')
		]);
		const initial = await loadSnapshot(api);
		expect(initial).toEqual({
			snapshot: {
				dashboard,
				widgets: expect.any(Array),
				sources: expect.any(Array),
				feeds: { f1: page },
				lists: { l1: list }
			}
		});
		expect(api.feedItems).toHaveBeenCalledOnce();
		expect(api.feedItems).toHaveBeenCalledWith('f1', { limit: 50 });
		expect(api.feedList).toHaveBeenCalledOnce();
	});

	it('leaves out a feed that fails, for its widget to load', async () => {
		const api = fakeApi([widget('a', { id: 'f1', source: 'demo' })], {
			feedItems: vi.fn<Api['feedItems']>(async () => {
				throw new Error('down');
			})
		});
		const initial = await loadSnapshot(api);
		expect('snapshot' in initial && initial.snapshot.feeds).toEqual({});
	});

	it('reports a dashboard that cannot be loaded', async () => {
		const api = fakeApi([], { dashboards: vi.fn<Api['dashboards']>(async () => []) });
		expect(await loadSnapshot(api)).toEqual({ error: 'No dashboard found.' });
	});
});
