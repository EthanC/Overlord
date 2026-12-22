<!--
	An image that may be animated (GIF, APNG, animated WebP or AVIF), paused while `playing` is
	false: a still frame drawn on a canvas covers it then (`drawStill`), since browsers cannot
	pause an `<img>`. A canvas only gets an `<img>`'s first frame, though, so once an `animated`
	image has played here, an `AnimationPlayer` decodes it and plays it on a canvas over the
	`<img>` instead: a pause keeps the frame it stopped on, and playing goes on from it. Where it
	cannot (no `ImageDecoder`, or a host without CORS), the `<img>` plays and a pause shows the
	first frame. Still images need neither `playing` nor `animated`. The canvas takes the image's
	classes and `absolute inset-0`, so the parent must be positioned and the image fill it.
	`capture` gives the frame shown as a PNG.
-->
<script lang="ts">
	import { untrack } from 'svelte';
	import type { HTMLImgAttributes } from 'svelte/elements';

	import { AnimationPlayer, canDecodeImages, drawStill } from './animation.svelte.ts';
	import { imageFrame } from './download';

	interface Props extends Omit<HTMLImgAttributes, 'src'> {
		src: string;
		/** Whether the animation plays; a still frame shows otherwise. */
		playing?: boolean;
		/** Whether the image is animated: it then pauses on the frame shown, where it can. */
		animated?: boolean;
		/** Longest side of the still frame, in pixels: enough for the size it is shown at. */
		stillSide?: number;
	}

	let {
		src,
		playing = true,
		animated = false,
		stillSide = 1024,
		class: className,
		onload,
		...rest
	}: Props = $props();

	let image = $state<HTMLImageElement | null>(null);
	/** The `src` that has loaded: a new one is not drawn before it has. */
	let loadedSrc = $state<string | null>(null);
	const loaded = $derived(loadedSrc === src);
	/** Whether the still frame is drawn; until then (or if it cannot be), the image shows. */
	let drawn = $state(false);

	/** The `src` whose animation has played here: an `AnimationPlayer` plays it from then on. */
	let playedSrc = $state<string | null>(null);
	let player = $state.raw<AnimationPlayer | null>(null);
	/** The player of the image shown, once it has a frame on its canvas. */
	const shownPlayer = $derived(player?.src === src ? player : null);

	$effect(() => {
		if (animated && loaded && playing) playedSrc = src;
	});

	// Opens the player when the animation first plays; it lives until `src` changes.
	$effect(() => {
		if (playedSrc !== src || !canDecodeImages()) return;
		const controller = new AbortController();
		let opened: AnimationPlayer | null = null;
		void AnimationPlayer.open(src, {
			maxSide: stillSide,
			signal: controller.signal
		}).then((next) => {
			if (controller.signal.aborted) next?.close();
			else player = opened = next;
		});
		return () => {
			controller.abort();
			opened?.close();
			if (untrack(() => player) === opened) player = null;
		};
	});

	$effect(() => {
		if (!shownPlayer) return;
		if (playing) shownPlayer.play();
		else shownPlayer.pause();
	});

	/**
	 * The frame shown, at the image's own size, as a PNG, and its index (from 0). Without a
	 * player (the animation has not played here, or cannot be decoded), the first frame.
	 */
	export async function capture(): Promise<{ blob: Blob; frame: number }> {
		if (shownPlayer?.ready) {
			return { blob: await shownPlayer.capture(), frame: shownPlayer.frameIndex };
		}
		if (!image || !loaded) throw new Error('The image has not loaded yet.');
		return { blob: await imageFrame(image), frame: 0 };
	}

	/** Draws the still frame once mounted. */
	function still(canvas: HTMLCanvasElement) {
		if (image) drawn = drawStill(image, canvas, stillSide);
		return () => (drawn = false);
	}
</script>

<img
	bind:this={image}
	{src}
	class={[className, (shownPlayer ? shownPlayer.ready : !playing && drawn) && 'invisible']}
	onload={(event) => {
		loadedSrc = src;
		onload?.(event);
	}}
	{...rest}
/>
{#if shownPlayer}
	<canvas
		class={[className, 'pointer-events-none absolute inset-0', !shownPlayer.ready && 'invisible']}
		aria-hidden="true"
		{@attach shownPlayer.attach}
	></canvas>
{:else if !playing && loaded}
	<canvas
		class={[className, 'pointer-events-none absolute inset-0', !drawn && 'invisible']}
		aria-hidden="true"
		{@attach still}
	></canvas>
{/if}
