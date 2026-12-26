<!-- The card that previews the post a reply is to, while the "Replying to" line above the reply
     is rested on (or the line's button has the keyboard's focus): see `HoverPreviewCard`. What
     it shows is a `FeedPost`, asked of the server as it opens (`answers.svelte.ts`): the
     author's avatar, name, badges and handle, the post's age, its text, its gallery and its
     poll's results, and nothing else of it. A text that came with a translation shows as a
     feed's does while the dashboard's "Translate Posts" is on, and the same button switches it,
     for as long as the card is open.

     What the line says of the author shows at once, and still skeletons hold the rest. A lookup
     that fails leaves that much, with one line saying why. The card opens to the side with room
     and stays there: a post that is taller than the room scrolls inside it. A click on it
     opens the post (`postLink`), and one on a picture the media viewer, which closes the card. -->
<script lang="ts">
	import { Skeleton } from '#lib/components/ui/skeleton/index.ts';
	import EmojiText from '#lib/emoji/EmojiText.svelte';
	import { troubleLine } from './answers.svelte.ts';
	import Avatar from './Avatar.svelte';
	import Gallery from './Gallery.svelte';
	import { hoverPreview } from './hover-preview.svelte.ts';
	import HoverPreviewCard from './HoverPreviewCard.svelte';
	import { postLink } from './link';
	import { isBare } from './parent-post';
	import PollResults from './PollResults.svelte';
	import PostText from './PostText.svelte';
	import ProfileLink from './ProfileLink.svelte';
	import Timestamp from './Timestamp.svelte';
	import { useTranslation } from './translated.svelte.ts';
	import TranslateButton from './TranslateButton.svelte';
	import UserBadges from './UserBadges.svelte';
	import { mediaViewer } from './viewer.svelte.ts';

	/** The room below the line that is enough for most posts, in pixels. */
	const ENOUGH_ROOM = 400;

	// Which text the post shows is one choice, shared by its text and its button.
	const choice = useTranslation();

	const uid = $props.id();
	/** What of the card describes the line: whose post it is, what it says and its poll. */
	const ids = { author: `${uid}-author`, text: `${uid}-text`, poll: `${uid}-poll` };

	const shown = $derived(hoverPreview.shown?.kind === 'post' ? hoverPreview.shown : undefined);
	const known = $derived(shown?.known);
	const post = $derived(known?.value);
	const pending = $derived(!!known?.pending);
	/** Who wrote it: as the post says, else as the line does. */
	const author = $derived(post?.author ?? shown?.person);
	const url = $derived(post?.url ?? shown?.url);
	/** Below the line, unless there is little room there and more above. Looked at once a card. */
	const side = $derived(shown ? sideWithRoom(shown.anchor) : 'bottom');

	function sideWithRoom(anchor: HTMLElement): 'top' | 'bottom' {
		const { top, bottom } = anchor.getBoundingClientRect();
		const below = window.innerHeight - bottom;
		return below >= ENOUGH_ROOM || below >= top ? 'bottom' : 'top';
	}

	// The viewer goes over the page, and shows what was picked in the card.
	$effect(() => {
		if (mediaViewer.open) hoverPreview.close();
	});
</script>

{#if shown && author}
	<HoverPreviewCard
		describedBy={Object.values(ids).join(' ')}
		{side}
		class="max-h-(--bits-link-preview-content-available-height) w-96 overflow-y-auto overscroll-contain"
	>
		<div class="flex cursor-pointer flex-col gap-2 px-4 py-3" {@attach postLink(url)}>
			<div id={ids.author} class="flex items-center gap-3">
				<Avatar name={author.name} src={author.avatar} hue={author.hue} size={36} />
				<div class="min-w-0 flex-1">
					<ProfileLink href={author.url} class="flex w-fit max-w-full items-center gap-1.5">
						<span class="min-w-8 truncate font-semibold hover:underline">
							<EmojiText text={author.name} />
						</span>
						{#if author.badges}
							<UserBadges badges={author.badges} class="-ml-0.5" />
						{/if}
					</ProfileLink>
					<div class="flex h-4 items-center gap-1.5">
						{#if author.handle}
							<ProfileLink
								href={author.url}
								class="truncate text-xs text-muted-foreground hover:underline"
							>
								@{author.handle}
							</ProfileLink>
						{/if}
						{#if pending}
							<Skeleton class="h-2.5 w-8 shrink-0 animate-none" />
						{:else if post?.publishedAt}
							{#if author.handle}
								<span class="text-xs text-dim-foreground" aria-hidden="true">·</span>
							{/if}
							<Timestamp iso={post.publishedAt} href={url} />
						{/if}
					</div>
				</div>
				{#if choice.offered && post?.translation}
					<TranslateButton translations={[post.translation]} class="-me-1.5 self-start" />
				{/if}
			</div>
			{#if pending}
				<div aria-hidden="true">
					<span class="flex h-5 items-center"><Skeleton class="h-2.5 w-full animate-none" /></span>
					<span class="flex h-5 items-center"><Skeleton class="h-2.5 w-3/5 animate-none" /></span>
				</div>
			{:else if post}
				{#if post.body.length > 0}
					<div id={ids.text}>
						<PostText
							text={post.body}
							translation={post.translation}
							class="text-sm break-words text-popover-foreground"
						/>
					</div>
				{/if}
				{#if post.media.length > 0}
					<Gallery media={post.media} postUrl={url} />
				{/if}
				{#if post.poll}
					<div id={ids.poll}><PollResults poll={post.poll} postUrl={url} /></div>
				{/if}
				{#if isBare(post)}
					<p id={ids.text} class="text-muted-foreground type-report">No text, media or poll.</p>
				{/if}
			{:else if known?.trouble}
				<p id={ids.text} class="text-muted-foreground type-report">
					{troubleLine(known.trouble, {
						unavailable: 'Post unavailable.',
						failed: 'The post could not be loaded.'
					})}
				</p>
			{/if}
		</div>
	</HoverPreviewCard>
{/if}
