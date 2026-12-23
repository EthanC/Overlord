<!--
	A post's text, or a quoted post's. With a `translation` (what the post's source made of the
	text in English, read with `feedTranslation` in `translation.ts`), the translation shows in
	the text's place while the post shows its translations (`translated.svelte.ts`: the
	dashboard's "Translate Posts", unless the post's button switched it). Nothing here says
	which of the two shows: the post's button does (`TranslateButton`). With `highlight`, what
	the feed's search found is marked in whichever text shows.
-->
<script lang="ts">
	import { markMatches, type TermMatcher } from './match';
	import type { ShownBlock } from './rich-text';
	import RichText from './RichText.svelte';
	import { useTranslation } from './translated.svelte.ts';
	import type { ShownTranslation } from './translation';

	interface Props {
		/** The text as it was written; not empty. */
		text: ShownBlock[];
		/** Its translation, shown in its place while the post shows translations; none shows the text. */
		translation?: ShownTranslation;
		/** Finds what to mark in the text shown (`termMatcher`, `match.ts`); nothing without. */
		highlight?: TermMatcher;
		class?: string;
	}

	let { text, translation, highlight, class: className }: Props = $props();

	/** Which text the post around shows. */
	const post = useTranslation();

	const translated = $derived(!!translation && post.shown);
	const blocks = $derived.by(() => {
		const shown = translation && post.shown ? translation.text : text;
		return highlight ? markMatches(shown, highlight) : shown;
	});
	/** The language of what shows, where it is known: a translation's is English. */
	const lang = $derived(translation ? (translated ? 'en' : translation.code) : undefined);
</script>

<RichText {blocks} {lang} class={className} />
