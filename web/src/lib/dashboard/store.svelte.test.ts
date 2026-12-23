import { beforeEach, describe, expect, it, vi } from 'vitest';

import type * as Client from '#lib/api/client.ts';
import type * as Realtime from '#lib/api/realtime.svelte.ts';
import type { Dashboard, DashboardDetail, GridLayout, Widget } from '#lib/api/types.ts';

vi.mock('#lib/api/client.ts', async (importOriginal) => {
	const original = await importOriginal<typeof Client>();
	return {
		...original,
		api: {
			dashboard: vi.fn<typeof Client.api.dashboard>(),
			updateWidget: vi.fn<typeof Client.api.updateWidget>(),
			createWidget: vi.fn<typeof Client.api.createWidget>(),
			deleteWidget: vi.fn<typeof Client.api.deleteWidget>(),
			updateDashboard: vi.fn<typeof Client.api.updateDashboard>(),
			saveLayout: vi.fn<typeof Client.api.saveLayout>()
		}
	};
});

vi.mock('#lib/api/realtime.svelte.ts', () => ({
	realtime: { subscribeDashboard: vi.fn<typeof Realtime.realtime.subscribeDashboard>() }
}));

const { ApiError, CLIENT_ID, api } = await import('#lib/api/client.ts');
const { realtime } = await import('#lib/api/realtime.svelte.ts');
const { DashboardStore } = await import('./store.svelte');

const fetchDashboard = vi.mocked(api.dashboard);
const updateWidget = vi.mocked(api.updateWidget);
const subscribeDashboard = vi.mocked(realtime.subscribeDashboard);
const createWidget = vi.mocked(api.createWidget);
const deleteWidget = vi.mocked(api.deleteWidget);
const updateDashboard = vi.mocked(api.updateDashboard);
const saveLayout = vi.mocked(api.saveLayout);

const at = (x: number, y = 0): GridLayout => ({ x, y, w: 4, h: 4 });
const widget = (id: string, layout: GridLayout): Widget =>
	({ id, dashboard_id: 'd1', kind: 'clock', title: id, layout, settings: {} }) as Widget;

function deferred() {
	let resolve!: () => void;
	let reject!: (error: unknown) => void;
	const promise = new Promise<void>((res, rej) => {
		resolve = res;
		reject = rej;
	});
	return { promise, resolve, reject };
}

let store: InstanceType<typeof DashboardStore>;
let errors: string[];

/** Puts the page on a screen `width` pixels wide, with a window no wider. */
function screenWidth(width: number) {
	Object.defineProperty(window.screen, 'availWidth', { value: width, configurable: true });
	Object.defineProperty(window, 'innerWidth', { value: width, configurable: true });
}

beforeEach(() => {
	// A 1080p screen: 48 columns.
	screenWidth(1920);
	fetchDashboard.mockReset();
	updateWidget.mockReset();
	subscribeDashboard.mockReset();
	createWidget.mockReset();
	deleteWidget.mockReset();
	updateDashboard.mockReset();
	saveLayout.mockReset();
	store = new DashboardStore();
	store.dashboard = {
		id: 'd1',
		name: 'Main',
		locked: false,
		widget_margin: 'none',
		widget_radius: 'medium',
		animate_arrivals: false,
		arrival_ms: 300,
		autoplay_animations: false,
		blur_explicit: true,
		translate_posts: true,
		theme: 'system'
	} as Dashboard;
	store.widgets = [widget('a', at(0)), widget('b', at(4))];
	store.status = 'ready';
	errors = [];
	store.reportError = (message) => errors.push(message);
});

describe('setLocked', () => {
	it('locks at once and keeps the lock the server confirms', async () => {
		const request = deferred();
		updateDashboard.mockReturnValue(
			request.promise.then(() => ({ id: 'd1', name: 'Main', locked: true }) as Dashboard)
		);
		const locking = store.setLocked(true);
		expect(store.locked).toBe(true);
		request.resolve();
		await locking;
		expect(updateDashboard).toHaveBeenCalledWith('d1', { locked: true });
		expect(store.locked).toBe(true);
	});

	it('reverts when the server rejects it', async () => {
		updateDashboard.mockRejectedValue(new Error('offline'));
		await expect(store.setLocked(true)).rejects.toThrow('offline');
		expect(store.locked).toBe(false);
	});
});

describe('setWidgetMargin', () => {
	it('applies at once and keeps what the server confirms', async () => {
		const request = deferred();
		updateDashboard.mockReturnValue(
			request.promise.then(() => ({ ...store.dashboard!, widget_margin: 'large' }))
		);
		const saving = store.setWidgetMargin('large');
		expect(store.widgetMargin).toBe('large');
		request.resolve();
		await saving;
		expect(updateDashboard).toHaveBeenCalledWith('d1', { widget_margin: 'large' });
		expect(store.widgetMargin).toBe('large');
	});

	it('reverts when the server rejects it', async () => {
		updateDashboard.mockRejectedValue(new Error('offline'));
		await expect(store.setWidgetMargin('small')).rejects.toThrow('offline');
		expect(store.widgetMargin).toBe('none');
	});

	it('lets a later choice win over an earlier response', async () => {
		const first = deferred();
		const second = deferred();
		updateDashboard
			.mockReturnValueOnce(
				first.promise.then(() => ({ ...store.dashboard!, widget_margin: 'small' }))
			)
			.mockReturnValueOnce(
				second.promise.then(() => ({ ...store.dashboard!, widget_margin: 'large' }))
			);
		const saving1 = store.setWidgetMargin('small');
		const saving2 = store.setWidgetMargin('large');
		first.resolve();
		await saving1;
		expect(store.widgetMargin).toBe('large');
		second.resolve();
		await saving2;
		expect(store.widgetMargin).toBe('large');
	});

	it('keeps a later choice when an earlier request fails', async () => {
		const first = deferred();
		updateDashboard
			.mockReturnValueOnce(first.promise.then(() => store.dashboard!))
			.mockResolvedValueOnce({ ...store.dashboard!, widget_margin: 'large' });
		const saving1 = store.setWidgetMargin('small');
		await store.setWidgetMargin('large');
		first.reject(new Error('offline'));
		await expect(saving1).rejects.toThrow('offline');
		expect(store.widgetMargin).toBe('large');
	});
});

describe('setWidgetRadius', () => {
	it('applies at once and keeps what the server confirms', async () => {
		const request = deferred();
		updateDashboard.mockReturnValue(
			request.promise.then(() => ({ ...store.dashboard!, widget_radius: 'none' }))
		);
		const saving = store.setWidgetRadius('none');
		expect(store.widgetRadius).toBe('none');
		request.resolve();
		await saving;
		expect(updateDashboard).toHaveBeenCalledWith('d1', { widget_radius: 'none' });
		expect(store.widgetRadius).toBe('none');
	});

	it('reverts when the server rejects it', async () => {
		updateDashboard.mockRejectedValue(new Error('offline'));
		await expect(store.setWidgetRadius('large')).rejects.toThrow('offline');
		expect(store.widgetRadius).toBe('medium');
	});

	it('keeps a margin change made while it saves', async () => {
		const request = deferred();
		// The server handled the radius first, so its response still has the old margin.
		const radiusSaved = { ...store.dashboard!, widget_radius: 'small' } as Dashboard;
		updateDashboard
			.mockReturnValueOnce(request.promise.then(() => radiusSaved))
			.mockResolvedValueOnce({ ...radiusSaved, widget_margin: 'large' });
		const saving = store.setWidgetRadius('small');
		await store.setWidgetMargin('large');
		request.resolve();
		await saving;
		expect(store.widgetRadius).toBe('small');
		expect(store.widgetMargin).toBe('large');
	});
});

describe('arrival animation', () => {
	it('applies both settings at once and saves each on its own', async () => {
		updateDashboard.mockImplementation(async (_id, patch) => ({ ...store.dashboard!, ...patch }));
		const animating = store.setAnimateArrivals(true);
		const timing = store.setArrivalMs(800);
		expect(store.animateArrivals).toBe(true);
		expect(store.arrivalMs).toBe(800);
		await Promise.all([animating, timing]);
		expect(updateDashboard).toHaveBeenCalledWith('d1', { animate_arrivals: true });
		expect(updateDashboard).toHaveBeenCalledWith('d1', { arrival_ms: 800 });
		expect(store.animateArrivals).toBe(true);
		expect(store.arrivalMs).toBe(800);
	});

	it('reverts when the server rejects it', async () => {
		updateDashboard.mockRejectedValue(new Error('offline'));
		await expect(store.setArrivalMs(1200)).rejects.toThrow('offline');
		expect(store.arrivalMs).toBe(300);
		await expect(store.setAnimateArrivals(true)).rejects.toThrow('offline');
		expect(store.animateArrivals).toBe(false);
	});

	it('keeps a speed change made while the switch saves', async () => {
		const request = deferred();
		const switched = { ...store.dashboard!, animate_arrivals: true } as Dashboard;
		updateDashboard
			.mockReturnValueOnce(request.promise.then(() => switched))
			.mockResolvedValueOnce({ ...switched, arrival_ms: 500 });
		const saving = store.setAnimateArrivals(true);
		await store.setArrivalMs(500);
		request.resolve();
		await saving;
		expect(store.animateArrivals).toBe(true);
		expect(store.arrivalMs).toBe(500);
	});
});

describe('animation autoplay', () => {
	it('is off by default, applies at once and saves', async () => {
		expect(store.autoplayAnimations).toBe(false);
		updateDashboard.mockImplementation(async (_id, patch) => ({ ...store.dashboard!, ...patch }));
		const saving = store.setAutoplayAnimations(true);
		expect(store.autoplayAnimations).toBe(true);
		await saving;
		expect(updateDashboard).toHaveBeenCalledWith('d1', { autoplay_animations: true });
		expect(store.autoplayAnimations).toBe(true);
	});

	it('reverts when the server rejects it', async () => {
		updateDashboard.mockRejectedValue(new Error('offline'));
		await expect(store.setAutoplayAnimations(true)).rejects.toThrow('offline');
		expect(store.autoplayAnimations).toBe(false);
	});
});

describe('explicit media blur', () => {
	it('is on by default, applies at once and saves', async () => {
		expect(new DashboardStore().blurExplicit).toBe(true);
		expect(store.blurExplicit).toBe(true);
		updateDashboard.mockImplementation(async (_id, patch) => ({ ...store.dashboard!, ...patch }));
		const saving = store.setBlurExplicit(false);
		expect(store.blurExplicit).toBe(false);
		await saving;
		expect(updateDashboard).toHaveBeenCalledWith('d1', { blur_explicit: false });
		expect(store.blurExplicit).toBe(false);
	});

	it('reverts when the server rejects it', async () => {
		updateDashboard.mockRejectedValue(new Error('offline'));
		await expect(store.setBlurExplicit(false)).rejects.toThrow('offline');
		expect(store.blurExplicit).toBe(true);
	});
});

describe('post translation', () => {
	it('is on by default, applies at once and saves', async () => {
		expect(new DashboardStore().translatePosts).toBe(true);
		expect(store.translatePosts).toBe(true);
		updateDashboard.mockImplementation(async (_id, patch) => ({ ...store.dashboard!, ...patch }));
		const saving = store.setTranslatePosts(false);
		expect(store.translatePosts).toBe(false);
		await saving;
		expect(updateDashboard).toHaveBeenCalledWith('d1', { translate_posts: false });
		expect(store.translatePosts).toBe(false);
	});

	it('reverts when the server rejects it', async () => {
		updateDashboard.mockRejectedValue(new Error('offline'));
		await expect(store.setTranslatePosts(false)).rejects.toThrow('offline');
		expect(store.translatePosts).toBe(true);
	});
});

describe('theme', () => {
	it('follows the system by default, applies at once and saves', async () => {
		expect(store.theme).toBe('system');
		updateDashboard.mockImplementation(async (_id, patch) => ({ ...store.dashboard!, ...patch }));
		const saving = store.setTheme('obsidian');
		expect(store.theme).toBe('obsidian');
		await saving;
		expect(updateDashboard).toHaveBeenCalledWith('d1', { theme: 'obsidian' });
		expect(store.theme).toBe('obsidian');
	});

	it('reverts when the server rejects it', async () => {
		updateDashboard.mockRejectedValue(new Error('offline'));
		await expect(store.setTheme('obsidian')).rejects.toThrow('offline');
		expect(store.theme).toBe('system');
	});
});

describe('renameDashboard', () => {
	it('takes the name as the server keeps it', async () => {
		updateDashboard.mockResolvedValue({ ...store.dashboard!, name: 'Work' });
		await store.renameDashboard('  Work  ');
		expect(updateDashboard).toHaveBeenCalledWith('d1', { name: '  Work  ' });
		expect(store.dashboard?.name).toBe('Work');
	});

	it('keeps a lock made while it saves', async () => {
		const before = store.dashboard!;
		const rename = deferred();
		updateDashboard
			.mockReturnValueOnce(rename.promise.then(() => ({ ...before, name: 'Work' })))
			.mockResolvedValueOnce({ ...before, name: 'Work', locked: true });
		const renaming = store.renameDashboard('Work');
		await store.setLocked(true);
		// The rename was saved first: its answer still has the dashboard unlocked.
		rename.resolve();
		await renaming;
		expect(store.dashboard?.name).toBe('Work');
		expect(store.locked).toBe(true);
	});

	it('keeps a name set while a setting saves', async () => {
		const before = store.dashboard!;
		const margin = deferred();
		updateDashboard
			.mockReturnValueOnce(margin.promise.then(() => ({ ...before, widget_margin: 'large' })))
			.mockResolvedValueOnce({ ...before, widget_margin: 'large', name: 'Work' });
		const saving = store.setWidgetMargin('large');
		await store.renameDashboard('Work');
		margin.resolve();
		await saving;
		expect(store.dashboard?.name).toBe('Work');
		expect(store.widgetMargin).toBe('large');
	});
});

/** Widgets of a slot's width and the grid's height, side by side from the left. */
const slots = (count: number) =>
	Array.from({ length: count }, (_, i) => widget(`s${i}`, { x: 12 * i, y: 0, w: 12, h: 24 }));

describe('addWidget', () => {
	it('refuses to add to a locked dashboard', async () => {
		store.dashboard = { ...store.dashboard!, locked: true };
		await expect(store.addWidget({ kind: 'clock', size: { w: 2, h: 2 } })).rejects.toThrow(
			'locked'
		);
		expect(createWidget).not.toHaveBeenCalled();
	});

	it('adds a widget at its smallest size with the clicked cell as its top left', async () => {
		createWidget.mockImplementation(async (_id, input) => widget('c', input.layout));
		await store.addWidget({
			kind: 'clock',
			size: { w: 6, h: 8 },
			minSize: { w: 3, h: 6 },
			area: { x: 10, y: 2, w: 1, h: 1 }
		});
		expect(createWidget).toHaveBeenLastCalledWith('d1', {
			kind: 'clock',
			layout: { x: 10, y: 2, w: 3, h: 6 }
		});
	});

	it('adds a widget over a dragged area, grown to its smallest size', async () => {
		createWidget.mockImplementation(async (_id, input) => widget('c', input.layout));
		const add = (area: GridLayout) =>
			store.addWidget({ kind: 'clock', size: { w: 6, h: 8 }, minSize: { w: 3, h: 6 }, area });

		await add({ x: 10, y: 2, w: 9, h: 12 });
		expect(createWidget).toHaveBeenLastCalledWith('d1', {
			kind: 'clock',
			layout: { x: 10, y: 2, w: 9, h: 12 }
		});

		store.widgets = store.widgets.slice(0, 2);
		await add({ x: 10, y: 2, w: 5, h: 3 });
		expect(createWidget).toHaveBeenLastCalledWith('d1', {
			kind: 'clock',
			layout: { x: 10, y: 2, w: 5, h: 6 }
		});
	});

	it('keeps a widget added at a cell within the reachable columns', async () => {
		createWidget.mockImplementation(async (_id, input) => widget('c', input.layout));
		await store.addWidget({
			kind: 'clock',
			size: { w: 6, h: 8 },
			minSize: { w: 3, h: 6 },
			area: { x: 11, y: 0, w: 1, h: 1 },
			columns: 12
		});
		expect(createWidget).toHaveBeenLastCalledWith('d1', {
			kind: 'clock',
			layout: { x: 9, y: 0, w: 3, h: 6 }
		});
	});

	it('adds a widget without a cell at its default size', async () => {
		createWidget.mockImplementation(async (_id, input) => widget('c', input.layout));
		await store.addWidget({ kind: 'clock', size: { w: 6, h: 8 }, minSize: { w: 3, h: 6 } });
		expect(createWidget).toHaveBeenLastCalledWith('d1', {
			kind: 'clock',
			layout: { x: 8, y: 0, w: 6, h: 8 }
		});
	});

	const slot = { kind: 'clock', size: { w: 12, h: 24 } };

	it('has room for as many widgets side by side as the screen shows', async () => {
		createWidget.mockImplementation(async (_id, input) => widget('c', input.layout));
		// A 1080p screen holds four default widgets...
		store.widgets = slots(3);
		await store.addWidget(slot);
		expect(createWidget).toHaveBeenLastCalledWith('d1', {
			kind: 'clock',
			layout: { x: 36, y: 0, w: 12, h: 24 }
		});
		store.widgets = slots(4);
		await expect(store.addWidget(slot)).rejects.toThrow('no room');

		// ...and a 1440p screen a fifth, beside the same four.
		screenWidth(2560);
		await store.addWidget(slot);
		expect(createWidget).toHaveBeenLastCalledWith('d1', {
			kind: 'clock',
			layout: { x: 48, y: 0, w: 12, h: 24 }
		});
	});

	it('reaches as far as widgets placed on a wider screen', async () => {
		createWidget.mockImplementation(async (_id, input) => widget('c', input.layout));
		// Placed on a 1440p screen, with a gap; shown on a 1080p one.
		store.widgets = [...slots(3), widget('far', { x: 48, y: 0, w: 12, h: 24 })];
		await store.addWidget(slot);
		expect(createWidget).toHaveBeenLastCalledWith('d1', {
			kind: 'clock',
			layout: { x: 36, y: 0, w: 12, h: 24 }
		});
		store.widgets = [...store.widgets.slice(0, 4), widget('gap', { x: 36, y: 0, w: 12, h: 24 })];
		await expect(store.addWidget(slot)).rejects.toThrow('no room');
	});

	it('prefers the columns in view to the rest of the screen', async () => {
		createWidget.mockImplementation(async (_id, input) => widget('c', input.layout));
		// A window half the screen wide: 24 columns in view, the first of them taken.
		store.widgets = [widget('a', { x: 0, y: 0, w: 12, h: 24 })];
		const add = () => store.addWidget({ ...slot, area: { x: 3, y: 0, w: 1, h: 1 }, columns: 24 });
		await add();
		expect(createWidget).toHaveBeenLastCalledWith('d1', {
			kind: 'clock',
			layout: { x: 12, y: 0, w: 12, h: 24 }
		});
		await add();
		expect(createWidget).toHaveBeenLastCalledWith('d1', {
			kind: 'clock',
			layout: { x: 24, y: 0, w: 12, h: 24 }
		});
	});
});

describe('removeWidget', () => {
	it('restores only the removed widget when the delete fails', async () => {
		const request = deferred();
		deleteWidget.mockReturnValue(request.promise);
		const removal = store.removeWidget('a');
		expect(store.widgets.map((w) => w.id)).toEqual(['b']);

		// Meanwhile b moves.
		store.applyLayout([{ id: 'b', layout: at(8) }]);
		request.reject(new Error('offline'));
		await expect(removal).rejects.toThrow('offline');

		expect(store.widgets.map((w) => [w.id, w.layout.x])).toEqual([
			['a', 0],
			['b', 8]
		]);
	});
});

describe('flushLayout', () => {
	it('saves one at a time and retries with the current layout', async () => {
		const first = deferred();
		saveLayout.mockReturnValueOnce(first.promise).mockResolvedValue(undefined);

		store.applyLayout([{ id: 'a', layout: at(1) }]);
		const save1 = store.flushLayout();
		store.applyLayout([{ id: 'a', layout: at(2) }]);
		const save2 = store.flushLayout();
		await Promise.resolve();
		expect(saveLayout).toHaveBeenCalledTimes(1);

		first.reject(new ApiError(0, 'network', 'offline'));
		await Promise.all([save1, save2]);
		expect(saveLayout).toHaveBeenCalledTimes(2);
		expect(saveLayout.mock.calls[1]?.[1].items).toEqual([{ id: 'a', layout: at(2) }]);

		// The failed save's old position is never sent again.
		await store.flushLayout();
		expect(saveLayout).toHaveBeenCalledTimes(2);
		expect(errors).toHaveLength(1);
	});

	it('does not retry a layout the server rejected', async () => {
		saveLayout.mockRejectedValueOnce(new ApiError(400, 'bad_request', 'layout is too tall'));
		store.applyLayout([{ id: 'a', layout: at(1) }]);
		await store.flushLayout();
		store.applyLayout([{ id: 'b', layout: at(9) }]);
		await store.flushLayout();
		expect(saveLayout.mock.calls[1]?.[1].items).toEqual([{ id: 'b', layout: at(9) }]);
	});
});

describe('applyLayout', () => {
	it('does not queue a layout the server would reject', async () => {
		store.applyLayout([{ id: 'a', layout: { x: 0, y: 20_000, w: 4, h: 4 } }]);
		store.applyLayout([{ id: 'a', layout: { x: 190, y: 0, w: 4, h: 4 } }]);
		await store.flushLayout();
		expect(saveLayout).not.toHaveBeenCalled();
		expect(errors).toHaveLength(2);
		expect(store.widgets[0]?.layout).toEqual(at(0));
	});

	it('queues a layout beyond the columns this screen shows', async () => {
		saveLayout.mockResolvedValue();
		const far = { x: 180, y: 0, w: 12, h: 24 };
		store.applyLayout([{ id: 'a', layout: far }]);
		await store.flushLayout();
		expect(saveLayout.mock.calls[0]?.[1].items).toEqual([{ id: 'a', layout: far }]);
		expect(errors).toEqual([]);
	});
});

/** The server's copy: the store's dashboard and widgets, changed by `change`. */
function server(change: Partial<DashboardDetail> = {}): DashboardDetail {
	return { dashboard: store.dashboard!, widgets: store.widgets, ...change };
}

describe('refresh', () => {
	it('takes changes saved elsewhere', async () => {
		const [a] = store.widgets;
		fetchDashboard.mockResolvedValue(
			server({
				dashboard: { ...store.dashboard!, name: 'Renamed', locked: true },
				widgets: [a!, widget('c', at(8))]
			})
		);
		await store.refresh();
		expect(fetchDashboard).toHaveBeenCalledWith('d1');
		expect(store.dashboard?.name).toBe('Renamed');
		expect(store.locked).toBe(true);
		expect(store.widgets.map((w) => w.id)).toEqual(['a', 'c']);
	});

	it('keeps unchanged widgets as they are', async () => {
		const [a] = store.widgets;
		fetchDashboard.mockResolvedValue(
			server({ widgets: [{ ...a! }, { ...store.widgets[1]!, title: 'New' }] })
		);
		await store.refresh();
		expect(store.widgets[0]).toBe(a);
		expect(store.widgets[1]?.title).toBe('New');
	});

	it('keeps layouts not saved yet', async () => {
		saveLayout.mockResolvedValue();
		store.applyLayout([{ id: 'a', layout: at(1) }]);
		fetchDashboard.mockResolvedValue(
			server({ widgets: [widget('a', at(0)), widget('b', at(12))] })
		);
		await store.refresh();
		expect(store.widgets.map((w) => w.layout)).toEqual([at(1), at(12)]);
		await store.flushLayout();
		expect(saveLayout.mock.calls[0]?.[1].items).toEqual([{ id: 'a', layout: at(1) }]);
	});

	it('waits for its own changes to reach the server', async () => {
		const request = deferred();
		updateWidget.mockReturnValue(request.promise.then(() => widget('a', at(0))));
		const updating = store.updateWidget('a', { title: 'Mine' });
		fetchDashboard.mockResolvedValue(server());
		await store.refresh();
		expect(fetchDashboard).not.toHaveBeenCalled();
		request.resolve();
		await updating;
		await vi.waitFor(() => expect(fetchDashboard).toHaveBeenCalledTimes(1));
	});

	it('reloads again when its own change overlapped a reload', async () => {
		const stale = deferred();
		fetchDashboard
			.mockReturnValueOnce(stale.promise.then(() => server({ widgets: [] })))
			.mockResolvedValueOnce(server({ widgets: [store.widgets[0]!] }));
		const refreshing = store.refresh();
		deleteWidget.mockResolvedValue();
		await store.removeWidget('b');
		stale.resolve();
		await refreshing;
		// The stale copy (fetched before the removal was answered) is not applied...
		await vi.waitFor(() => expect(fetchDashboard).toHaveBeenCalledTimes(2));
		// ...the fresh one is.
		await vi.waitFor(() => expect(store.widgets.map((w) => w.id)).toEqual(['a']));
	});

	it('runs one reload at a time and one more for changes meanwhile', async () => {
		const first = deferred();
		fetchDashboard
			.mockReturnValueOnce(first.promise.then(() => server()))
			.mockResolvedValue(server());
		const refreshing = store.refresh();
		void store.refresh();
		void store.refresh();
		expect(fetchDashboard).toHaveBeenCalledTimes(1);
		first.resolve();
		await refreshing;
		await vi.waitFor(() => expect(fetchDashboard).toHaveBeenCalledTimes(2));
	});
});

describe('sync', () => {
	it('reloads when subscribed and on changes from other tabs, not its own', async () => {
		const stop = vi.fn<() => void>();
		let handler: Realtime.DashboardHandler | undefined;
		subscribeDashboard.mockImplementation((_id, h) => {
			handler = h;
			return stop;
		});
		fetchDashboard.mockResolvedValue(server());
		const unsubscribe = store.sync('d1');
		expect(subscribeDashboard).toHaveBeenCalledWith('d1', expect.any(Function));

		handler!({ type: 'dashboard_subscribed', dashboard_id: 'd1' });
		await vi.waitFor(() => expect(fetchDashboard).toHaveBeenCalledTimes(1));
		handler!({ type: 'dashboard_changed', dashboard_id: 'd1', origin: CLIENT_ID });
		await Promise.resolve();
		expect(fetchDashboard).toHaveBeenCalledTimes(1);
		handler!({ type: 'dashboard_changed', dashboard_id: 'd1', origin: 'other-tab' });
		await vi.waitFor(() => expect(fetchDashboard).toHaveBeenCalledTimes(2));
		handler!({ type: 'dashboard_changed', dashboard_id: 'd1', origin: null });
		await vi.waitFor(() => expect(fetchDashboard).toHaveBeenCalledTimes(3));

		unsubscribe();
		expect(stop).toHaveBeenCalled();
	});
});

/** The layouts, by id, of a store started with `widgets` whose types are at least 8 by 6. */
function startedLayouts(widgets: Widget[]) {
	const fresh = new DashboardStore();
	fresh.minSizeOf = () => ({ w: 8, h: 6 });
	fresh.start({
		snapshot: { dashboard: store.dashboard!, widgets, sources: [], feeds: {}, lists: {} }
	});
	return Object.fromEntries(fresh.widgets.map((w) => [w.id, w.layout]));
}

describe('start', () => {
	const page = { items: [], next_cursor: null };
	const list = { items: [], updated_at: null };

	it('takes the dashboard the page was rendered with, and its seeds until hydrated', () => {
		const fresh = new DashboardStore();
		fresh.start({
			snapshot: {
				dashboard: store.dashboard!,
				widgets: store.widgets,
				sources: [],
				feeds: { f1: page },
				lists: { l1: list }
			}
		});
		expect(fresh.status).toBe('ready');
		expect(fresh.dashboard?.id).toBe('d1');
		expect(fresh.widgets.map((w) => w.id)).toEqual(['a', 'b']);
		expect(fresh.initialRender).toBe(true);
		expect(fresh.feedSeed('f1')).toBe(page);
		expect(fresh.listSeed('l1')).toBe(list);
		expect(fresh.feedSeed('l1')).toBeUndefined();

		fresh.hydrated();
		expect(fresh.initialRender).toBe(false);
		expect(fresh.feedSeed('f1')).toBeUndefined();
		expect(fresh.listSeed('l1')).toBeUndefined();
	});

	it('grows widgets under their minimum size, within the columns the widgets reach', () => {
		// In place where there is room; a 1080p screen's columns at least.
		expect(startedLayouts([widget('a', { x: 40, y: 0, w: 4, h: 6 })])).toEqual({
			a: { x: 40, y: 0, w: 8, h: 6 }
		});
		// At the edge of those columns it shifts left rather than widen the dashboard...
		expect(startedLayouts([widget('a', { x: 44, y: 0, w: 4, h: 6 })])).toEqual({
			a: { x: 40, y: 0, w: 8, h: 6 }
		});
		// ...unless the dashboard is that wide already.
		expect(
			startedLayouts([
				widget('a', { x: 44, y: 0, w: 4, h: 6 }),
				widget('b', { x: 48, y: 6, w: 12, h: 6 })
			])
		).toEqual({ a: { x: 44, y: 0, w: 8, h: 6 }, b: { x: 48, y: 6, w: 12, h: 6 } });
	});

	it('shows why the server could not load the dashboard', () => {
		const fresh = new DashboardStore();
		fresh.start({ error: 'Could not reach the Overlord server.' });
		expect(fresh.status).toBe('error');
		expect(fresh.error).toBe('Could not reach the Overlord server.');
	});
});
