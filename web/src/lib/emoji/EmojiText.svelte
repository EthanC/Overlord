<!-- Text with its emoji drawn as Twemoji pictures (`emoji.ts`), inline and sized to the text.
     Each picture's `alt` is the emoji, so screen readers, copying and the accessible name read
     the text as written. A picture that fails to load (offline, blocked) shows the emoji as
     text instead, everywhere it appears. `data-emoji` has the page's `EmojiTooltip` name the emoji
     when it is pointed at. The template has whitespace
     only at the edges of tags and blocks, where Svelte drops it: between two it would show in the text. -->
<script lang="ts">
	import { emojiParts } from './emoji';
	import { failedEmoji as failed } from './failed';

	interface Props {
		text: string;
	}

	let { text }: Props = $props();

	const parts = $derived(emojiParts(text));
</script>

{#each parts as part, index (index)}
	{#if typeof part === 'string'}
		{part}
	{:else if failed.has(part.src)}
		<span data-emoji={part.text}>{part.text}</span>
	{:else}
		<img
			src={part.src}
			alt={part.text}
			data-emoji={part.text}
			draggable="false"
			decoding="async"
			class="mx-[0.05em] inline-block size-[1.2em] max-w-none align-[-0.25em]"
			onerror={() => failed.add(part.src)}
		/>
	{/if}
{/each}
