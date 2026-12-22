import { flushSync, tick } from 'svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { clock, formatAge, formatClock, formatCountdown, secondClock } from './time.svelte';

/** What `$app/env` says: tests run as the browser unless one says otherwise. */
const env = vi.hoisted(() => ({ browser: true }));
vi.mock('$app/env', () => ({
	get browser() {
		return env.browser;
	}
}));

const START = Date.parse('2026-01-01T00:00:00Z');
const DAY = 24 * 3600 * 1000;

afterEach(() => {
	vi.useRealTimers();
	env.browser = true;
});

describe('clock', () => {
	it('reads the time itself on the server, where nothing ticks', () => {
		vi.useFakeTimers({ now: START });
		env.browser = false;
		expect(clock.now).toBe(START);

		// The renderer has run for three days: a post from five minutes ago is not "now".
		vi.setSystemTime(START + 3 * DAY);
		expect(clock.now).toBe(START + 3 * DAY);
		const posted = new Date(START + 3 * DAY - 5 * 60_000).toISOString();
		expect(formatAge(posted, clock.now)).toBe('5m');
	});

	it('ticks in the browser while an effect reads it', () => {
		vi.useFakeTimers({ now: START });
		let seen = 0;
		const stop = $effect.root(() => {
			$effect(() => {
				seen = clock.now;
			});
		});
		flushSync();
		expect(seen).toBe(START);

		vi.advanceTimersByTime(30_000);
		flushSync();
		expect(seen).toBe(START + 30_000);
		stop();
	});

	it('ticks every second for a countdown, and only while one shows', async () => {
		vi.useFakeTimers({ now: START });
		let seen = 0;
		const stop = $effect.root(() => {
			$effect(() => {
				seen = secondClock.now;
			});
		});
		flushSync();
		vi.advanceTimersByTime(1000);
		flushSync();
		expect(seen).toBe(START + 1000);

		stop();
		await tick();
		expect(vi.getTimerCount()).toBe(0);
	});
});

describe('formatCountdown', () => {
	it('counts down in the two largest units', () => {
		expect(formatCountdown(START + 45_000, START)).toBe('45s');
		expect(formatCountdown(START + 60_000, START)).toBe('1m 0s');
		expect(formatCountdown(START + 581_000, START)).toBe('9m 41s');
		expect(formatCountdown(START + 3_900_000, START)).toBe('1h 5m');
	});

	it('shows a second until it has passed, and nothing after', () => {
		expect(formatCountdown(START + 1, START)).toBe('1s');
		expect(formatCountdown(START, START)).toBeNull();
		expect(formatCountdown(START - 5000, START)).toBeNull();
	});
});

describe('formatClock', () => {
	it('gives the local time of day to the second, on a 24-hour clock', () => {
		const afternoon = new Date(2026, 0, 1, 14, 2, 31).getTime();
		const parts = formatClock(afternoon).split(/\D/);
		expect(parts).toEqual(['14', '02', '31']);
		// Midnight is 00, not 24 or 12.
		expect(formatClock(new Date(2026, 0, 1, 0, 5, 9).getTime()).split(/\D/)).toEqual([
			'00',
			'05',
			'09'
		]);
	});
});
