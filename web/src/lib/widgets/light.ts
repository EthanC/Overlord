// What a widget's live light (`LiveLight`) says of its feed: the status it shows, and the words
// of its tooltip.

import type { FeedStatus } from '#lib/api/types.ts';
import { formatCountdown } from '#lib/time.svelte.ts';

/**
 * The status the light shows. Without a connection to the server nothing arrives, whatever the
 * feed was last known to do, so it is stalled; a feed that was failing still shows its error.
 * `null` until the server has said.
 */
export function lightStatus(status: FeedStatus | null, connected: boolean): FeedStatus | null {
	if (status === null || connected || status.state === 'error') return status;
	return {
		state: 'warning',
		message: 'Connection to the server lost. Reconnecting.',
		due_at: null,
		updated_at: status.updated_at
	};
}

/** The tooltip at the time `now`: why the feed is in its state, and the time left until what is due. */
export function lightDetail(status: FeedStatus | null, now: number): string {
	if (status === null) return 'Connecting.';
	const due = status.due_at === null ? null : Date.parse(status.due_at);
	const left = due === null ? null : formatCountdown(due, now);
	switch (status.state) {
		case 'idle':
			return 'Not running.';
		case 'starting':
			return 'Starting.';
		case 'ok':
			if (due === null) return 'Live.';
			return left ? `Next refresh in ${left}.` : 'Refreshing.';
		case 'warning': {
			const cause = sentence(status.message ?? 'Stalled');
			if (due === null) return cause;
			// The source learns that it is over when it next asks.
			return `${cause} Expected to reset ${left ? `in ${left}` : 'at the next refresh'}.`;
		}
		case 'error': {
			const cause = sentence(status.message ?? 'The source is failing');
			if (due === null) return cause;
			return `${cause} ${left ? `Next attempt in ${left}` : 'Retrying'}.`;
		}
	}
}

/** Ends a message with a full stop: an error's text often has none. */
function sentence(text: string): string {
	const trimmed = text.trim();
	return /[.!?…]$/.test(trimmed) ? trimmed : `${trimmed}.`;
}
