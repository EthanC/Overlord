import { flushSync, tick } from 'svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { clock, formatAge, formatCountdown, formatNumber, secondClock } from './time.svelte';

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

describe('formatNumber', () => {
	it("writes a count in full, as the reader's locale does", () => {
		expect(formatNumber(999)).toBe('999');
		expect(formatNumber(1_234_567)).toBe((1_234_567).toLocaleString());
	});
});

/** The time as a reader with this locale and time zone sees it. */
async function readBy(locale: string, timeZone: string): Promise<string> {
	vi.unstubAllGlobals();
	const { DateTimeFormat, NumberFormat, RelativeTimeFormat } = Intl;
	vi.stubGlobal('Intl', {
		NumberFormat,
		RelativeTimeFormat,
		DateTimeFormat: class extends DateTimeFormat {
			constructor(_: undefined, options: Intl.DateTimeFormatOptions) {
				super(locale, { ...options, timeZone });
			}
		}
	});
	vi.resetModules();
	const { formatZonedTime } = await import('./time.svelte');
	// The space before AM or PM is a narrow no-break one.
	return formatZonedTime(Date.UTC(2026, 0, 1, 19, 2, 31)).replace(/\s/g, ' ');
}

describe('formatZonedTime', () => {
	afterEach(() => {
		vi.unstubAllGlobals();
		vi.resetModules();
	});

	it("follows the reader's 12- or 24-hour clock and names the time zone", async () => {
		expect(await readBy('en-US', 'America/New_York')).toBe('2:02:31 PM EST');
		expect(await readBy('en-GB', 'Europe/London')).toBe('19:02:31 GMT');
	});
});
