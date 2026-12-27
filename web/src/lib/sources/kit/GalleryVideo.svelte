<!--
	A video tile of a gallery: an inline player. The first click (or Enter/Space) plays it; once
	it has started, a click on the tile opens the media viewer where the video is, and pointing
	at the tile (or focusing into it, or a tap) shows its controls, two pieces afloat over its
	foot with the video showing between them: play/pause at the left and the time at the right
	(when the tile is wide enough). Pausing is that button's alone; seeking and sound are the
	viewer's. Before it has started, only the play button and the length show. While it plays, a
	thin progress line shows along its foot. It pauses once scrolled out of view, and left paused
	for five minutes it stops: the tile goes back to how it was before the video first played.
	Videos load only their metadata (or nothing, with a poster) until played.

	A stream (a broadcast: `video.stream`) loads nothing at all until played, since its address
	is asked of its source then. Before it plays, the tile says "Live" in place of a length while
	it is broadcast, and how many watched it (or watch) when the tile has room. Where the browser
	plays no stream by itself, or once one has failed, a click opens the post it belongs to
	(`postUrl`) instead. A video of sound alone (`video.audio`: an audio room) has no picture: the
	tile is a row with a play button, the time and the count. It plays in the mini player
	(`mini-player.svelte.ts`), never here, so it plays on when its post scrolls away: a click
	starts it there, and while the mini player holds it the row shows that player's state and a
	click plays and pauses it there. It never opens the viewer.

	An explicit video not yet revealed (`concealed`) is blurred, with the word "Explicit" in
	place of the play button: the first click asks for it to be revealed (`onreveal`) and plays
	nothing. Revealed, it has a small button in its corner that asks for it to be hidden again
	(`onhide`), which pauses it.
-->
<script lang="ts">
	import ArrowUpRight from '@lucide/svelte/icons/arrow-up-right';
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
	import { formatCount } from '#lib/time.svelte.ts';
	import ExplicitLabel from './ExplicitLabel.svelte';
	import { formatTime, viewsLabel } from './gallery';
	import HideButton from './HideButton.svelte';
	import { miniPlayer } from './mini-player.svelte.ts';
	import { nativeMenu } from './native-menu';
	import { canPlayStreams, VideoPlayer } from './video.svelte.ts';

	interface Props {
		video: FeedVideo;
		/** Accessible name of the tile ("Video 2 of 4: ..."). */
		label: string;
		/** Tooltip of the tile: the description; none when empty. */
		tooltip: string;
		/** CSS `grid-column` and `grid-row` of the tile. */
		column: string;
		row: string;
		/** Link to the post the video belongs to, already checked: where a stream that cannot play here opens. */
		postUrl?: string;
		/** Whether the video is explicit and still blurred: a click then asks for `onreveal`. */
		concealed?: boolean;
		/** Accessible name of the tile while it is (`revealLabel`). */
		revealLabel?: string;
		/** The video is to be revealed. */
		onreveal?: () => void;
		/** Accessible name of the button that hides the video again (`hideLabel`). */
		hideLabel?: string;
		/** The video, explicit and revealed, is to be hidden again: only then has it the button. */
		onhide?: () => void;
		/** Opens the viewer at this video, from `time` seconds. */
		onexpand: (time: number) => void;
	}

	let {
		video,
		label,
		tooltip,
		column,
		row,
		postUrl,
		concealed = false,
		revealLabel = 'Reveal explicit video',
		onreveal,
		hideLabel = 'Hide explicit video',
		onhide,
		onexpand
	}: Props = $props();

	/** How long a tap shows the controls on a touch screen, in milliseconds. */
	const TAP_REVEAL_MS = 3000;
	/** How long a video may stay paused before it stops, in milliseconds. */
	const PAUSED_STOP_MS = 5 * 60 * 1000;

	const createPlayer = () =>
		untrack(
			() =>
				new VideoPlayer({
					duration: video.duration,
					live: video.live,
					stream: video.stream,
					audio: video.audio,
					loop: video.loop
				})
		);

	// Key the tile by URL: a player belongs to one video. Stopping replaces it (`stop`).
	let own = $state.raw(createPlayer());
	/** The mini player's player, while it plays this video of sound alone. */
	const held = $derived(video.audio && miniPlayer.holds(video, postUrl) ? miniPlayer.player : null);
	/**
	 * The player the tile shows the state of: its own, which drives its `<video>`. Sound alone has
	 * no `<video>` here: its row shows the mini player's while that plays it, else its own, which
	 * never plays and so says how it is at rest.
	 */
	const player = $derived(held ?? own);

	let tile = $state<HTMLElement | null>(null);
	let tileButton = $state<HTMLElement | null>(null);
	let controls = $state<HTMLElement | null>(null);
	let hovered = $state(false);
	let focused = $state(false);
	let tapped = $state(false);
	let tapTimer: ReturnType<typeof setTimeout> | undefined;
	/** Whether the controls show: not before the video has first played, and never over sound alone. */
	const active = $derived(
		player.started && !video.audio && !concealed && (hovered || focused || tapped)
	);

	/** Whether the browser plays no stream by itself. Known once the page runs. */
	let unplayable = $state(false);
	$effect(() => {
		if (video.stream) unplayable = !canPlayStreams();
	});
	/** Whether a click opens the post instead: its stream cannot play here, or has failed. */
	const external = $derived(!!video.stream && !!postUrl && (unplayable || player.failed));
	/** How many watched it, or watch. */
	const count = $derived(viewsLabel(video, formatCount));

	function onpointerdown(event: PointerEvent) {
		if (event.pointerType === 'mouse') return;
		tapped = true;
		clearTimeout(tapTimer);
		tapTimer = setTimeout(() => (tapped = false), TAP_REVEAL_MS);
	}

	$effect(() => () => clearTimeout(tapTimer));

	function onfocusout(event: FocusEvent) {
		const next = event.relatedTarget;
		if (next instanceof Node) focused = !!tile?.contains(next);
		// Focus that goes nowhere may be back at once: a control first focused is rendered anew
		// by its tooltip, which focuses it again. Taken as gone meanwhile, the controls would go,
		// and that control with them. So look once that has had its turn.
		else setTimeout(() => (focused = !!tile?.contains(document.activeElement)));
	}

	// Scrolled out of view, it pauses: nobody watches it, and its sound would come from nowhere.
	// Not sound alone, which plays in the mini player wherever its post is.
	$effect(() => {
		if (video.audio || player.paused || !tile) return;
		const observer = new IntersectionObserver(([entry]) => {
			if (entry && !entry.isIntersecting) player.pause();
		});
		observer.observe(tile);
		return () => observer.disconnect();
	});

	// Blurred while it plays (it was hidden again, or the dashboard's blur was turned on meanwhile),
	// it pauses: nobody watches a blur, and playing under one costs every frame.
	$effect(() => {
		if (concealed && !video.audio && !player.paused) player.pause();
	});

	// Left paused (or at its end) for long, it stops. Playing again in time calls that off. The
	// mini player keeps what it plays until it is closed.
	$effect(() => {
		if (video.audio || !player.started || !player.paused || player.failed) return;
		const timer = setTimeout(stop, PAUSED_STOP_MS);
		return () => clearTimeout(timer);
	});

	/**
	 * Puts the tile back to how it was before the video first played. A new player and a new
	 * `<video>` do that whole: the poster shows again and what was loaded is let go.
	 */
	function stop() {
		// The controls go, and the focus a click or a key left in them with them. Only the
		// keyboard's place is kept: focusing the tile after a click would open its tooltip unasked.
		const focus = document.activeElement;
		if (focus instanceof HTMLElement && controls?.contains(focus)) {
			if (focus.matches(':focus-visible')) tileButton?.focus();
			else focus.blur();
		}
		own = createPlayer();
	}

	const playLabel = $derived(player.ended ? 'Replay' : player.paused ? 'Play' : 'Pause');
	const PlayIcon = $derived(player.ended ? RotateCcw : player.paused ? Play : Pause);

	function expand() {
		const time = player.currentTime;
		player.pause();
		onexpand(time);
	}

	/** A click on the tile. */
	function press() {
		if (concealed) onreveal?.();
		else if (external) window.open(postUrl, '_blank', 'noopener,noreferrer');
		else if (video.audio) {
			// Sound alone plays in the mini player: there already, or from now.
			if (held) held.toggle();
			else miniPlayer.show([{ ...video, type: 'video' }], 0, { postUrl });
		} else if (player.started) expand();
		else player.toggle();
	}

	const tileLabel = $derived(
		concealed
			? revealLabel
			: external
				? `Open ${label} in a new tab`
				: video.audio
					? `${playLabel} ${label}`
					: player.started
						? `Open ${label} in viewer`
						: `Play ${label}`
	);
	/** What stands where the times do: "Live", or `time` if the video has a length. */
	const figure = (time: string) => (player.live ? 'Live' : player.duration > 0 ? time : '');
</script>

<div
	bind:this={tile}
	class={[
		'group/video relative min-h-0 min-w-0 overflow-hidden bg-muted',
		// A size container answers the width queries below too.
		concealed ? 'explicit-box' : '@container'
	]}
	style:grid-column={column}
	style:grid-row={row}
	onpointerenter={(event) => event.pointerType === 'mouse' && (hovered = true)}
	onpointerleave={(event) => event.pointerType === 'mouse' && (hovered = false)}
	{onpointerdown}
	onfocusin={() => (focused = true)}
	{onfocusout}
	role="group"
	aria-label={label}
	{@attach nativeMenu}
>
	{#if player.failed}
		<VideoOff class="absolute inset-0 m-auto size-5 text-muted-foreground" aria-hidden="true" />
	{:else if !video.audio}
		{#key own}
			<!-- Feeds carry no captions; the description names the video. -->
			<!-- svelte-ignore a11y_media_has_caption -->
			<video
				src={video.url}
				poster={video.poster}
				width={video.width}
				height={video.height}
				preload={video.poster || video.stream ? 'none' : 'metadata'}
				loop={video.loop}
				playsinline
				disablepictureinpicture
				class={['size-full object-cover', concealed && 'scale-140 explicit-veil']}
				{@attach own.attach}
			></video>
		{/key}
	{/if}

	<!-- The whole tile plays the video, then opens the viewer; the controls sit above it. -->
	<SimpleTooltip content={tooltip} disabled={!tooltip || concealed} onclick={press}>
		{#snippet child({ props })}
			<button
				{...props}
				bind:this={tileButton}
				type="button"
				class={[
					'absolute inset-0 flex items-center outline-none after:pointer-events-none after:absolute after:inset-0 focus-visible:after:ring-2 focus-visible:after:ring-ring focus-visible:after:ring-inset',
					video.audio ? 'gap-2.5 px-2 text-start' : 'justify-center',
					player.started && !video.audio && !external && !concealed
						? 'cursor-zoom-in'
						: 'cursor-pointer'
				]}
				aria-label={tileLabel}
				disabled={player.failed && !external}
			>
				{#if video.audio}
					<!-- Sound alone: the row is its player. -->
					{#if !player.failed}
						<span
							class="flex size-8 shrink-0 items-center justify-center rounded-full bg-popover/85 text-popover-foreground shadow-md ring-1 ring-foreground/10"
							aria-hidden="true"
						>
							{#if external}
								<ArrowUpRight class="size-4" />
							{:else if player.waiting && !player.paused}
								<Spinner class="size-4" />
							{:else if player.paused && !player.ended}
								<Play class="size-4 translate-x-px fill-current" />
							{:else}
								<PlayIcon class="size-4" />
							{/if}
						</span>
						{const time = $derived(
							player.started
								? `${formatTime(player.currentTime)} / ${formatTime(player.duration)}`
								: formatTime(player.duration)
						)}
						{#if figure(time)}
							<span class="shrink-0 text-foreground type-figure">{figure(time)}</span>
						{/if}
						{#if count}
							<span class="ms-auto truncate pe-1 text-muted-foreground type-figure">{count}</span>
						{/if}
					{/if}
				{:else if concealed}
					<ExplicitLabel />
				{:else if player.waiting && !player.paused}
					<Spinner class="size-6 text-popover-foreground" />
				{:else if !player.started && !player.failed}
					<span
						class="flex size-10 items-center justify-center rounded-full bg-popover/85 text-popover-foreground shadow-md ring-1 ring-foreground/10 transition-transform group-hover/video:scale-105"
						aria-hidden="true"
					>
						{#if external}
							<ArrowUpRight class="size-5" />
						{:else}
							<Play class="size-5 translate-x-px fill-current" />
						{/if}
					</span>
				{/if}
			</button>
		{/snippet}
	</SimpleTooltip>

	{#if active && !player.failed}
		<!-- The controls: two pieces afloat over the video, one at each end of its foot. Only the
		     button takes the pointer, so a click between them, or on the time, is the tile's. -->
		{const time = $derived(
			figure(`${formatTime(player.currentTime)} / ${formatTime(player.duration)}`)
		)}
		<div
			bind:this={controls}
			class="pointer-events-none absolute inset-x-1 bottom-1 flex items-center justify-between gap-1 text-popover-foreground"
			transition:fade={{ duration: 120 }}
		>
			<span
				class="pointer-events-auto flex shrink-0 rounded-md bg-popover/85 p-0.5 shadow-sm ring-1 ring-foreground/10 supports-backdrop-filter:backdrop-blur-sm"
			>
				<SimpleTooltip content={playLabel} onclick={() => player.toggle()}>
					{#snippet child({ props })}
						<Button {...props} variant="ghost" size="icon-sm" aria-label={playLabel}>
							<PlayIcon aria-hidden="true" />
						</Button>
					{/snippet}
				</SimpleTooltip>
			</span>
			{#if time}
				<!-- A badge like those the tile has at rest, as far from the edge as they are: no blur,
				     so one layer a tile, as before. -->
				<span
					class="me-0.5 hidden rounded-sm bg-popover/85 px-1.5 py-0.5 type-figure @[8rem]:inline"
					aria-hidden="true"
				>
					{time}
				</span>
			{/if}
		</div>
	{:else if
		!video.audio &&
		player.paused &&
		(player.live || player.duration > 0 || (count && !player.started))
	}
		<!-- At rest: "Live" or the length (what is left of it, once it has played), then, before it
		     has played and where there is room, how many watched, in a badge of its own. -->
		{const length = $derived(
			figure(formatTime(player.started ? player.duration - player.currentTime : player.duration))
		)}
		{const badge = $derived('rounded-sm bg-popover/85 px-1.5 py-0.5 type-figure')}
		<span
			class="pointer-events-none absolute bottom-1.5 left-1.5 flex max-w-[calc(100%-0.75rem)] gap-1"
		>
			{#if length}
				<span
					class={[badge, 'shrink-0 text-popover-foreground']}
					aria-hidden={player.live ? undefined : 'true'}
				>
					{length}
				</span>
			{/if}
			{#if count && !player.started}
				<span class={[badge, 'truncate text-muted-foreground', length && 'hidden @[11rem]:inline']}>
					{count}
				</span>
			{/if}
		</span>
	{/if}

	{#if onhide && !player.failed}
		<HideButton
			kind="video"
			label={hideLabel}
			tile={tileButton}
			{onhide}
			class="absolute inset-0"
		/>
	{/if}

	{#if !player.paused && !player.live}
		<!-- Progress while it plays, under the controls too: transform only. -->
		<span
			class="pointer-events-none absolute inset-x-0 bottom-0 h-0.5 bg-foreground/20"
			aria-hidden="true"
		>
			<span
				class="block h-full origin-left bg-primary"
				style:transform="scaleX({player.progress})"
			></span>
		</span>
	{/if}
</div>
