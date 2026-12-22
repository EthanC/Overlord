import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import type { FeedItem } from '#lib/api/types.ts';

vi.mock('./sound', () => ({ playChime: vi.fn<(gesture?: boolean) => void>() }));

const { playChime } = await import('./sound');
const { claim, Notifier } = await import('./notifier.svelte');

const chime = vi.mocked(playChime);

const item = (id: number): FeedItem => ({
	id,
	external_id: `e${id}`,
	published_at: new Date(Date.UTC(2026, 0, 1) + id * 1000).toISOString(),
	payload: { text: `Item ${id}` }
});
/** Feed ids unique to each report, since tabs' claims (`claim`) outlast a test. */
let feeds = 0;
const feed = (name: string) => `${name}-${++feeds}`;
const settle = () => new Promise((resolve) => setTimeout(resolve, 0));

/** A stand-in for the browser's `Notification`, recording what is shown. */
const shown: { title: string; options: NotificationOptions }[] = [];
class FakeNotification extends EventTarget {
	static permission: NotificationPermission = 'granted';
	constructor(title: string, options: NotificationOptions) {
		super();
		shown.push({ title, options });
	}
	close() {}
}

beforeEach(() => {
	shown.length = 0;
	chime.mockReset();
	FakeNotification.permission = 'granted';
	vi.stubGlobal('Notification', FakeNotification);
	vi.stubGlobal('isSecureContext', true);
});

afterEach(() => vi.unstubAllGlobals());

describe('Notifier.report', () => {
	it('chimes once for the sound reports of one task', async () => {
		const notifier = new Notifier();
		notifier.report({ feedId: feed('a'), mode: 'sound', title: 'A', items: [item(1)] });
		notifier.report({ feedId: feed('b'), mode: 'sound', title: 'B', items: [item(2)] });
		await settle();
		expect(chime).toHaveBeenCalledTimes(1);
		expect(shown).toEqual([]);
	});

	it('shows one notification per feed, in the strongest mode of its widgets', async () => {
		const notifier = new Notifier();
		const a = feed('a');
		notifier.report({ feedId: a, mode: 'sound', title: 'A', items: [item(1)] });
		notifier.report({ feedId: a, mode: 'on', title: 'A2', items: [item(2), item(1)] });
		await settle();
		expect(chime).not.toHaveBeenCalled();
		expect(shown).toHaveLength(1);
		expect(shown[0]!.title).toBe('A');
		expect(shown[0]!.options).toMatchObject({ body: '2 new items\nItem 2', tag: `overlord:${a}` });
	});

	it('announces an item once', async () => {
		const notifier = new Notifier();
		const a = feed('a');
		notifier.report({ feedId: a, mode: 'sound', title: 'A', items: [item(1)] });
		await settle();
		notifier.report({ feedId: a, mode: 'sound', title: 'A', items: [item(1)] });
		await settle();
		expect(chime).toHaveBeenCalledTimes(1);
	});

	it('shows nothing without permission, and ignores off', async () => {
		FakeNotification.permission = 'denied';
		const notifier = new Notifier();
		notifier.report({ feedId: feed('a'), mode: 'on', title: 'A', items: [item(1)] });
		notifier.report({ feedId: feed('b'), mode: 'off', title: 'B', items: [item(2)] });
		await settle();
		expect(shown).toEqual([]);
		expect(chime).not.toHaveBeenCalled();
	});
});

/** Web Locks for `ifAvailable` requests, which jsdom lacks. */
function fakeLocks() {
	const held = new Set<string>();
	return {
		request(name: string, _options: object, callback: (lock: object | null) => unknown) {
			if (held.has(name)) return Promise.resolve(callback(null));
			held.add(name);
			return Promise.resolve(callback({ name })).finally(() => held.delete(name));
		}
	};
}

describe('Notifier.report with a service worker', () => {
	it('shows notifications through the active registration', async () => {
		const showNotification = vi.fn<ServiceWorkerRegistration['showNotification']>(async () => {});
		const registration = { active: {}, showNotification };
		vi.stubGlobal('navigator', {
			serviceWorker: { getRegistration: async () => registration, ready: Promise.resolve() }
		});
		const notifier = new Notifier();
		const a = feed('a');
		notifier.report({ feedId: a, mode: 'on', title: 'A', items: [item(1)] });
		await settle();
		expect(showNotification).toHaveBeenCalledWith(
			'A',
			expect.objectContaining({ body: 'Item 1', tag: `overlord:${a}` })
		);
		expect(shown).toEqual([]);
	});

	it('falls back to the page when the registration cannot show one', async () => {
		const showNotification = vi.fn<ServiceWorkerRegistration['showNotification']>(async () => {
			throw new TypeError('No active registration');
		});
		vi.stubGlobal('navigator', {
			serviceWorker: {
				getRegistration: async () => ({ active: {}, showNotification }),
				ready: Promise.resolve()
			}
		});
		const notifier = new Notifier();
		notifier.report({ feedId: feed('a'), mode: 'on', title: 'A', items: [item(1)] });
		await settle();
		expect(shown).toHaveLength(1);
	});
});

describe('claim', () => {
	it('lets only the first claim of a key through while it lasts', async () => {
		vi.useFakeTimers();
		vi.stubGlobal('navigator', { locks: fakeLocks() });
		try {
			expect(await claim('k')).toBe(true);
			expect(await claim('k')).toBe(false);
			expect(await claim('other')).toBe(true);
			await vi.advanceTimersByTimeAsync(10_000);
			expect(await claim('k')).toBe(true);
		} finally {
			vi.useRealTimers();
		}
	});

	it('lets every claim through without Web Locks', async () => {
		vi.stubGlobal('navigator', {});
		expect(await claim('k')).toBe(true);
		expect(await claim('k')).toBe(true);
	});
});
