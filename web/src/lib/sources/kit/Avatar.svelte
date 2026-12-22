<!-- Round avatar: an image, or initials on a coloured background. -->
<script lang="ts">
	interface Props {
		name: string;
		src?: string | null;
		/** Background hue (0-359) for the initials fallback. */
		hue?: number;
		size?: number;
		/** Whether the picture failed to load (initials show instead). */
		failed?: boolean;
	}

	let { name, src, hue = 220, size = 36, failed = $bindable(false) }: Props = $props();
	const initials = $derived(
		name
			.split(/\s+/)
			// Each word's first letter or digit, so an emoji (or half of one) never becomes one.
			.map((part) => part.match(/[\p{L}\p{N}]/u)?.[0]?.toUpperCase() ?? '')
			.filter(Boolean)
			.slice(0, 2)
			.join('')
	);
</script>

{#if src && !failed}
	<img
		{src}
		alt=""
		width={size}
		height={size}
		loading="lazy"
		decoding="async"
		referrerpolicy="no-referrer"
		class="shrink-0 rounded-full bg-muted object-cover"
		style:width="{size}px"
		style:height="{size}px"
		onerror={() => (failed = true)}
	/>
{:else}
	<span
		aria-hidden="true"
		class="inline-flex shrink-0 items-center justify-center rounded-full font-semibold text-white"
		style:width="{size}px"
		style:height="{size}px"
		style:font-size="{Math.round(size * 0.38)}px"
		style:background="oklch(0.55 0.13 {hue})"
	>
		{initials}
	</span>
{/if}
