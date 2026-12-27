<!-- A post quoted inside an item (a `FeedQuote`, read with `feedQuote` in `quote.ts`): a bordered
     card with the quoted author, the post's age, its text and its gallery. With a link, a button at
     the top right opens the quoted post in a new tab. A long-form post (an article: one with a
     title) shows its gallery (the cover) first, then the title on at most two lines, then its text
     clipped to six lines with an ellipsis. An article by the item's own author (`postAuthor`) has
     no author line, since the post around it names them; its title links to it instead of the
     button. A broadcast or an audio room (a quote with a `form`) is laid out like an article, its
     video in the cover's place, and named for what it is ("Broadcast by …", "Open Space").
     A quote that is unavailable shows `UnavailableQuote` instead. With `highlight`, what
     the search of the feed around it found is marked in its author's name and handle and in its
     text. A text that came with a translation shows that in its place (`PostText.svelte`)
     while the post around it shows its translations.

     The post a quoted post quotes in turn (its own `quote`) shows at the foot of its card, laid
     out the same but smaller: no box of its own but a rule at its start, a 16 px avatar and its
     text clipped to three lines. Nothing shows inside that one. -->
<script lang="ts">
	import ArrowUpRight from '@lucide/svelte/icons/arrow-up-right';

	import SimpleTooltip from '#lib/components/SimpleTooltip.svelte';
	import EmojiText from '#lib/emoji/EmojiText.svelte';
	import { Button } from '#lib/components/ui/button/index.ts';
	import { cn } from '#lib/utils.ts';
	import Disclosures from './Disclosures.svelte';
	import Gallery from './Gallery.svelte';
	import { postLink } from './link';
	import MarkedText from './MarkedText.svelte';
	import type { TermMatcher } from './match';
	import type { ShownUser } from './post-context';
	import PostText from './PostText.svelte';
	import ProfileLink from './ProfileLink.svelte';
	import { quoteNouns, sameUser, type ShownQuote, type ShownQuotedPost } from './quote';
	import TaggedPeople from './TaggedPeople.svelte';
	import UnavailableQuote from './UnavailableQuote.svelte';
	import Timestamp from './Timestamp.svelte';
	import UserBadges from './UserBadges.svelte';
	import ViewableAvatar from './ViewableAvatar.svelte';

	interface Props {
		quote: ShownQuote;
		/** The author of the item around the quote: an article of theirs has no author line. */
		postAuthor?: ShownUser;
		/** Finds what to mark in the quoted post (`termMatcher`, `match.ts`); nothing without. */
		highlight?: TermMatcher;
		class?: string;
	}

	let { quote, postAuthor, highlight, class: className }: Props = $props();
</script>

<!-- The text of `quote`, or its translation (`PostText`). `clip` cuts it to that many lines. -->
{#snippet written(quote: ShownQuotedPost, clip: string | undefined)}
	{#if quote.text}
		<PostText
			text={quote.text}
			translation={quote.translation}
			{highlight}
			class={cn('text-sm break-words text-foreground/90', clip)}
		/>
	{/if}
{/snippet}

<!-- `quote`, as the card of the item by `around` or, `nested`, as the post inside that card,
     whose author is then `around`. -->
{#snippet quoted(
	quote: ShownQuote,
	around: ShownUser | undefined,
	nested: boolean,
	className: string | undefined
)}
	{#if quote.kind === 'unavailable'}
		<UnavailableQuote {quote} class={className} />
	{:else}
		{const author = $derived(quote.author)}
		{const nouns = $derived(quoteNouns(quote))}
		<!-- An article by the author of the post around it, which already names them. -->
		{const ownArticle = $derived(!!quote.title && sameUser(author, around))}
		<!-- Clipped across its blocks, so the last line shown ends with an ellipsis: a nested
		     post's text to three lines, an article's to six, any other not at all. -->
		{const clip = $derived(nested ? 'line-clamp-3' : quote.title ? 'line-clamp-6' : undefined)}

		<!-- With a link, a click on the post outside its links and controls opens it (not the post
		     around it); the button at the top right (or an own article's title) is the keyboard's
		     way there. The card's hover fill gives way to that of a linked post inside it, which a
		     click there opens instead. A nested post reaches into the card's end padding, so its
		     fill has room past its text and its button stands under the card's. -->
		<article
			aria-label="{nouns.name} by {author.name}"
			class={cn(
				'@container flex min-w-0 flex-col gap-1',
				nested
					? '-me-1.5 rounded-e-md border-s-2 border-muted-foreground/40 py-1 ps-3 pe-1.5'
					: 'rounded-lg border border-border px-3 py-2',
				quote.url && 'cursor-pointer transition-colors',
				quote.url &&
					(nested ? 'hover:bg-accent/40' : 'hover:not-has-[[data-post-link]:hover]:bg-accent/40'),
				className
			)}
			{@attach postLink(quote.url)}
		>
			{#if !ownArticle}
				<div class={['flex items-center gap-1.5', nested ? 'min-h-5' : 'min-h-6']}>
					<ViewableAvatar
						name={author.name}
						src={author.avatar}
						hue={author.hue}
						size={nested ? 16 : 20}
					/>
					<span class="flex min-w-6 items-baseline gap-1.5">
						<ProfileLink
							href={author.url}
							person={author}
							class="min-w-6 truncate text-sm font-semibold hover:underline"
						>
							{#if highlight}
								<MarkedText text={author.name} {highlight} />
							{:else}
								<EmojiText text={author.name} />
							{/if}
						</ProfileLink>
						{#if author.badges}
							<UserBadges badges={author.badges} size="sm" class="-ml-0.5 self-center" />
						{/if}
						{#if author.handle}
							<!-- Hidden in a narrow card, where it would squeeze the name out. -->
							<ProfileLink
								href={author.url}
								person={author}
								tabindex={author.url ? -1 : undefined}
								class="-mb-1 hidden truncate pb-1 text-xs text-muted-foreground hover:underline @3xs:inline"
							>
								{#if highlight}
									<MarkedText text={`@${author.handle}`} {highlight} handle />
								{:else}
									@{author.handle}
								{/if}
							</ProfileLink>
						{/if}
					</span>
					{#if quote.publishedAt}
						<span class="text-xs text-dim-foreground" aria-hidden="true">·</span>
						<Timestamp iso={quote.publishedAt} />
					{/if}
					{#if quote.url}
						{const label = $derived(nouns.open)}
						<SimpleTooltip content={label}>
							{#snippet child({ props: { type: _button, ...props } })}
								<!-- `type` is meant for a <button> trigger; this one is a link. -->
								<Button
									{...props}
									href={quote.url}
									target="_blank"
									rel="noopener noreferrer"
									variant="ghost"
									size="icon-xs"
									class="-my-1 -mr-1.5 ml-auto text-muted-foreground"
									aria-label={label}
								>
									<ArrowUpRight aria-hidden="true" />
								</Button>
							{/snippet}
						</SimpleTooltip>
					{/if}
				</div>
			{/if}
			{#if quote.title}
				{#if quote.media.length > 0}
					<Gallery media={quote.media} postUrl={quote.url} class="mt-1 mb-0.5" />
				{/if}
				<p class="line-clamp-2 text-sm font-semibold break-words">
					{#if quote.url && ownArticle}
						<a
							href={quote.url}
							target="_blank"
							rel="noopener noreferrer"
							class="rounded-sm hover:underline focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
						>
							<EmojiText text={quote.title} />
						</a>
					{:else}
						<EmojiText text={quote.title} />
					{/if}
				</p>
				{@render written(quote, clip)}
			{:else}
				{@render written(quote, clip)}
				{#if quote.media.length > 0}
					<Gallery media={quote.media} postUrl={quote.url} class="mt-1 mb-0.5" />
				{/if}
			{/if}
			{#if quote.tagged}
				<TaggedPeople people={quote.tagged} />
			{/if}
			{#if quote.disclosures}
				<Disclosures disclosures={quote.disclosures} />
			{/if}
			{#if quote.quote && !nested}
				{@render quoted(quote.quote, author, true, 'mt-1')}
			{/if}
		</article>
	{/if}
{/snippet}

{@render quoted(quote, postAuthor, false, className)}
