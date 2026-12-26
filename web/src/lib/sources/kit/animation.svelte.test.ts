import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { AnimationPlayback, AnimationPlayer, stillSize } from './animation.svelte.ts';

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
		playback.set('/b.gif', false);
		expect(playback.playing('/b.gif')).toBe(false);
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

/** Lets what is under way finish, and `ms` pass. */
const pass = (ms = 0) => vi.advanceTimersByTimeAsync(ms);

describe('AnimationPlayer', () => {
	/** How long each frame of the file lasts, in milliseconds. */
	let durations: number[];
	let repetitions: number;
	/** How long decoding a frame takes, in milliseconds. */
	let decodeMs: number;
	/** The frames asked of the decoder, in order. */
	let decoded: number[];
	let broken: number | null;
	/** What was done to the canvas: `clear`, or the frame drawn. */
	let canvasLog: (number | 'clear')[];
	let closed: boolean;

	class FakeImageDecoder {
		static isTypeSupported = async () => true;
		completed = Promise.resolve();
		tracks = {
			ready: Promise.resolve(),
			selectedTrack: { frameCount: durations.length, repetitionCount: repetitions }
		};
		async decode({ frameIndex }: { frameIndex: number }) {
			decoded.push(frameIndex);
			if (decodeMs > 0) await new Promise((resolve) => setTimeout(resolve, decodeMs));
			if (closed || frameIndex === broken) throw new Error('not decoded');
			const image = {
				frameIndex,
				displayWidth: 40,
				displayHeight: 20,
				duration: durations[frameIndex]! * 1000,
				close() {}
			};
			return { image };
		}
		close() {
			closed = true;
		}
	}

	beforeEach(() => {
		vi.useFakeTimers();
		durations = [100, 50, 200, 100];
		repetitions = Infinity;
		decodeMs = 0;
		decoded = [];
		broken = null;
		canvasLog = [];
		closed = false;
		vi.stubGlobal('ImageDecoder', FakeImageDecoder);
		vi.stubGlobal(
			'fetch',
			async () => new Response(new ArrayBuffer(8), { headers: { 'content-type': 'image/gif' } })
		);
	});

	afterEach(() => {
		vi.useRealTimers();
		vi.unstubAllGlobals();
	});

	const context = {
		clearRect: () => canvasLog.push('clear'),
		drawImage: (image: { frameIndex: number }) => canvasLog.push(image.frameIndex)
	};
	/** The frame on the canvas. */
	const shown = () => canvasLog.findLast((entry) => entry !== 'clear');
	/** A player with its canvas, its first frame drawn. */
	async function open() {
		const player = (await AnimationPlayer.open('/a.gif', { maxSide: 100 }))!;
		const canvas = { width: 0, height: 0, getContext: () => context };
		const detach = player.attach(canvas as unknown as HTMLCanvasElement);
		await pass(decodeMs);
		return { player, canvas, detach };
	}

	it('opens paused, on the first frame', async () => {
		const { player, canvas } = await open();
		expect(player.frameCount).toBe(4);
		expect(player.paused).toBe(true);
		expect(player.ready).toBe(true);
		expect(shown()).toBe(0);
		expect([canvas.width, canvas.height]).toEqual([40, 20]);
		await pass(1000);
		expect(player.frameIndex).toBe(0);
	});

	it('opens nothing that is no animation, or that nothing here decodes', async () => {
		durations = [100];
		expect(await AnimationPlayer.open('/a.gif', { maxSide: 100 })).toBeNull();
		expect(closed).toBe(true);
		vi.stubGlobal('ImageDecoder', undefined);
		const fetched = vi.fn<typeof fetch>();
		vi.stubGlobal('fetch', fetched);
		expect(await AnimationPlayer.open('/a.gif', { maxSide: 100 })).toBeNull();
		expect(fetched).not.toHaveBeenCalled();
	});

	it('shows each frame for its own time, over and over', async () => {
		const { player } = await open();
		player.play();
		await pass(99);
		expect(player.frameIndex).toBe(0);
		await pass(1);
		expect(player.frameIndex).toBe(1);
		await pass(50);
		expect(player.frameIndex).toBe(2);
		await pass(199);
		expect(player.frameIndex).toBe(2);
		await pass(1 + 100);
		expect(player.frameIndex).toBe(0);
		expect(player.paused).toBe(false);
		// The last frame would show through a transparent one: each starts from a clear canvas.
		expect(canvasLog).toEqual(['clear', 0, 'clear', 1, 'clear', 2, 'clear', 3, 'clear', 0]);
	});

	it('does not add what decoding takes to the time of a frame', async () => {
		decodeMs = 30;
		const { player } = await open();
		player.play();
		await pass(100 + 50 + 200 + 99);
		expect(player.frameIndex).toBe(3);
		await pass(1);
		expect(player.frameIndex).toBe(0);
	});

	it('pauses on the frame shown and goes on from it', async () => {
		const { player } = await open();
		player.play();
		await pass(120);
		player.pause();
		await pass(1000);
		expect(player.frameIndex).toBe(1);
		expect(shown()).toBe(1);
		player.toggle();
		await pass(50);
		expect(player.frameIndex).toBe(2);
	});

	it('ends after as many repetitions as the file asks for, and starts over when played', async () => {
		repetitions = 1;
		const { player } = await open();
		player.play();
		await pass(450 + 449);
		expect(player.ended).toBe(false);
		await pass(1);
		expect(player.ended).toBe(true);
		expect(player.paused).toBe(true);
		expect(player.frameIndex).toBe(3);
		player.toggle();
		expect(player.ended).toBe(false);
		expect(player.frameIndex).toBe(0);
		await pass(450 + 449);
		expect(player.paused).toBe(false);
		await pass(1);
		expect(player.ended).toBe(true);
		// Moved off its end, it is paused there.
		player.seek(1);
		expect(player.ended).toBe(false);
		expect(player.paused).toBe(true);
	});

	it('loops as its file says until told otherwise', async () => {
		const { player } = await open();
		expect(player.loop).toBe(true);
		player.play();
		await pass(450 + 10);
		player.setLoop(false);
		expect(player.loop).toBe(false);
		// It plays on to its end, and stops there.
		await pass(439);
		expect(player.ended).toBe(false);
		await pass(1);
		expect(player.ended).toBe(true);
		expect(player.frameIndex).toBe(3);

		// Told to loop, it waits to be played, and then does not end.
		player.setLoop(true);
		await pass(1000);
		expect(player.ended).toBe(true);
		player.toggle();
		expect(player.frameIndex).toBe(0);
		await pass(450 * 5);
		expect(player.paused).toBe(false);
		expect(player.frameIndex).toBe(0);
	});

	it('loops a file that plays a set number of times only when told to', async () => {
		repetitions = 1;
		const { player } = await open();
		expect(player.loop).toBe(false);
		player.play();
		await pass(450);
		player.setLoop(true);
		await pass(450 * 3);
		expect(player.ended).toBe(false);
		player.setLoop(false);
		await pass(450);
		expect(player.ended).toBe(true);
	});

	it('plays at the speed set, the frame shown included', async () => {
		const { player } = await open();
		player.setRate(2);
		player.play();
		await pass(50);
		expect(player.frameIndex).toBe(1);
		await pass(25);
		expect(player.frameIndex).toBe(2);
		// Half of its time has passed when it slows down: the rest is as long again.
		await pass(50);
		player.setRate(0.5);
		await pass(349);
		expect(player.frameIndex).toBe(2);
		await pass(1);
		expect(player.frameIndex).toBe(3);
		player.setRate(0);
		player.setRate(Number.NaN);
		expect(player.rate).toBe(0.5);
	});

	it('steps a frame at a time, paused, round the ends', async () => {
		const { player } = await open();
		player.play();
		player.stepFrame(1);
		expect(player.paused).toBe(true);
		await pass(1000);
		expect(player.frameIndex).toBe(1);
		player.stepFrame(-1);
		player.stepFrame(-1);
		await pass();
		expect(player.frameIndex).toBe(3);
		expect(shown()).toBe(3);
		player.stepFrame(1);
		expect(player.frameIndex).toBe(0);
	});

	it('skips no frame while a key is held down, however slow they are to decode', async () => {
		const { player } = await open();
		decodeMs = 40;
		decoded = [];
		// Three repeats for each frame.
		for (let i = 0; i < 9; i++) {
			player.stepFrame(1, i > 0);
			await pass(15);
		}
		await pass(40);
		expect(decoded).toEqual([1, 2, 3]);
	});

	it('follows a seek bar as fast as it can decode, up to the newest frame', async () => {
		durations = Array.from({ length: 50 }, () => 100);
		const { player } = await open();
		decodeMs = 40;
		decoded = [];
		for (let i = 1; i <= 20; i++) {
			player.seek(i);
			expect(player.frameIndex).toBe(i);
			await pass(10);
		}
		await pass(100);
		expect(shown()).toBe(20);
		// Shown on the way, not only at the end, and none that waited behind a newer one.
		expect(decoded.length).toBeGreaterThan(3);
		expect(decoded.length).toBeLessThan(9);
		player.seek(1e9);
		expect(player.frameIndex).toBe(49);
		player.seek(Number.NaN);
		expect(player.frameIndex).toBe(49);
	});

	it('holds while the seek bar is dragged, and plays on from where it is let go', async () => {
		const { player } = await open();
		player.play();
		await pass(20);
		player.hold();
		expect(player.paused).toBe(false);
		player.seek(2);
		await pass(1000);
		expect(player.frameIndex).toBe(2);
		expect(shown()).toBe(2);
		player.release();
		await pass(200);
		expect(player.frameIndex).toBe(3);

		// Paused while it is held, or before, it stays paused.
		player.hold();
		player.pause();
		player.release();
		await pass(1000);
		expect(player.frameIndex).toBe(3);
		player.hold();
		player.seek(1);
		player.release();
		await pass(1000);
		expect(player.frameIndex).toBe(1);
	});

	it('plays on past a frame that cannot be decoded', async () => {
		broken = 1;
		const { player } = await open();
		player.play();
		await pass(150);
		expect(shown()).toBe(0);
		await pass(100);
		expect(shown()).toBe(2);
	});

	it('draws on a new canvas where it was, and nothing once closed', async () => {
		const { player, detach } = await open();
		player.seek(2);
		await pass();
		detach();
		expect(player.ready).toBe(false);
		canvasLog = [];
		player.attach({ getContext: () => context } as unknown as HTMLCanvasElement);
		await pass();
		expect(shown()).toBe(2);
		player.play();
		player.close();
		expect(closed).toBe(true);
		canvasLog = [];
		await pass(1000);
		expect(canvasLog).toEqual([]);
	});
});
