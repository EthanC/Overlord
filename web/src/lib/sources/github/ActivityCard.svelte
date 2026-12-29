<!-- The card of what someone did something to on GitHub, as a shadcn Item like a stock card: a
     picture (square for an organization, as on GitHub), a name, a description and what else its
     `children` show. `RepositoryCard.svelte` and `AccountCard.svelte` fill it.

     The picture is a button that opens it in the media viewer, so the card is no `<a>`: a click
     anywhere else on it opens its page (`postLink`), and its name is the link to it. -->
<script lang="ts">
	import type { Snippet } from 'svelte';

	import * as Item from '#lib/components/ui/item/index.ts';
	import EmojiText from '#lib/emoji/EmojiText.svelte';
	import { cn } from '#lib/utils.ts';
	import { postLink } from '../kit/link';
	import { mediaViewer } from '../kit/viewer.svelte.ts';

	interface Props {
		/** Its page, `http(s)` only. */
		url?: string;
		/** Already checked (`isSafeImageUrl`). */
		avatar?: string;
		/** Whose picture it is: its first character stands in for one. */
		owner: string;
		/** Whether the picture is an organization's. */
		organization: boolean;
		description?: string;
		name: Snippet;
		children?: Snippet;
		class?: string;
	}

	let {
		url,
		avatar,
		owner,
		organization,
		description,
		name,
		children,
		class: className
	}: Props = $props();

	/** The picture that failed to load, if any: the owner's first character stands in. */
	let failedAvatar = $state<string>();
	/** What the picture shows, in the viewer. */
	const portrait = $derived(`${owner}'s avatar`);
	const shape = $derived(organization ? 'rounded-sm' : 'rounded-full');
</script>

<Item.Root
	variant="outline"
	size="sm"
	class={cn('rounded-lg', url && 'cursor-pointer', className)}
	{@attach postLink(url)}
>
	<!-- Rounded and clipped inside, not by `Item.Media`, which would clip the button's focus
	     outline too. -->
	<Item.Media variant="image" class="overflow-visible">
		{#if avatar && avatar !== failedAvatar}
			<button
				type="button"
				aria-label="View {portrait}"
				class={['block size-full cursor-zoom-in overflow-hidden bg-muted', shape]}
				onclick={() => mediaViewer.show([{ type: 'image', url: avatar, alt: portrait }])}
			>
				<!-- Decorative: the button is named for it. -->
				<img
					src={avatar}
					alt=""
					loading="lazy"
					decoding="async"
					referrerpolicy="no-referrer"
					draggable="false"
					onerror={() => (failedAvatar = avatar)}
				/>
			</button>
		{:else}
			<span
				class={[
					'flex size-full items-center justify-center bg-muted text-xs font-semibold text-muted-foreground uppercase',
					shape
				]}
				aria-hidden="true"
			>
				{owner.charAt(0)}
			</span>
		{/if}
	</Item.Media>
	<Item.Content class="min-w-0 gap-0.5">
		<Item.Title class="block w-auto">
			{#if url}
				<!-- Underlined while a click would open it: not over the picture, which opens itself. -->
				<a
					href={url}
					target="_blank"
					rel="noopener noreferrer"
					class="line-clamp-2 rounded-sm break-words underline-offset-auto group-hover/item:underline group-has-[button:hover]/item:no-underline"
				>
					{@render name()}
				</a>
			{:else}
				<span class="line-clamp-2 break-words">{@render name()}</span>
			{/if}
		</Item.Title>
		{#if description}
			<Item.Description class="break-words">
				<EmojiText text={description} />
			</Item.Description>
		{/if}
		{@render children?.()}
	</Item.Content>
</Item.Root>
