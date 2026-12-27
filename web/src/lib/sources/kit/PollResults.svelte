<!-- The results of a poll in an item (a `FeedPoll`, read with `feedPoll` in `poll.ts`), as a bar
     chart: one row per option, its bar filled to its share of the votes, with its emoji, label,
     votes and percentage. The leading option's bar is stronger and its label bold; once voting
     has ended it also gets a check. Below them, the total and when voting ends ("Ends in 3
     hours", "Ended 2 days ago", the date in a tooltip). Read-only: there is no voting. Where a
     row is too narrow for the label beside the numbers, the numbers wrap below it. A bar
     fills with `clip-path`, not `width`, so a change of votes eases without layout; the votes
     and their total roll, as a post's counts do (`RollingCount`). An option with a picture has
     it as a thumbnail before its bar (`PollPicture`), which opens the media viewer on the poll's
     pictures; in such a poll the rows are as high as a thumbnail, and an option without a
     picture keeps its place empty, so the bars line up. -->
<script lang="ts">
	import CircleCheck from '@lucide/svelte/icons/circle-check';

	import SimpleTooltip from '#lib/components/SimpleTooltip.svelte';
	import EmojiText from '#lib/emoji/EmojiText.svelte';
	import { clock, formatDateTime, formatNumber } from '#lib/time.svelte.ts';
	import { cn } from '#lib/utils.ts';
	import { formatVotes, pollTiming, votesNoun, type ShownPoll } from './poll';
	import PollPicture from './PollPicture.svelte';
	import RollingCount from './RollingCount.svelte';
	import { mediaViewer } from './viewer.svelte.ts';

	interface Props {
		poll: ShownPoll;
		/** Link to the post the poll belongs to, already checked (`httpUrl`): the viewer copies it. */
		postUrl?: string;
		class?: string;
	}

	let { poll, postUrl, class: className }: Props = $props();

	const timing = $derived(poll.endsAt ? pollTiming(poll.endsAt, clock.now) : undefined);
</script>

<section aria-label="Poll results" class={cn('@container flex flex-col gap-1.5', className)}>
	<ul class="flex flex-col gap-1">
		{#each poll.options as option, index (index)}
			{const image = $derived(
				option.imageIndex === undefined ? undefined : poll.images?.[option.imageIndex]
			)}
			<li class="flex gap-1.5">
				{#if image}
					<PollPicture
						{image}
						name={option.label ?? option.emoji ?? `Option ${index + 1}`}
						onopen={() => mediaViewer.show(poll.images ?? [], option.imageIndex, { postUrl })}
					/>
				{:else if poll.images}
					<span class="size-10 shrink-0 rounded-md bg-muted/60" aria-hidden="true"></span>
				{/if}
				<div
					class={[
						'relative flex min-w-0 flex-1 flex-wrap items-center gap-x-2 overflow-hidden rounded-md bg-muted/60 px-2.5 py-1 text-sm',
						poll.images ? 'min-h-10' : 'min-h-8'
					]}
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
						{#if option.emoji}<EmojiText text={option.emoji} />{/if}{#if
							option.emoji && option.label
						}
							&nbsp;
						{/if}{#if option.label}<EmojiText text={option.label} />{/if}{#if
							option.leading && timing?.ended
						}
							&nbsp;<CircleCheck class="inline size-3.5 align-[-0.125em]" aria-hidden="true" /><span
								class="sr-only"
							>
								, most votes
							</span>
						{/if}
					</span>
					{#if option.votes !== undefined}
						<span
							class="relative hidden shrink-0 text-muted-foreground type-figure @[16rem]:inline"
							aria-hidden="true"
						>
							<RollingCount value={option.votes} />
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
				</div>
			</li>
		{/each}
	</ul>
	{#if poll.total !== undefined || timing}
		<p class="flex flex-wrap items-baseline gap-x-1.5 text-dim-foreground type-figure">
			{#if poll.total !== undefined}
				<span>
					<RollingCount value={poll.total} format={formatNumber} />
					{votesNoun(poll.total)}
				</span>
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
