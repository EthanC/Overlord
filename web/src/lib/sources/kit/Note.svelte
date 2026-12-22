<!-- A note below an item (a `FeedNote`, read with `feedNote` in `note.ts`): context, a content
     warning or a correction, shown as a shadcn Alert in the note's tone. -->
<script lang="ts">
	import Info from '@lucide/svelte/icons/info';
	import OctagonAlert from '@lucide/svelte/icons/octagon-alert';
	import TriangleAlert from '@lucide/svelte/icons/triangle-alert';

	import EmojiText from '#lib/emoji/EmojiText.svelte';
	import * as Alert from '#lib/components/ui/alert/index.ts';
	import { cn } from '#lib/utils.ts';
	import type { ShownNote } from './note';

	interface Props {
		note: ShownNote;
		class?: string;
	}

	let { note, class: className }: Props = $props();

	const ICONS = { info: Info, warning: TriangleAlert, destructive: OctagonAlert };
	const variant = $derived(note.tone === 'info' ? 'default' : note.tone);
	const Icon = $derived(ICONS[note.tone]);
</script>

<!-- `role="note"`: an alert's role would be announced every time a row renders. -->
<Alert.Root {variant} role="note" class={cn('px-3 py-2.5', className)}>
	<Icon aria-hidden="true" />
	{#if note.title}
		<Alert.Title><EmojiText text={note.title} /></Alert.Title>
	{/if}
	<Alert.Description class="break-words whitespace-pre-line">
		<EmojiText text={note.text} />
	</Alert.Description>
</Alert.Root>
