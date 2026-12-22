<!-- The results of a poll in an item (a `FeedPoll`, read with `feedPoll` in `poll.ts`), as a bar
     chart: one row per option, its bar filled to its share of the votes, with its emoji, label,
     votes and percentage. The leading option's bar is stronger and its label bold; once voting
     has ended it also gets a check. Below them, the total and when voting ends ("Ends in 3
     hours", "Ended 2 days ago", the date in a tooltip). Read-only: there is no voting. Where a
     row is too narrow for the label beside the numbers, the numbers wrap below it. A bar
     fills with `clip-path`, not `width`, so a change of votes eases without layout. -->
<script lang="ts">
	import CircleCheck from '@lucide/svelte/icons/circle-check';

	import SimpleTooltip from '#lib/components/SimpleTooltip.svelte';
	import EmojiText from '#lib/emoji/EmojiText.svelte';
	import { clock, formatCount, formatDateTime } from '#lib/time.svelte.ts';
	import { cn } from '#lib/utils.ts';
	import { formatVotes, pollTiming, type ShownPoll } from './poll';

	interface Props {
		poll: ShownPoll;
		class?: string;
	}

	let { poll, class: className }: Props = $props();

	const timing = $derived(poll.endsAt ? pollTiming(poll.endsAt, clock.now) : undefined);
</script>

<section aria-label="Poll results" class={cn('@container flex flex-col gap-1.5', className)}>
	<ul class="flex flex-col gap-1">
		{#each poll.options as option, index (index)}
			<li
				class="relative flex min-h-8 flex-wrap items-center gap-x-2 overflow-hidden rounded-md bg-muted/60 px-2.5 py-1 text-sm"
			>
				{#if option.share !== undefined}
					<div
						class={[
							'absolute inset-0 transition-[clip-path] duration-500 ease-out motion-reduce:transition-none',
							option.leading ? 'bg-primary/20' : 'bg-muted-foreground/15'
						]}
						style:clip-path="inset(0 {100 - option.share * 100}% 0 0 round var(--radius-md))"
						aria-hidden="true"
					></div>
				{/if}
				<span class={['relative min-w-12 flex-1 break-words', option.leading && 'font-semibold']}>
					{#if option.emoji}<EmojiText
							text={option.emoji}
						/>{/if}{#if option.emoji && option.label}&nbsp;{/if}{#if option.label}<EmojiText
							text={option.label}
						/>{/if}{#if option.leading && timing?.ended}&nbsp;<CircleCheck
							class="inline size-3.5 align-[-0.125em]"
							aria-hidden="true"
						/><span class="sr-only">, most votes</span>{/if}
				</span>
				{#if option.votes !== undefined}
					<span
						class="relative hidden shrink-0 text-muted-foreground type-figure @[16rem]:inline"
						aria-hidden="true"
					>
						{formatCount(option.votes)}
					</span>
					<span class="sr-only">, {formatVotes(option.votes)},</span>
					<span
						class={[
							'relative ml-auto min-w-[4ch] shrink-0 text-right type-figure',
							!option.leading && 'text-muted-foreground'
						]}
					>
						{option.percent}%
					</span>
				{/if}
			</li>
		{/each}
	</ul>
	{#if poll.total !== undefined || timing}
		<p class="flex flex-wrap items-baseline gap-x-1.5 text-dim-foreground type-figure">
			{#if poll.total !== undefined}
				<span>{formatVotes(poll.total)}</span>
			{/if}
			{#if poll.total !== undefined && timing}
				<span aria-hidden="true">·</span>
			{/if}
			{#if poll.endsAt && timing}
				<SimpleTooltip content={formatDateTime(poll.endsAt)} tabindex={-1}>
					{#snippet child({ props: { type: _button, ...props } })}
						<!-- `type` is meant for a <button> trigger; this element has none. -->
						<time {...props} datetime={poll.endsAt}>{timing.text}</time>
					{/snippet}
				</SimpleTooltip>
			{/if}
		</p>
	{/if}
</section>
