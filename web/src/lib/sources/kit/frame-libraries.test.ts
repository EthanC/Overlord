import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import {
	type Disposal,
	gifRepetitions,
	type Layer,
	LayeredFrames,
	MAX_WEBP_BYTES,
	openWithLibrary,
	webpInfo
} from './frame-libraries';

/**
 * A canvas one pixel high, for jsdom, which draws nothing: each pixel is a character, a space
 * where it is transparent.
 */
class FakeCanvas {
	height = 1;
	pixels: string[] = [];
	set width(width: number) {
		this.pixels = Array.from({ length: width }, () => ' ');
	}
	getContext() {
		return {
			clearRect: (x: number, _: number, width: number) => this.pixels.fill(' ', x, x + width),
			drawImage: (from: { pixels: string[] }, x: number) =>
				from.pixels.forEach((pixel, i) => {
					if (pixel !== ' ' && x + i < this.pixels.length) this.pixels[x + i] = pixel;
				})
		};
	}
}

/** Frame `index` as its pixels. */
async function frame(frames: LayeredFrames, index: number) {
	const { image } = await frames.decode(index);
	return (image as unknown as FakeCanvas).pixels.join('');
}

describe('LayeredFrames', () => {
	/** The layers drawn, in order. */
	let drawn: string[];

	beforeEach(() => {
		drawn = [];
		const create = document.createElement.bind(document);
		vi.spyOn(document, 'createElement').mockImplementation(((name: string) =>
			name === 'canvas' ? new FakeCanvas() : create(name)) as typeof document.createElement);
		vi.stubGlobal('createImageBitmap', async (from: FakeCanvas) => ({
			pixels: [...from.pixels],
			close() {}
		}));
	});

	afterEach(() => {
		vi.restoreAllMocks();
		vi.unstubAllGlobals();
	});

	const layer = (
		pixels: string,
		left = 0,
		disposal: Disposal = 'keep',
		replaces = false
	): Layer => ({
		left,
		top: 0,
		width: pixels.length,
		height: 1,
		duration: 100,
		disposal,
		replaces,
		picture: async () => {
			drawn.push(pixels);
			if (pixels === '!') throw new Error('broken');
			return { pixels: [...pixels], close() {} } as unknown as ImageBitmap;
		}
	});

	it('lays each frame over what the one before it left', async () => {
		const layers = [
			layer('aaaa'),
			layer('bb', 1, 'clear'),
			layer('c', 0, 'restore'),
			layer('d', 3),
			layer('e  ', 0, 'keep', true),
			layer('f f', 0)
		];
		const whole = ['aaaa', 'abba', 'c  a', 'a  d', 'e  d', 'f fd'];
		const frames = new LayeredFrames(layers, 4, 1, Infinity);
		expect(frames.frameCount).toBe(6);
		for (const [i, pixels] of whole.entries()) expect(await frame(frames, i)).toBe(pixels);
		// In any order, too, and asked for all at once.
		const order = [5, 2, 3, 0, 4, 1, 1];
		expect(await Promise.all(order.map((i) => frame(frames, i)))).toEqual(
			order.map((i) => whole[i])
		);
	});

	it('goes back from what it kept, not from the start', async () => {
		// A frame of 4 MB, so that one in two is kept.
		const layers = Array.from({ length: 32 }, (_, i) => layer(String.fromCharCode(97 + i)));
		const frames = new LayeredFrames(layers, 1024, 1024, Infinity);
		await frame(frames, 31);
		drawn = [];
		await frame(frames, 30);
		expect(drawn).toHaveLength(1);
		drawn = [];
		await frame(frames, 29);
		expect(drawn).toHaveLength(2);
		// Straight on is a layer's work.
		drawn = [];
		await frame(frames, 30);
		expect(drawn).toHaveLength(1);
	});

	it('leaves out a layer that is broken, and refuses a frame there is none of', async () => {
		const frames = new LayeredFrames([layer('aa'), layer('!'), layer('c', 1)], 2, 1, 0);
		expect(await frame(frames, 1)).toBe('aa');
		expect(await frame(frames, 2)).toBe('ac');
		await expect(frames.decode(3)).rejects.toThrow('no frame 3');
		// It goes on after that, until it is closed.
		expect(await frame(frames, 0)).toBe('aa');
		frames.close();
		await expect(frames.decode(1)).rejects.toThrow('closed');
	});
});

describe('gifRepetitions', () => {
	it('reads the looping block', () => {
		expect(gifRepetitions([1, 0, 0])).toBe(Infinity);
		expect(gifRepetitions([1, 3, 0])).toBe(3);
		expect(gifRepetitions([1, 1, 1])).toBe(257);
	});

	it('plays once without one', () => {
		expect(gifRepetitions(undefined)).toBe(0);
		expect(gifRepetitions([2, 0, 0, 0, 0])).toBe(0);
	});
});

/** A chunk of a RIFF file. */
const chunk = (tag: string, data: number[]) => [
	...[...tag].map((c) => c.charCodeAt(0)),
	...[0, 8, 16, 24].map((shift) => (data.length >> shift) & 255),
	...data,
	...(data.length % 2 ? [0] : [])
];

/** A number in three bytes, the lowest first. */
const uint24 = (n: number) => [n & 255, (n >> 8) & 255, (n >> 16) & 255];

/** An animated WebP of `frameCount` frames without pictures, which nothing here decodes. */
function webp(width: number, height: number, frameCount: number, plays = 0): ArrayBuffer {
	const body = [
		...[...'WEBP'].map((c) => c.charCodeAt(0)),
		...chunk('VP8X', [2, 0, 0, 0, ...uint24(width - 1), ...uint24(height - 1)]),
		...chunk('ANIM', [0, 0, 0, 0, plays & 255, plays >> 8]),
		// Of an odd length, so that each is followed by a byte of padding.
		...Array.from({ length: frameCount }, () => chunk('ANMF', Array(17).fill(0))).flat()
	];
	const riff = chunk('RIFF', body);
	return new Uint8Array(riff).buffer;
}

describe('webpInfo', () => {
	it('reads the size, the frames and how often it plays', () => {
		expect(webpInfo(webp(400, 225, 59, 300))).toEqual({
			width: 400,
			height: 225,
			plays: 300,
			frameCount: 59
		});
		expect(webpInfo(webp(16_384, 1, 2))).toMatchObject({ width: 16_384, height: 1, plays: 0 });
	});

	it('knows a file that is no animated WebP, or is cut short', () => {
		expect(webpInfo(new ArrayBuffer(0))).toBeNull();
		expect(webpInfo(new ArrayBuffer(64))).toBeNull();
		expect(webpInfo(webp(400, 225, 0))).toBeNull();
		expect(webpInfo(webp(400, 225, 3).slice(0, 40))).toBeNull();
	});
});

describe('openWithLibrary', () => {
	it('leaves a WebP too large to decode whole alone', async () => {
		const frameBytes = 1024 * 1024 * 4;
		const decodeAnimation = vi.fn<() => Promise<null>>(async () => null);
		vi.doMock('wasm-webp', () => ({ decodeAnimation }));
		const most = MAX_WEBP_BYTES / frameBytes;
		await openWithLibrary(webp(1024, 1024, most + 1), 'image/webp');
		expect(decodeAnimation).not.toHaveBeenCalled();
		await openWithLibrary(webp(1024, 1024, most), 'image/webp');
		expect(decodeAnimation).toHaveBeenCalledOnce();
		vi.doUnmock('wasm-webp');
	});

	it('opens no type it has no library for', async () => {
		expect(await openWithLibrary(new ArrayBuffer(8), 'image/avif')).toBeNull();
	});
});
