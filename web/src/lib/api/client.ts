// Typed REST client for the Overlord server (`/api/v1`).

import type {
	ApiErrorBody,
	CheckConfig,
	ConfigCheck,
	CreateWidget,
	Dashboard,
	DashboardDetail,
	FeedItem,
	FeedItemsPage,
	FeedItemsQuery,
	FeedList,
	FeedPost,
	FeedProfile,
	LayoutUpdate,
	SourceMeta,
	StockQuote,
	UpdateDashboard,
	UpdateWidget,
	Widget
} from './types';

export const API_BASE = '/api/v1';

/**
 * This tab's id, sent with every request (`X-Overlord-Client`). The server passes it on with
 * the `dashboard_changed` messages a request causes, so the tab can skip its own changes.
 * Built from `getRandomValues`, which (unlike `randomUUID`) works over plain HTTP too.
 */
export const CLIENT_ID = Array.from(crypto.getRandomValues(new Uint8Array(16)), (b) =>
	b.toString(16).padStart(2, '0')
).join('');

export class ApiError extends Error {
	constructor(
		readonly status: number,
		/** Server error code (`not_found`, `bad_request`, ...) or `network`. */
		readonly code: string,
		message: string,
		/** How long the server said to wait before asking again (`Retry-After`), if it did. */
		readonly retryAfterMs?: number
	) {
		super(message);
		this.name = 'ApiError';
	}
}

interface RequestOptions {
	body?: unknown;
	signal?: AbortSignal;
	/** Let the request outlive the page (used when saving on unload). */
	keepalive?: boolean;
}

/** The `fetch` requests go through: the global one in the browser, SvelteKit's in a `load`. */
type Fetch = typeof fetch;

async function request<T>(
	fetcher: Fetch,
	method: string,
	path: string,
	options: RequestOptions = {}
): Promise<T> {
	const { body, signal, keepalive } = options;
	let response: Response;
	try {
		response = await fetcher(API_BASE + path, {
			method,
			signal,
			keepalive,
			headers:
				body === undefined
					? { 'x-overlord-client': CLIENT_ID }
					: { 'x-overlord-client': CLIENT_ID, 'content-type': 'application/json' },
			body: body === undefined ? undefined : JSON.stringify(body)
		});
	} catch (error) {
		if (error instanceof DOMException && error.name === 'AbortError') throw error;
		throw new ApiError(0, 'network', 'Could not reach the Overlord server.');
	}

	if (response.status === 204) return undefined as T;
	const text = await response.text();
	let data: unknown;
	try {
		data = text ? JSON.parse(text) : undefined;
	} catch {
		data = undefined;
	}
	if (!response.ok) {
		const error = (data as ApiErrorBody | undefined)?.error;
		throw new ApiError(
			response.status,
			error?.code ?? 'http_error',
			error?.message ?? `Request failed (${response.status})`,
			retryAfter(response.headers.get('retry-after'))
		);
	}
	return data as T;
}

/** A `Retry-After` header given in seconds, as the server sends it, in milliseconds. */
export function retryAfter(header: string | null): number | undefined {
	if (!header || !/^\d+$/.test(header.trim())) return undefined;
	return Number(header.trim()) * 1000;
}

/** Keyset cursor for items older than `item` (format defined by the server). */
export function cursorFor(item: FeedItem): string {
	return `${item.published_at}_${item.id}`;
}

/** A human-readable message for any thrown value. */
export function errorMessage(error: unknown): string {
	if (error instanceof Error) return error.message;
	return String(error);
}

/**
 * The API, with requests made through `fetcher`. Pages rendered on the server pass the `fetch`
 * of their `load`, which `hooks.server.ts` points at the Rust server.
 */
export function createApi(fetcher: Fetch = (input, init) => fetch(input, init)) {
	const call = <T>(method: string, path: string, options?: RequestOptions) =>
		request<T>(fetcher, method, path, options);
	return {
		dashboards: () => call<Dashboard[]>('GET', '/dashboards'),
		dashboard: (id: string) => call<DashboardDetail>('GET', `/dashboards/${id}`),
		updateDashboard: (id: string, body: UpdateDashboard) =>
			call<Dashboard>('PATCH', `/dashboards/${id}`, { body }),
		sources: () => call<SourceMeta[]>('GET', '/sources'),
		/** Whether a source would accept a config, and what it uses of the source's limit. */
		checkSourceConfig: (sourceId: string, body: CheckConfig, signal?: AbortSignal) =>
			call<ConfigCheck>('POST', `/sources/${encodeURIComponent(sourceId)}/check`, {
				body,
				signal
			}),

		createWidget: (dashboardId: string, body: CreateWidget) =>
			call<Widget>('POST', `/dashboards/${dashboardId}/widgets`, { body }),
		updateWidget: (id: string, body: UpdateWidget) =>
			call<Widget>('PATCH', `/widgets/${id}`, { body }),
		deleteWidget: (id: string) => call<void>('DELETE', `/widgets/${id}`),
		saveLayout: (dashboardId: string, body: LayoutUpdate, keepalive = false) =>
			call<void>('PUT', `/dashboards/${dashboardId}/layout`, { body, keepalive }),

		feedItems: (feedId: string, query: FeedItemsQuery = {}, signal?: AbortSignal) => {
			const params = new URLSearchParams();
			if (query.cursor) params.set('cursor', query.cursor);
			if (query.limit) params.set('limit', String(query.limit));
			const qs = params.size ? `?${params}` : '';
			return call<FeedItemsPage>('GET', `/feeds/${feedId}/items${qs}`, { signal });
		},
		/** The list a list source last pushed, in its order (empty before the first). */
		feedList: (feedId: string, signal?: AbortSignal) =>
			call<FeedList>('GET', `/feeds/${feedId}/list`, { signal }),
		/**
		 * What an asset trades at: `path` is a stock card's (`quotePath`, `kit/stock.ts`:
		 * `/stocks/<resolver>/<symbol>`).
		 */
		stockQuote: (path: string, signal?: AbortSignal) => call<StockQuote>('GET', path, { signal }),
		/**
		 * Someone's profile: `path` is that of the name rested on (`profilePath`,
		 * `kit/profile.ts`: `/profiles/<resolver>/<handle>`).
		 */
		profile: (path: string, signal?: AbortSignal) => call<FeedProfile>('GET', path, { signal }),
		/**
		 * The post a reply is to: `path` is that of the line rested on (`postPath`,
		 * `kit/parent-post.ts`: `/posts/<resolver>?url=<its link>`).
		 */
		post: (path: string, signal?: AbortSignal) => call<FeedPost>('GET', path, { signal })
	};
}

export type Api = ReturnType<typeof createApi>;

/** The API, through the global `fetch`. */
export const api = createApi();
