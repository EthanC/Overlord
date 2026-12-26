import { beforeEach, describe, expect, it, vi } from 'vitest';

import type { FeedMedia } from '#lib/api/types.ts';
import type { AnimationPlayer } from './animation.svelte.ts';
import { RevealedMedia } from './explicit.svelte.ts';
import { DEFAULT_BOX } from './mini-geometry';
import { canPopOut, miniPlayer } from './mini-player.svelte.ts';

const POST = 'https://example.com/posts/1';
const still: FeedMedia = { type: 'image', url: 'https://example.com/a.jpg' };
const gif: FeedMedia = { type: 'image', url: 'https://example.com/b.gif' };
const clip: FeedMedia = { type: 'video', url: 'https://example.com/clip.mp4', duration: 60 };
const space: FeedMedia = {
	type: 'video',
	url: '/api/v1/media/x/28_1',
	stream: true,
	live: true,
	audio: true
};
const media = [still, gif, clip];

beforeEach(() => {
	localStorage.clear();
	miniPlayer.close();
	miniPlayer.box = DEFAULT_BOX;
});

describe('miniPlayer', () => {
	it('plays videos and animated images, and no still image', () => {
		expect(canPopOut(clip)).toBe(true);
		expect(canPopOut(space)).toBe(true);
		expect(canPopOut(gif)).toBe(true);
		expect(canPopOut(still)).toBe(false);
		miniPlayer.show(media, 0);
		expect(miniPlayer.open).toBe(false);
		expect(miniPlayer.item).toBeUndefined();
	});

	it('goes on from where the video was, playing unless it was paused', () => {
		const revealed = new RevealedMedia();
		miniPlayer.show(media, 2, { time: 12, rate: 1.5, postUrl: POST, revealed });
		expect(miniPlayer.open).toBe(true);
		expect(miniPlayer.item).toBe(clip);
		expect(miniPlayer.postUrl).toBe(POST);
		expect(miniPlayer.revealed).toBe(revealed);
		const player = miniPlayer.player!;
		expect(player.currentTime).toBe(12);
		expect(player.duration).toBe(60);
		expect(player.rate).toBe(1.5);
		// It plays once it has its `<video>`.
		const playing = document.createElement('video');
		let played = false;
		playing.play = () => ((played = true), Promise.resolve());
		const detach = $effect.root(() => player.attach(playing));
		expect(played).toBe(true);
		detach();

		miniPlayer.show(media, 2, { time: 12, paused: true });
		expect(miniPlayer.player).not.toBe(player);
		const waiting = document.createElement('video');
		played = false;
		waiting.play = () => ((played = true), Promise.resolve());
		$effect.root(() => miniPlayer.player!.attach(waiting))();
		expect(played).toBe(false);
	});

	it('has no player for an animated image, which plays unless it was paused', () => {
		miniPlayer.show(media, 1);
		expect(miniPlayer.item).toBe(gif);
		expect(miniPlayer.player).toBeNull();
		expect(miniPlayer.animating).toBe(true);
		miniPlayer.show(media, 1, { paused: true });
		expect(miniPlayer.animating).toBe(false);
	});

	it('has an animated image go on from its frame, and says where it was', () => {
		const animation = {
			frameIndex: 0,
			rate: 1,
			paused: true,
			ended: false,
			seek: (index: number) => (animation.frameIndex = index),
			setRate: (rate: number) => (animation.rate = rate),
			play: () => (animation.paused = false),
			pause: () => (animation.paused = true)
		};
		const adopt = () => miniPlayer.adopt(animation as unknown as AnimationPlayer);

		miniPlayer.show(media, 1, { frame: 7, rate: 0.5 });
		adopt();
		expect(animation).toMatchObject({ frameIndex: 7, rate: 0.5 });
		// Its picture plays it, as it is told to.
		animation.play();
		miniPlayer.toggleAnimation();
		expect(miniPlayer.animating).toBe(false);
		expect(animation.paused).toBe(true);
		animation.frameIndex = 9;
		expect(miniPlayer.take()).toEqual({ time: 0, frame: 9, paused: true, rate: 0.5 });
		expect(miniPlayer.animation).toBeNull();

		// Given up before it had its player, it is where it came from.
		miniPlayer.show(media, 1, { frame: 7, rate: 0.5 });
		expect(miniPlayer.take()).toEqual({ time: 0, frame: 7, paused: false, rate: 0.5 });

		// One that has ended waits to be played, and then plays.
		miniPlayer.show(media, 1);
		adopt();
		Object.assign(animation, { ended: true, paused: true });
		miniPlayer.toggleAnimation();
		expect(miniPlayer.animating).toBe(true);
		expect(animation.paused).toBe(false);
		expect(miniPlayer.take().paused).toBe(true);
	});

	it('has an item loop as it does by itself, or as it was told to', () => {
		miniPlayer.show(media, 2);
		expect(miniPlayer.player?.loop).toBe(false);
		expect(miniPlayer.take().loop).toBeUndefined();
		miniPlayer.show(media, 2, { loop: true });
		expect(miniPlayer.player?.loop).toBe(true);
		expect(miniPlayer.take().loop).toBe(true);

		const setLoop = vi.fn<(loop: boolean) => void>();
		const animation = { frameIndex: 0, rate: 1, seek() {}, setRate() {}, setLoop };
		const adopt = () => miniPlayer.adopt(animation as unknown as AnimationPlayer);
		miniPlayer.show(media, 1);
		adopt();
		expect(setLoop).not.toHaveBeenCalled();
		miniPlayer.show(media, 1, { loop: false });
		adopt();
		expect(setLoop).toHaveBeenCalledExactlyOnceWith(false);
		expect(miniPlayer.take().loop).toBe(false);
	});

	it('holds an item of a post: not the same file of another, nor as another kind', () => {
		miniPlayer.show([space], 0, { postUrl: POST });
		expect(miniPlayer.holds(space, POST)).toBe(true);
		expect(miniPlayer.holds(space, 'https://example.com/posts/2')).toBe(false);
		expect(miniPlayer.holds(space)).toBe(false);
		// The same file, shown as a video elsewhere.
		expect(miniPlayer.holds({ url: space.url }, POST)).toBe(false);
		expect(miniPlayer.holds(clip, POST)).toBe(false);
		miniPlayer.close();
		expect(miniPlayer.holds(space, POST)).toBe(false);
	});

	it('says where its item was as it gives it up', () => {
		miniPlayer.show(media, 2, { time: 12, rate: 2, paused: true });
		miniPlayer.player!.seek(30);
		expect(miniPlayer.take()).toEqual({ time: 30, frame: 0, paused: true, rate: 2 });
		expect(miniPlayer.open).toBe(false);
		expect(miniPlayer.player).toBeNull();

		miniPlayer.show(media, 1);
		miniPlayer.animating = false;
		expect(miniPlayer.take()).toEqual({ time: 0, frame: 0, paused: true, rate: 1 });

		// A broadcast goes on where it is by then, not where this player was.
		miniPlayer.show([space], 0);
		expect(miniPlayer.take().time).toBe(0);
	});

	it('keeps where it was put', () => {
		const box = { corner: 'tl' as const, dx: 40, dy: 24, size: 480 };
		miniPlayer.setBox(box);
		expect(miniPlayer.box).toEqual(box);
		expect(JSON.parse(localStorage.getItem('overlord:mini-player') ?? 'null')).toEqual(box);
		// Closing and showing another item leaves it there.
		miniPlayer.show(media, 2);
		miniPlayer.close();
		expect(miniPlayer.box).toEqual(box);
	});
});
