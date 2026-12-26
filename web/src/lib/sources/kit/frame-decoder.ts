// The frames of an animated image (GIF, APNG, animated WebP or AVIF), decoded one at a time and
// in any order, for `AnimationPlayer` (`animation.svelte.ts`). The browser's own decoder
// (WebCodecs' `ImageDecoder`) does it where there is one. Safari has none, nor has any browser on
// a page that is no secure context (plain HTTP to a LAN address): there, a library for each
// format does (`frame-libraries.ts`, loaded when an image first needs one), for whoever asks for
// it. No library decodes an animated AVIF.

/** A frame shorter than this, in milliseconds, lasts `SHORT_FRAME_MS`, as browsers show it. */
const MIN_FRAME_MS = 10;
export const SHORT_FRAME_MS = 100;

/** How long a frame lasts, in milliseconds, from what its file says. */
export function frameMs(ms: number | null | undefined): number {
	return ms && ms > MIN_FRAME_MS ? ms : SHORT_FRAME_MS;
}

/** One frame, whole: what the image shows while it lasts. */
export interface DecodedFrame {
	image: CanvasImageSource;
	/** The image's own size. */
	width: number;
	height: number;
	/** How long it lasts, in milliseconds. */
	duration: number;
	/** Frees it, once drawn. */
	close(): void;
}

/** An opened animation. */
export interface FrameDecoder {
	readonly frameCount: number;
	/** How many times the animation repeats after the first: `Infinity` for ever. */
	readonly repetitions: number;
	/** Frame `index` (from 0). Rejects for one that cannot be decoded, or once closed. */
	decode(index: number): Promise<DecodedFrame>;
	close(): void;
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
 * Opens the animation in `data`, a file of `type`. `null` when it is none (a single frame) or
 * cannot be decoded: by the browser, nor, with `libraries`, by a library.
 */
export async function openFrames(
	data: ArrayBuffer,
	type: string,
	{ libraries = false }: { libraries?: boolean } = {}
): Promise<FrameDecoder | null> {
	if (canDecodeImages() && (await ImageDecoder.isTypeSupported(type)))
		return openNative(data, type);
	if (!libraries) return null;
	const { openWithLibrary } = await import('./frame-libraries');
	return openWithLibrary(data, type);
}

/** Opens `data` with the browser's own decoder. */
async function openNative(data: ArrayBuffer, type: string): Promise<FrameDecoder | null> {
	const decoder = new ImageDecoder({ data, type });
	try {
		// The tracks are known once parsed, the frame count once all the data is in.
		await decoder.tracks.ready;
		await decoder.completed;
	} catch (error) {
		decoder.close();
		throw error;
	}
	const track = decoder.tracks.selectedTrack;
	if (!track || track.frameCount < 2) {
		decoder.close();
		return null;
	}
	return {
		frameCount: track.frameCount,
		repetitions: track.repetitionCount,
		async decode(frameIndex) {
			const { image } = await decoder.decode({ frameIndex });
			return {
				image,
				width: image.displayWidth,
				height: image.displayHeight,
				// In microseconds.
				duration: frameMs((image.duration ?? 0) / 1000),
				close: () => image.close()
			};
		},
		close: () => decoder.close()
	};
}
