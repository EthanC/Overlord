<!-- A plain text (a name, a handle) with what `highlight` finds in it marked (`Mark`), its
     emoji as Twemoji pictures like `EmojiText`'s. In a `handle`, whose words are written
     together, a term is found inside a word too (`markHandle`). The template has whitespace
     only at the edges of tags and blocks, where Svelte drops it: between two it would show in the text. -->
<script lang="ts">
	import EmojiText from '#lib/emoji/EmojiText.svelte';
	import Mark from './Mark.svelte';
	import { markHandle, markText, type TermMatcher } from './match';

	interface Props {
		text: string;
		/** Finds what to mark (`termMatcher`, `match.ts`). */
		highlight: TermMatcher;
		/** The text is a handle, with its `@`. */
		handle?: boolean;
	}

	let { text, highlight, handle = false }: Props = $props();

	/** `undefined` when nothing is found: the text shows as it is. */
	const pieces = $derived(handle ? markHandle(text, highlight) : markText(text, highlight));
</script>

{#if pieces}
	{#each pieces as piece, index (index)}
		{#if piece.match}<Mark text={piece.text} />{:else}<EmojiText text={piece.text} />{/if}
	{/each}
{:else}
	<EmojiText {text} />
{/if}
