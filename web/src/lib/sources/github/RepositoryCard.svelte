<!-- A repository someone starred, created or forked, as a shadcn Item like a stock card: its
     owner's picture (square for an organization, as on GitHub), its name, its description, the
     language it is written in and its stars. The language has a dot in the colour GitHub gives
     it, which says nothing its name does not. One that GitHub tells nothing of is its name alone.

     The picture is a button that opens it in the media viewer, so the card is no `<a>`: a click
     anywhere else on it opens the repository (`postLink`), and its name is the link to it. -->
<script lang="ts">
	import Star from '@lucide/svelte/icons/star';

	import * as Item from '#lib/components/ui/item/index.ts';
	import EmojiText from '#lib/emoji/EmojiText.svelte';
	import { cn } from '#lib/utils.ts';
	import { postLink } from '../kit/link';
	import Metric from '../kit/Metric.svelte';
	import { mediaViewer } from '../kit/viewer.svelte.ts';
	import type { ShownRepository } from './activity';

	interface Props {
		repository: ShownRepository;
		class?: string;
	}

	let { repository, class: className }: Props = $props();

	/** The picture that failed to load, if any: the owner's first character stands in. */
	let failedAvatar = $state<string>();
	const avatar = $derived(repository.avatar);
	/** Its owner, with the slash, and its name: where they do not fit on a line, it breaks there. */
	const cut = $derived(repository.name.indexOf('/') + 1);
	const owner = $derived(repository.name.slice(0, Math.max(0, cut - 1)) || repository.name);
	/** What the picture shows, in the viewer. */
	const portrait = $derived(`${owner}'s avatar`);
	const shape = $derived(repository.organization ? 'rounded-sm' : 'rounded-full');
</script>

{#snippet name()}
	{repository.name.slice(0, cut)}<wbr />{repository.name.slice(cut)}
{/snippet}

<Item.Root
	variant="outline"
	size="sm"
	class={cn('rounded-lg', repository.url && 'cursor-pointer', className)}
	{@attach postLink(repository.url)}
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
				{repository.name.charAt(0)}
			</span>
		{/if}
	</Item.Media>
	<Item.Content class="min-w-0 gap-0.5">
		<Item.Title class="block w-auto">
			{#if repository.url}
				<!-- Underlined while a click would open it: not over the picture, which opens itself. -->
				<a
					href={repository.url}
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
		{#if repository.description}
			<Item.Description class="break-words">
				<EmojiText text={repository.description} />
			</Item.Description>
		{/if}
		{#if repository.language || repository.stars !== undefined}
			<div class="mt-0.5 flex flex-wrap items-center gap-x-4 gap-y-0.5">
				{#if repository.language}
					<span class="flex min-w-0 items-center gap-1.5 text-xs text-muted-foreground">
						{#if repository.language.color}
							<!-- The hairline keeps a dot the colour of the card apart from it. -->
							<span
								class="size-2.5 shrink-0 rounded-full border border-border"
								style:background-color={repository.language.color}
								aria-hidden="true"
							></span>
						{/if}
						<span class="truncate">{repository.language.name}</span>
					</span>
				{/if}
				{#if repository.stars !== undefined}
					<Metric icon={Star} value={repository.stars} label="stars" singular="star" />
				{/if}
			</div>
		{/if}
	</Item.Content>
</Item.Root>
