<!-- The empty state of a quoted post (`QuotedPost.svelte`): a shadcn Item with an icon, "Quoted
     post unavailable" and, when the source says why, the reason below it. With the quoted post's
     link, the whole Item is a link to it (new tab). -->
<script lang="ts">
	import ArrowUpRight from '@lucide/svelte/icons/arrow-up-right';
	import Ban from '@lucide/svelte/icons/ban';
	import Lock from '@lucide/svelte/icons/lock';
	import MessageSquareOff from '@lucide/svelte/icons/message-square-off';
	import Trash2 from '@lucide/svelte/icons/trash-2';

	import * as Item from '#lib/components/ui/item/index.ts';
	import { cn } from '#lib/utils.ts';
	import { UNAVAILABLE_REASON, type ShownUnavailableQuote } from './quote';

	interface Props {
		quote: ShownUnavailableQuote;
		class?: string;
	}

	let { quote, class: className }: Props = $props();

	const ICONS = { unknown: MessageSquareOff, deleted: Trash2, private: Lock, blocked: Ban };
	const Icon = $derived(ICONS[quote.reason]);
	const reason = $derived(UNAVAILABLE_REASON[quote.reason]);
</script>

{#snippet content()}
	<Item.Media variant="icon" class="text-muted-foreground" aria-hidden="true">
		<Icon />
	</Item.Media>
	<Item.Content class="min-w-0 gap-0.5">
		<Item.Title class="text-muted-foreground">Quoted post unavailable</Item.Title>
		{#if reason}
			<Item.Description class="text-xs">{reason}</Item.Description>
		{/if}
	</Item.Content>
	{#if quote.url}
		<Item.Actions>
			<ArrowUpRight class="size-4 text-muted-foreground" aria-hidden="true" />
		</Item.Actions>
	{/if}
{/snippet}

<!-- Dashed, like an empty state; an <a> with a link, so a click opens the quoted post's page
     rather than the post around it (`postLink` leaves links alone). -->
<Item.Root
	variant="outline"
	size="sm"
	class={cn('flex-nowrap rounded-lg border-dashed', className)}
>
	{#snippet child({ props })}
		{#if quote.url}
			<a {...props} href={quote.url} target="_blank" rel="noopener noreferrer">
				{@render content()}
			</a>
		{:else}
			<div {...props}>{@render content()}</div>
		{/if}
	{/snippet}
</Item.Root>
