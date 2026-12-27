<!-- The small picture after a word (`ShownIcon`: X's hashflag after a hashtag), as large as an
     emoji. It shows until its end (`until`), by the shared clock. Decoration: no `alt`, no
     tooltip, and nothing at all once it fails to load. -->
<script module lang="ts">
	import { SvelteSet } from 'svelte/reactivity';

	import type { ShownIcon } from './rich-text';

	/** The pictures that failed to load, by URL. */
	const failed = new SvelteSet<string>();
</script>

<script lang="ts">
	import { clock } from '#lib/time.svelte.ts';
	import { cn } from '#lib/utils.ts';

	interface Props {
		icon: ShownIcon;
		class?: string;
	}

	let { icon, class: className }: Props = $props();

	const shows = $derived(
		!failed.has(icon.url) && (icon.until === undefined || clock.now < icon.until)
	);
</script>

{#if shows}
	<img
		src={icon.url}
		alt=""
		draggable="false"
		decoding="async"
		class={cn('ms-[0.15em] inline-block size-[1.2em] max-w-none align-[-0.25em]', className)}
		onerror={() => failed.add(icon.url)}
	/>
{/if}
