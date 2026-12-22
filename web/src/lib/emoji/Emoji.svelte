<!-- One emoji as its Twemoji picture (`emoji.ts`), sized by `class` (e.g. as an icon). Like
     `EmojiText`, a picture that fails to load shows the emoji as text instead. Decorative: the
     surrounding control names it. -->
<script lang="ts">
	import { cn } from '#lib/utils.ts';

	import { emojiSrc } from './emoji';
	import { failedEmoji } from './failed';

	interface Props {
		emoji: string;
		class?: string;
	}

	let { emoji, class: className }: Props = $props();

	const src = $derived(emojiSrc(emoji));
</script>

{#if src && !failedEmoji.has(src)}
	<img
		{src}
		alt=""
		aria-hidden="true"
		draggable="false"
		decoding="async"
		class={cn('inline-block max-w-none shrink-0', className)}
		onerror={() => failedEmoji.add(src)}
	/>
{:else}
	<span
		aria-hidden="true"
		class={cn('inline-flex shrink-0 items-center justify-center leading-none', className)}
	>
		{emoji}
	</span>
{/if}
