// Animated images decoded by libraries, where the browser has no decoder of its own to offer
// (`frame-decoder.ts`): gifuct-js (GIF), apng-js (APNG) and wasm-webp (WebP), each loaded when an
// image first needs it. The first two give a file's frames as it holds them, patches laid over
// what came before, which `LayeredFrames` puts together; the last gives whole pictures.

import { type DecodedFrame, type FrameDecoder, frameMs } from './frame-decoder';

/** A picture's size in memory, in bytes a pixel. */
const PIXEL_BYTES = 4;
/** Most memory, in bytes, `LayeredFrames` keeps pictures in to go back from. */
const KEPT_BYTES = 64 * 1024 * 1024;
/**
 * Largest animated WebP opened, in bytes with every frame decoded: the library decodes them all
 * at once. Beyond it (some 200 frames of 640x480), the image has no player.
 */
export const MAX_WEBP_BYTES = 256 * 1024 * 1024;

/** Opens the animation in `data`, a file of `type`. `null` when it is none, or no library reads it. */
export async function openWithLibrary(
	data: ArrayBuffer,
	type: string
): Promise<FrameDecoder | null> {
	switch (type) {
		case 'image/gif':
			return openGif(data);
		case 'image/png':
		case 'image/apng':
			return openApng(data);
		case 'image/webp':
			return openWebp(data);
		default:
			return null;
	}
}

/** What becomes of a layer once its time is up. */
export type Disposal =
	/** It stays, under the next one. */
	| 'keep'
	/** Its area is cleared. */
	| 'clear'
	/** Its area goes back to what it was before it. */
	| 'restore';

/** A frame as its file holds it: a patch over what the frames before it left. */
export interface Layer {
	left: number;
	top: number;
	width: number;
	height: number;
	/** How long the frame lasts, in milliseconds. */
	duration: number;
	disposal: Disposal;
	/** Whether it takes the place of what is under it, its transparent parts too. */
	replaces: boolean;
	picture(): Promise<ImageBitmap>;
}

/** A canvas of its own size, with its context. */
function surface(width: number, height: number) {
	const canvas = document.createElement('canvas');
	canvas.width = width;
	canvas.height = height;
	const context = canvas.getContext('2d');
	if (!context) throw new Error('The frame could not be drawn.');
	return { canvas, context };
}

/**
 * Puts the layers of an animation together into whole frames. A frame needs every one before it,
 * so going on is a layer's work, and going back would be all of them again: every few frames,
 * what the layers had made by then is kept to start from, as many as `KEPT_BYTES` hold.
 */
export class LayeredFrames implements FrameDecoder {
	readonly frameCount: number;
	readonly repetitions: number;

	#layers: Layer[];
	#width: number;
	#height: number;
	#canvas: HTMLCanvasElement;
	#context: CanvasRenderingContext2D;
	/** The frame on the canvas; -1 for none, the canvas being clear. */
	#at = -1;
	/** What was on the canvas before a layer that goes back to it. */
	#before: HTMLCanvasElement | null = null;
	/** What the frame at each index is laid over, for one frame in `#every`. */
	#kept = new Map<number, HTMLCanvasElement>();
	#every: number;
	/** The last frame asked for: they are made one after another, there being one canvas. */
	#last: Promise<unknown> = Promise.resolve();
	#closed = false;

	constructor(layers: Layer[], width: number, height: number, repetitions: number) {
		this.frameCount = layers.length;
		this.repetitions = repetitions;
		this.#layers = layers;
		this.#width = width;
		this.#height = height;
		({ canvas: this.#canvas, context: this.#context } = surface(width, height));
		this.#every = Math.max(
			1,
			Math.ceil((layers.length * width * height * PIXEL_BYTES) / KEPT_BYTES)
		);
	}

	decode(index: number): Promise<DecodedFrame> {
		const made = this.#last.then(() => this.#make(index));
		this.#last = made.catch(() => {});
		return made;
	}

	close() {
		this.#closed = true;
		this.#kept.clear();
		this.#before = null;
	}

	async #make(index: number): Promise<DecodedFrame> {
		const target = this.#layers[index];
		if (!target) throw new RangeError(`There is no frame ${index}.`);
		if (this.#at !== index) {
			// From the frame on the canvas, or what was kept closest before the one asked for.
			let start = 0;
			for (const kept of this.#kept.keys()) if (kept <= index && kept > start) start = kept;
			if (this.#at < index && this.#at + 1 >= start) start = this.#at + 1;
			for (let i = start; i <= index; i++) await this.#lay(i);
		}
		if (this.#closed) throw new Error('The animation is closed.');
		// A picture of its own: the canvas goes on to other frames.
		const image = await createImageBitmap(this.#canvas);
		return {
			image,
			width: this.#width,
			height: this.#height,
			duration: target.duration,
			close: () => image.close()
		};
	}

	/** Puts frame `index` on the canvas, over the one before it or what was kept for it. */
	async #lay(index: number) {
		const layer = this.#layers[index];
		if (this.#closed || !layer) throw new Error('The animation is closed.');
		// A broken layer shows nothing: the frames after it are still worth showing.
		const picture = await layer.picture().catch(() => null);
		const { left, top, width, height } = layer;
		if (index > 0 && this.#at === index - 1) this.#dispose();
		else this.#put(this.#kept.get(index) ?? null);
		if (index > 0 && index % this.#every === 0 && !this.#kept.has(index)) {
			this.#kept.set(index, this.#copy());
		}
		this.#before = layer.disposal === 'restore' ? this.#copy() : null;
		if (picture) {
			if (layer.replaces) this.#context.clearRect(left, top, width, height);
			this.#context.drawImage(picture, left, top);
			picture.close();
		}
		this.#at = index;
	}

	/** Does with the frame on the canvas what its layer says, its time being up. */
	#dispose() {
		const layer = this.#layers[this.#at];
		if (layer?.disposal === 'clear') {
			this.#context.clearRect(layer.left, layer.top, layer.width, layer.height);
		} else if (layer?.disposal === 'restore') this.#put(this.#before);
	}

	/** Puts `picture`, the size of the canvas, in place of what is on it; nothing, without one. */
	#put(picture: HTMLCanvasElement | null) {
		this.#context.clearRect(0, 0, this.#width, this.#height);
		if (picture) this.#context.drawImage(picture, 0, 0);
	}

	#copy(): HTMLCanvasElement {
		const { canvas, context } = surface(this.#width, this.#height);
		context.drawImage(this.#canvas, 0, 0);
		return canvas;
	}
}

/** Repetitions after the first play, from how many `plays` a file asks for (0 for ever). */
const repetitionsOf = (plays: number) => (plays > 0 ? plays - 1 : Infinity);

/** The blocks a GIF says in how often it repeats. */
const GIF_LOOPING = new Set(['NETSCAPE2.0', 'ANIMEXTS1.0']);

const GIF_DISPOSAL: Record<number, Disposal> = { 2: 'clear', 3: 'restore' };

/**
 * How many times a GIF repeats, from its looping block (`GIF_LOOPING`), whose data
 * is a 1 and the count in two bytes, 0 for ever. Without one it plays once.
 */
export function gifRepetitions(blocks: ArrayLike<number> | undefined): number {
	if (!blocks || blocks.length < 3 || blocks[0] !== 1) return 0;
	return (blocks[1] ?? 0) + (blocks[2] ?? 0) * 256 || Infinity;
}

async function openGif(data: ArrayBuffer): Promise<FrameDecoder | null> {
	const { decompressFrame, parseGIF } = await import('gifuct-js');
	const gif = parseGIF(data);
	const layers: Layer[] = [];
	let looping: ArrayLike<number> | undefined;
	for (const block of gif.frames) {
		if ('application' in block) {
			if (GIF_LOOPING.has(block.application.id)) looping = block.application.blocks;
			continue;
		}
		// Comments and text are blocks too.
		if (!('image' in block)) continue;
		const { left, top, width, height } = block.image.descriptor;
		layers.push({
			left,
			top,
			width,
			height,
			// In hundredths of a second. A frame may come without its control block.
			duration: frameMs((block.gce?.delay ?? 0) * 10),
			disposal: GIF_DISPOSAL[block.gce?.extras.disposal ?? 0] ?? 'keep',
			replaces: false,
			picture: async () => {
				const { patch } = decompressFrame(block, gif.gct, true);
				return createImageBitmap(new ImageData(new Uint8ClampedArray(patch), width, height));
			}
		});
	}
	if (layers.length < 2) return null;
	return new LayeredFrames(layers, gif.lsd.width, gif.lsd.height, gifRepetitions(looping));
}

const APNG_DISPOSAL: Record<number, Disposal> = { 1: 'clear', 2: 'restore' };

async function openApng(data: ArrayBuffer): Promise<FrameDecoder | null> {
	const library = await import('apng-js');
	// A CommonJS module with a `default` of its own: bundlers differ on which of the two `default`
	// then is.
	const parse =
		typeof library.default === 'function'
			? library.default
			: (library.default as unknown as typeof library).default;
	const apng = parse(data);
	// An error is what it returns for a PNG that is not animated, too.
	if (apng instanceof Error || apng.frames.length < 2) return null;
	const layers = apng.frames.map((frame): Layer => {
		const { left, top, width, height, imageData } = frame;
		return {
			left,
			top,
			width,
			height,
			duration: frameMs(frame.delay),
			disposal: APNG_DISPOSAL[frame.disposeOp] ?? 'keep',
			replaces: frame.blendOp === 0,
			picture: async () => {
				if (!imageData) throw new Error('The frame has no picture.');
				return createImageBitmap(imageData);
			}
		};
	});
	return new LayeredFrames(layers, apng.width, apng.height, repetitionsOf(apng.numPlays));
}

/** What an animated WebP says of itself before anything of it is decoded. */
export interface WebpInfo {
	width: number;
	height: number;
	/** How many times it plays; 0 for ever. */
	plays: number;
	frameCount: number;
}

/** Reads the chunks of the WebP file in `data`. `null` when it is not an animated one. */
export function webpInfo(data: ArrayBuffer): WebpInfo | null {
	const view = new DataView(data);
	const tag = (at: number) =>
		at + 4 <= view.byteLength ? String.fromCharCode(...new Uint8Array(data, at, 4)) : '';
	if (tag(0) !== 'RIFF' || tag(8) !== 'WEBP' || tag(12) !== 'VP8X' || view.byteLength < 30) {
		return null;
	}
	const uint24 = (at: number) => view.getUint16(at, true) + view.getUint8(at + 2) * 65_536;
	const info = { width: uint24(24) + 1, height: uint24(27) + 1, plays: 0, frameCount: 0 };
	for (let at = 12; at + 8 <= view.byteLength;) {
		const size = view.getUint32(at + 4, true);
		const kind = tag(at);
		if (kind === 'ANIM' && at + 14 <= view.byteLength) info.plays = view.getUint16(at + 12, true);
		else if (kind === 'ANMF') info.frameCount++;
		// Chunks start at even places.
		at += 8 + size + (size % 2);
	}
	return info.frameCount > 0 ? info : null;
}

async function openWebp(data: ArrayBuffer): Promise<FrameDecoder | null> {
	const info = webpInfo(data);
	if (!info || info.frameCount < 2) return null;
	if (info.frameCount * info.width * info.height * PIXEL_BYTES > MAX_WEBP_BYTES) return null;
	const { decodeAnimation } = await import('wasm-webp');
	let frames = await decodeAnimation(new Uint8Array(data), true);
	if (!frames || frames.length < 2) return null;
	return {
		frameCount: frames.length,
		repetitions: repetitionsOf(info.plays),
		async decode(index) {
			const frame = frames?.[index];
			if (!frame) throw new RangeError(`There is no frame ${index}.`);
			const { width, height, duration } = frame;
			const pixels = new Uint8ClampedArray(frame.data);
			const image = await createImageBitmap(new ImageData(pixels, width, height));
			return { image, width, height, duration: frameMs(duration), close: () => image.close() };
		},
		close: () => (frames = null)
	};
}
