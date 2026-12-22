<!-- The picture of a poll's option, as a thumbnail before its bar (`PollResults.svelte`): a
     button that opens it in the media viewer. Its box is square whatever the picture is, so a
     row's height never depends on the loaded picture. An animated one plays only if the dashboard
     autoplays animations (never under reduced motion). One that fails to load is an `image-off`
     icon and no button. -->
<script lang="ts">
	import ImageOff from '@lucide/svelte/icons/image-off';
	import { prefersReducedMotion } from 'svelte/motion';

	import type { FeedMedia } from '#lib/api/types.ts';
	import { getDashboard, hasDashboard } from '#lib/dashboard/store.svelte.ts';
	import AnimatedImage from './AnimatedImage.svelte';
	import { animationBadge } from './gallery';

	interface Props {
		/** The picture, already checked (`feedPoll`). */
		image: FeedMedia;
		/** What the option is called: its label, else its emoji. */
		name: string;
		/** Opens the picture in the media viewer. */
		onopen: () => void;
	}

	let { image, name, onopen }: Props = $props();

	/** The dashboard the poll is on, if any: it decides whether an animation plays. */
	const dashboard = hasDashboard() ? getDashboard() : null;
	const animated = $derived(image.type === 'image' && animationBadge(image) !== undefined);
	const playing = $derived(!!dashboard?.autoplayAnimations && !prefersReducedMotion.current);
	/** The picture that failed to load; a new one gets its own chance. */
	let failedUrl = $state<string>();
	const failed = $derived(failedUrl === image.url);
</script>

{#if failed}
	<span
		role="img"
		aria-label="Picture of {name}, unavailable"
		class="flex size-10 shrink-0 items-center justify-center rounded-md bg-muted text-muted-foreground"
	>
		<ImageOff class="size-4" aria-hidden="true" />
	</span>
{:else}
	<button
		type="button"
		aria-label="View picture of {name}"
		class="relative size-10 shrink-0 cursor-zoom-in overflow-hidden rounded-md bg-muted"
		onclick={onopen}
	>
		<!-- Decorative: the button is named by the option. -->
		<AnimatedImage
			src={image.url}
			playing={!animated || playing}
			stillSide={128}
			alt=""
			loading="lazy"
			decoding="async"
			referrerpolicy="no-referrer"
			draggable="false"
			class="size-full object-cover transition-opacity hover:opacity-90"
			onerror={() => (failedUrl = image.url)}
		/>
	</button>
{/if}
