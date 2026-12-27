<!--
	An item's pictures and videos: one at its own aspect (within limits), or 2 to 6 tiles in a
	16:9 grid. Past six, the last tile counts the rest ("+N"). Hovering a tile shows its item's
	description (alt text) in a tooltip ("N more images" on the "+N" tile). Picture tiles (and
	the "+N" tile) open the media viewer at their item; video tiles are inline players
	(`GalleryVideo`). Animated images carry a badge ("GIF") that plays and pauses them; they
	play on their own only if the dashboard autoplays animations (never under reduced motion,
	nor while the viewer is open). The box's size comes from the
	payload, not the media, so rows do not change height as they load. A lone video of sound
	alone (an audio room's) is a row 3rem high instead: there is no picture to give room to.

	An explicit item (`explicit`) is blurred under the word "Explicit" until it is clicked, each
	on its own, unless the dashboard blurs none (`explicit.svelte.ts`): the first click on its
	tile reveals it, in this post of this widget alone, and does nothing else. Until then its animation is still, and it has no
	tooltip and no badge. Revealed, it has a small button in its corner that hides it again
	(`HideButton`). The "+N" tile stays blurred under its count and opens the viewer, where
	the item is still hidden.
-->
<script lang="ts">
	import ImageOff from '@lucide/svelte/icons/image-off';
	import Pause from '@lucide/svelte/icons/pause';
	import Play from '@lucide/svelte/icons/play';
	import { SvelteSet } from 'svelte/reactivity';

	import { prefersReducedMotion } from 'svelte/motion';

	import type { FeedMedia } from '#lib/api/types.ts';
	import SimpleTooltip from '#lib/components/SimpleTooltip.svelte';
	import { getDashboard, hasDashboard } from '#lib/dashboard/store.svelte.ts';
	import AnimatedImage from './AnimatedImage.svelte';
	import { AnimationPlayback } from './animation.svelte.ts';
	import { concealed, hideable, useRevealed } from './explicit.svelte.ts';
	import ExplicitLabel from './ExplicitLabel.svelte';
	import {
		animationBadge,
		GALLERY_ASPECT,
		GALLERY_MAX_HEIGHT_REM,
		galleryLabel,
		galleryLayout,
		hideLabel,
		isAudio,
		revealLabel,
		singleAspect,
		tileLabel,
		tileTooltip
	} from './gallery';
	import GalleryVideo from './GalleryVideo.svelte';
	import HideButton from './HideButton.svelte';
	import { mediaViewer } from './viewer.svelte.ts';

	interface Props {
		/** Pictures and videos to show, already checked (`galleryMedia`). */
		media: FeedMedia[];
		/** Link to the post the gallery belongs to, already checked (`httpUrl`): the viewer copies it. */
		postUrl?: string;
		class?: string;
	}

	let { media, postUrl, class: className }: Props = $props();

	const layout = $derived(galleryLayout(media.length));
	/** Each tile with its item. */
	const tiles = $derived(
		layout.tiles.flatMap((tile) => {
			const item = media[tile.index];
			return item ? [{ ...tile, item }] : [];
		})
	);
	const aspect = $derived(
		tiles.length === 1 && tiles[0] ? singleAspect(tiles[0].item) : GALLERY_ASPECT
	);
	/** Whether the gallery is one video of sound alone: a row, not a picture's box. */
	const audioOnly = $derived(tiles.length === 1 && !!tiles[0] && isAudio(tiles[0].item));
	/** Items without a tile of their own, counted on the last tile. */
	const hidden = $derived(media.slice(tiles.length));
	/** URLs that failed to load. */
	const failed = new SvelteSet<string>();
	/** The dashboard the gallery is on, if any: it decides whether animations play on their own. */
	const dashboard = hasDashboard() ? getDashboard() : null;
	/** Whether explicit media is blurred until it is clicked: unless the dashboard says not. */
	const blur = $derived(dashboard?.blurExplicit ?? true);
	/** What has been revealed in the gallery's post, in its widget: the viewer it opens shares it. */
	const revealed = useRevealed();
	/** The buttons of the picture tiles, by index. */
	const buttons: Record<number, HTMLElement | null> = $state({});
	/** Which animated images play. */
	const playback = new AnimationPlayback(
		() => !!dashboard?.autoplayAnimations && !prefersReducedMotion.current
	);
</script>

{#if tiles.length > 0}
	<div
		role="group"
		aria-label={galleryLabel(media)}
		class={[
			'grid max-w-full gap-0.5 overflow-hidden rounded-lg border border-border bg-border',
			audioOnly && 'h-12',
			className
		]}
		style:grid-template-columns="repeat({layout.columns}, minmax(0, 1fr))"
		style:grid-template-rows="repeat({layout.rows}, minmax(0, 1fr))"
		style:aspect-ratio={audioOnly ? undefined : aspect}
		style:width="min(100%, {GALLERY_MAX_HEIGHT_REM * aspect}rem)"
	>
		{#each tiles as { item, ...tile } (tile.index)}
			{const more = $derived(tile.index === tiles.length - 1 ? layout.hidden : 0)}
			{const tooltip = $derived(tileTooltip(item.alt, more > 0 ? hidden : []))}
			{const kind = $derived(isAudio(item) ? 'audio' : item.type)}
			{const label = $derived(tileLabel(tile.index, media.length, kind, item.alt, more))}
			{const column = $derived(`${tile.column} / span ${tile.columnSpan}`)}
			{const row = $derived(`${tile.row} / span ${tile.rowSpan}`)}
			{const still = $derived(item.type === 'video' ? item.poster : item.url)}
			{const badge = $derived(item.type === 'image' ? animationBadge(item) : undefined)}
			{const broken = $derived(failed.has(item.url) || (!!still && failed.has(still)))}
			<!-- Explicit and not revealed yet: blurred. -->
			{const hide = $derived(concealed(item, blur, revealed))}
			<!-- Explicit and revealed: a button hides it again. -->
			{const canHide = $derived(hideable(item, blur, revealed))}
			<!-- The "+N" tile stays still, as what is blurred does; the viewer takes over while it is open. -->
			{const playing = $derived(
				!!badge && more === 0 && !hide && playback.playing(item.url) && !mediaViewer.open
			)}
			{#if item.type === 'video' && more === 0}
				{#key item.url}
					<GalleryVideo
						video={item}
						{label}
						{tooltip}
						{column}
						{row}
						{postUrl}
						concealed={hide}
						revealLabel={revealLabel(tile.index, media.length, 'video')}
						onreveal={() => revealed.reveal(item.url)}
						hideLabel={hideLabel(tile.index, media.length, 'video')}
						onhide={canHide ? () => revealed.hide(item.url) : undefined}
						onexpand={(time) => mediaViewer.show(media, tile.index, { time, postUrl, revealed })}
					/>
				{/key}
			{:else}
				<!-- A blurred tile is revealed by its first click; the "+N" tile opens the rest whatever it shows. -->
				{const reveals = $derived(hide && more === 0)}
				<!-- The description on hover ("N more images" on the "+N" tile); none without one, nor while blurred. -->
				<SimpleTooltip
					content={tooltip}
					disabled={!tooltip || reveals}
					onclick={() =>
						reveals
							? revealed.reveal(item.url)
							: mediaViewer.show(media, tile.index, { postUrl, revealed })
					}
				>
					{#snippet child({ props })}
						<button
							{...props}
							bind:this={buttons[tile.index]}
							class={[
								'relative min-h-0 min-w-0 overflow-hidden bg-muted outline-none after:pointer-events-none after:absolute after:inset-0 focus-visible:after:ring-2 focus-visible:after:ring-ring focus-visible:after:ring-inset',
								// The "+N" tile opens the rest of the gallery rather than enlarging one picture.
								more > 0 || reveals ? 'cursor-pointer' : 'cursor-zoom-in',
								hide && 'explicit-box'
							]}
							style:grid-column={column}
							style:grid-row={row}
							aria-label={reveals ? revealLabel(tile.index, media.length, item.type) : label}
						>
							{#if broken}
								<ImageOff
									class="absolute inset-0 m-auto size-5 text-muted-foreground"
									aria-hidden="true"
								/>
							{:else if still}
								<AnimatedImage
									src={still}
									playing={!badge || playing}
									animated={!!badge}
									stillSide={768}
									alt=""
									width={item.width}
									height={item.height}
									loading="lazy"
									decoding="async"
									referrerpolicy="no-referrer"
									draggable="false"
									class={[
										// Nothing of the picture answers the pointer (the cursor does): an
										// opacity dims a post's media, and fading one has the browser draw the
										// picture on a layer of its own, where it is scaled differently.
										'size-full object-cover',
										// Scaled, so the tile clips the blur's soft edge.
										hide && 'scale-140 explicit-veil'
									]}
									onerror={() => failed.add(still)}
								/>
							{:else if item.type === 'video' && !item.stream}
								<!-- A video without a poster: its first frame. Not a stream's, which is
								     asked for only when played. -->
								<video
									src={item.url}
									preload="metadata"
									muted
									playsinline
									class={['size-full object-cover', hide && 'scale-140 explicit-veil']}
									onerror={() => failed.add(item.url)}
								></video>
							{/if}
							{#if reveals && !broken}
								<ExplicitLabel />
							{/if}
							{#if more > 0}
								<span
									aria-hidden="true"
									class="pointer-events-none absolute inset-0 flex items-center justify-center bg-background/60 text-xl font-semibold text-foreground tabular-nums"
								>
									+{more}
								</span>
							{/if}
						</button>
					{/snippet}
				</SimpleTooltip>
				{#if badge && more === 0 && !broken && !hide}
					<!-- Over the tile, in its grid area: the badge pauses and plays the animation. -->
					{const action = $derived(playback.playing(item.url) ? 'Pause' : 'Play')}
					<SimpleTooltip content="{action} animation" onclick={() => playback.toggle(item.url)}>
						{#snippet child({ props })}
							<button
								{...props}
								type="button"
								class="relative z-10 m-1.5 flex h-5 cursor-pointer items-center gap-1 self-end justify-self-start rounded-sm bg-popover/85 px-1.5 text-[0.625rem] font-semibold tracking-wide text-popover-foreground shadow-sm ring-1 ring-foreground/10 outline-none hover:bg-popover focus-visible:ring-2 focus-visible:ring-ring"
								style:grid-column={column}
								style:grid-row={row}
								aria-label="{action} {label}"
							>
								{#if action === 'Pause'}
									<Pause class="size-2.5 fill-current" aria-hidden="true" />
								{:else}
									<Play class="size-2.5 fill-current" aria-hidden="true" />
								{/if}
								{badge}
							</button>
						{/snippet}
					</SimpleTooltip>
				{/if}
				{#if canHide && !broken}
					<!-- Over the tile, in its grid area, as the badge is. -->
					<HideButton
						kind={item.type}
						label={hideLabel(tile.index, media.length, item.type)}
						tile={buttons[tile.index]}
						onhide={() => revealed.hide(item.url)}
						class="relative z-10"
						style="grid-column: {column}; grid-row: {row}"
					/>
				{/if}
			{/if}
		{/each}
	</div>
{/if}
