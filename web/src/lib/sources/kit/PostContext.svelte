<!-- One line above a post (read with `postContexts`, `feedReply` or `feedRepost` in
     `post-context.ts`): "Replying to Ada Byte and 2 others" or "Reposted by Grace Loop", with the avatars
     of the people named and an icon at the right (the parent post, or a repost). GitHub's activity
     has one above a fork, "Forked from engines/loom", which names the repository. A shadcn Item.
     The person named links to their profile when they have one, and resting on their name
     previews it (`profile-preview.svelte.ts`); an avatar picture opens in the
     media viewer (`ViewableAvatar`). With the line's own link, a
     click elsewhere on the line opens it (`postLink`), and the icon becomes a button that does,
     the keyboard's way there. Resting anywhere on a reply's line but the name previews
     the post it is to (`post-preview.svelte.ts`), all of the line that a hover fills; so does
     the button once it has the keyboard's focus. -->
<script lang="ts">
	import CornerLeftUp from '@lucide/svelte/icons/corner-left-up';
	import GitFork from '@lucide/svelte/icons/git-fork';
	import Repeat2 from '@lucide/svelte/icons/repeat-2';

	import SimpleTooltip from '#lib/components/SimpleTooltip.svelte';
	import EmojiText from '#lib/emoji/EmojiText.svelte';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Item from '#lib/components/ui/item/index.ts';
	import { cn } from '#lib/utils.ts';
	import { postLink } from './link';
	import {
		CONTEXT_LEAD,
		CONTEXT_LINK_LABEL,
		contextOthers,
		contextTarget,
		MAX_CONTEXT_AVATARS,
		type ShownPostContext
	} from './post-context';
	import { usePostPreview } from './post-preview.svelte.ts';
	import { useProfilePreview } from './profile-preview.svelte.ts';
	import ViewableAvatar from './ViewableAvatar.svelte';

	interface Props {
		context: ShownPostContext;
		class?: string;
	}

	let { context, class: className }: Props = $props();

	const preview = useProfilePreview();
	const previewPost = usePostPreview();
	/** The whole line, which the card of the post replied to opens beside. */
	let line = $state<HTMLElement | null>(null);

	/** The parent post's icon for a reply; the same as the repost metric's for a repost. */
	const ICONS = { reply: CornerLeftUp, repost: Repeat2, fork: GitFork };
	const Icon = $derived(ICONS[context.kind]);
	const avatars = $derived(context.people.slice(0, MAX_CONTEXT_AVATARS));
	const others = $derived(contextOthers(context));
	const first = $derived(context.people[0]);
	const linkLabel = $derived(CONTEXT_LINK_LABEL[context.kind]);
</script>

<!-- Borderless; the negative margin lines it up with the post while a linked line's hover
     background keeps its padding. Like a post (`Post.svelte`): a 36px avatar column,
     `gap-3`. Not an <a>, since the person named can be a link of their own. What the hover fills
     is what previews the parent post; the name in it opens its own card (`hoverPreview` gives
     an event to the innermost). -->
<Item.Root
	bind:ref={line}
	size="xs"
	class={cn(
		'-mx-2.5 w-auto flex-nowrap gap-3 border-0 py-1.5',
		context.url && 'cursor-pointer hover:bg-muted',
		className
	)}
	{@attach postLink(context.url)}
	{@attach previewPost(() => context)}
>
	<!-- Centred under the post's avatar: three 16px avatars overlapping by 6px fill its 36px. A
	     picture opens in the media viewer, as the post author's does (initials are decorative). -->
	<Item.Media class="w-9 gap-0 -space-x-1.5">
		{#each avatars as user, index (index)}
			<!-- A 2px gap cut around the next avatar (its centre 18px from this one's left) separates
			     them on any background, hovered rows and links included. -->
			<span
				class="flex not-last:mask-[radial-gradient(circle_10px_at_calc(100%_+_2px)_50%,transparent_99%,black_100%)]"
			>
				<ViewableAvatar name={user.name} src={user.avatar} hue={user.hue} size={16} />
			</span>
		{/each}
	</Item.Media>
	<Item.Content class="min-w-0">
		<Item.Title class="block w-full truncate text-xs font-normal text-muted-foreground">
			{CONTEXT_LEAD[context.kind]}
			{#if first.url}
				<a
					href={first.url}
					target="_blank"
					rel="noopener noreferrer"
					class="rounded-sm font-medium text-foreground underline-offset-auto hover:underline"
					{@attach preview(() => first)}
				>
					<EmojiText text={contextTarget(first)} />
				</a>
			{:else}
				<span class="font-medium text-foreground" {@attach preview(() => first)}>
					<EmojiText text={contextTarget(first)} />
				</span>
			{/if}
			{others}
		</Item.Title>
	</Item.Content>
	<Item.Actions>
		{#if context.url}
			<SimpleTooltip content={linkLabel}>
				{#snippet child({ props: { type: _button, ...props } })}
					<!-- `type` is meant for a <button> trigger; this one is a link. -->
					<Button
						{...props}
						href={context.url}
						target="_blank"
						rel="noopener noreferrer"
						variant="ghost"
						size="icon-xs"
						class="-my-1 -mr-1 text-muted-foreground"
						aria-label={linkLabel}
						{@attach previewPost(() => context, { anchor: () => line, keyboard: true })}
					>
						<Icon aria-hidden="true" />
					</Button>
				{/snippet}
			</SimpleTooltip>
		{:else}
			<Icon class="size-3.5 text-muted-foreground" aria-hidden="true" />
		{/if}
	</Item.Actions>
</Item.Root>
