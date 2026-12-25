<!--
	What Overlord states where a widget's content would be: an empty state, a failing feed, a
	failed load. One line in mono (`type-report`), under a label when it is an error
	("ERROR · 2:02:31 PM EST"), with room for one control after it. No icon and no picture
	(`brand/style-guide.md`, "Imagery").

	`plain` states a fact. `error` adds the label and an outline, both `destructive`; the line
	stays `foreground`, so the error is read in its words and not by its colour.
-->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import type { ClassValue } from 'svelte/elements';

	import { formatZonedTime } from '#lib/time.svelte.ts';
	import { cn } from '#lib/utils.ts';

	interface Props {
		tone?: 'plain' | 'error';
		/** When the error was reported (an ISO time). Without it: when this report first showed. */
		at?: string | null;
		/** One control after the line, such as Retry. */
		action?: Snippet;
		class?: ClassValue;
		/** The line. */
		children: Snippet;
	}

	let { tone = 'plain', at = null, action, class: className, children }: Props = $props();

	/** When the report first showed. Set once the page runs: the server states no time. */
	let shownAt = $state<number | null>(null);
	$effect(() => {
		shownAt = Date.now();
	});

	const time = $derived(at ? Date.parse(at) : shownAt);
</script>

<div
	role="status"
	class={cn(
		'm-2 flex flex-col items-start gap-1 px-3 py-2',
		tone === 'error' && 'rounded-sm border border-destructive',
		className
	)}
>
	{#if tone === 'error'}
		<p class="type-label text-destructive">
			Error{#if time !== null && !Number.isNaN(time)}{' · '}<time
					datetime={new Date(time).toISOString()}
				>
					{formatZonedTime(time)}
				</time>{/if}
		</p>
	{/if}
	<p class="max-w-full min-w-0 break-words type-report">{@render children()}</p>
	{#if action}
		<div class="mt-1">{@render action()}</div>
	{/if}
</div>
