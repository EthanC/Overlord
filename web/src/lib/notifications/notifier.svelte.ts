// Announces new feed items: a chime (`sound`) or a desktop notification (`on`), as the feed
// widget's `notify` setting asks. Feed widgets report the items their store got pushed
// (`FeedStore.onArrival`); reports made in the same task are announced together, once each:
// one chime for all feeds, one notification per feed (replacing that feed's last one). Widgets
// that share a feed announce its items once, in the strongest of their modes, and so do the
// tabs of one browser (`claim`).

import { browser } from '$app/env';

import type { FeedItem } from '#lib/api/types.ts';
import { compareItems } from '#lib/feeds/merge.ts';
import { type NotifyMode, strongerMode } from './mode';
import { playChime } from './sound';
import { arrivalSummary } from './summary';

/**
 * Whether this browser shows desktop notifications: the page's permission, `unsupported`
 * without the Notification API, or `insecure` on a page that is not a secure context (plain
 * HTTP to another machine), where browsers refuse them.
 */
export type NotifyPermission = NotificationPermission | 'unsupported' | 'insecure';

/** Items a widget's feed got pushed, which it was not showing before. */
export interface Arrival {
	feedId: string;
	mode: NotifyMode;
	/** The notification's title (`notificationTitle`). */
	title: string;
	/** Newest first. */
	items: readonly FeedItem[];
}

/** How long a tab keeps its claim on announcing a batch: longer than tabs disagree on it. */
const CLAIM_MS = 10_000;
/** How long a notification waits for a service worker that is still installing. */
const READY_MS = 3000;
/** Items remembered as announced, so a second report of one stays quiet. */
const MAX_REMEMBERED = 2000;

/**
 * Claims announcing `key` among this browser's tabs: `true` in the first tab to ask, `false` in
 * the others while the claim lasts (`CLAIM_MS`). Every tab gets the same pushed items at about
 * the same time, so only one chimes or notifies. Always `true` without Web Locks (insecure
 * pages).
 */
export function claim(key: string): Promise<boolean> {
	const locks = typeof navigator === 'undefined' ? undefined : navigator.locks;
	if (!locks) return Promise.resolve(true);
	return new Promise((resolve) => {
		locks
			.request(key, { ifAvailable: true }, (lock) => {
				resolve(lock !== null);
				if (!lock) return;
				return new Promise((release) => setTimeout(release, CLAIM_MS));
			})
			.catch(() => resolve(true));
	});
}

interface Batch {
	mode: NotifyMode;
	title: string;
	items: Map<number, FeedItem>;
}

export class Notifier {
	/** This browser's notification permission; `null` until `watchPermission` reads it. */
	permission = $state<NotifyPermission | null>(null);

	#pending = new Map<string, Batch>();
	#scheduled = false;
	/** `feedId:itemId` of the items announced, oldest first. */
	#announced = new Set<string>();
	#watching = false;

	/**
	 * Reads the permission and keeps it current. Call it from an effect (it reads the browser);
	 * later calls do nothing.
	 */
	watchPermission(): void {
		if (this.#watching || !browser) return;
		this.#watching = true;
		this.permission = currentPermission();
		void navigator.permissions
			?.query({ name: 'notifications' })
			.then((status) => {
				status.addEventListener('change', () => (this.permission = currentPermission()));
			})
			.catch(() => {});
	}

	/** Asks for permission to show notifications; call it from a click. */
	async requestPermission(): Promise<NotifyPermission> {
		const current = currentPermission();
		if (current !== 'default') return (this.permission = current);
		try {
			await Notification.requestPermission();
		} catch {
			// Older Safari takes a callback and returns nothing; the permission below tells.
		}
		return (this.permission = currentPermission());
	}

	/** Announces `arrival`'s items, with the other reports of this task. */
	report(arrival: Arrival): void {
		if (arrival.mode === 'off' || arrival.items.length === 0) return;
		const batch = this.#pending.get(arrival.feedId);
		if (batch) {
			batch.mode = strongerMode(batch.mode, arrival.mode);
			for (const item of arrival.items) batch.items.set(item.id, item);
		} else {
			this.#pending.set(arrival.feedId, {
				mode: arrival.mode,
				title: arrival.title,
				items: new Map(arrival.items.map((item) => [item.id, item]))
			});
		}
		if (this.#scheduled) return;
		this.#scheduled = true;
		queueMicrotask(() => void this.#flush());
	}

	async #flush(): Promise<void> {
		this.#scheduled = false;
		const batches = [...this.#pending];
		this.#pending.clear();
		const chimes = await Promise.all(
			batches.map(async ([feedId, batch]) => {
				const items = [...batch.items.values()]
					.filter((item) => this.#remember(`${feedId}:${item.id}`))
					.toSorted(compareItems);
				const newest = items[0];
				if (!newest || !(await claim(`overlord-notify:${feedId}:${newest.id}`))) return false;
				if (batch.mode === 'on') await this.#show(feedId, batch.title, items);
				return batch.mode === 'sound';
			})
		);
		if (chimes.some(Boolean)) playChime();
	}

	/** Remembers `key` as announced; `false` if it was already. */
	#remember(key: string): boolean {
		if (this.#announced.has(key)) return false;
		this.#announced.add(key);
		if (this.#announced.size > MAX_REMEMBERED) {
			const oldest = this.#announced.values().next().value;
			if (oldest !== undefined) this.#announced.delete(oldest);
		}
		return true;
	}

	/**
	 * Shows the notification through the service worker (`src/service-worker/`), which also
	 * brings the app forward when it is clicked; without one (not registered yet, or no
	 * service workers here), through `new Notification`.
	 */
	async #show(feedId: string, title: string, items: readonly FeedItem[]): Promise<void> {
		if (currentPermission() !== 'granted') return;
		const summary = arrivalSummary(title, items);
		const options = {
			body: summary.body,
			icon: summary.icon,
			// One notification per feed: a newer one replaces it, and alerts again.
			tag: `overlord:${feedId}`,
			renotify: true
		} as NotificationOptions;
		const registration = await activeRegistration();
		if (registration) {
			try {
				await registration.showNotification(summary.title, options);
				return;
			} catch {
				// Not active after all: try the page's own below.
			}
		}
		try {
			const notification = new Notification(summary.title, options);
			notification.addEventListener('click', () => {
				window.focus();
				notification.close();
			});
		} catch {
			// Chrome on Android shows notifications only through a service worker.
		}
	}
}

/**
 * The page's service worker registration once it is active, waiting up to `READY_MS` for one
 * that is installing; `undefined` without one.
 */
async function activeRegistration(): Promise<ServiceWorkerRegistration | undefined> {
	const container = navigator.serviceWorker as ServiceWorkerContainer | undefined;
	if (!container) return undefined;
	const registration = await container.getRegistration().catch(() => undefined);
	if (!registration || registration.active) return registration;
	return Promise.race([
		container.ready,
		new Promise<undefined>((resolve) => setTimeout(resolve, READY_MS))
	]);
}

function currentPermission(): NotifyPermission {
	if (!window.isSecureContext) return 'insecure';
	if (typeof Notification === 'undefined') return 'unsupported';
	return Notification.permission;
}

/** The page's notifier. It holds no timers or requests until a widget reports to it. */
export const notifier = new Notifier();
