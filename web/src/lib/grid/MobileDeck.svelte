<!--
	Small-screen dashboard: one full-height widget at a time, swiped
	horizontally (scroll snapping). Layout editing is desktop-only.

	Every widget is mounted, so each stays live (a feed announces its new items from any
	page), but each is told whether its page has been reached yet (`DeckPage`): the page
	shown and the ones beside it.
-->
<script lang="ts">
	import type { Snippet } from 'svelte';

	import type { Widget } from '#lib/api/types.ts';
	import { Button } from '#lib/components/ui/button/index.ts';

	import DeckPage from './DeckPage.svelte';
	import { byPosition } from './layout';

	interface Props {
		widgets: Widget[];
		item: Snippet<[Widget]>;
	}

	let { widgets, item }: Props = $props();

	const ordered = $derived(widgets.toSorted(byPosition));
	let scroller = $state<HTMLElement>();
	let index = $state(0);

	function onscroll() {
		if (!scroller || scroller.clientWidth === 0) return;
		index = Math.round(scroller.scrollLeft / scroller.clientWidth);
	}

	function go(target: number) {
		scroller?.scrollTo({ left: target * scroller.clientWidth, behavior: 'smooth' });
	}
</script>

<div class="flex h-full flex-col">
	<div
		bind:this={scroller}
		{onscroll}
		class="flex min-h-0 flex-1 snap-x snap-mandatory [scrollbar-width:none] overflow-x-auto overscroll-x-contain"
	>
		{#each ordered as widget, i (widget.id)}
			<div
				class="h-full w-full shrink-0 snap-center snap-always p-2"
				role="group"
				aria-roledescription="slide"
				aria-label="{i + 1} of {ordered.length}"
			>
				<DeckPage near={Math.abs(i - index) <= 1}>
					{@render item(widget)}
				</DeckPage>
			</div>
		{/each}
	</div>
	{#if ordered.length > 1}
		<nav
			class="flex shrink-0 justify-center gap-1 pb-[max(0.5rem,env(safe-area-inset-bottom))]"
			aria-label="Widgets"
		>
			{#each ordered as widget, i (widget.id)}
				<Button
					variant="ghost"
					size="icon-xs"
					class="hover:bg-transparent"
					aria-label="Show {widget.title || `widget ${i + 1}`}"
					aria-current={i === index ? 'true' : undefined}
					onclick={() => go(i)}
				>
					<span
						class={[
							'block h-1.5 rounded-full transition-all',
							i === index ? 'w-4 bg-primary' : 'w-1.5 bg-input'
						]}
					></span>
				</Button>
			{/each}
		</nav>
	{/if}
</div>
