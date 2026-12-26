<!-- Fallback renderer for sources without their own item component. -->
<script lang="ts">
	import EmojiText from '#lib/emoji/EmojiText.svelte';
	import type { JsonValue } from '#lib/api/types.ts';
	import Disclosures from './kit/Disclosures.svelte';
	import { feedDisclosures } from './kit/disclosure';
	import Gallery from './kit/Gallery.svelte';
	import { payloadMedia } from './kit/gallery';
	import { httpUrl, postLink } from './kit/link';
	import LinkPreview from './kit/LinkPreview.svelte';
	import { payloadLinkPreview } from './kit/link-preview';
	import StockCard from './kit/StockCard.svelte';
	import { payloadStock } from './kit/stock';
	import Note from './kit/Note.svelte';
	import { payloadNote } from './kit/note';
	import { payloadPoll } from './kit/poll';
	import PollResults from './kit/PollResults.svelte';
	import PostContext from './kit/PostContext.svelte';
	import PostText from './kit/PostText.svelte';
	import { feedUser, postContexts } from './kit/post-context';
	import QuotedPost from './kit/QuotedPost.svelte';
	import { payloadQuote, quoteTranslations } from './kit/quote';
	import { payloadText } from './kit/rich-text';
	import { taggedPeople } from './kit/tagged';
	import TaggedPeople from './kit/TaggedPeople.svelte';
	import Timestamp from './kit/Timestamp.svelte';
	import TranslateButton from './kit/TranslateButton.svelte';
	import { useTranslation } from './kit/translated.svelte.ts';
	import { payloadTranslation } from './kit/translation';
	import type { SourceItemProps } from './types';

	let { item, payload }: SourceItemProps<JsonValue> = $props();

	// Which text the item shows is one choice, shared by its text, its quoted posts' and its
	// button: outside a feed row this makes it the item's own.
	const choice = useTranslation();

	const record = $derived(
		payload && typeof payload === 'object' && !Array.isArray(payload)
			? (payload as Record<string, JsonValue>)
			: {}
	);
	const pick = (...keys: string[]) => {
		for (const key of keys) {
			const value = record[key];
			if (typeof value === 'string' && value.trim()) return value;
		}
		return undefined;
	};
	const title = $derived(pick('title', 'name', 'headline'));
	/** Plain or formatted (a `FeedText`, `server/src/sources/rich_text.rs`). */
	const body = $derived(payloadText(record, ['body', 'text', 'content', 'summary', 'description']));
	/**
	 * A `translation` field (a `FeedTranslation`) is the text in English, shown in its place
	 * while the dashboard translates posts.
	 */
	const translation = $derived(body.length > 0 ? payloadTranslation(record) : undefined);
	/** The item's page: its title, its timestamp and the item (outside its links and controls) open it. */
	const safeUrl = $derived(httpUrl(pick('url', 'link', 'href')));
	/**
	 * A `media` field of `FeedMedia`s (`server/src/sources/media.rs`), or an `images` field of
	 * `FeedImage`s, shows as a gallery.
	 */
	const media = $derived(payloadMedia(record));
	/** A `tagged` field (`FeedUser`s) names the people tagged in the gallery, below it. */
	const tagged = $derived(taggedPeople(record.tagged));
	/**
	 * A `disclosures` field (`FeedDisclosure`s, `server/src/sources/disclosure.rs`) shows below
	 * the item's text and gallery.
	 */
	const disclosures = $derived(feedDisclosures(record.disclosures));
	/** A `note` field (a `FeedNote`, `server/src/sources/note.rs`) shows below the item. */
	const note = $derived(payloadNote(record));
	/**
	 * `repost` and `reply` fields (a `FeedRepost` and a `FeedReply`,
	 * `server/src/sources/post_context.rs`) show above the item.
	 */
	const contexts = $derived(postContexts(record));
	/** A `quote` field (a `FeedQuote`, `server/src/sources/quote.rs`) shows inside the item. */
	const quote = $derived(payloadQuote(record));
	/** The translations the item came with, while posts are translated: with one, it has the button that switches it. */
	const translations = $derived(
		choice.offered ? [...(translation ? [translation] : []), ...quoteTranslations(quote)] : []
	);
	/**
	 * A `link_preview` field (a `FeedLinkPreview`, `server/src/sources/link_preview.rs`) shows
	 * inside the item, below its text and gallery.
	 */
	const linkPreview = $derived(payloadLinkPreview(record));
	/**
	 * A `poll` field (a `FeedPoll`, `server/src/sources/poll.rs`) shows its results inside the
	 * item, below its text and gallery, with the pictures its options have.
	 */
	const poll = $derived(payloadPoll(record));
	/**
	 * A `stock` field (a `FeedStock`, `server/src/sources/stock.rs`) shows the asset the item
	 * names as a stock card, below its text and gallery.
	 */
	const stock = $derived(payloadStock(record));
</script>

<div
	class={['flex flex-col gap-1 px-4 py-3', safeUrl && 'cursor-pointer']}
	{@attach postLink(safeUrl)}
>
	{#if contexts.length > 0}
		<div class="mb-1 flex flex-col">
			{#each contexts as context (context.kind)}
				<PostContext {context} />
			{/each}
		</div>
	{/if}
	<div class="flex items-baseline gap-2">
		{#if title}
			<p class="min-w-0 flex-1 truncate font-medium">
				{#if safeUrl}
					<a href={safeUrl} target="_blank" rel="noopener noreferrer" class="hover:underline">
						<EmojiText text={title} />
					</a>
				{:else}
					<EmojiText text={title} />
				{/if}
			</p>
		{:else}
			<p class="min-w-0 flex-1 truncate text-xs text-dim-foreground">{item.external_id}</p>
		{/if}
		<Timestamp iso={item.published_at} href={safeUrl} />
		{#if translations.length > 0}
			<!-- Switches the item between its translations and its texts as written. -->
			<TranslateButton {translations} class="-my-1 -me-1.5 shrink-0 self-center" />
		{/if}
	</div>
	{#if body.length > 0}
		<PostText text={body} {translation} class="break-words text-foreground/90" />
	{/if}
	{#if media.length > 0}
		<Gallery {media} postUrl={safeUrl} class="mt-1" />
	{:else if body.length === 0 && !title && !note && !quote && !linkPreview && !poll && !stock}
		<pre class="overflow-hidden text-xs text-muted-foreground">{
			JSON.stringify(payload, null, 2).slice(0, 400)
		}</pre>
	{/if}
	{#if tagged.length > 0}
		<TaggedPeople people={tagged} class="mt-0.5" />
	{/if}
	{#if disclosures.length > 0}
		<Disclosures {disclosures} class="mt-0.5" />
	{/if}
	{#if poll}
		<PollResults {poll} postUrl={safeUrl} class="mt-1" />
	{/if}
	{#if stock}
		<StockCard {stock} class="mt-1" />
	{/if}
	{#if linkPreview}
		<LinkPreview preview={linkPreview} class="mt-1" />
	{/if}
	{#if quote}
		<QuotedPost {quote} postAuthor={feedUser(record.author)} class="mt-1" />
	{/if}
	{#if note}
		<Note {note} class="mt-1" />
	{/if}
</div>
