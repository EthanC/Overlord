import { describe, expect, it } from 'vitest';

import { frameMs, imageType, openFrames } from './frame-decoder';

describe('frameMs', () => {
	it('lengthens frames too short for browsers to show', () => {
		expect(frameMs(40)).toBe(40);
		expect(frameMs(11)).toBe(11);
		expect(frameMs(10)).toBe(100);
		expect(frameMs(0)).toBe(100);
		expect(frameMs(null)).toBe(100);
		expect(frameMs(Number.NaN)).toBe(100);
	});
});

describe('imageType', () => {
	it("takes the response's type", () => {
		expect(imageType('image/GIF; charset=binary', '/a.png')).toBe('image/gif');
	});

	it("falls back to the URL's extension", () => {
		expect(imageType('application/octet-stream', 'https://example.com/a/spin.WEBP?x=1')).toBe(
			'image/webp'
		);
		expect(imageType(null, '/demo/life.gif')).toBe('image/gif');
		expect(imageType(null, 'https://example.com/a')).toBeUndefined();
		expect(imageType(null, 'data:,x.gif')).toBeUndefined();
	});
});

describe('openFrames', () => {
	// jsdom has no `ImageDecoder`, as Safari has none.
	it('takes a library only when asked to, and none for AVIF', async () => {
		expect(await openFrames(new ArrayBuffer(8), 'image/gif')).toBeNull();
		expect(await openFrames(new ArrayBuffer(8), 'image/avif', { libraries: true })).toBeNull();
	});
});
