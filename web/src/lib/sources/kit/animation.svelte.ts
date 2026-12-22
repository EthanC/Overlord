// Playing and pausing animated images (GIF, APNG, animated WebP and AVIF). Browsers cannot
// pause an `<img>`, so a paused one is covered by a still frame drawn on a canvas
// (`AnimatedImage.svelte`): drawing works for images of any origin, it only taints the canvas.
// But a canvas only ever gets an `<img>`'s first frame, so once an animation has played,
// `AnimationPlayer` decodes it (WebCodecs' `ImageDecoder`) and plays its frames on a canvas
// itself: a pause then keeps the frame it stopped on.

import { prefersReducedMotion } from 'svelte/motion';
import { SvelteMap } from 'svelte/reactivity';

import { encodePng } from './download';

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

	/** Pauses the animation at `url` if it plays, else plays it. */
	toggle(url: string) {
		this.#choices.set(url, !this.playing(url));
	}
}

/** A frame shorter than this, in milliseconds, lasts `SHORT_FRAME_MS`, as browsers show it. */
const MIN_FRAME_MS = 10;
const SHORT_FRAME_MS = 100;

/** How long a frame lasts, in milliseconds, from its `duration` (in microseconds, if known). */
export function frameMs(duration: number | null | undefined): number {
	const ms = (duration ?? 0) / 1000;
	return ms > MIN_FRAME_MS ? ms : SHORT_FRAME_MS;
}

const EXTENSION_TYPES: Record<string, string> = {
	gif: 'image/gif',
	png: 'image/png',
	apng: 'image/apng',
	webp: 'image/webp',
	avif: 'image/avif'
};

/** The image type of a file: its response's, else its URL's extension. */
export function imageType(contentType: string | null, url: string): string | undefined {
	const type = contentType?.split(';')[0]?.trim().toLowerCase();
	if (type?.startsWith('image/')) return type;
	if (/^data:/i.test(url)) return undefined;
	try {
		const extension = /\.([a-z0-9]+)$/i.exec(new URL(url, 'http://localhost').pathname)?.[1];
		return extension ? EXTENSION_TYPES[extension.toLowerCase()] : undefined;
	} catch {
		return undefined;
	}
}

/** Whether this browser can decode images itself (WebCodecs). */
export const canDecodeImages = () => typeof ImageDecoder !== 'undefined';

/**
 * Plays an animated image's frames on a canvas, so that it can pause on any frame and go on
 * from it. Open one with `AnimationPlayer.open`; attach it to its canvas with
 * `{@attach player.attach}`; `close` it when done.
 */
export class AnimationPlayer {
	readonly src: string;
	/** Whether a frame is on the canvas. */
	ready = $state(false);

	#decoder: ImageDecoder;
	#frameCount: number;
	/** How many times the animation repeats after the first: `Infinity` for ever. */
	#repetitions: number;
	#maxSide: number;
	#canvas: HTMLCanvasElement | null = null;
	/** The frame to show, the one shown and how long that one lasts. */
	#index = 0;
	#shown = -1;
	#duration = SHORT_FRAME_MS;
	#loops = 0;
	/** Bumped by every pause and play: a loop of an older generation stops. */
	#generation = 0;
	#playing = false;
	#closed = false;
	#wake: (() => void) | null = null;
	#timer: ReturnType<typeof setTimeout> | undefined;

	private constructor(
		src: string,
		decoder: ImageDecoder,
		frameCount: number,
		repetitions: number,
		maxSide: number
	) {
		this.src = src;
		this.#decoder = decoder;
		this.#frameCount = frameCount;
		this.#repetitions = repetitions;
		this.#maxSide = maxSide;
	}

	/**
	 * Fetches and opens the image at `src`. `null` when it cannot: the browser has no
	 * `ImageDecoder` or cannot decode its type, its host does not allow CORS, or it has a
	 * single frame.
	 */
	static async open(
		src: string,
		{ maxSide, signal }: { maxSide: number; signal?: AbortSignal }
	): Promise<AnimationPlayer | null> {
		if (!canDecodeImages()) return null;
		let decoder: ImageDecoder | undefined;
		try {
			const response = await fetch(src, {
				signal,
				credentials: 'omit',
				referrerPolicy: 'no-referrer'
			});
			if (!response.ok) return null;
			const type = imageType(response.headers.get('content-type'), src);
			if (!type || !(await ImageDecoder.isTypeSupported(type))) return null;
			const data = await response.arrayBuffer();
			if (signal?.aborted) return null;
			decoder = new ImageDecoder({ data, type });
			// The tracks are known once parsed, the frame count once all the data is in.
			await decoder.tracks.ready;
			await decoder.completed;
			const track = decoder.tracks.selectedTrack;
			if (signal?.aborted || !track || track.frameCount < 2) {
				decoder.close();
				return null;
			}
			return new AnimationPlayer(src, decoder, track.frameCount, track.repetitionCount, maxSide);
		} catch {
			// Not fetched (no CORS, offline, aborted) or not decoded: the `<img>` plays instead.
			decoder?.close();
			return null;
		}
	}

	/** Index (from 0) of the frame shown; the first before any is. */
	get frameIndex(): number {
		return Math.max(0, this.#shown);
	}

	/** The frame shown, at the image's own size, as a PNG. */
	async capture(): Promise<Blob> {
		const { image } = await this.#decoder.decode({ frameIndex: this.frameIndex });
		try {
			return await encodePng(image, image.displayWidth, image.displayHeight);
		} finally {
			image.close();
		}
	}

	/** Draws on `canvas` (an attachment); playing goes on where it was. */
	attach = (canvas: HTMLCanvasElement) => {
		this.#canvas = canvas;
		this.#shown = -1;
		void this.#draw(this.#index, this.#generation);
		return () => {
			if (this.#canvas === canvas) this.#canvas = null;
			this.ready = false;
		};
	};

	play() {
		if (this.#closed || this.#playing) return;
		this.#playing = true;
		// Played again after it ended: start over.
		if (this.#finished) {
			this.#index = 0;
			this.#loops = 0;
		}
		void this.#run(++this.#generation);
	}

	/** Stops on the frame shown. */
	pause() {
		if (!this.#playing) return;
		this.#playing = false;
		this.#stop();
	}

	close() {
		if (this.#closed) return;
		this.#closed = true;
		this.#playing = false;
		this.#stop();
		this.#decoder.close();
	}

	get #finished() {
		return (
			this.#index === this.#frameCount - 1 &&
			this.#repetitions !== Infinity &&
			this.#loops >= this.#repetitions
		);
	}

	#stop() {
		this.#generation++;
		clearTimeout(this.#timer);
		this.#wake?.();
		this.#wake = null;
	}

	async #run(generation: number) {
		while (generation === this.#generation) {
			if (this.#shown !== this.#index) {
				await this.#draw(this.#index, generation);
				if (generation !== this.#generation) return;
			}
			// The frame stays for its duration (again in full after a pause).
			await new Promise<void>((resolve) => {
				this.#wake = resolve;
				this.#timer = setTimeout(resolve, this.#duration);
			});
			this.#wake = null;
			if (generation !== this.#generation) return;
			if (this.#finished) {
				this.#playing = false;
				return;
			}
			if (this.#index + 1 < this.#frameCount) this.#index++;
			else {
				this.#index = 0;
				this.#loops++;
			}
		}
	}

	/** Decodes frame `index` and draws it, unless a pause or play came meanwhile. */
	async #draw(index: number, generation: number) {
		let frame: VideoFrame | undefined;
		try {
			frame = (await this.#decoder.decode({ frameIndex: index })).image;
		} catch {
			// Closed, or a broken frame: keep the one shown.
			return;
		}
		const canvas = this.#canvas;
		const context = canvas?.getContext('2d');
		// A pause during the decode keeps the frame shown, unless none is yet.
		const current = generation === this.#generation || this.#shown < 0;
		if (!this.#closed && canvas && context && current) {
			const size = stillSize(frame.displayWidth, frame.displayHeight, this.#maxSide);
			if (size) {
				if (canvas.width !== size.width) canvas.width = size.width;
				if (canvas.height !== size.height) canvas.height = size.height;
				context.drawImage(frame, 0, 0, size.width, size.height);
				this.#shown = index;
				this.#index = index;
				this.#duration = frameMs(frame.duration);
				this.ready = true;
			}
		}
		frame.close();
	}
}
