<!-- A list item's square picture: a button that opens it in the media viewer. Its box is square
     whatever the picture is. One that fails to load is an `image-off` icon on `bg-muted` and no
     button. The box is rounded and clipped here, not by `Item.Media`, which would clip the
     button's focus outline too. -->
<script lang="ts">
	import ImageOff from '@lucide/svelte/icons/image-off';

	interface Props {
		src: string;
		/** What the picture shows, as its source describes it; empty for a decorative one. */
		alt: string;
		/** What the button is named for: the picture's description, else its row's title. */
		name?: string;
		size: number;
		/** Opens the picture in the media viewer. */
		onopen: () => void;
	}

	let { src, alt, name, size, onopen }: Props = $props();

	/** The picture that failed to load; a new one gets its own chance. */
	let failedSrc = $state<string | null>(null);
	const failed = $derived(failedSrc === src);
</script>

{#if failed}
	<span
		role={alt ? 'img' : undefined}
		aria-label={alt || undefined}
		aria-hidden={alt ? undefined : 'true'}
		class="flex size-full items-center justify-center rounded-sm bg-muted text-muted-foreground"
	>
		<ImageOff class="size-1/2" aria-hidden="true" />
	</span>
{:else}
	<button
		type="button"
		aria-label={name ? `View picture of ${name}` : 'View picture'}
		class="block size-full cursor-zoom-in overflow-hidden rounded-sm"
		onclick={onopen}
	>
		<!-- Decorative: the button is named for it. -->
		<img
			{src}
			alt=""
			width={size}
			height={size}
			loading="lazy"
			decoding="async"
			referrerpolicy="no-referrer"
			draggable="false"
			class="bg-muted"
			onerror={() => (failedSrc = src)}
		/>
	</button>
{/if}
