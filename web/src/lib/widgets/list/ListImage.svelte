<!-- A list item's square image; an `image-off` icon on `bg-muted` if it fails to load. -->
<script lang="ts">
	import ImageOff from '@lucide/svelte/icons/image-off';

	interface Props {
		src: string;
		alt: string;
		size: number;
	}

	let { src, alt, size }: Props = $props();

	/** The picture that failed to load; a new one gets its own chance. */
	let failedSrc = $state<string | null>(null);
	const failed = $derived(failedSrc === src);
</script>

{#if failed}
	<span
		role={alt ? 'img' : undefined}
		aria-label={alt || undefined}
		aria-hidden={alt ? undefined : 'true'}
		class="flex size-full items-center justify-center bg-muted text-muted-foreground"
	>
		<ImageOff class="size-1/2" aria-hidden="true" />
	</span>
{:else}
	<img
		{src}
		{alt}
		width={size}
		height={size}
		loading="lazy"
		decoding="async"
		referrerpolicy="no-referrer"
		class="bg-muted"
		onerror={() => (failedSrc = src)}
	/>
{/if}
