<!--
	One image of the image viewer: as large as it fits in `area`, centred in the viewport.
	A click zooms in at the pointer (to the picture's own pixels, at least 2x), and the wheel
	zooms in and out at the pointer; dragging then pans, and a click zooms back out.
	Unzoomed, a horizontal swipe asks for the next or previous image. Moves only change
	`transform`. An animated image plays while `playing` (`AnimatedImage`), and `onplayer` hands
	its player over for the viewer's controls; `capture` gives the frame shown. Key it by URL:
	zoom state is per image.

	An explicit image not yet revealed (`concealed`) is blurred under the word "Explicit": a
	click asks for it to be revealed (`onreveal`) instead of zooming, the wheel does nothing, and
	a button over it does the same for the keyboard.
-->
<script lang="ts">
	import ImageOff from '@lucide/svelte/icons/image-off';
	import { on } from 'svelte/events';

	import type { FeedImage } from '#lib/api/types.ts';
	import { Spinner } from '#lib/components/ui/spinner/index.ts';
	import AnimatedImage from './AnimatedImage.svelte';
	import type { AnimationPlayer } from './animation.svelte.ts';
	import { veilRadius } from './explicit.svelte.ts';
	import ExplicitLabel from './ExplicitLabel.svelte';
	import {
		clampOffset,
		fitScale,
		type Point,
		type Size,
		wheelPixels,
		wheelZoom,
		zoomAt,
		zoomScale
	} from './zoom';

	interface Props {
		image: FeedImage;
		/** Room for the image, centred in the viewport. */
		area: Size;
		viewport: Size;
		/** Whether the image is zoomed in at all; set by the component, read by the viewer. */
		zoomed?: boolean;
		/** Whether an animated image plays; a still frame shows otherwise. */
		playing?: boolean;
		/** Whether the image is animated: it then pauses on the frame shown (`AnimatedImage`). */
		animated?: boolean;
		/** Whether the image is explicit and still blurred: a click then asks for `onreveal`. */
		concealed?: boolean;
		/** Whether the image could not be loaded; set by the component, read by the viewer. */
		failed?: boolean;
		/** The image is to be revealed. */
		onreveal?: () => void;
		/**
		 * Receives an animated image's player, for the controls: `null` when it cannot have one,
		 * `undefined` while it has none (yet).
		 */
		onplayer?: (player: AnimationPlayer | null | undefined) => void;
		/** A swipe asked for the next (1) or previous (-1) image. */
		onswipe?: (direction: 1 | -1) => void;
	}

	let {
		image,
		area,
		viewport,
		zoomed = $bindable(false),
		playing = true,
		animated = false,
		concealed = false,
		failed = $bindable(false),
		onreveal,
		onplayer,
		onswipe
	}: Props = $props();

	let animatedImage = $state<ReturnType<typeof AnimatedImage>>();

	/** The frame shown, at the image's own size, as a PNG, and its index (`AnimatedImage`). */
	export function capture(): Promise<{ blob: Blob; frame: number }> {
		if (!animatedImage) return Promise.reject(new Error('The image has not loaded yet.'));
		return animatedImage.capture();
	}

	// The viewer keeps its bindings across images; each image starts unzoomed, and yet to load.
	zoomed = false;
	failed = false;
	/** Whether the image is being dragged. */
	let dragging = $state(false);

	/** Movement, in pixels, after which a press is a drag rather than a click. */
	const DRAG_PX = 5;
	/** Horizontal distance, in pixels, a swipe must cover to change the image. */
	const SWIPE_PX = 48;

	/** The picture's own size: from the payload until it has loaded. */
	let loadedSize = $state<Size | null>(null);
	const natural = $derived<Size | null>(
		loadedSize ??
			(image.width && image.height ? { width: image.width, height: image.height } : null)
	);
	let loaded = $state(false);

	const fit = $derived(natural ? fitScale(natural, area) : 1);
	const base = $derived<Size | null>(
		natural ? { width: natural.width * fit, height: natural.height * fit } : null
	);
	/** The level a click zooms to. */
	const zoom = $derived(zoomScale(fit));
	/** Zoom relative to the fitted size: 1 is fitted. */
	let level = $state(1);

	/** Pan offset from the centre, as last set; `offset` keeps it within bounds. */
	let pan = $state<Point>({ x: 0, y: 0 });
	const offset = $derived(base ? clampPan(pan, level) : { x: 0, y: 0 });

	function clampPan(point: Point, at: number): Point {
		if (!base) return { x: 0, y: 0 };
		return clampOffset(point, { width: base.width * at, height: base.height * at }, viewport);
	}

	/** Zooms to `next` keeping the picture's point under `pointer` (from the centre) in place. */
	function zoomTo(next: number, pointer: Point = { x: 0, y: 0 }) {
		if (!base) return;
		pan = next > 1 ? clampPan(zoomAt(pointer, offset, level, next), next) : { x: 0, y: 0 };
		level = next;
		zoomed = next > 1;
	}

	/** Pointer position relative to the viewport's centre. */
	function fromCentre(event: MouseEvent): Point {
		return { x: event.clientX - viewport.width / 2, y: event.clientY - viewport.height / 2 };
	}

	function onload(event: Event) {
		const img = event.currentTarget as HTMLImageElement;
		if (img.naturalWidth > 0 && img.naturalHeight > 0) {
			loadedSize = { width: img.naturalWidth, height: img.naturalHeight };
		}
		loaded = true;
	}

	/** Click or wheel to zoom, drag to pan, swipe to change the image. */
	function interact(element: HTMLElement) {
		let press: { id: number; x: number; y: number; from: Point; moved: boolean } | null = null;
		const end = () => {
			press = null;
			dragging = false;
		};
		const offs = [
			on(element, 'pointerdown', (event) => {
				if (!event.isPrimary || event.button !== 0) return;
				event.preventDefault();
				element.setPointerCapture(event.pointerId);
				press = {
					id: event.pointerId,
					x: event.clientX,
					y: event.clientY,
					from: offset,
					moved: false
				};
			}),
			on(element, 'pointermove', (event) => {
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
				if (!press || press.id !== event.pointerId) return;
				const { moved, x, y } = press;
				end();
				const dx = event.clientX - x;
				const dy = event.clientY - y;
				if (!moved) {
					if (concealed) onreveal?.();
					else zoomTo(zoomed ? 1 : zoom, fromCentre(event));
				} else if (!zoomed && Math.abs(dx) >= SWIPE_PX && Math.abs(dx) > Math.abs(dy)) {
					onswipe?.(dx < 0 ? 1 : -1);
				}
			}),
			on(element, 'pointercancel', end),
			on(element, 'lostpointercapture', end),
			on(
				element,
				'wheel',
				(event) => {
					// Also a trackpad pinch, which browsers send as a wheel event with `ctrlKey`.
					event.preventDefault();
					if (press || concealed) return;
					const next = wheelZoom(level, wheelPixels(event, viewport.height));
					if (next === level) return;
					zoomTo(next, fromCentre(event));
				},
				{ passive: false }
			)
		];
		return () => offs.forEach((off) => off());
	}
</script>

{#if failed}
	<div
		class="pointer-events-none absolute inset-0 flex flex-col items-center justify-center gap-2 text-muted-foreground"
		role="status"
	>
		<ImageOff class="size-10" aria-hidden="true" />
		<p>The image could not be loaded.</p>
	</div>
{:else}
	{#if !loaded}
		<Spinner
			class="pointer-events-none absolute top-1/2 left-1/2 size-8 -translate-x-1/2 -translate-y-1/2 text-muted-foreground"
		/>
	{/if}
	<!-- The box zooms and pans; the picture (or its still frame) fills it. `data-media`: the viewer's panel shows while the mouse is on it. -->
	<div
		data-media
		class={[
			'absolute top-1/2 left-1/2 touch-none select-none',
			// Clicks and the wheel zoom smoothly; a drag follows the pointer at once.
			!dragging && 'transition-transform duration-200 ease-out motion-reduce:transition-none',
			!loaded && 'opacity-0',
			concealed
				? 'cursor-pointer'
				: zoomed
					? dragging
						? 'cursor-grabbing'
						: 'cursor-grab'
					: 'cursor-zoom-in'
		]}
		style:width={base ? `${base.width}px` : undefined}
		style:height={base ? `${base.height}px` : undefined}
		style:--explicit-blur={concealed && base ? `${veilRadius(base)}px` : undefined}
		style:transform="translate(-50%, -50%) translate({offset.x}px, {offset.y}px) scale({level})"
		{@attach interact}
	>
		<AnimatedImage
			bind:this={animatedImage}
			src={image.url}
			{playing}
			{animated}
			stillSide={4096}
			alt={image.alt ?? ''}
			decoding="async"
			referrerpolicy="no-referrer"
			draggable="false"
			class={['size-full max-w-none', concealed && 'explicit-veil']}
			{onload}
			onerror={() => (failed = true)}
			onplayer={concealed ? undefined : onplayer}
		/>
	</div>
	{#if concealed && loaded && base}
		<!-- The keyboard's way to reveal it; the pointer's click is the picture's, below, so a swipe still works. -->
		<button
			type="button"
			class="pointer-events-none absolute top-1/2 left-1/2 -translate-x-1/2 -translate-y-1/2 outline-none focus-visible:ring-2 focus-visible:ring-ring"
			style:width="{base.width}px"
			style:height="{base.height}px"
			aria-label="Reveal explicit image"
			data-reveal
			onclick={() => onreveal?.()}
		>
			<ExplicitLabel />
		</button>
	{/if}
{/if}
