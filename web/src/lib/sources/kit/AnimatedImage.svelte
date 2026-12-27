<!--
	An image that may be animated (GIF, APNG, animated WebP or AVIF), paused while `playing` is
	false: a still frame drawn on a canvas covers it then (`drawStill`), since browsers cannot
	pause an `<img>`. A canvas only gets an `<img>`'s first frame, though, so once an `animated`
	image has played here, an `AnimationPlayer` decodes it and plays it on a canvas over the
	`<img>` instead: a pause keeps the frame it stopped on, and playing goes on from it. Where it
	cannot (no `ImageDecoder`, or a host without CORS), the `<img>` plays and a pause shows the
	first frame. Whoever controls the animation (the media viewer, the mini player) takes the
	player with `onplayer`: it is then opened as soon as the image has loaded, played or not, and
	by a library where the browser has no decoder. Still images need neither `playing` nor
	`animated`. The canvas takes the image's classes and `absolute inset-0`, so the parent must be
	positioned and the image fill it. `capture` gives the frame shown as a PNG.
-->
<script lang="ts">
	import { untrack } from 'svelte';
	import type { HTMLImgAttributes } from 'svelte/elements';

	import { AnimationPlayer, drawStill } from './animation.svelte.ts';
	import { imageFrame } from './download';
	import { canDecodeImages } from './frame-decoder';
	import { nativeMenu } from './native-menu';
	import { useRowView } from './row-view';

	interface Props extends Omit<HTMLImgAttributes, 'src'> {
		src: string;
		/** Whether the animation plays; a still frame shows otherwise. */
		playing?: boolean;
		/** Whether the image is animated: it then pauses on the frame shown, where it can. */
		animated?: boolean;
		/** Longest side of the still frame, in pixels: enough for the size it is shown at. */
		stillSide?: number;
		/**
		 * Receives the animation's player, before it shows a frame, for whoever controls it: `null`
		 * when the image cannot have one, `undefined` while it has none yet or no longer.
		 */
		onplayer?: (player: AnimationPlayer | null | undefined) => void;
	}

	let {
		src,
		playing = true,
		animated = false,
		stillSide = 1024,
		onplayer,
		class: className,
		onload,
		...rest
	}: Props = $props();

	const row = useRowView();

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

	/** Whether someone controls the animation, and not only plays and pauses it. */
	const controlled = $derived(!!onplayer);
	/** Whether the image is to have a player: once played, or at once for whoever controls it. */
	const wanted = $derived(controlled ? animated && loaded : playedSrc === src && canDecodeImages());

	// Opens the player once it is wanted; it lives until `src` changes.
	$effect(() => {
		if (!wanted) return;
		const controller = new AbortController();
		let opened: AnimationPlayer | null = null;
		void AnimationPlayer.open(src, {
			maxSide: stillSide,
			libraries: controlled,
			signal: controller.signal
		}).then((next) => {
			if (controller.signal.aborted) {
				next?.close();
				return;
			}
			onplayer?.(next);
			player = opened = next;
		});
		return () => {
			controller.abort();
			opened?.close();
			untrack(() => {
				if (player === opened) player = null;
				onplayer?.(undefined);
			});
		};
	});

	$effect(() => {
		if (!shownPlayer) return;
		// Not in a feed's row out of view: browsers leave an `<img>` still there by themselves.
		if (playing && row.drawn) shownPlayer.play();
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

	/** A right press reaches the picture, though hidden behind its canvas: its box hands it over. */
	const menu = (node: HTMLElement) =>
		node.parentElement ? nativeMenu(node.parentElement) : undefined;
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
	{@attach menu}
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
