<!--
	One video of the media viewer: as large as it fits in `area` (up or down), centred in the
	viewport. It plays as soon as it is shown,
	from where its inline player was (`mediaViewer.takeStart`), or waits there paused if the mini
	player handed it over paused. A click or tap plays and pauses
	it. The wheel (or a trackpad pinch) zooms in and out at the pointer, between the fitted size
	and `MAX_ZOOM`, as does a two-finger pinch on a touch screen; zoomed in, dragging pans
	(clamped so the video never leaves the screen). Unzoomed, a horizontal swipe asks for the
	next or previous item. Moves only change `transform`. Its controls are in the viewer's panel
	(which hides while it is zoomed in: `zoomed`); `onplayer` hands the player over. Key it by URL: a player belongs to one video.

	An explicit video not yet revealed (`concealed`) is blurred under the word "Explicit" and
	does not start by itself: a click asks for it to be revealed (`onreveal`) instead of playing
	it, the wheel and a pinch do nothing, and a button over it does the same for the keyboard.
-->
<script lang="ts">
	import VideoOff from '@lucide/svelte/icons/video-off';
	import { untrack } from 'svelte';
	import { on } from 'svelte/events';

	import type { FeedVideo } from '#lib/api/types.ts';
	import { Spinner } from '#lib/components/ui/spinner/index.ts';
	import { veilRadius } from './explicit.svelte.ts';
	import ExplicitLabel from './ExplicitLabel.svelte';
	import { VideoPlayer } from './video.svelte.ts';
	import { mediaViewer } from './viewer.svelte.ts';
	import {
		fitScale,
		MAX_ZOOM,
		type Point,
		type Size,
		wheelPixels,
		wheelZoom,
		zoomAt
	} from './zoom';

	interface Props {
		video: FeedVideo;
		/** Index of the video in the gallery, for the hand-over from its inline player. */
		index: number;
		/** Room for the video. */
		area: Size;
		viewport: Size;
		/** Whether the video is zoomed in at all; set by the component, read by the viewer. */
		zoomed?: boolean;
		/** Hide the pointer (the viewer's controls are hidden while it plays). */
		hideCursor?: boolean;
		/** Whether the video is explicit and still blurred: a click then asks for `onreveal`. */
		concealed?: boolean;
		/** The video is to be revealed. */
		onreveal?: () => void;
		/** Receives this video's player, for the controls. */
		onplayer: (player: VideoPlayer) => void;
		/** A swipe asked for the next (1) or previous (-1) item. */
		onswipe?: (direction: 1 | -1) => void;
	}

	let {
		video,
		index,
		area,
		viewport,
		zoomed = $bindable(false),
		hideCursor = false,
		concealed = false,
		onreveal,
		onplayer,
		onswipe
	}: Props = $props();

	/** Movement, in pixels, after which a press is a drag or swipe rather than a click. */
	const DRAG_PX = 5;
	/** Horizontal distance, in pixels, a swipe must cover to change the item. */
	const SWIPE_PX = 48;
	/** Pinched zoom levels closer than this to the fitted size snap back to it. */
	const SNAP = 1.05;

	const player = untrack(() => {
		const start = mediaViewer.takeStart(index);
		const created = new VideoPlayer({
			duration: video.duration,
			live: video.live,
			stream: video.stream,
			audio: video.audio,
			loop: video.loop,
			// Revealed, it is played by whoever revealed it; handed over paused, by whoever plays it.
			autoplay: !concealed && !start?.paused,
			startTime: start?.time,
			rate: mediaViewer.rate,
			trackFrames: true
		});
		const loop = mediaViewer.loops.get(video.url);
		if (loop !== undefined) created.setLoop(loop);
		return created;
	});
	untrack(() => onplayer(player));

	/** The video's own size: from the payload until it has loaded, else 16:9. */
	let loadedSize = $state<Size | null>(null);
	const natural = $derived<Size>(
		loadedSize ??
			(video.width && video.height
				? { width: video.width, height: video.height }
				: { width: 16, height: 9 })
	);
	const fit = $derived(fitScale(natural, area));
	const size = $derived({ width: natural.width * fit, height: natural.height * fit });

	/** Zoom relative to the fitted size: 1 is fitted. */
	let level = $state(1);
	// The viewer keeps its binding across items; each video starts unzoomed.
	zoomed = false;
	/** Whether a drag or pinch is moving the video: it then follows at once, without easing. */
	let dragging = $state(false);
	/** Centre of the video relative to the viewport's, as last set; `offset` keeps it on screen. */
	let pan = $state<Point>({ x: 0, y: 0 });
	const offset = $derived(zoomed ? clampPan(pan, level) : { x: 0, y: 0 });

	/**
	 * `point` kept where the video stays on screen: within the viewport while it fits along an
	 * axis, and covering it while it is larger.
	 */
	function clampPan(point: Point, at: number): Point {
		const axis = (value: number, length: number, room: number) => {
			const limit = Math.abs(length * at - room) / 2;
			return Math.min(limit, Math.max(-limit, value)) + 0;
		};
		return {
			x: axis(point.x, size.width, viewport.width),
			y: axis(point.y, size.height, viewport.height)
		};
	}

	/** Zooms to `next` keeping the video's point under `pointer` (from the centre) in place. */
	function zoomTo(next: number, pointer: Point) {
		const target = Math.min(MAX_ZOOM, Math.max(1, next));
		pan = target > 1 ? clampPan(zoomAt(pointer, offset, level, target), target) : { x: 0, y: 0 };
		level = target;
		zoomed = target > 1;
	}

	/** A position relative to the viewport's centre. */
	const fromCentre = (x: number, y: number): Point => ({
		x: x - viewport.width / 2,
		y: y - viewport.height / 2
	});

	function onloadedmetadata(event: Event) {
		const element = event.currentTarget as HTMLVideoElement;
		if (element.videoWidth > 0 && element.videoHeight > 0) {
			loadedSize = { width: element.videoWidth, height: element.videoHeight };
		}
	}

	/**
	 * Click or tap to play and pause; wheel or pinch to zoom; drag to pan while zoomed; swipe to
	 * change the item while not.
	 */
	function interact(element: HTMLElement) {
		/** Pointers down on the video, by id. */
		const pointers = new Map<number, Point>();
		let press: { id: number; x: number; y: number; from: Point; moved: boolean } | null = null;
		let pinch: { distance: number; mid: Point; level: number; offset: Point } | null = null;

		const spread = () => {
			const [a, b] = [...pointers.values()];
			if (!a || !b) return null;
			return {
				distance: Math.max(1, Math.hypot(a.x - b.x, a.y - b.y)),
				mid: fromCentre((a.x + b.x) / 2, (a.y + b.y) / 2)
			};
		};
		const release = (id: number) => {
			pointers.delete(id);
			if (pinch && pointers.size < 2) {
				pinch = null;
				dragging = false;
				if (level < SNAP) zoomTo(1, { x: 0, y: 0 });
			}
			if (press?.id === id) press = null;
			if (pointers.size === 0) dragging = false;
		};

		const offs = [
			on(element, 'pointerdown', (event) => {
				if (event.button !== 0) return;
				event.preventDefault();
				element.setPointerCapture(event.pointerId);
				pointers.set(event.pointerId, { x: event.clientX, y: event.clientY });
				const fingers = concealed ? null : spread();
				if (fingers) {
					// A second finger: a pinch, not a click, drag or swipe.
					press = null;
					pinch = { ...fingers, level, offset };
					dragging = true;
				} else if (event.isPrimary) {
					press = {
						id: event.pointerId,
						x: event.clientX,
						y: event.clientY,
						from: offset,
						moved: false
					};
				}
			}),
			on(element, 'pointermove', (event) => {
				if (!pointers.has(event.pointerId)) return;
				pointers.set(event.pointerId, { x: event.clientX, y: event.clientY });
				const fingers = pinch && spread();
				if (pinch && fingers) {
					// Zoom around where the pinch began, and follow its centre as it moves.
					const next = pinch.level * (fingers.distance / pinch.distance);
					const at = zoomAt(pinch.mid, pinch.offset, pinch.level, next);
					const moved = {
						x: at.x + fingers.mid.x - pinch.mid.x,
						y: at.y + fingers.mid.y - pinch.mid.y
					};
					level = Math.min(MAX_ZOOM, Math.max(1, next));
					zoomed = level > 1;
					pan = clampPan(moved, level);
					return;
				}
				if (!press || press.id !== event.pointerId) return;
				const dx = event.clientX - press.x;
				const dy = event.clientY - press.y;
				if (!press.moved && Math.hypot(dx, dy) < DRAG_PX) return;
				press.moved = true;
				if (!zoomed) return;
				dragging = true;
				pan = clampPan({ x: press.from.x + dx, y: press.from.y + dy }, level);
			}),
			on(element, 'pointerup', (event) => {
				const current = press?.id === event.pointerId ? press : null;
				release(event.pointerId);
				if (!current) return;
				const dx = event.clientX - current.x;
				const dy = event.clientY - current.y;
				if (!current.moved) {
					if (concealed) onreveal?.();
					else player.toggle();
				} else if (!zoomed && Math.abs(dx) >= SWIPE_PX && Math.abs(dx) > Math.abs(dy)) {
					onswipe?.(dx < 0 ? 1 : -1);
				}
			}),
			on(element, 'pointercancel', (event) => release(event.pointerId)),
			on(element, 'lostpointercapture', (event) => release(event.pointerId)),
			on(
				element,
				'wheel',
				(event) => {
					// Also a trackpad pinch, which browsers send as a wheel event with `ctrlKey`.
					event.preventDefault();
					if (pointers.size > 0 || concealed) return;
					const next = wheelZoom(level, wheelPixels(event, viewport.height));
					if (next !== level) zoomTo(next, fromCentre(event.clientX, event.clientY));
				},
				{ passive: false }
			)
		];
		return () => offs.forEach((off) => off());
	}
</script>

{#if player.failed}
	<div
		class="pointer-events-none absolute inset-0 flex flex-col items-center justify-center gap-2 text-muted-foreground"
		role="status"
	>
		<VideoOff class="size-10" aria-hidden="true" />
		<p>The video could not be played.</p>
	</div>
{:else}
	<!-- Feeds carry no captions; the description names the video. -->
	<!-- svelte-ignore a11y_media_has_caption -->
	<video
		src={video.url}
		poster={video.poster}
		preload="auto"
		loop={player.loop}
		playsinline
		aria-label={video.alt ?? 'Video'}
		data-media
		class={[
			'absolute top-1/2 left-1/2 max-w-none touch-none select-none',
			// The wheel zooms smoothly; a drag or pinch follows the pointer at once.
			!dragging && 'transition-transform duration-200 ease-out motion-reduce:transition-none',
			concealed && 'explicit-veil',
			hideCursor
				? 'cursor-none'
				: zoomed
					? dragging
						? 'cursor-grabbing'
						: 'cursor-grab'
					: 'cursor-pointer'
		]}
		style:width="{size.width}px"
		style:height="{size.height}px"
		style:--explicit-blur={concealed ? `${veilRadius(size)}px` : undefined}
		style:transform="translate(-50%, -50%) translate({offset.x}px, {offset.y}px) scale({level})"
		{onloadedmetadata}
		{@attach player.attach}
		{@attach interact}
	></video>
	{#if concealed}
		<!-- The keyboard's way to reveal it; the pointer's click is the video's, below, so a swipe still works. -->
		<button
			type="button"
			class="pointer-events-none absolute top-1/2 left-1/2 -translate-x-1/2 -translate-y-1/2 outline-none focus-visible:ring-2 focus-visible:ring-ring"
			style:width="{size.width}px"
			style:height="{size.height}px"
			aria-label="Reveal explicit video"
			data-reveal
			onclick={() => onreveal?.()}
		>
			<ExplicitLabel />
		</button>
	{:else if player.waiting}
		<Spinner
			class="pointer-events-none absolute top-1/2 left-1/2 size-8 -translate-x-1/2 -translate-y-1/2 text-muted-foreground"
		/>
	{/if}
{/if}
