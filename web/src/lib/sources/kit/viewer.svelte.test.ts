import { beforeEach, describe, expect, it } from 'vitest';

import { RevealedMedia } from './explicit.svelte.ts';
import { miniPlayer } from './mini-player.svelte.ts';
import { mediaViewer } from './viewer.svelte.ts';

const images = ['a', 'b', 'c'].map((name) => ({
	type: 'image' as const,
	url: `https://example.com/${name}.jpg`
}));

describe('mediaViewer', () => {
	beforeEach(() => mediaViewer.close());

	it('opens at the image asked for, kept in range', () => {
		mediaViewer.show(images, 1);
		expect(mediaViewer.open).toBe(true);
		expect(mediaViewer.index).toBe(1);
		mediaViewer.show(images, 9);
		expect(mediaViewer.index).toBe(2);
	});

	it('does not open without images', () => {
		mediaViewer.show([], 0);
		expect(mediaViewer.open).toBe(false);
	});

	it('steps without wrapping around', () => {
		mediaViewer.show(images, 0);
		expect(mediaViewer.hasPrevious).toBe(false);
		expect(mediaViewer.hasNext).toBe(true);
		mediaViewer.step(-1);
		expect(mediaViewer.index).toBe(0);
		mediaViewer.step(1);
		expect(mediaViewer.index).toBe(1);
		expect(mediaViewer.hasPrevious).toBe(true);
		mediaViewer.step(4);
		expect(mediaViewer.index).toBe(2);
		expect(mediaViewer.hasNext).toBe(false);
	});

	it('goes only to images that exist', () => {
		mediaViewer.show(images, 0);
		mediaViewer.go(2);
		expect(mediaViewer.index).toBe(2);
		mediaViewer.go(3);
		mediaViewer.go(-1);
		expect(mediaViewer.index).toBe(2);
	});

	it('hands a video over once, at the index it was opened at', () => {
		mediaViewer.show(images, 1, { time: 4.5 });
		expect(mediaViewer.takeStart(0)).toBeNull();
		mediaViewer.show(images, 1, { time: 4.5 });
		expect(mediaViewer.takeStart(1)).toMatchObject({ time: 4.5, paused: false });
		expect(mediaViewer.takeStart(1)).toBeNull();
		mediaViewer.show(images, 1);
		expect(mediaViewer.takeStart(1)).toBeNull();
	});

	describe('with the mini player', () => {
		const POST = 'https://example.com/posts/1';
		const media = [
			{ type: 'image' as const, url: 'https://example.com/a.jpg' },
			{ type: 'video' as const, url: 'https://example.com/clip.mp4', duration: 60 }
		];

		beforeEach(() => miniPlayer.close());

		it('takes back the item it plays, where it was', () => {
			miniPlayer.show(media, 1, { postUrl: POST, time: 12, paused: true, rate: 1.5 });
			mediaViewer.show(media, 1, { postUrl: POST, time: 3 });
			// The mini player's position, not the inline player's older one; and it is gone.
			expect(miniPlayer.open).toBe(false);
			expect(mediaViewer.rate).toBe(1.5);
			expect(mediaViewer.takeStart(1)).toMatchObject({ time: 12, paused: true });
		});

		it('takes back an animated image on its frame', () => {
			const gif = [{ type: 'image' as const, url: 'https://example.com/b.gif' }];
			miniPlayer.show(gif, 0, { postUrl: POST, frame: 7, rate: 0.5, paused: true });
			mediaViewer.show(gif, 0, { postUrl: POST });
			expect(miniPlayer.open).toBe(false);
			expect(mediaViewer.rate).toBe(0.5);
			expect(mediaViewer.takeStart(0)).toMatchObject({ frame: 7, paused: true });
			expect(mediaViewer.loops.size).toBe(0);
			// Opened from its post, it starts by itself.
			mediaViewer.show(gif, 0, { postUrl: POST });
			expect(mediaViewer.takeStart(0)).toBeNull();
		});

		it('has what it takes back loop as it was told to, until the next gallery', () => {
			const gif = [{ type: 'image' as const, url: 'https://example.com/b.gif' }];
			miniPlayer.show(gif, 0, { postUrl: POST, loop: false });
			mediaViewer.show(gif, 0, { postUrl: POST });
			expect(mediaViewer.loops.get('https://example.com/b.gif')).toBe(false);
			mediaViewer.show(gif, 0, { postUrl: POST });
			expect(mediaViewer.loops.size).toBe(0);
		});

		it('leaves it playing under another item, or the same file of another post', () => {
			miniPlayer.show(media, 1, { postUrl: POST, time: 12 });
			mediaViewer.show(media, 0, { postUrl: POST });
			expect(miniPlayer.open).toBe(true);
			mediaViewer.show(media, 1, { postUrl: 'https://example.com/posts/2', time: 3 });
			expect(miniPlayer.open).toBe(true);
			expect(mediaViewer.takeStart(1)).toMatchObject({ time: 3, paused: false });
		});
	});

	it('keeps the link to the post of the gallery opened', () => {
		mediaViewer.show(images, 0, { postUrl: 'https://example.com/posts/1' });
		expect(mediaViewer.postUrl).toBe('https://example.com/posts/1');
		mediaViewer.show(images, 0);
		expect(mediaViewer.postUrl).toBeUndefined();
	});

	it("shares what the gallery's widget revealed, and nothing of another's", () => {
		const widget = new RevealedMedia();
		widget.reveal(images[0]!.url);
		mediaViewer.show(images, 0, { revealed: widget });
		expect(mediaViewer.revealed).toBe(widget);
		// What the viewer reveals, the widget's gallery shows.
		mediaViewer.revealed.reveal(images[1]!.url);
		expect(widget.has(images[1]!.url)).toBe(true);
		// Opened from elsewhere, it starts with nothing revealed.
		mediaViewer.show(images, 0);
		expect(mediaViewer.revealed).not.toBe(widget);
		expect(mediaViewer.revealed.has(images[0]!.url)).toBe(false);
	});

	it('resets the speed when opened', () => {
		mediaViewer.show(images, 0);
		mediaViewer.rate = 2;
		mediaViewer.step(1);
		expect(mediaViewer.rate).toBe(2);
		mediaViewer.show(images, 0);
		expect(mediaViewer.rate).toBe(1);
	});
});
