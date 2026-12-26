// Shared clocks: a coarse one for relative timestamps ("5m ago"), one that ticks every second
// for countdowns. Each is one interval for the whole app, running only while something reads it.

import { browser } from '$app/env';
import { createSubscriber } from 'svelte/reactivity';

class Clock {
	#now = Date.now();
	#subscribe: () => void;

	constructor(tickMs: number) {
		this.#subscribe = createSubscriber((update) => {
			this.#now = Date.now();
			const timer = setInterval(() => {
				this.#now = Date.now();
				update();
			}, tickMs);
			return () => clearInterval(timer);
		});
	}

	get now(): number {
		// The page renderer runs for days and nothing ticks there (`createSubscriber` does
		// nothing on the server): each page it renders reads the time itself.
		if (!browser) return Date.now();
		this.#subscribe();
		return this.#now;
	}
}

export const clock = new Clock(30_000);
/** For a countdown. Read it only where one shows: whatever reads it runs again every second. */
export const secondClock = new Clock(1000);

const UNITS: [Intl.RelativeTimeFormatUnit, number][] = [
	['year', 365 * 24 * 3600],
	['month', 30 * 24 * 3600],
	['week', 7 * 24 * 3600],
	['day', 24 * 3600],
	['hour', 3600],
	['minute', 60]
];

/** Compact relative time: "now", "5m", "3h", "2d", then a date. */
export function formatAge(iso: string, now: number): string {
	const seconds = Math.max(0, (now - Date.parse(iso)) / 1000);
	if (seconds < 45) return 'now';
	if (seconds < 3600) return `${Math.round(seconds / 60)}m`;
	if (seconds < 24 * 3600) return `${Math.round(seconds / 3600)}h`;
	if (seconds < 7 * 24 * 3600) return `${Math.round(seconds / 86400)}d`;
	return shortDate.format(Date.parse(iso));
}

// Formatters are built once: constructing an `Intl` formatter costs far more than using one,
// and feeds format several values per row.
const shortDate = new Intl.DateTimeFormat(undefined, { month: 'short', day: 'numeric' });
// The fields `Date.prototype.toLocaleString()` shows by default.
const fullDate = new Intl.DateTimeFormat(undefined, {
	year: 'numeric',
	month: 'numeric',
	day: 'numeric',
	hour: 'numeric',
	minute: '2-digit',
	second: '2-digit'
});
// The time of day as the reader's locale writes it (12 or 24 hours), with the time zone.
const zonedTime = new Intl.DateTimeFormat(undefined, { timeStyle: 'long' });
const monthYear = new Intl.DateTimeFormat(undefined, { month: 'long', year: 'numeric' });
const whole = new Intl.NumberFormat();
const compact = new Intl.NumberFormat(undefined, { notation: 'compact', maximumFractionDigits: 1 });

/** Local time of day in the reader's own format, for a report: "2:02:31 PM EST". */
export function formatZonedTime(time: number): string {
	return zonedTime.format(time);
}

/** The time left until `time`, for a countdown: "45s", "9m 41s", "1h 5m"; `null` once reached. */
export function formatCountdown(time: number, now: number): string | null {
	const seconds = Math.ceil((time - now) / 1000);
	if (seconds <= 0) return null;
	if (seconds < 60) return `${seconds}s`;
	const minutes = Math.floor(seconds / 60);
	if (minutes < 60) return `${minutes}m ${seconds % 60}s`;
	return `${Math.floor(minutes / 60)}h ${minutes % 60}m`;
}

/** Full local date and time, for tooltips. */
export function formatDateTime(iso: string): string {
	return fullDate.format(Date.parse(iso));
}

/** The month a moment is in: "March 2019". */
export function formatMonth(iso: string): string {
	return monthYear.format(Date.parse(iso));
}

const relative = new Intl.RelativeTimeFormat(undefined, { numeric: 'auto' });

/** Long relative time for tooltips and screen readers: "5 minutes ago". */
export function formatRelative(iso: string, now: number): string {
	const seconds = (Date.parse(iso) - now) / 1000;
	for (const [unit, size] of UNITS) {
		if (Math.abs(seconds) >= size) return relative.format(Math.round(seconds / size), unit);
	}
	return relative.format(Math.round(seconds), 'second');
}

/** A count in full, grouped as the reader's locale writes it: 1,234 (1.234 in German). */
export function formatNumber(value: number): string {
	return whole.format(value);
}

/** Compact counts: 999, 1.2K, 34K, 1.5M. */
export function formatCount(value: number): string {
	return compact.format(value);
}
