<!--
	A count, in its compact form ("1.2K") unless `format` writes it another way. While the
	dashboard animates new items, a change of it rolls: the characters that changed give way to
	the new ones, upward when the count grew and downward when it fell, over the dashboard's
	`arrival_ms`. At rest it is plain text, so a feed's rows carry nothing for it. Nothing rolls as the count first shows, when a change is
	too small to show ("34.1K" either way), in a feed's row out of view or under reduced motion.
-->
<script lang="ts">
	import { untrack } from 'svelte';
	import { prefersReducedMotion } from 'svelte/motion';

	import { arrivalDuration } from '#lib/dashboard/arrival.ts';
	import { getDashboard, hasDashboard } from '#lib/dashboard/store.svelte.ts';
	import { formatCount } from '#lib/time.svelte.ts';
	import { countRoll, type CountRoll } from './count';
	import { useRowView } from './row-view';

	interface Props {
		value: number;
		/** How the count is written. */
		format?: (value: number) => string;
	}

	let { value, format = formatCount }: Props = $props();

	const dashboard = hasDashboard() ? getDashboard() : null;
	const row = useRowView();
	const text = $derived(format(value));

	/** The change being shown; none at rest. */
	let roll = $state.raw<CountRoll | null>(null);
	/** The count as last shown. */
	let shown = untrack(() => ({ text, value }));

	// Before the DOM is updated, so the new text never shows without its roll.
	$effect.pre(() => {
		const next = text;
		untrack(() => {
			if (next === shown.text) return;
			const animate = dashboard?.animateArrivals && row.drawn && !prefersReducedMotion.current;
			roll = animate ? countRoll(shown.text, next, value > shown.value) : null;
			shown = { text: next, value };
		});
	});

	/** Rolls an element in from `from` or out to `to` (shares of its height). No fade: the
	 * line's clip hides what has left it, and two half-faded figures passing are hard to see. */
	function travel(element: HTMLElement, from: number, to: number): Animation {
		const keyframes = [from, to].map((y) => ({ transform: `translateY(${y * 100}%)` }));
		return element.animate(keyframes, {
			duration: arrivalDuration(dashboard?.arrivalMs),
			// `cubicOut`, as the feed's arrivals.
			easing: 'cubic-bezier(0.33, 1, 0.68, 1)',
			fill: 'forwards'
		});
	}

	// Both read their state once: a change meanwhile makes the elements anew (`#key`).
	function rollIn(element: HTMLElement) {
		return untrack(() => {
			const animation = travel(element, roll?.up ? 1 : -1, 0);
			animation.onfinish = () => (roll = null);
			return () => animation.cancel();
		});
	}

	function rollOut(element: HTMLElement) {
		return untrack(() => {
			const animation = travel(element, 0, roll?.up ? -1 : 1);
			return () => animation.cancel();
		});
	}
</script>

<!--
	No whitespace between the parts: it would show. The clip is of the line's height alone: a
	longer text that leaves may reach past a shorter one's end.
-->
{#if roll}
	{#key roll}
		{roll.start}<span class="relative inline-block [clip-path:inset(0_-4ch)]">
			<span class="inline-block" {@attach rollIn}>{roll.after}</span><span
				class="absolute start-0 top-0 select-none"
				aria-hidden="true"
				{@attach rollOut}
			>
				{roll.before}
			</span>
		</span>{roll.end}
	{/key}
{:else}
	{text}
{/if}
