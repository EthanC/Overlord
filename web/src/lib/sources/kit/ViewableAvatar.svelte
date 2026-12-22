<!-- An author's avatar. With a picture, a button that opens it in the media viewer; with only
     initials (or a picture that failed to load), plain, so a click falls through to the post. -->
<script lang="ts">
	import { cn } from '#lib/utils.ts';
	import Avatar from './Avatar.svelte';
	import { mediaViewer } from './viewer.svelte.ts';

	interface Props {
		name: string;
		/** Already checked (`isSafeImageUrl`). */
		src?: string;
		/** Background hue (0-359) for the initials. */
		hue?: number;
		size?: number;
		class?: string;
	}

	let { name, src, hue, size, class: className }: Props = $props();

	let failed = $state(false);
	const label = $derived(`View ${name}'s avatar`);
</script>

{#if src && !failed}
	<button
		type="button"
		aria-label={label}
		class={cn('flex shrink-0 cursor-zoom-in rounded-full', className)}
		onclick={() => mediaViewer.show([{ type: 'image', url: src, alt: `${name}'s avatar` }])}
	>
		<Avatar {name} {src} {hue} {size} bind:failed />
	</button>
{:else}
	<span class={cn('flex shrink-0', className)}>
		<Avatar {name} {src} {hue} {size} bind:failed />
	</span>
{/if}
