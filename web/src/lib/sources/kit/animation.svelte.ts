// Playing and pausing animated images (GIF, APNG, animated WebP and AVIF). Browsers cannot
// pause an `<img>`, so a paused one is covered by a still frame drawn on a canvas
// (`AnimatedImage.svelte`): drawing works for images of any origin, it only taints the canvas.
// But a canvas only ever gets an `<img>`'s first frame, so once an animation has played, or is to
// be controlled (the media viewer), `AnimationPlayer` decodes it (`frame-decoder.ts`) and plays
// its frames on a canvas itself: a pause then keeps the frame it stopped on, and it can be moved
// to any other.

import { untrack } from 'svelte';
import { prefersReducedMotion } from 'svelte/motion';
import { SvelteMap } from 'svelte/reactivity';

import { encodePng } from './download';
import {
	canDecodeImages,
	type DecodedFrame,
	type FrameDecoder,
	imageType,
	openFrames,
	SHORT_FRAME_MS
} from './frame-decoder';

export interface StillSize {
	width: number;
	height: number;
}

/**
 * Size of the still frame of a `width` x `height` image: its own, scaled down so that its
 * longest side is at most `maxSide`. `null` when the image has no size.
 */
export function stillSize(width: number, height: number, maxSide: number): StillSize | null {
	if (!(width > 0 && height > 0 && maxSide > 0)) return null;
	const scale = Math.min(1, maxSide / Math.max(width, height));
	return {
		width: Math.max(1, Math.round(width * scale)),
		height: Math.max(1, Math.round(height * scale))
	};
}

/**
 * Draws a still frame of the loaded `image` on `canvas`, at most `maxSide` pixels on its longest
 * side. Browsers draw the frame on screen or the first one. Whether it could draw one.
 */
export function drawStill(
	image: HTMLImageElement,
	canvas: HTMLCanvasElement,
	maxSide: number
): boolean {
	const size = stillSize(image.naturalWidth, image.naturalHeight, maxSide);
	const context = size && canvas.getContext('2d');
	if (!size || !context) return false;
	canvas.width = size.width;
	canvas.height = size.height;
	try {
		context.drawImage(image, 0, 0, size.width, size.height);
		return true;
	} catch {
		// A broken image: show it as it is.
		return false;
	}
}

/**
 * Which animated images play, by URL. Until one is played or paused, `autoplay` decides: by
 * default all play unless the system asks for reduced motion (galleries pass the dashboard's
 * setting too). One per gallery and one per media viewer.
 */
export class AnimationPlayback {
	#choices = new SvelteMap<string, boolean>();
	#autoplay: () => boolean;

	constructor(autoplay = () => !prefersReducedMotion.current) {
		this.#autoplay = autoplay;
	}

	/** Whether the animation at `url` plays. */
	playing(url: string): boolean {
		return this.#choices.get(url) ?? this.#autoplay();
	}

	/** Plays the animation at `url`, or pauses it. */
	set(url: string, playing: boolean) {
		this.#choices.set(url, playing);
	}

	/** Pauses the animation at `url` if it plays, else plays it. */
	toggle(url: string) {
		this.set(url, !this.playing(url));
	}
}

export interface AnimationOptions {
	/** Longest side of the canvas, in pixels: enough for the size it is shown at. */
	maxSide: number;
	/** Whether a library may decode it where the browser cannot (`frame-decoder.ts`). */
	libraries?: boolean;
	signal?: AbortSignal;
}

/**
 * Plays an animated image's frames on a canvas, so that it can pause on any frame, go on from it,
 * move to another and play at another speed. Open one with `AnimationPlayer.open`; attach it to
 * its canvas with `{@attach player.attach}`; `close` it when done.
 */
export class AnimationPlayer {
	readonly src: string;
	readonly frameCount: number;
	/** Whether a frame is on the canvas. */
	ready = $state(false);
	/** Index (from 0) of the frame shown, or being fetched to be. */
	frameIndex = $state(0);
	paused = $state(true);
	/** Whether it stopped by itself, having played as often as it is to. */
	ended = $state(false);
	/** Playback speed; 1 is normal. */
	rate = $state(1);
	/** Whether it plays over and over: at first, whether its file says so. */
	loop = $state(false);

	#decoder: FrameDecoder;
	#maxSide: number;
	#canvas: HTMLCanvasElement | null = null;
	/** The frame on the canvas (-1 for none) and how long it lasts, in milliseconds. */
	#shown = -1;
	#duration = SHORT_FRAME_MS;
	/** How often it has started over, and how often it may. */
	#loops = 0;
	#repetitions: number;
	/** Whether it waits, playing, for `release`. */
	#held = false;
	/** The frames being drawn, if any: one at a time, the newest asked for next. */
	#drawing: Promise<void> | null = null;
	/** Bumped whenever playing stops or moves: a loop of an older generation ends. */
	#generation = 0;
	#closed = false;
	/** The frame's wait for its time to pass: since when, and what ends it. */
	#wait: { since: number; done: () => void } | null = null;
	#timer: ReturnType<typeof setTimeout> | undefined;

	private constructor(src: string, decoder: FrameDecoder, maxSide: number) {
		this.src = src;
		this.frameCount = decoder.frameCount;
		this.#decoder = decoder;
		this.#repetitions = decoder.repetitions;
		this.loop = decoder.repetitions === Infinity;
		this.#maxSide = maxSide;
	}

	/**
	 * Fetches and opens the image at `src`. `null` when it cannot: nothing here decodes its type
	 * (`openFrames`), its host does not allow CORS, or it has a single frame.
	 */
	static async open(
		src: string,
		{ maxSide, libraries = false, signal }: AnimationOptions
	): Promise<AnimationPlayer | null> {
		if (!libraries && !canDecodeImages()) return null;
		try {
			const response = await fetch(src, {
				signal,
				credentials: 'omit',
				referrerPolicy: 'no-referrer'
			});
			if (!response.ok) return null;
			const type = imageType(response.headers.get('content-type'), src);
			if (!type) return null;
			const data = await response.arrayBuffer();
			if (signal?.aborted) return null;
			const decoder = await openFrames(data, type, { libraries });
			if (!signal?.aborted) return decoder && new AnimationPlayer(src, decoder, maxSide);
			decoder?.close();
			return null;
		} catch {
			// Not fetched (no CORS, offline, aborted) or not decoded: the `<img>` plays instead.
			return null;
		}
	}

	/** The frame shown, at the image's own size, as a PNG. */
	async capture(): Promise<Blob> {
		const frame = await this.#decoder.decode(untrack(() => this.frameIndex));
		try {
			return await encodePng(frame.image, frame.width, frame.height);
		} finally {
			frame.close();
		}
	}

	/** Draws on `canvas` (an attachment); playing goes on where it was. */
	attach = (canvas: HTMLCanvasElement) =>
		untrack(() => {
			this.#canvas = canvas;
			this.#shown = -1;
			void this.#draw();
			return () => {
				if (this.#canvas === canvas) this.#canvas = null;
				this.ready = false;
			};
		});

	/** Plays on from the frame shown; once it has ended, from the start. */
	play() {
		untrack(() => {
			if (this.#closed || !this.paused) return;
			if (this.ended) {
				this.ended = false;
				this.frameIndex = 0;
				this.#loops = 0;
			}
			this.paused = false;
			this.#restart();
		});
	}

	/** Stops on the frame shown. */
	pause() {
		untrack(() => {
			this.#held = false;
			if (this.paused) return;
			this.paused = true;
			this.#restart();
		});
	}

	/** Plays or pauses; once it has ended, plays from the start. */
	toggle() {
		if (untrack(() => this.paused)) this.play();
		else this.pause();
	}

	/** Moves to frame `index`, kept within the animation, and plays on from there if it plays. */
	seek(index: number) {
		untrack(() => {
			if (this.#closed || !Number.isFinite(index)) return;
			this.frameIndex = Math.max(0, Math.min(this.frameCount - 1, Math.round(index)));
			this.ended = false;
			this.#restart();
			void this.#draw();
		});
	}

	/**
	 * Pauses and shows the next frame (`1`) or the previous one (`-1`), round the ends. A `repeat`
	 * (a key held down) does nothing while the last one is still being drawn, so a held key shows
	 * every frame, no faster than they can be decoded, instead of skipping ahead.
	 */
	stepFrame(direction: 1 | -1, repeat = false) {
		untrack(() => {
			if (repeat && this.#drawing) return;
			this.pause();
			this.seek((this.frameIndex + direction + this.frameCount) % this.frameCount);
		});
	}

	/**
	 * Holds playback on the frame shown while the seek bar is dragged, until `release`. It still
	 * counts as playing.
	 */
	hold() {
		untrack(() => {
			if (this.paused || this.#held) return;
			this.#held = true;
			this.#restart();
		});
	}

	/** Plays on after `hold`, unless it was paused meanwhile. */
	release() {
		untrack(() => {
			if (!this.#held) return;
			this.#held = false;
			this.#restart();
		});
	}

	/** Sets the playback speed (1 is normal), the frame shown included. */
	setRate(rate: number) {
		if (!(rate > 0 && Number.isFinite(rate))) return;
		this.rate = rate;
		if (this.#wait) this.#time();
	}

	/**
	 * Has it play over and over, or stop at its end, whatever its file says. One that has ended
	 * waits to be played.
	 */
	setLoop(loop: boolean) {
		this.loop = loop;
		this.#repetitions = loop ? Infinity : 0;
	}

	close() {
		if (this.#closed) return;
		this.#closed = true;
		this.#restart();
		this.#decoder.close();
	}

	/** Ends the loop under way, if any, and starts one if it plays. */
	#restart() {
		const generation = ++this.#generation;
		clearTimeout(this.#timer);
		this.#wait?.done();
		this.#wait = null;
		if (!this.#closed && !this.#held && !untrack(() => this.paused)) void this.#run(generation);
	}

	async #run(generation: number) {
		/** When the frame shown was due: what decoding it took is not added to its time. */
		let due: number | undefined;
		for (;;) {
			await this.#draw();
			if (generation !== this.#generation) return;
			const now = performance.now();
			// Too late for the frame's whole time: from now on, or it would race to catch up.
			if (due === undefined || now - due >= this.#duration / this.rate) due = now;
			// The frame stays for its duration (again in full after a pause).
			const since = due;
			await new Promise<void>((done) => {
				this.#wait = { since, done };
				this.#time();
			});
			if (generation !== this.#generation) return;
			this.#wait = null;
			due = since + this.#duration / this.rate;
			if (this.frameIndex + 1 < this.frameCount) this.frameIndex++;
			else if (this.#loops < this.#repetitions) {
				this.frameIndex = 0;
				this.#loops++;
			} else {
				this.paused = true;
				this.ended = true;
				return;
			}
		}
	}

	/** Has the frame's wait end once it has been shown its time, at the speed now set. */
	#time() {
		const wait = this.#wait;
		if (!wait) return;
		clearTimeout(this.#timer);
		const until = wait.since + this.#duration / untrack(() => this.rate);
		this.#timer = setTimeout(wait.done, Math.max(0, until - performance.now()));
	}

	/**
	 * Draws the frame asked for. One is decoded at a time: those asked for meanwhile (a seek bar
	 * being dragged) replace each other, so the canvas follows as fast as frames can be decoded.
	 */
	#draw(): Promise<void> {
		this.#drawing ??= this.#drawFrames();
		return this.#drawing;
	}

	async #drawFrames() {
		// Once `#drawing` holds this: there may be nothing to draw.
		await Promise.resolve();
		try {
			while (!this.#closed && this.#canvas) {
				const index = this.frameIndex;
				if (index === this.#shown) return;
				let frame: DecodedFrame;
				try {
					frame = await this.#decoder.decode(index);
				} catch {
					// Closed, or a broken frame: keep the one shown.
					if (index === this.frameIndex) return;
					continue;
				}
				this.#paint(frame, index);
				frame.close();
			}
		} finally {
			this.#drawing = null;
		}
	}

	#paint(frame: DecodedFrame, index: number) {
		const canvas = this.#canvas;
		const context = canvas?.getContext('2d');
		const size = stillSize(frame.width, frame.height, this.#maxSide);
		if (this.#closed || !canvas || !context || !size) return;
		if (canvas.width !== size.width) canvas.width = size.width;
		if (canvas.height !== size.height) canvas.height = size.height;
		// The last frame would show through this one's transparent parts.
		context.clearRect(0, 0, size.width, size.height);
		context.drawImage(frame.image, 0, 0, size.width, size.height);
		this.#shown = index;
		this.#duration = frame.duration;
		this.ready = true;
	}
}
