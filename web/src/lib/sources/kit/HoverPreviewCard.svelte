<!-- The card that previews what a line of a post points to, whichever kind it is
     (`ProfilePreview`, `PostPreview`): a shadcn HoverCard beside what was rested on. When it
     opens and closes is `hoverPreview`'s to say (`hover-preview.svelte.ts`). The pointer may go
     into it and use its links; none of it is needed, since what it previews can be opened from
     what was rested on, so for the keyboard and screen readers it describes that and takes no
     focus. It closes once that is out of sight (scrolled out of its widget, which clips it), and
     when the media viewer opens, as a click on a picture in the card has it do. -->
<script lang="ts">
	import type { Snippet } from 'svelte';

	import * as HoverCard from '#lib/components/ui/hover-card/index.ts';
	import { cn } from '#lib/utils.ts';
	import { hoverPreview } from './hover-preview.svelte.ts';
	import { mediaViewer } from './viewer.svelte.ts';

	interface Props {
		/** Ids of what in the card describes what was rested on, a space apart. */
		describedBy: string;
		side?: 'top' | 'bottom';
		class?: string;
		children: Snippet;
	}

	let { describedBy, side = 'bottom', class: className, children }: Props = $props();

	const shown = $derived(hoverPreview.shown);

	// The viewer goes over the page, and shows what was picked in the card.
	$effect(() => {
		if (mediaViewer.open) hoverPreview.close();
	});

	$effect(() => {
		if (!shown || !hoverPreview.open) return;
		const { trigger, anchor } = shown;
		// Beside what describes it already: the tooltip of a button.
		const others = (trigger.getAttribute('aria-describedby') ?? '').split(' ').filter(Boolean);
		trigger.setAttribute('aria-describedby', [...others, describedBy].join(' '));
		const sight = new IntersectionObserver((entries) => {
			if (!entries.at(-1)?.isIntersecting) hoverPreview.close();
		});
		sight.observe(anchor);
		return () => {
			const ids = (trigger.getAttribute('aria-describedby') ?? '').split(' ');
			const left = ids.filter((id) => id && !describedBy.split(' ').includes(id));
			if (left.length > 0) trigger.setAttribute('aria-describedby', left.join(' '));
			else trigger.removeAttribute('aria-describedby');
			sight.disconnect();
		};
	});
</script>

{#if shown}
	{#key shown}
		<!-- The delays are `hoverPreview`'s, and so are the pointer's comings and goings: Bits' own
		     trigger would open the card for a name that slides in under a still pointer, and call a
		     link to a profile a button. -->
		<HoverCard.Root
			bind:open={
				() => hoverPreview.open,
				(open) => {
					if (!open) hoverPreview.close();
				}
			}
			onOpenChangeComplete={(open) => {
				if (!open) hoverPreview.closed();
			}}
			closeDelay={0}
		>
			<HoverCard.Content
				role="tooltip"
				customAnchor={shown.anchor}
				{side}
				align="start"
				collisionPadding={8}
				class={cn('@container max-w-[calc(100vw-1rem)] p-0', className)}
				onpointerenter={() => hoverPreview.hold()}
				onpointerleave={() => hoverPreview.release()}
				onEscapeKeydown={() => hoverPreview.dismiss()}
			>
				{@render children()}
			</HoverCard.Content>
		</HoverCard.Root>
	{/key}
{/if}
