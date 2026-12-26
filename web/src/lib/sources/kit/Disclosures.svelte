<!-- What a post's source states about it (its `FeedDisclosure`s, read with `feedDisclosures` in
     `disclosure.ts`), such as "Made with AI": a quiet line below the text and gallery it is
     about, each with the icon of its kind. In a post and in a quoted post alike. -->
<script lang="ts">
	import Handshake from '@lucide/svelte/icons/handshake';
	import Info from '@lucide/svelte/icons/info';
	import Sparkles from '@lucide/svelte/icons/sparkles';

	import EmojiText from '#lib/emoji/EmojiText.svelte';
	import { cn } from '#lib/utils.ts';
	import type { ShownDisclosure } from './disclosure';

	interface Props {
		disclosures: ShownDisclosure[];
		class?: string;
	}

	let { disclosures, class: className }: Props = $props();

	const ICONS = { ai: Sparkles, paid: Handshake, other: Info };
</script>

<ul
	aria-label="Disclosures"
	class={cn('flex flex-wrap gap-x-3 gap-y-0.5 text-xs text-muted-foreground', className)}
>
	{#each disclosures as disclosure (disclosure.label)}
		{const Icon = $derived(ICONS[disclosure.kind])}
		<li class="flex min-w-0 items-start gap-1">
			<Icon class="mt-0.5 size-3 shrink-0" aria-hidden="true" />
			<span class="min-w-0 break-words"><EmojiText text={disclosure.label} /></span>
		</li>
	{/each}
</ul>
