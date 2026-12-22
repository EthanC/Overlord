<!-- What a feed's search found in a text (`match.ts`), marked: a blue fill (`info`) under the
     text, which is set in `foreground` (muted text would fall under 4.5:1 on the fill) and
     keeps its place, since the fill has no padding. The one place the look is set. -->
<script lang="ts">
	import EmojiText from '#lib/emoji/EmojiText.svelte';

	interface Props {
		text: string;
	}

	let { text }: Props = $props();
</script>

<mark class="rounded-xs bg-info/40 [box-decoration-break:clone] text-foreground">
	<EmojiText {text} />
</mark>
