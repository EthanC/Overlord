import { describe, expect, it } from 'vitest';

import type { FeedStatus } from '#lib/api/types.ts';

import { lightDetail, lightStatus } from './light';

const NOW = Date.parse('2026-01-01T00:00:00Z');

const status = (
	state: FeedStatus['state'],
	message: string | null = null,
	/** Seconds from now. */
	due: number | null = null
): FeedStatus => ({
	state,
	message,
	due_at: due === null ? null : new Date(NOW + due * 1000).toISOString(),
	updated_at: '2026-01-01T00:00:00Z'
});

const detail = (...args: Parameters<typeof status>) => lightDetail(status(...args), NOW);

describe('lightDetail', () => {
	it('counts down to the next refresh of a working feed', () => {
		expect(detail('ok', null, 92)).toBe('Next refresh in 1m 32s.');
		expect(detail('ok', null, 0)).toBe('Refreshing.');
		expect(detail('ok')).toBe('Live.');
	});

	it('says what holds a stalled feed up and counts down to its end', () => {
		const limit = 'Encountered a rate-limit from X.';
		expect(detail('warning', limit, 581)).toBe(`${limit} Expected to reset in 9m 41s.`);
		expect(detail('warning', limit, -3)).toBe(`${limit} Expected to reset at the next refresh.`);
		expect(detail('warning', limit)).toBe(limit);
	});

	it('states the error of a failing feed and counts down to the next attempt', () => {
		expect(detail('error', 'connection refused', 12)).toBe(
			'connection refused. Next attempt in 12s.'
		);
		expect(detail('error', 'Source crashed; restarting', -1)).toBe(
			'Source crashed; restarting. Retrying.'
		);
		expect(detail('error', "Unknown source 'x'")).toBe("Unknown source 'x'.");
	});

	it('has words for a feed that has no state to show yet', () => {
		expect(lightDetail(null, NOW)).toBe('Connecting.');
		expect(detail('starting')).toBe('Starting.');
		expect(detail('idle')).toBe('Not running.');
	});
});

describe('lightStatus', () => {
	it('shows the feed as stalled while the connection is lost', () => {
		const ok = status('ok', null, 60);
		expect(lightStatus(ok, true)).toBe(ok);
		const lost = lightStatus(ok, false);
		expect(lost?.state).toBe('warning');
		expect(lightDetail(lost, NOW)).toBe('Connection to the server lost. Reconnecting.');
	});

	it('keeps an error, and what is not known yet', () => {
		const failing = status('error', 'boom');
		expect(lightStatus(failing, false)).toBe(failing);
		expect(lightStatus(null, false)).toBeNull();
	});
});
