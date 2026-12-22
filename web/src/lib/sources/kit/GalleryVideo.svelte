<!--
	A video tile of a gallery: an inline player. The first click (or Enter/Space) plays it; once
	it has started, a click on the tile opens the media viewer where the video is, and pointing
	at the tile (or focusing into it, or a tap) shows a bar across its foot: play/pause at the
	left and the time at the right (when the tile is wide enough). Pausing is that button's
	alone; seeking and sound are the viewer's. Before it has started, only the play button and
	the length show. While playing with the bar hidden, a thin progress line shows. It pauses
	once scrolled out of view, and left paused for five minutes it stops: the tile goes back to
	how it was before the video first played. Videos load only their metadata (or nothing, with a
	poster) until played.
-->
<script lang="ts">
	import Pause from '@lucide/svelte/icons/pause';
	import Play from '@lucide/svelte/icons/play';
	import RotateCcw from '@lucide/svelte/icons/rotate-ccw';
	import VideoOff from '@lucide/svelte/icons/video-off';
	import { untrack } from 'svelte';
	import { fade } from 'svelte/transition';

	import type { FeedVideo } from '#lib/api/types.ts';
	import SimpleTooltip from '#lib/components/SimpleTooltip.svelte';
	import { Button } from '#lib/components/ui/button/index.ts';
	import { Spinner } from '#lib/components/ui/spinner/index.ts';
	import { formatTime } from './gallery';
	import { VideoPlayer } from './video.svelte.ts';

	interface Props {
		video: FeedVideo;
		/** Accessible name of the tile ("Video 2 of 4: ..."). */
		label: string;
		/** Tooltip of the tile: the description; none when empty. */
		tooltip: string;
		/** CSS `grid-column` and `grid-row` of the tile. */
		column: string;
		row: string;
		/** Opens the viewer at this video, from `time` seconds. */
		onexpand: (time: number) => void;
	}

	let { video, label, tooltip, column, row, onexpand }: Props = $props();

	/** How long a tap shows the controls on a touch screen, in milliseconds. */
	const TAP_REVEAL_MS = 3000;
	/** How long a video may stay paused before it stops, in milliseconds. */
	const PAUSED_STOP_MS = 5 * 60 * 1000;

	const createPlayer = () => new VideoPlayer({ duration: untrack(() => video.duration) });

	// Key the tile by URL: a player belongs to one video. Stopping replaces it (`stop`).
	let player = $state.raw(createPlayer());

	let tile = $state<HTMLElement | null>(null);
	let tileButton = $state<HTMLElement | null>(null);
	let bar = $state<HTMLElement | null>(null);
	let hovered = $state(false);
	let focused = $state(false);
	let tapped = $state(false);
	let tapTimer: ReturnType<typeof setTimeout> | undefined;
	/** Whether the controls show: not before the video has first played. */
	const active = $derived(player.started && (hovered || focused || tapped));

	function onpointerdown(event: PointerEvent) {
		if (event.pointerType === 'mouse') return;
		tapped = true;
		clearTimeout(tapTimer);
		tapTimer = setTimeout(() => (tapped = false), TAP_REVEAL_MS);
	}

	$effect(() => () => clearTimeout(tapTimer));

	// Scrolled out of view, it pauses: nobody watches it, and its sound would come from nowhere.
	$effect(() => {
		if (player.paused || !tile) return;
		const observer = new IntersectionObserver(([entry]) => {
			if (entry && !entry.isIntersecting) player.pause();
		});
		observer.observe(tile);
		return () => observer.disconnect();
	});

	// Left paused (or at its end) for long, it stops. Playing again in time calls that off.
	$effect(() => {
		if (!player.started || !player.paused || player.failed) return;
		const timer = setTimeout(stop, PAUSED_STOP_MS);
		return () => clearTimeout(timer);
	});

	/**
	 * Puts the tile back to how it was before the video first played. A new player and a new
	 * `<video>` do that whole: the poster shows again and what was loaded is let go.
	 */
	function stop() {
		// The bar goes, and the focus a click or a key left in it with it. Only the keyboard's
		// place is kept: focusing the tile after a click would open its tooltip unasked.
		const focus = document.activeElement;
		if (focus instanceof HTMLElement && bar?.contains(focus)) {
			if (focus.matches(':focus-visible')) tileButton?.focus();
			else focus.blur();
		}
		player = createPlayer();
	}

	const playLabel = $derived(player.ended ? 'Replay' : player.paused ? 'Play' : 'Pause');
	const PlayIcon = $derived(player.ended ? RotateCcw : player.paused ? Play : Pause);

	function expand() {
		const time = player.currentTime;
		player.pause();
		onexpand(time);
	}
</script>

<div
	bind:this={tile}
	class="group/video @container relative min-h-0 min-w-0 overflow-hidden bg-muted"
	style:grid-column={column}
	style:grid-row={row}
	onpointerenter={(event) => event.pointerType === 'mouse' && (hovered = true)}
	onpointerleave={(event) => event.pointerType === 'mouse' && (hovered = false)}
	{onpointerdown}
	onfocusin={() => (focused = true)}
	onfocusout={(event) =>
		(focused = event.relatedTarget instanceof Node && !!tile?.contains(event.relatedTarget))}
	role="group"
	aria-label={label}
>
	{#if player.failed}
		<VideoOff class="absolute inset-0 m-auto size-5 text-muted-foreground" aria-hidden="true" />
	{:else}
		{#key player}
			<!-- Feeds carry no captions; the description names the video. -->
			<!-- svelte-ignore a11y_media_has_caption -->
			<video
				src={video.url}
				poster={video.poster}
				width={video.width}
				height={video.height}
				preload={video.poster ? 'none' : 'metadata'}
				loop={video.loop}
				playsinline
				disablepictureinpicture
				class="size-full object-cover"
				{@attach player.attach}
			></video>
		{/key}
	{/if}

	<!-- The whole tile plays the video, then opens the viewer; the bar sits above it. -->
	<SimpleTooltip
		content={tooltip}
		disabled={!tooltip}
		onclick={() => (player.started ? expand() : player.toggle())}
	>
		{#snippet child({ props })}
			<button
				{...props}
				bind:this={tileButton}
				type="button"
				class="absolute inset-0 flex items-center justify-center outline-none after:pointer-events-none after:absolute after:inset-0 focus-visible:after:ring-2 focus-visible:after:ring-ring focus-visible:after:ring-inset {player.started
					? 'cursor-zoom-in'
					: 'cursor-pointer'}"
				aria-label={player.started ? `Open ${label} in viewer` : `Play ${label}`}
				disabled={player.failed}
			>
				{#if player.waiting && !player.paused}
					<Spinner class="size-6 text-popover-foreground" />
				{:else if !player.started && !player.failed}
					<span
						class="flex size-10 items-center justify-center rounded-full bg-popover/85 text-popover-foreground shadow-md ring-1 ring-foreground/10 transition-transform group-hover/video:scale-105"
						aria-hidden="true"
					>
						<Play class="size-5 translate-x-px fill-current" />
					</span>
				{/if}
			</button>
		{/snippet}
	</SimpleTooltip>

	{#if active && !player.failed}
		<div
			bind:this={bar}
			class="absolute inset-x-1 bottom-1 flex items-center justify-between gap-1 rounded-md bg-popover/85 p-0.5 text-popover-foreground shadow-sm ring-1 ring-foreground/10 supports-backdrop-filter:backdrop-blur-sm"
			transition:fade={{ duration: 120 }}
		>
			<SimpleTooltip content={playLabel} onclick={() => player.toggle()}>
				{#snippet child({ props })}
					<Button {...props} variant="ghost" size="icon-sm" class="shrink-0" aria-label={playLabel}>
						<PlayIcon aria-hidden="true" />
					</Button>
				{/snippet}
			</SimpleTooltip>
			<span
				class="hidden pe-1.5 text-muted-foreground type-figure @[8rem]:inline"
				aria-hidden="true"
			>
				{formatTime(player.currentTime)} / {formatTime(player.duration)}
			</span>
		</div>
	{:else if player.paused && player.duration > 0}
		<span
			class="pointer-events-none absolute bottom-1.5 left-1.5 rounded-sm bg-popover/85 px-1.5 py-0.5 text-popover-foreground type-figure"
			aria-hidden="true"
		>
			{formatTime(player.started ? player.duration - player.currentTime : player.duration)}
		</span>
	{:else if !player.paused}
		<!-- Progress while the controls are hidden: transform only. -->
		<span
			class="pointer-events-none absolute inset-x-0 bottom-0 h-0.5 bg-foreground/20"
			aria-hidden="true"
		>
			<span class="block h-full origin-left bg-primary" style:transform="scaleX({player.progress})"
			></span>
		</span>
	{/if}
</div>
