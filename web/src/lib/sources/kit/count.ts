// How a count that changed is shown changing (`RollingCount.svelte`).

/** A count's text going from one value to the next: what stays, and what rolls between. */
export interface CountRoll {
	/** The text before the part that changes, the same in both. */
	start: string;
	before: string;
	after: string;
	/** The text after it, the same in both. */
	end: string;
	/** Whether the count grew. */
	up: boolean;
}

/**
 * What changes when a count goes from the text `before` to `after`: "1.2K" to "1.3K" is the 2
 * alone. The figures are set in a fixed width, so texts of one length keep every other
 * character in place; texts of different lengths line up nowhere and change whole. `null`
 * when they are the same.
 */
export function countRoll(before: string, after: string, up: boolean): CountRoll | null {
	if (before === after) return null;
	if (before.length !== after.length) return { start: '', before, after, end: '', up };
	let from = 0;
	while (before[from] === after[from]) from++;
	let to = before.length;
	while (before[to - 1] === after[to - 1]) to--;
	return {
		start: before.slice(0, from),
		before: before.slice(from, to),
		after: after.slice(from, to),
		end: before.slice(to),
		up
	};
}
