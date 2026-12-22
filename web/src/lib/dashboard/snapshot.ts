// What a page is rendered with: the dashboard, its widgets and sources, and the newest items
// of each widget's feed (or the list of a list source's). The server loads it for the page it
// renders (`routes/+page.server.ts`); the browser takes it over while hydrating, so the first
// paint is complete and nothing is loaded twice.

import { errorMessage, type Api } from '#lib/api/client.ts';
import type {
	Dashboard,
	DashboardDetail,
	FeedItemsPage,
	FeedList,
	SourceMeta,
	Widget
} from '#lib/api/types.ts';
import { FEED_PAGE_SIZE } from '#lib/feeds/store.svelte.ts';

/** A dashboard with its widgets and the sources the server offers. */
export interface LoadedDashboard {
	dashboard: Dashboard;
	widgets: Widget[];
	sources: SourceMeta[];
}

export interface DashboardSnapshot extends LoadedDashboard {
	/** The newest page of each feed source's feed that a widget shows, by feed id. */
	feeds: Record<string, FeedItemsPage>;
	/** The list of each list source's feed that a widget shows, by feed id. */
	lists: Record<string, FeedList>;
}

/** The snapshot, or why the dashboard could not be loaded. */
export type InitialDashboard = { snapshot: DashboardSnapshot } | { error: string };

/**
 * Loads a dashboard, its widgets and the sources. Without an id the user's first dashboard
 * is used (multi-dashboard routing can pass one explicitly).
 */
export async function fetchDashboard(api: Api, dashboardId?: string): Promise<LoadedDashboard> {
	let detail: DashboardDetail;
	let sources: SourceMeta[];
	if (dashboardId) {
		[detail, sources] = await Promise.all([api.dashboard(dashboardId), api.sources()]);
	} else {
		const [dashboards, all] = await Promise.all([api.dashboards(), api.sources()]);
		const id = dashboards[0]?.id;
		if (!id) throw new Error('No dashboard found.');
		[detail, sources] = [await api.dashboard(id), all];
	}
	return { dashboard: detail.dashboard, widgets: detail.widgets, sources };
}

/**
 * Loads everything a page shows at first. A feed (or list) that fails to load is left out:
 * its widget loads it in the browser instead, and shows the error if it fails there too.
 */
export async function loadSnapshot(api: Api, dashboardId?: string): Promise<InitialDashboard> {
	let loaded: LoadedDashboard;
	try {
		loaded = await fetchDashboard(api, dashboardId);
	} catch (error) {
		return { error: errorMessage(error) };
	}

	const outputs = new Map(loaded.sources.map((s) => [s.id, s.output]));
	const feeds: Record<string, FeedItemsPage> = {};
	const lists: Record<string, FeedList> = {};
	const shown = new Map(loaded.widgets.flatMap((w) => (w.feed ? [[w.feed.id, w.feed]] : [])));
	await Promise.all(
		[...shown.values()].map(async (feed) => {
			try {
				if (outputs.get(feed.source) === 'list') {
					lists[feed.id] = await api.feedList(feed.id);
				} else {
					feeds[feed.id] = await api.feedItems(feed.id, { limit: FEED_PAGE_SIZE });
				}
			} catch {
				// The widget loads it itself.
			}
		})
	);
	return { snapshot: { ...loaded, feeds, lists } };
}
