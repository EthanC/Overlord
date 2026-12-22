// WebSocket client for `/api/v1/ws`: one shared connection, per-feed and
// per-dashboard subscriptions, automatic reconnect with backoff. See server
// `realtime/protocol.rs` for the protocol.

import { API_BASE } from './client';
import type { ClientMessage, DashboardMessage, FeedMessage, ServerMessage } from './types';

/** Must match `PROTOCOL_VERSION` in `server/src/realtime/protocol.rs`. */
export const PROTOCOL_VERSION = 1;

export type ConnectionState = 'connecting' | 'open' | 'reconnecting' | 'offline';
export type FeedHandler = (message: FeedMessage) => void;
export type DashboardHandler = (message: DashboardMessage) => void;

const MAX_BACKOFF_MS = 30_000;

export class RealtimeClient {
	state = $state<ConnectionState>('connecting');

	#url: () => string;
	#socket: WebSocket | null = null;
	#handlers = new Map<string, Set<FeedHandler>>();
	#dashboardHandlers = new Map<string, Set<DashboardHandler>>();
	#attempt = 0;
	#timer: ReturnType<typeof setTimeout> | undefined;
	#running = false;

	constructor(url: () => string = defaultUrl) {
		this.#url = url;
	}

	/** Opens the connection (idempotent). */
	start() {
		if (this.#running) return;
		this.#running = true;
		window.addEventListener('online', this.#wake);
		document.addEventListener('visibilitychange', this.#wake);
		this.#connect();
	}

	stop() {
		this.#running = false;
		clearTimeout(this.#timer);
		window.removeEventListener('online', this.#wake);
		document.removeEventListener('visibilitychange', this.#wake);
		const socket = this.#socket;
		this.#socket = null;
		socket?.close();
	}

	/**
	 * Receives messages for `feedId` until the returned function is called.
	 * The server answers each (re)subscription with `subscribed`.
	 */
	subscribe(feedId: string, handler: FeedHandler): () => void {
		let handlers = this.#handlers.get(feedId);
		if (!handlers) {
			handlers = new Set();
			this.#handlers.set(feedId, handlers);
			this.#send({ type: 'subscribe', feeds: [feedId] });
		}
		handlers.add(handler);

		return () => {
			const current = this.#handlers.get(feedId);
			if (!current?.delete(handler) || current.size > 0) return;
			this.#handlers.delete(feedId);
			this.#send({ type: 'unsubscribe', feeds: [feedId] });
		};
	}

	/**
	 * Receives messages for the dashboard `dashboardId` until the returned function is called:
	 * `dashboard_subscribed` on each (re)subscription, then `dashboard_changed` whenever it or
	 * its widgets are saved.
	 */
	subscribeDashboard(dashboardId: string, handler: DashboardHandler): () => void {
		let handlers = this.#dashboardHandlers.get(dashboardId);
		if (!handlers) {
			handlers = new Set();
			this.#dashboardHandlers.set(dashboardId, handlers);
			this.#send({ type: 'subscribe_dashboard', dashboard_id: dashboardId });
		}
		handlers.add(handler);

		return () => {
			const current = this.#dashboardHandlers.get(dashboardId);
			if (!current?.delete(handler) || current.size > 0) return;
			this.#dashboardHandlers.delete(dashboardId);
			this.#send({ type: 'unsubscribe_dashboard', dashboard_id: dashboardId });
		};
	}

	#connect() {
		clearTimeout(this.#timer);
		this.state = this.#attempt === 0 ? 'connecting' : 'reconnecting';
		const socket = new WebSocket(this.#url());
		this.#socket = socket;

		socket.addEventListener('open', () => {
			this.#attempt = 0;
			this.state = 'open';
			const feeds = [...this.#handlers.keys()];
			if (feeds.length > 0) this.#send({ type: 'subscribe', feeds });
			for (const dashboardId of this.#dashboardHandlers.keys()) {
				this.#send({ type: 'subscribe_dashboard', dashboard_id: dashboardId });
			}
		});
		socket.addEventListener('message', (event) => {
			if (typeof event.data === 'string') this.#dispatch(event.data);
		});
		socket.addEventListener('error', () => socket.close());
		socket.addEventListener('close', () => {
			if (this.#socket !== socket) return;
			this.#socket = null;
			if (!this.#running) return;
			this.state = navigator.onLine ? 'reconnecting' : 'offline';
			this.#scheduleReconnect();
		});
	}

	#scheduleReconnect() {
		const base = Math.min(MAX_BACKOFF_MS, 1000 * 2 ** this.#attempt);
		this.#attempt += 1;
		this.#timer = setTimeout(() => this.#connect(), base * (0.8 + Math.random() * 0.4));
	}

	/** Reconnects right away when the tab becomes visible or the network returns. */
	#wake = () => {
		if (!this.#running || this.#socket || document.visibilityState !== 'visible') return;
		this.#attempt = 0;
		this.#connect();
	};

	#send(message: ClientMessage) {
		if (this.#socket?.readyState === WebSocket.OPEN) this.#socket.send(JSON.stringify(message));
	}

	#dispatch(raw: string) {
		let message: ServerMessage;
		try {
			message = JSON.parse(raw) as ServerMessage;
		} catch {
			return;
		}
		if (message.type === 'hello') {
			if (message.protocol !== PROTOCOL_VERSION) {
				console.warn(`Overlord: server protocol ${message.protocol}, client ${PROTOCOL_VERSION}`);
			}
			return;
		}
		if (message.type === 'error' && message.feed_id === null) {
			console.warn('Overlord realtime error:', message.message);
			return;
		}
		if (message.type === 'dashboard_subscribed' || message.type === 'dashboard_changed') {
			for (const handler of this.#dashboardHandlers.get(message.dashboard_id) ?? []) {
				handler(message);
			}
			return;
		}
		const feedMessage = message as FeedMessage;
		for (const handler of this.#handlers.get(feedMessage.feed_id) ?? []) handler(feedMessage);
	}
}

function defaultUrl(): string {
	const protocol = location.protocol === 'https:' ? 'wss:' : 'ws:';
	return `${protocol}//${location.host}${API_BASE}/ws`;
}

/** The app-wide connection. Started by the root layout. */
export const realtime = new RealtimeClient();
