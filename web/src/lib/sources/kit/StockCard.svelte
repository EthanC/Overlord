<!-- A stock card: a traded asset an item names (a `FeedStock`, read with `feedStock` in
     `stock.ts`), as a shadcn Item: the asset's logo (the symbol's first character without one),
     its name and its ticker. When the stock names a resolver, the card asks the server what the
     asset trades at once it is shown (`stock-quotes.svelte.ts`: one answer an asset, shared by
     every card) and shows the price, the change over the day and a chart of the day's prices
     (`StockChart.svelte`, loaded on demand). While the first answer is awaited, skeletons hold
     the figures' and the chart's places, so the row keeps its height; they are still (no
     pulse: nothing in a post moves by itself). Without an answer the card is the asset alone.

     The logo is a button that opens it in the media viewer, so the card is no `<a>`: with a
     link, a click anywhere else on it opens that (`postLink`, new tab), and its name is the
     link to it, the keyboard's way there. -->
<script lang="ts">
	import * as Item from '#lib/components/ui/item/index.ts';
	import { Skeleton } from '#lib/components/ui/skeleton/index.ts';
	import EmojiText from '#lib/emoji/EmojiText.svelte';
	import { cn } from '#lib/utils.ts';
	import { postLink } from './link';
	import { formatChange, formatPrice, stockInitial, type ShownStock } from './stock';
	import { loadStockChart, stockChart } from './stock-chart.svelte.ts';
	import { stockQuotes } from './stock-quotes.svelte.ts';
	import { mediaViewer } from './viewer.svelte.ts';

	interface Props {
		stock: ShownStock;
		class?: string;
	}

	let { stock, class: className }: Props = $props();

	const name = $derived(stock.name ?? stock.symbol);

	/** What the asset trades at, shared with every card naming it; none when nothing tells. */
	const watched = $derived(stockQuotes.of(stock));
	// Asked while the card shows: a feed mounts it only near the viewport.
	$effect(() => (watched ? stockQuotes.watch(watched) : undefined));

	const quote = $derived(watched?.quote);
	/** Whether the first answer is awaited: the figures' and the chart's places are held. */
	const pending = $derived(!!watched?.pending && !quote);
	const charted = $derived(!!quote && quote.points.length > 0);
	const StockChart = $derived(stockChart());
	$effect(() => {
		if (charted) void loadStockChart();
	});

	/** The logo that came with the price, else the stock's own. */
	const logo = $derived(quote?.logo ?? stock.logo);
	/** The logo that failed to load, if any: the symbol's first character stands in. */
	let failedLogo = $state<string>();
</script>

<!-- No fill of its own when hovered: on the light theme the chart's `success` line would be 2.89
     against `muted`, under the 3 a graphic needs. The row's hover fill and the underlined name
     say it is a link. -->
<Item.Root
	variant="outline"
	size="sm"
	class={cn('rounded-lg', stock.url && 'cursor-pointer', className)}
	{@attach postLink(stock.url)}
>
	<!-- Rounded and clipped inside, not by `Item.Media`, which would clip the button's focus
	     outline too. -->
	<Item.Media variant="image" class="overflow-visible">
		{#if logo && logo !== failedLogo}
			<button
				type="button"
				aria-label="View logo of {name}"
				class="block size-full cursor-zoom-in overflow-hidden rounded-sm bg-muted"
				onclick={() => mediaViewer.show([{ type: 'image', url: logo, alt: `Logo of ${name}` }])}
			>
				<!-- Decorative: the button is named for it. -->
				<img
					src={logo}
					alt=""
					loading="lazy"
					decoding="async"
					referrerpolicy="no-referrer"
					draggable="false"
					onerror={() => (failedLogo = logo)}
				/>
			</button>
		{:else}
			<span
				class="flex size-full items-center justify-center rounded-sm bg-muted text-xs font-semibold text-muted-foreground"
				aria-hidden="true"
			>
				{stockInitial(stock.symbol)}
			</span>
		{/if}
	</Item.Media>
	<Item.Content class="min-w-0 gap-0">
		<!-- `underline-offset-auto`: any lower, `truncate` clips the underline. Clipped by what is
		     in it, not by `Item.Title`, which would clip the link's focus outline too. -->
		<Item.Title class="flex w-auto overflow-visible">
			{#if stock.url}
				<!-- Underlined while a click would open it: not over the logo, which opens itself. -->
				<a
					href={stock.url}
					target="_blank"
					rel="noopener noreferrer"
					class="truncate rounded-sm underline-offset-auto group-hover/item:underline group-has-[button:hover]/item:no-underline"
				>
					<EmojiText text={name} />
				</a>
			{:else}
				<span class="truncate"><EmojiText text={name} /></span>
			{/if}
		</Item.Title>
		<span class="truncate text-xs text-muted-foreground">{stock.symbol}</span>
	</Item.Content>
	{#if pending}
		<Item.Actions class="flex-col items-end gap-0" aria-hidden="true">
			<span class="flex h-4 items-center"><Skeleton class="h-2.5 w-14 animate-none" /></span>
			<span class="flex h-4 items-center"><Skeleton class="h-2.5 w-10 animate-none" /></span>
		</Item.Actions>
		<Item.Footer><Skeleton class="h-9 w-full animate-none" /></Item.Footer>
	{:else if quote}
		{#if quote.price !== undefined || quote.change !== undefined}
			<Item.Actions class="flex-col items-end gap-0">
				{#if quote.price !== undefined}
					<span class="text-foreground type-figure">
						{formatPrice(quote.price, quote.currency)}
					</span>
				{/if}
				{#if quote.change !== undefined}
					<!-- The sign says which way: the colour is the chart's alone. -->
					<span class="text-muted-foreground type-figure">{formatChange(quote.change)}</span>
				{/if}
			</Item.Actions>
		{/if}
		{#if charted}
			<Item.Footer>
				{#if StockChart}
					<StockChart points={quote.points} tone={quote.tone} />
				{:else}
					<Skeleton class="h-9 w-full animate-none" />
				{/if}
			</Item.Footer>
		{/if}
	{/if}
</Item.Root>
