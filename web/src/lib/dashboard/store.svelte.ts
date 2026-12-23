// State of the open dashboard: its widgets and the available sources.
// Mutations go to the server; layout changes are debounced and saved in bulk.
// Changes saved elsewhere (another tab) are announced over the WebSocket and reloaded.

import { browser } from '$app/env';
import { createContext, untrack } from 'svelte';

import { ApiError, CLIENT_ID, api, errorMessage } from '#lib/api/client.ts';
import { realtime } from '#lib/api/realtime.svelte.ts';
import type {
	CreateWidget,
	Dashboard,
	DashboardTheme,
	FeedItemsPage,
	FeedList,
	GridLayout,
	LayoutItem,
	SourceMeta,
	UpdateDashboard,
	UpdateWidget,
	Widget,
	WidgetMargin,
	WidgetRadius
} from '#lib/api/types.ts';
import { ARRIVAL_MS } from './arrival';
import { fetchDashboard, type InitialDashboard, type LoadedDashboard } from './snapshot';
import { DEFAULT_VIEW_HEIGHT, type InitialView } from './view';
import { DEFAULT_THEME } from './theme';
import {
	findFreeSlot,
	fitMinSizes,
	isValidLayout,
	sameLayout,
	slotCovering,
	type Size
} from '#lib/grid/layout.ts';
import {
	DEFAULT_SCREEN_COLUMNS,
	GRID_BOUNDS,
	GRID_ROWS,
	MAX_COLUMNS,
	currentScreenColumns
} from '#lib/grid/screen.ts';

const LAYOUT_SAVE_DELAY_MS = 500;

export interface NewWidget extends Omit<CreateWidget, 'layout'> {
	/** The widget's default size, used when it is added without a cell. */
	size: Size;
	/** The widget's smallest size (`size` if absent). */
	minSize?: Size;
	/**
	 * Cells picked on the grid for the widget: one clicked cell, or a dragged rectangle.
	 * The widget takes this area, grown to `minSize` where it is smaller (shifted up and
	 * left if the grown widget does not fit there, so it still covers the area's top-left
	 * cell). Without an area, or room there, it takes the first free slot at `size`.
	 */
	area?: GridLayout;
	/**
	 * Columns, from the left, that a widget added at `area` may reach (so it does not
	 * widen the dashboard): those in view, as the grid counts them. By default those the
	 * screen shows, or up to the rightmost widget if that is further. A widget that does
	 * not fit there still prefers a free slot within them.
	 */
	columns?: number;
}

/** Dashboard fields changed optimistically through `#setField`. */
type OptimisticField =
	| 'locked'
	| 'widget_margin'
	| 'widget_radius'
	| 'animate_arrivals'
	| 'arrival_ms'
	| 'autoplay_animations'
	| 'blur_explicit'
	| 'translate_posts'
	| 'theme';

export class DashboardStore {
	dashboard = $state.raw<Dashboard | null>(null);
	widgets = $state.raw<Widget[]>([]);
	sources = $state.raw<SourceMeta[]>([]);
	status = $state<'loading' | 'ready' | 'error'>('loading');
	error = $state<string | null>(null);

	#pendingLayout = new Map<string, GridLayout>();
	#saveTimer: ReturnType<typeof setTimeout> | undefined;
	/** The layout save in flight. Saves run one at a time so they reach the server in order. */
	#saving: Promise<void> | null = null;
	/** Requests to the server that change the dashboard, not yet answered. */
	#writes = 0;
	/** Counts the writes started, so a reload knows whether one overlapped it. */
	#writesStarted = 0;
	/** A reload is in flight. */
	#refreshing = false;
	/** Another reload is due once the one in flight (or the writes in flight) end. */
	#refreshDue = false;
	/** Called when a background save fails. */
	reportError: (message: string) => void = () => {};
	/** The smallest size of widgets of a type (`widgetMinSize` in the app). */
	minSizeOf: (kind: string) => Size = () => ({ w: 1, h: 1 });

	/** The newest items and lists the page was rendered with, by feed id (see `start`). */
	#seeds: { feeds: Record<string, FeedItemsPage>; lists: Record<string, FeedList> } | null = null;
	#initialRender = true;
	/**
	 * The window the page is first rendered for, the same on the server and in the browser
	 * while it hydrates (`routes/+page.server.ts`); read only while `initialRender`.
	 */
	initialView: InitialView = { height: DEFAULT_VIEW_HEIGHT, deck: false };

	/**
	 * Takes the dashboard the page was rendered with (`routes/+page.server.ts`), on the server
	 * and again in the browser while hydrating, so both render the same. Its feeds' items and
	 * lists seed the widgets' stores (`feedSeed`, `listSeed`) until `hydrated` is called.
	 */
	start(initial: InitialDashboard): void {
		if ('error' in initial) {
			this.error = initial.error;
			this.status = 'error';
			return;
		}
		const { feeds, lists, ...loaded } = initial.snapshot;
		this.#seeds = { feeds, lists };
		this.#take(loaded);
	}

	/**
	 * Whether the page is still showing what the server rendered: always on the server, and in
	 * the browser until `hydrated`. Rendering may not depend on the browser's window meanwhile,
	 * or it would differ from the server's.
	 */
	get initialRender(): boolean {
		return this.#initialRender;
	}

	/** Ends the initial render: later widgets load their feeds themselves. */
	hydrated(): void {
		this.#initialRender = false;
		this.#seeds = null;
	}

	/** The newest items of a feed as the page was rendered, while it is hydrating. */
	feedSeed(feedId: string): FeedItemsPage | undefined {
		return this.#seeds?.feeds[feedId];
	}

	/** A list source's list as the page was rendered, while it is hydrating. */
	listSeed(feedId: string): FeedList | undefined {
		return this.#seeds?.lists[feedId];
	}

	/**
	 * Loads the dashboard. Without an id the user's first dashboard is used
	 * (multi-dashboard routing can pass one explicitly).
	 */
	async load(dashboardId?: string): Promise<void> {
		this.status = 'loading';
		this.error = null;
		try {
			this.#take(await fetchDashboard(api, dashboardId));
		} catch (error) {
			this.error = errorMessage(error);
			this.status = 'error';
		}
	}

	#take({ dashboard, widgets, sources }: LoadedDashboard): void {
		this.dashboard = dashboard;
		this.widgets = widgets;
		this.sources = sources;
		this.error = null;
		this.status = 'ready';
		this.#growToMinSizes();
	}

	/**
	 * Keeps the dashboard `dashboardId` in step with the server until the returned function is
	 * called: it reloads when the subscription starts (so nothing saved before it is missed) and
	 * whenever another client (another tab) saves the dashboard or its widgets. Call it from an
	 * `$effect`.
	 */
	sync(dashboardId: string): () => void {
		return untrack(() =>
			realtime.subscribeDashboard(dashboardId, (message) => {
				if (message.type === 'dashboard_changed' && message.origin === CLIENT_ID) return;
				if (this.dashboard?.id === dashboardId) void this.refresh();
			})
		);
	}

	/**
	 * Reloads the dashboard and its widgets from the server, keeping what this tab has not saved
	 * yet (layouts waiting for their debounced save). While this tab's own changes are on their
	 * way to the server it waits for them, and a reload that one overlapped is done again, so
	 * a response never undoes a change made meanwhile.
	 */
	async refresh(): Promise<void> {
		const dashboard = this.dashboard;
		if (!dashboard || this.status !== 'ready') return;
		if (this.#refreshing || this.#writes > 0) {
			this.#refreshDue = true;
			return;
		}
		this.#refreshing = true;
		this.#refreshDue = false;
		const started = this.#writesStarted;
		try {
			const detail = await api.dashboard(dashboard.id);
			if (this.dashboard?.id !== dashboard.id) return;
			if (this.#writesStarted !== started) {
				this.#refreshDue = true;
				return;
			}
			this.#apply(detail.dashboard, detail.widgets);
		} catch {
			// Nothing to tell: the next change, or reconnecting, reloads again.
		} finally {
			this.#refreshing = false;
			if (this.#refreshDue && this.#writes === 0) void this.refresh();
		}
	}

	/** Takes the server's dashboard and widgets, keeping unsaved layouts and unchanged widgets. */
	#apply(dashboard: Dashboard, widgets: readonly Widget[]): void {
		const current = new Map(this.widgets.map((w) => [w.id, w]));
		const ids = new Set(widgets.map((w) => w.id));
		for (const id of this.#pendingLayout.keys()) {
			if (!ids.has(id)) this.#pendingLayout.delete(id);
		}
		this.dashboard = dashboard;
		this.widgets = widgets.map((widget) => {
			const pending = this.#pendingLayout.get(widget.id);
			const next = pending ? { ...widget, layout: pending } : widget;
			const old = current.get(widget.id);
			// The same object for an unchanged widget, so nothing showing it updates.
			return old && JSON.stringify(old) === JSON.stringify(next) ? old : next;
		});
	}

	/** Counts `request` as a write until it settles (see `refresh`). */
	async #write<T>(request: Promise<T>): Promise<T> {
		this.#writes += 1;
		this.#writesStarted += 1;
		try {
			return await request;
		} finally {
			this.#writes -= 1;
			if (this.#writes === 0 && this.#refreshDue && !this.#refreshing) void this.refresh();
		}
	}

	/** Whether the layout is locked: no adding, moving or resizing widgets. */
	get locked(): boolean {
		return this.dashboard?.locked ?? false;
	}

	/** Locks or unlocks the layout. Applied at once; reverted if the server rejects it. */
	setLocked(locked: boolean): Promise<void> {
		return this.#setField('locked', locked);
	}

	/**
	 * Grows widgets smaller than their type's minimum size, which may have grown since they
	 * were placed, and saves them. The grid would otherwise grow them on its own, over their
	 * neighbours. They stay within the columns the widgets reach, or a 1080p screen's if that
	 * is further: not this screen's, which the server rendering the page does not know.
	 */
	#growToMinSizes(): void {
		const fitted = fitMinSizes(
			this.widgets.map((w) => ({ id: w.id, layout: w.layout, minSize: this.minSizeOf(w.kind) })),
			{ columns: Math.max(DEFAULT_SCREEN_COLUMNS, this.#usedColumns()), rows: GRID_ROWS }
		);
		if (fitted) this.applyLayout([...fitted].map(([id, layout]) => ({ id, layout })));
	}

	/** Gap around each widget on the desktop grid. */
	get widgetMargin(): WidgetMargin {
		return this.dashboard?.widget_margin ?? 'small';
	}

	/** Sets the gap around widgets. Applied at once; reverted if the server rejects it. */
	setWidgetMargin(margin: WidgetMargin): Promise<void> {
		return this.#setField('widget_margin', margin);
	}

	/** Corner rounding of each widget. */
	get widgetRadius(): WidgetRadius {
		return this.dashboard?.widget_radius ?? 'small';
	}

	/** Sets the corner rounding of widgets. Applied at once; reverted if the server rejects it. */
	setWidgetRadius(radius: WidgetRadius): Promise<void> {
		return this.#setField('widget_radius', radius);
	}

	/** Whether feed widgets slide new items in instead of showing them at once. */
	get animateArrivals(): boolean {
		return this.dashboard?.animate_arrivals ?? false;
	}

	/** Turns the arrival animation on or off. Applied at once; reverted if the server rejects it. */
	setAnimateArrivals(animate: boolean): Promise<void> {
		return this.#setField('animate_arrivals', animate);
	}

	/** Length of the arrival animation, in ms (see `ARRIVAL_MS`). */
	get arrivalMs(): number {
		return this.dashboard?.arrival_ms ?? ARRIVAL_MS.default;
	}

	/** Sets the length of the arrival animation. Applied at once; reverted if the server rejects it. */
	setArrivalMs(ms: number): Promise<void> {
		return this.#setField('arrival_ms', ms);
	}

	/** Whether animated images in feed galleries play on their own (else they show a still frame). */
	get autoplayAnimations(): boolean {
		return this.dashboard?.autoplay_animations ?? false;
	}

	/** Turns autoplay of animated images on or off. Applied at once; reverted if the server rejects it. */
	setAutoplayAnimations(autoplay: boolean): Promise<void> {
		return this.#setField('autoplay_animations', autoplay);
	}

	/** Whether media a source marks as explicit shows blurred until it is clicked. */
	get blurExplicit(): boolean {
		return this.dashboard?.blur_explicit ?? true;
	}

	/** Turns the blur of explicit media on or off. Applied at once; reverted if the server rejects it. */
	setBlurExplicit(blur: boolean): Promise<void> {
		return this.#setField('blur_explicit', blur);
	}

	/**
	 * Whether a post that came with a translation shows it in place of its text at first; a
	 * post's own button switches it either way.
	 */
	get translatePosts(): boolean {
		return this.dashboard?.translate_posts ?? true;
	}

	/** Turns the translation of posts on or off. Applied at once; reverted if the server rejects it. */
	setTranslatePosts(translate: boolean): Promise<void> {
		return this.#setField('translate_posts', translate);
	}

	/** Colour theme of the page while it shows the dashboard. */
	get theme(): DashboardTheme {
		return this.dashboard?.theme ?? DEFAULT_THEME;
	}

	/** Sets the colour theme. Applied at once; reverted if the server rejects it. */
	setTheme(theme: DashboardTheme): Promise<void> {
		return this.#setField('theme', theme);
	}

	/**
	 * Changes one dashboard field optimistically. A later change of the same field wins over
	 * an earlier request's failure. Nothing is taken from the response: the field is set
	 * already, and the response's other fields are the server's when it answered, older than
	 * any change this tab has made since (its name or another setting, whose own request may
	 * still be on its way). Changes saved elsewhere come through `refresh`.
	 */
	async #setField<K extends OptimisticField>(field: K, value: Dashboard[K]): Promise<void> {
		const dashboard = this.#requireDashboard();
		const previous = dashboard[field];
		this.dashboard = { ...dashboard, [field]: value };
		try {
			await this.#write(api.updateDashboard(dashboard.id, { [field]: value } as UpdateDashboard));
		} catch (error) {
			if (this.dashboard?.id === dashboard.id && this.dashboard[field] === value) {
				this.dashboard = { ...this.dashboard, [field]: previous };
			}
			throw error;
		}
	}

	source(id: string | undefined): SourceMeta | undefined {
		return id === undefined ? undefined : this.sources.find((s) => s.id === id);
	}

	async addWidget({ size, minSize = size, area, columns, ...input }: NewWidget): Promise<Widget> {
		const dashboard = this.#requireDashboard();
		if (dashboard.locked) throw new Error('The dashboard is locked. Unlock it to add widgets.');
		const occupied = this.widgets.map((w) => w.layout);
		const areaSize = area && { w: Math.max(area.w, minSize.w), h: Math.max(area.h, minSize.h) };
		// The grid on this screen: the columns it shows, or up to the rightmost widget.
		const grid = Math.max(currentScreenColumns(), this.#usedColumns());
		// Always room for the area itself (it may be only partly visible) and the widget.
		const reach = Math.min(
			MAX_COLUMNS,
			Math.max(columns ?? grid, area ? area.x + area.w : 0, areaSize?.w ?? 0)
		);
		const layout =
			(area && areaSize && slotCovering(occupied, area, areaSize, reach, GRID_ROWS)) ??
			(size.w <= reach ? findFreeSlot(occupied, size.w, size.h, reach, GRID_ROWS) : null) ??
			findFreeSlot(occupied, size.w, size.h, grid, GRID_ROWS);
		if (!layout) {
			throw new Error('There is no room for this widget. Make space on the dashboard first.');
		}
		const widget = await this.#write(api.createWidget(dashboard.id, { ...input, layout }));
		this.widgets = [...this.widgets, widget];
		return widget;
	}

	/** Renames the dashboard. The name shows once the server has it, as it keeps it (trimmed). */
	async renameDashboard(name: string): Promise<void> {
		const dashboard = this.#requireDashboard();
		const updated = await this.#write(api.updateDashboard(dashboard.id, { name }));
		// Only the name: the response's other fields may be older than changes made meanwhile.
		if (this.dashboard?.id === updated.id) {
			this.dashboard = { ...this.dashboard, name: updated.name };
		}
	}

	async updateWidget(id: string, patch: UpdateWidget): Promise<Widget> {
		const updated = await this.#write(api.updateWidget(id, patch));
		// Keep the local layout: it may hold unsaved drag/resize changes.
		this.widgets = this.widgets.map((w) => (w.id === id ? { ...updated, layout: w.layout } : w));
		return updated;
	}

	async removeWidget(id: string): Promise<void> {
		const index = this.widgets.findIndex((w) => w.id === id);
		const removed = this.widgets[index];
		const pending = this.#pendingLayout.get(id);
		this.widgets = this.widgets.filter((w) => w.id !== id);
		this.#pendingLayout.delete(id);
		try {
			await this.#write(api.deleteWidget(id));
		} catch (error) {
			// Put back only this widget: other changes made meanwhile stay.
			if (removed && !this.widgets.some((w) => w.id === id)) {
				this.widgets = this.widgets.toSpliced(Math.min(index, this.widgets.length), 0, removed);
				if (pending && !this.#pendingLayout.has(id)) this.#pendingLayout.set(id, pending);
			}
			throw error;
		}
	}

	/** Records positions reported by the grid and schedules a save. */
	applyLayout(changes: readonly LayoutItem[]): void {
		const byId = new Map(changes.map((c) => [c.id, c.layout]));
		let changed = false;
		let rejected = false;
		const next = this.widgets.map((widget) => {
			const layout = byId.get(widget.id);
			if (!layout || sameLayout(layout, widget.layout)) return widget;
			if (!isValidLayout(layout, GRID_BOUNDS)) {
				// The server would reject it, and with it every save it rides along with.
				rejected = true;
				return widget;
			}
			changed = true;
			this.#pendingLayout.set(widget.id, layout);
			return { ...widget, layout };
		});
		if (rejected) this.reportError('A widget is too large or too far down to save its position.');
		if (!changed) return;
		this.widgets = next;
		// A page rendered on the server saves nothing: the browser does, once it takes over.
		if (!browser) return;
		clearTimeout(this.#saveTimer);
		this.#saveTimer = setTimeout(() => void this.flushLayout(), LAYOUT_SAVE_DELAY_MS);
	}

	/** Saves pending layout changes now. `keepalive` lets it finish during page unload. */
	async flushLayout(keepalive = false): Promise<void> {
		clearTimeout(this.#saveTimer);
		// Wait for the save in flight, so an older layout never lands after a newer one.
		// On unload there is no time to wait: send at once.
		if (!keepalive) {
			while (this.#saving) await this.#saving;
		}
		const dashboard = this.dashboard;
		if (!dashboard || this.#pendingLayout.size === 0) return;
		const items = [...this.#pendingLayout].map(([id, layout]) => ({ id, layout }));
		this.#pendingLayout.clear();
		const save = this.#saveLayout(dashboard.id, items, keepalive);
		this.#saving = save;
		try {
			await save;
		} finally {
			if (this.#saving === save) this.#saving = null;
		}
	}

	async #saveLayout(dashboardId: string, items: LayoutItem[], keepalive: boolean): Promise<void> {
		try {
			await this.#write(api.saveLayout(dashboardId, { items }, keepalive));
		} catch (error) {
			// The server rejected the request itself: sending it again cannot succeed.
			const rejected = error instanceof ApiError && error.status >= 400 && error.status < 500;
			if (!rejected) {
				// Retry with the next change, using each widget's layout as it is *now*:
				// the one captured in `items` may be older than a later save.
				for (const { id } of items) {
					const current = this.widgets.find((w) => w.id === id)?.layout;
					if (current && !this.#pendingLayout.has(id)) this.#pendingLayout.set(id, current);
				}
			}
			this.reportError(`Could not save the layout: ${errorMessage(error)}`);
		}
	}

	/** Columns from the left edge to the right edge of the rightmost widget. */
	#usedColumns(): number {
		return Math.max(0, ...this.widgets.map((w) => w.layout.x + w.layout.w));
	}

	#requireDashboard(): Dashboard {
		if (!this.dashboard) throw new Error('Dashboard is not loaded.');
		return this.dashboard;
	}
}

export const [getDashboard, setDashboard, hasDashboard] = createContext<DashboardStore>();
