<!--
	A post: the lines above it (who reposted it, whom it replies to), its author's avatar, name,
	badges and handle, its age, then its text, gallery and the people tagged in it,
	disclosures, poll, stock card, link preview and quoted post, its metrics and its note, each only when the payload has it (`shownPost`, `post.ts`). The whole
	layout of a source whose items are posts: its renderer passes the payload and the metrics.
	With `highlight`, what its feed's search found is marked in its author's name and handle, in
	its text, and in its quoted post's. A text that came with a translation shows that in its
	place (`PostText.svelte`), the quoted posts' too, while the dashboard translates posts; a
	post with one has a button at the end of its author line that switches it between the two
	and whose tooltip says what it was translated from (`TranslateButton.svelte`). A post that
	was edited has a pencil there, before that button, which opens its edit history
	(`EditHistoryLink.svelte`). A post that was deleted at its source has a trash can before
	those (`DeletedMark.svelte`) and a red border at its start.

	In a thread (`thread`, `thread.ts`: posts one author wrote one after another, each a reply to
	the last, which the feed shows in the order they are read with no rule between them), a post
	that follows another is the thread's first post going on: no "Replying to" line, no avatar
	and no author line, its content in the text's column, and its age (the link to it), its
	trash can, its pencil and its translation button at the end of its metrics' row. The posts of a thread stand half as far
	apart as two posts do.
-->
<script lang="ts">
	import DeletedMark from './DeletedMark.svelte';
	import Disclosures from './Disclosures.svelte';
	import EditHistoryLink from './EditHistoryLink.svelte';
	import EmojiText from '#lib/emoji/EmojiText.svelte';
	import type { FeedItem } from '#lib/api/types.ts';
	import Gallery from './Gallery.svelte';
	import { postLink } from './link';
	import LinkPreview from './LinkPreview.svelte';
	import MarkedText from './MarkedText.svelte';
	import type { TermMatcher } from './match';
	import Metric from './Metric.svelte';
	import Note from './Note.svelte';
	import PollResults from './PollResults.svelte';
	import { postTranslations, shownPost, type PostFields, type PostMetric } from './post';
	import PostContext from './PostContext.svelte';
	import PostText from './PostText.svelte';
	import ProfileLink from './ProfileLink.svelte';
	import QuotedPost from './QuotedPost.svelte';
	import StockCard from './StockCard.svelte';
	import TaggedPeople from './TaggedPeople.svelte';
	import { continuesThread, threadGoesOn, type ThreadPlace } from './thread';
	import Timestamp from './Timestamp.svelte';
	import TranslateButton from './TranslateButton.svelte';
	import { useTranslation } from './translated.svelte.ts';
	import UserBadges from './UserBadges.svelte';
	import ViewableAvatar from './ViewableAvatar.svelte';

	interface Props {
		/** The feed item the post is the payload of: its age is the item's. */
		item: FeedItem;
		/** The payload, or its fields that a post shows. */
		post: PostFields;
		/** The counts below the post, in order; no row without any. */
		metrics?: PostMetric[];
		/** Finds what to mark in the post (`termMatcher`, `match.ts`); nothing without. */
		highlight?: TermMatcher;
		/** Whether the asset the post names shows as a stock card; it does unless this is false. */
		stocks?: boolean;
		/** Where the post stands in a thread its feed shows as one post; in none without it. */
		thread?: ThreadPlace;
	}

	let { item, post, metrics = [], highlight, stocks = true, thread }: Props = $props();

	// Which text the post shows is one choice, shared by its text, its quoted posts' and its
	// button: outside a feed row this makes it the post's own.
	const choice = useTranslation();

	/** Where a metric that gives way in a narrow post is left out. */
	const DROP = { first: '@max-[18rem]:hidden', second: '@max-[14rem]:hidden' } as const;

	const shown = $derived(shownPost(post));
	const author = $derived(shown.author);
	/**
	 * The translations the post came with, while the dashboard translates posts: with one, it has
	 * the button that switches it.
	 */
	const translations = $derived(choice.offered ? postTranslations(shown) : []);
	/** A row that drops metrics where the post is narrow closes up there too. */
	const crowded = $derived(metrics.some((metric) => metric.drop));
	/** Whether the post follows another of its thread: that one's author line is its own. */
	const follows = $derived(continuesThread(thread));
	/** Whether another post of its thread follows it. */
	const followed = $derived(threadGoesOn(thread));
</script>

<!-- What ends the author line. Past the line's own height on both sides, so it makes the line no
     taller; a pencil that ends it stands under the icon of a "Replying to" line. -->
{#snippet controls(place?: string)}
	{#if shown.deleted || shown.editHistory || translations.length > 0}
		<div class={['-my-1 -me-1 flex shrink-0', place]}>
			{#if shown.deleted}
				<DeletedMark />
			{/if}
			{#if shown.editHistory}
				<EditHistoryLink href={shown.editHistory} />
			{/if}
			{#if translations.length > 0}
				<TranslateButton {translations} class="-me-0.5" />
			{/if}
		</div>
	{/if}
{/snippet}

<div
	class={[
		'@container flex flex-col gap-2 px-4',
		follows ? 'pt-1.5' : 'pt-3',
		followed ? 'pb-1.5' : 'pb-3',
		// The border takes its 2px of the padding, so the content stays where it was.
		shown.deleted && 'border-s-2 border-destructive ps-3.5',
		shown.url && 'cursor-pointer'
	]}
	{@attach postLink(shown.url)}
>
	<!-- A post that follows another replies to it, which its place says already. -->
	{#if !follows && shown.contexts.length > 0}
		<div class="flex flex-col">
			{#each shown.contexts as context (context.kind)}
				<PostContext {context} />
			{/each}
		</div>
	{/if}
	<div class="flex gap-3">
		{#if follows}
			<!-- The avatar's column, kept empty: the thread's first post shows whose it is. -->
			<span class="w-9 shrink-0" aria-hidden="true"></span>
		{:else}
			<ViewableAvatar
				name={author.name}
				src={author.avatar}
				hue={author.hue}
				size={36}
				class="self-start"
			/>
		{/if}
		<div class="flex min-w-0 flex-1 flex-col gap-1">
			{#if follows}
				<!-- Each post is a row of the feed: a screen reader hears whose this one is, too. -->
				<span class="sr-only">{author.name}</span>
			{:else}
				<div class="flex items-baseline gap-1.5">
					<span class="flex min-w-0 items-baseline gap-1.5">
						<ProfileLink
							href={author.url}
							person={author}
							class="min-w-8 truncate font-semibold hover:underline"
						>
							{#if highlight}
								<MarkedText text={author.name} {highlight} />
							{:else}
								<EmojiText text={author.name} />
							{/if}
						</ProfileLink>
						{#if author.badges}
							<UserBadges badges={author.badges} class="-ml-0.5 self-center" />
						{/if}
						{#if author.handle}
							<ProfileLink
								href={author.url}
								person={author}
								tabindex={author.url ? -1 : undefined}
								class="-mb-1 truncate pb-1 text-xs text-muted-foreground hover:underline"
							>
								{#if highlight}
									<MarkedText text={`@${author.handle}`} {highlight} handle />
								{:else}
									@{author.handle}
								{/if}
							</ProfileLink>
						{/if}
					</span>
					<span class="text-xs text-dim-foreground" aria-hidden="true">·</span>
					<Timestamp iso={item.published_at} href={shown.url} />
					{@render controls('ms-auto self-center')}
				</div>
			{/if}
			{#if shown.body.length > 0}
				<PostText
					text={shown.body}
					translation={shown.translation}
					{highlight}
					class="break-words"
				/>
			{/if}
			{#if shown.media.length > 0}
				<Gallery media={shown.media} postUrl={shown.url} class="mt-1.5" />
			{/if}
			{#if shown.tagged.length > 0}
				<TaggedPeople people={shown.tagged} class="mt-0.5" />
			{/if}
			<!-- Before the quoted post, which has its own: these are of this post alone. -->
			{#if shown.disclosures.length > 0}
				<Disclosures disclosures={shown.disclosures} class="mt-0.5" />
			{/if}
			{#if shown.poll}
				<PollResults poll={shown.poll} postUrl={shown.url} class="mt-1.5" />
			{/if}
			{#if shown.stock && stocks}
				<StockCard stock={shown.stock} class="mt-1.5" />
			{/if}
			{#if shown.linkPreview}
				<LinkPreview preview={shown.linkPreview} class="mt-1.5" />
			{/if}
			{#if shown.quote}
				<QuotedPost quote={shown.quote} postAuthor={author} {highlight} class="mt-1.5" />
			{/if}
			{#snippet counts(space?: string)}
				<div class={['flex items-center gap-5', crowded && '@max-[18rem]:gap-4', space]}>
					{#each metrics as metric (metric.label)}
						{#if metric.drop}
							<span class={['contents', DROP[metric.drop]]}>
								<Metric
									icon={metric.icon}
									value={metric.value}
									label={metric.label}
									singular={metric.singular}
									animation={metric.animation}
								/>
							</span>
						{:else}
							<Metric
								icon={metric.icon}
								value={metric.value}
								label={metric.label}
								singular={metric.singular}
								animation={metric.animation}
							/>
						{/if}
					{/each}
				</div>
			{/snippet}
			{#if follows}
				<!-- Where the row is too narrow for the counts and the age, the age goes below. -->
				<div class="mt-0.5 flex flex-wrap items-center gap-x-2 gap-y-1">
					{#if metrics.length > 0}
						{@render counts()}
					{/if}
					<!-- What the author line holds of a post, for one that has none. -->
					<div class="ms-auto flex items-center gap-1.5">
						<Timestamp iso={item.published_at} href={shown.url} />
						{@render controls()}
					</div>
				</div>
			{:else if metrics.length > 0}
				{@render counts('mt-0.5')}
			{/if}
			{#if shown.note}
				<Note note={shown.note} class="mt-1.5" />
			{/if}
		</div>
	</div>
</div>
