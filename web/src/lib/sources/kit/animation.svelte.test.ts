import { describe, expect, it } from 'vitest';

import { AnimationPlayback, frameMs, imageType, stillSize } from './animation.svelte.ts';

describe('stillSize', () => {
	it('keeps small images at their own size', () => {
		expect(stillSize(320, 240, 1024)).toEqual({ width: 320, height: 240 });
	});

	it('scales large images down to the longest side', () => {
		expect(stillSize(4000, 1000, 1000)).toEqual({ width: 1000, height: 250 });
		expect(stillSize(900, 1600, 96)).toEqual({ width: 54, height: 96 });
		expect(stillSize(10000, 1, 100)).toEqual({ width: 100, height: 1 });
	});

	it('has no size for an image without one', () => {
		expect(stillSize(0, 100, 100)).toBeNull();
		expect(stillSize(100, Number.NaN, 100)).toBeNull();
		expect(stillSize(100, 100, 0)).toBeNull();
	});
});

describe('AnimationPlayback', () => {
	it('plays every animation by default, and toggles each on its own', () => {
		const playback = new AnimationPlayback(() => true);
		expect(playback.playing('/a.gif')).toBe(true);
		playback.toggle('/a.gif');
		expect(playback.playing('/a.gif')).toBe(false);
		expect(playback.playing('/b.gif')).toBe(true);
		playback.toggle('/a.gif');
		expect(playback.playing('/a.gif')).toBe(true);
	});

	it('pauses every animation when motion is reduced, until played', () => {
		let reduced = true;
		const playback = new AnimationPlayback(() => !reduced);
		expect(playback.playing('/a.gif')).toBe(false);
		playback.toggle('/a.gif');
		expect(playback.playing('/a.gif')).toBe(true);
		reduced = false;
		expect(playback.playing('/b.gif')).toBe(true);
	});
});

describe('frameMs', () => {
	it('reads microseconds as milliseconds', () => {
		expect(frameMs(40_000)).toBe(40);
	});

	it('lengthens frames too short for browsers to show', () => {
		expect(frameMs(10_000)).toBe(100);
		expect(frameMs(0)).toBe(100);
		expect(frameMs(null)).toBe(100);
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
