<!--
	A post: the lines above it (who reposted it, whom it replies to), its author's avatar, name,
	badges and handle, its age, then its text, gallery, poll, stock card, link preview and quoted
	post, its metrics and its note, each only when the payload has it (`shownPost`, `post.ts`). The whole
	layout of a source whose items are posts: its renderer passes the payload and the metrics.
	With `highlight`, what its feed's search found is marked in its author's name and handle, in
	its text, and in its quoted post's. A text that came with a translation shows that in its
	place (`PostText.svelte`), the quoted posts' too, while the dashboard translates posts; a
	post with one has a button at the end of its author line that switches it between the two
	and whose tooltip says what it was translated from (`TranslateButton.svelte`).
-->
<script lang="ts">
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
	}

	let { item, post, metrics = [], highlight, stocks = true }: Props = $props();

	// Which text the post shows is one choice, shared by its text, its quoted posts' and its
	// button: outside a feed row this makes it the post's own.
	useTranslation();

	/** Where a metric that gives way in a narrow post is left out. */
	const DROP = { first: '@max-[18rem]:hidden', second: '@max-[14rem]:hidden' } as const;

	const shown = $derived(shownPost(post));
	const author = $derived(shown.author);
	/** The translations the post came with: with one, it has the button that switches it. */
	const translations = $derived(postTranslations(shown));
	/** A row that drops metrics where the post is narrow closes up there too. */
	const crowded = $derived(metrics.some((metric) => metric.drop));
</script>

<div
	class={['@container flex flex-col gap-2 px-4 py-3', shown.url && 'cursor-pointer']}
	{@attach postLink(shown.url)}
>
	{#if shown.contexts.length > 0}
		<div class="flex flex-col">
			{#each shown.contexts as context (context.kind)}
				<PostContext {context} />
			{/each}
		</div>
	{/if}
	<div class="flex gap-3">
		<ViewableAvatar
			name={author.name}
			src={author.avatar}
			hue={author.hue}
			size={36}
			class="self-start"
		/>
		<div class="flex min-w-0 flex-1 flex-col gap-1">
			<div class="flex items-baseline gap-1.5">
				<ProfileLink href={author.url} class="flex min-w-0 items-baseline gap-1.5">
					<span class="min-w-8 truncate font-semibold hover:underline">
						{#if highlight}
							<MarkedText text={author.name} {highlight} />
						{:else}
							<EmojiText text={author.name} />
						{/if}
					</span>
					{#if author.badges}
						<UserBadges badges={author.badges} class="-ml-0.5 self-center" />
					{/if}
					{#if author.handle}
						<span class="-mb-1 truncate pb-1 text-xs text-muted-foreground hover:underline">
							{#if highlight}
								<MarkedText text={`@${author.handle}`} {highlight} handle />
							{:else}
								@{author.handle}
							{/if}
						</span>
					{/if}
				</ProfileLink>
				<span class="text-xs text-dim-foreground" aria-hidden="true">·</span>
				<Timestamp iso={item.published_at} href={shown.url} />
				{#if translations.length > 0}
					<!-- Past the line's own height on both sides, so it makes the line no taller. -->
					<TranslateButton {translations} class="-my-1 ms-auto -me-1.5 shrink-0 self-center" />
				{/if}
			</div>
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
			{#if metrics.length > 0}
				<div class={['mt-0.5 flex items-center gap-5', crowded && '@max-[18rem]:gap-4']}>
					{#each metrics as metric (metric.label)}
						{#if metric.drop}
							<span class={['contents', DROP[metric.drop]]}>
								<Metric icon={metric.icon} value={metric.value} label={metric.label} />
							</span>
						{:else}
							<Metric icon={metric.icon} value={metric.value} label={metric.label} />
						{/if}
					{/each}
				</div>
			{/if}
			{#if shown.note}
				<Note note={shown.note} class="mt-1.5" />
			{/if}
		</div>
	</div>
</div>
