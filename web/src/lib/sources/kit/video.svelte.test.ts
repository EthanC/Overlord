import { flushSync } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import {
	canPlayStreams,
	DEFAULT_FRAME_SECONDS,
	detectAudio,
	FrameClock,
	formatRate,
	pauseAll,
	playback,
	stepRate,
	VideoPlayer
} from './video.svelte.ts';

/** A `<video>` whose playback jsdom does not do: `play`/`pause` flip `paused` and send events. */
function fakeVideo(duration = 10) {
	const video = document.createElement('video');
	let paused = true;
	Object.defineProperties(video, {
		paused: { get: () => paused },
		ended: { get: () => false },
		duration: { get: () => duration }
	});
	video.play = () => {
		paused = false;
		video.dispatchEvent(new Event('play'));
		return Promise.resolve();
	};
	video.pause = () => {
		paused = true;
		video.dispatchEvent(new Event('pause'));
	};
	return video;
}

let cleanups: (() => void)[] = [];

/** Attaches `player` to `video` inside an effect root, as `{@attach}` would. */
function attach(player: VideoPlayer, video: HTMLVideoElement) {
	cleanups.push(
		$effect.root(() => {
			const detach = player.attach(video);
			return () => detach?.();
		})
	);
	flushSync();
}

beforeEach(() => {
	localStorage.clear();
	playback.setVolume(1);
	playback.setMuted(true);
});

afterEach(() => {
	cleanups.forEach((cleanup) => cleanup());
	cleanups = [];
});

describe('VideoPlayer', () => {
	it('lets one video play at a time', () => {
		const [a, b] = [new VideoPlayer(), new VideoPlayer()];
		const [first, second] = [fakeVideo(), fakeVideo()];
		attach(a, first);
		attach(b, second);
		a.toggle();
		expect(a.paused).toBe(false);
		b.toggle();
		expect(b.paused).toBe(false);
		expect(a.paused).toBe(true);
		pauseAll();
		expect(b.paused).toBe(true);
	});

	it('loops as it is told to, which leaves the turns as they were', () => {
		const [video, clip] = [new VideoPlayer(), new VideoPlayer({ loop: true })];
		expect([video.loop, clip.loop]).toEqual([false, true]);
		video.setLoop(true);
		clip.setLoop(false);
		expect([video.loop, clip.loop]).toEqual([true, false]);
		attach(video, fakeVideo());
		attach(clip, fakeVideo());
		video.toggle();
		clip.toggle();
		expect(video.paused).toBe(false);
		const other = new VideoPlayer();
		attach(other, fakeVideo());
		other.toggle();
		// A video told to loop still gives way to the next; a clip told not to still does not.
		expect(video.paused).toBe(true);
		expect(clip.paused).toBe(false);
	});

	it('starts over from its end when it was told to loop there', () => {
		const player = new VideoPlayer();
		const video = fakeVideo(10);
		attach(player, video);
		video.currentTime = 10;
		player.play();
		expect(video.currentTime).toBe(10);
		player.pause();
		player.setLoop(true);
		video.loop = player.loop;
		player.play();
		expect(video.currentTime).toBe(0);
	});

	it('leaves a looping clip out of the turns: it pauses no video, and none pauses it', () => {
		const [video, clip] = [new VideoPlayer(), new VideoPlayer({ loop: true })];
		attach(video, fakeVideo());
		attach(clip, fakeVideo());
		video.toggle();
		clip.toggle();
		expect(video.paused).toBe(false);
		// Another video takes the first one's turn, not the clip's.
		const other = new VideoPlayer();
		attach(other, fakeVideo());
		other.toggle();
		expect(video.paused).toBe(true);
		expect(clip.paused).toBe(false);
		// The viewer, as it opens, pauses the clip with the rest.
		pauseAll();
		expect(other.paused).toBe(true);
		expect(clip.paused).toBe(true);
	});

	it("plays the mini player's video on when the viewer opens, until another video starts", () => {
		const [mini, clip] = [
			new VideoPlayer({ floating: true }),
			new VideoPlayer({ floating: true, loop: true })
		];
		attach(mini, fakeVideo());
		attach(clip, fakeVideo());
		mini.toggle();
		clip.toggle();
		pauseAll();
		expect(mini.paused).toBe(false);
		expect(clip.paused).toBe(false);
		const viewer = new VideoPlayer();
		attach(viewer, fakeVideo());
		viewer.toggle();
		expect(mini.paused).toBe(true);
		expect(clip.paused).toBe(false);
	});

	it('says where another player of the video goes on', () => {
		const player = new VideoPlayer({ duration: 10 });
		attach(player, fakeVideo());
		player.seek(4);
		expect(player.resumeTime).toBe(4);
		// A broadcast goes on where it is by then.
		expect(new VideoPlayer({ live: true, startTime: 30 }).resumeTime).toBe(0);
	});

	it('seeks within the video and skips', () => {
		const player = new VideoPlayer({ duration: 10 });
		const video = fakeVideo();
		attach(player, video);
		player.seek(4);
		expect(video.currentTime).toBe(4);
		expect(player.progress).toBeCloseTo(0.4);
		player.skip(20);
		expect(player.currentTime).toBe(10);
		player.skip(-30);
		expect(player.currentTime).toBe(0);
	});

	it('starts where it was handed over and autoplays', () => {
		const player = new VideoPlayer({ startTime: 3, autoplay: true });
		const video = fakeVideo();
		attach(player, video);
		expect(player.paused).toBe(false);
		video.dispatchEvent(new Event('durationchange'));
		video.dispatchEvent(new Event('loadedmetadata'));
		expect(player.duration).toBe(10);
		expect(video.currentTime).toBe(3);
	});

	it('marks a video that cannot play', () => {
		const player = new VideoPlayer();
		const video = fakeVideo();
		attach(player, video);
		video.dispatchEvent(new Event('error'));
		expect(player.failed).toBe(true);
	});
});

describe('a live video', () => {
	it('has no length and nowhere to seek', () => {
		// The payload says so before the video does.
		const player = new VideoPlayer({ live: true });
		expect(player.live).toBe(true);
		const video = fakeVideo(Infinity);
		attach(player, video);
		video.dispatchEvent(new Event('durationchange'));
		expect(player.live).toBe(true);
		expect(player.duration).toBe(0);
		expect(player.progress).toBe(0);
		player.seek(30);
		player.skip(5);
		expect(video.currentTime).toBe(0);
		expect(player.currentTime).toBe(0);
		// Stepping a frame would pause it for nothing.
		player.toggle();
		player.stepFrame(1);
		expect(player.paused).toBe(false);
	});

	it('is told by the video, whatever the payload said', () => {
		// Stored as ended, with its length, but still being broadcast.
		const running = new VideoPlayer({ duration: 60 });
		const endless = fakeVideo(Infinity);
		attach(running, endless);
		expect(running.live).toBe(false);
		endless.dispatchEvent(new Event('durationchange'));
		expect(running.live).toBe(true);
		expect(running.duration).toBe(0);

		// Stored as live, but over: what plays is its recording.
		const over = new VideoPlayer({ live: true });
		const recording = fakeVideo(8387);
		attach(over, recording);
		recording.dispatchEvent(new Event('durationchange'));
		expect(over.live).toBe(false);
		expect(over.duration).toBe(8387);
		over.seek(100);
		expect(recording.currentTime).toBe(100);
		// A length and "live" at once make no sense: the length wins.
		expect(new VideoPlayer({ live: true, duration: 10 }).live).toBe(false);
	});
});

describe('streams', () => {
	afterEach(() => vi.restoreAllMocks());

	it('play where the browser has an HLS player of its own', () => {
		const types: string[] = [];
		const answer = vi.spyOn(HTMLMediaElement.prototype, 'canPlayType');
		answer.mockImplementation((type) => (types.push(type), ''));
		expect(canPlayStreams()).toBe(false);
		expect(types).toEqual(['application/vnd.apple.mpegurl', 'application/x-mpegURL']);
		answer.mockImplementation((type) => (type === 'application/x-mpegURL' ? 'maybe' : ''));
		expect(canPlayStreams()).toBe(true);
		answer.mockImplementation(() => 'probably');
		expect(canPlayStreams()).toBe(true);
	});

	it('have sound, whatever the browser has decoded of them', () => {
		const probe = { readyState: 4, webkitAudioDecodedByteCount: 0 };
		const video = fakeVideo();
		Object.defineProperties(video, {
			readyState: { get: () => probe.readyState },
			webkitAudioDecodedByteCount: { get: () => probe.webkitAudioDecodedByteCount }
		});
		const player = new VideoPlayer({ stream: true });
		attach(player, video);
		expect(player.hasAudio).toBe(true);
		video.dispatchEvent(new Event('canplay'));
		expect(player.hasAudio).toBe(true);
		player.toggleMuted();
		expect(playback.muted).toBe(false);
	});
});

describe('sound alone', () => {
	it('is never muted, and is heard at the shared volume', () => {
		const player = new VideoPlayer({ audio: true });
		const video = fakeVideo();
		attach(player, video);
		// Videos start muted; there is nothing else of this one to play.
		expect(playback.muted).toBe(true);
		expect(video.muted).toBe(false);
		expect(player.muted).toBe(false);
		expect(player.hasAudio).toBe(true);
		playback.setVolume(0.4);
		flushSync();
		expect(video.volume).toBe(0.4);
		playback.setVolume(0);
		flushSync();
		expect(video.muted).toBe(false);
		expect(video.volume).toBe(1);
		// Other videos keep the shared setting.
		const other = fakeVideo();
		attach(new VideoPlayer(), other);
		expect(other.muted).toBe(true);
	});
});

describe('frames', () => {
	it('measure their length from the shortest gap between frames presented in a row', () => {
		const clock = new FrameClock();
		expect(clock.duration).toBe(DEFAULT_FRAME_SECONDS);
		clock.observe(1, 10);
		// A seek (one frame presented, far away) and dropped frames are no frame's length.
		clock.observe(6, 11);
		clock.observe(6.08, 12);
		expect(clock.duration).toBeCloseTo(0.08);
		clock.observe(6.12, 13);
		expect(clock.duration).toBeCloseTo(0.04);
		// Going back, or several frames at once, says nothing.
		clock.observe(6.11, 14);
		clock.observe(6.111, 16);
		expect(clock.duration).toBeCloseTo(0.04);
		expect(clock.shown).toBe(6.111);
		clock.reset();
		expect(clock.duration).toBe(DEFAULT_FRAME_SECONDS);
		expect(clock.shown).toBeUndefined();
	});

	it('step to the middle of the next frame from the one shown, else a frame from the position', () => {
		const clock = new FrameClock();
		expect(clock.target(1, 1)).toBeCloseTo(1 + DEFAULT_FRAME_SECONDS);
		clock.observe(2, 1);
		clock.observe(2.04, 2);
		expect(clock.target(2.05, 1)).toBeCloseTo(2.1);
		expect(clock.target(2.05, -1)).toBeCloseTo(2.02);
		// A position past the frame shown (a seek not presented yet) steps from itself.
		expect(clock.target(2.1, 1)).toBeCloseTo(2.14);
	});

	it('are stepped through paused, within the video', () => {
		const player = new VideoPlayer({ duration: 10 });
		const video = fakeVideo();
		attach(player, video);
		player.toggle();
		player.seek(5);
		player.stepFrame(1);
		expect(player.paused).toBe(true);
		expect(video.currentTime).toBeCloseTo(5 + DEFAULT_FRAME_SECONDS);
		player.stepFrame(-1);
		expect(video.currentTime).toBeCloseTo(5);
		player.seek(0);
		player.stepFrame(-1);
		expect(player.currentTime).toBe(0);
	});

	it('held down, replace the seek waiting rather than queue behind the one under way', () => {
		const player = new VideoPlayer({ duration: 10 });
		const video = fakeVideo();
		let seeking = false;
		Object.defineProperty(video, 'seeking', { get: () => seeking });
		attach(player, video);
		player.seek(5);
		seeking = true;
		for (let i = 0; i < 3; i++) player.stepFrame(1);
		// The video stays where the seek under way goes; the player shows where it will be.
		expect(video.currentTime).toBe(5);
		expect(player.currentTime).toBeCloseTo(5 + 3 * DEFAULT_FRAME_SECONDS);
		video.dispatchEvent(new Event('timeupdate'));
		expect(player.currentTime).toBeCloseTo(5 + 3 * DEFAULT_FRAME_SECONDS);
		seeking = false;
		video.dispatchEvent(new Event('seeked'));
		expect(video.currentTime).toBeCloseTo(5 + 3 * DEFAULT_FRAME_SECONDS);
	});

	it('held down, wait for the frame sought before stepping again', () => {
		const player = new VideoPlayer({ duration: 10 });
		const video = fakeVideo();
		let seeking = false;
		Object.defineProperty(video, 'seeking', { get: () => seeking });
		attach(player, video);
		player.seek(5);
		player.stepFrame(1, true);
		seeking = true;
		player.stepFrame(1, true);
		player.stepFrame(1, true);
		expect(player.currentTime).toBeCloseTo(5 + DEFAULT_FRAME_SECONDS);
		seeking = false;
		video.dispatchEvent(new Event('seeked'));
		player.stepFrame(1, true);
		expect(player.currentTime).toBeCloseTo(5 + 2 * DEFAULT_FRAME_SECONDS);
	});
});

describe('playback settings', () => {
	it('apply to every video and are saved', () => {
		const player = new VideoPlayer();
		const video = fakeVideo();
		attach(player, video);
		expect(video.muted).toBe(true);
		player.toggleMuted();
		flushSync();
		expect(video.muted).toBe(false);
		expect(JSON.parse(localStorage.getItem('overlord:video') ?? '{}')).toEqual({
			muted: false,
			volume: 1
		});
		playback.setVolume(0.4);
		flushSync();
		expect(video.volume).toBeCloseTo(0.4);
	});

	it('mute at no volume and turn up again when unmuted', () => {
		playback.setVolume(0);
		expect(playback.muted).toBe(true);
		playback.setMuted(false);
		expect(playback.volume).toBe(1);
	});
});

/** What a browser says about a video's sound, changeable as the test goes. */
interface Probe {
	readyState: number;
	audioTracks?: { length: number };
	mozHasAudio?: boolean;
	webkitAudioDecodedByteCount?: number;
}

/** A video at `url` whose readiness and sound read from `probe`. */
function probedVideo(url: string, probe: Probe) {
	const video = fakeVideo();
	video.src = url;
	// Every key, unset ones too: jsdom has an `audioTracks` of its own, always empty.
	const keys = ['readyState', 'audioTracks', 'mozHasAudio', 'webkitAudioDecodedByteCount'] as const;
	for (const key of keys) {
		Object.defineProperty(video, key, { get: () => probe[key] });
	}
	return video;
}

const { HAVE_NOTHING, HAVE_METADATA, HAVE_CURRENT_DATA, HAVE_FUTURE_DATA } = HTMLMediaElement;

describe('sound', () => {
	it('is read from the audio tracks, or from Firefox, once the metadata is in', () => {
		const tracks = probedVideo('/a.mp4', { readyState: HAVE_NOTHING, audioTracks: { length: 0 } });
		expect(detectAudio(tracks)).toBeUndefined();
		const ready = { readyState: HAVE_METADATA };
		expect(detectAudio(probedVideo('/a.mp4', { ...ready, audioTracks: { length: 0 } }))).toBe(
			false
		);
		expect(detectAudio(probedVideo('/a.mp4', { ...ready, audioTracks: { length: 1 } }))).toBe(true);
		expect(detectAudio(probedVideo('/a.mp4', { ...ready, mozHasAudio: false }))).toBe(false);
		expect(detectAudio(probedVideo('/a.mp4', { ...ready, mozHasAudio: true }))).toBe(true);
		expect(detectAudio(probedVideo('/a.mp4', ready))).toBeUndefined();
	});

	it('is guessed from the sound Chromium decoded before it can play', () => {
		const probe: Probe = { readyState: HAVE_CURRENT_DATA, webkitAudioDecodedByteCount: 0 };
		const video = probedVideo('/a.mp4', probe);
		expect(detectAudio(video)).toBeUndefined();
		probe.readyState = HAVE_FUTURE_DATA;
		expect(detectAudio(video)).toBe(false);
		probe.webkitAudioDecodedByteCount = 869;
		expect(detectAudio(video)).toBe(true);
	});

	it('is followed by the player, which mutes nothing without it', () => {
		const probe: Probe = { readyState: HAVE_NOTHING, webkitAudioDecodedByteCount: 0 };
		const player = new VideoPlayer();
		attach(player, probedVideo('/silent.mp4', probe));
		expect(player.hasAudio).toBeUndefined();
		probe.readyState = HAVE_FUTURE_DATA;
		player.element?.dispatchEvent(new Event('canplay'));
		expect(player.hasAudio).toBe(false);
		player.toggleMuted();
		expect(playback.muted).toBe(true);
		// Sound that turns up later still counts.
		probe.webkitAudioDecodedByteCount = 100;
		player.element?.dispatchEvent(new Event('timeupdate'));
		expect(player.hasAudio).toBe(true);
	});

	it('is remembered by URL for the next player of the same video', () => {
		const first = new VideoPlayer();
		attach(
			first,
			probedVideo('/remembered.mp4', { readyState: HAVE_METADATA, mozHasAudio: false })
		);
		first.element?.dispatchEvent(new Event('loadedmetadata'));
		expect(first.hasAudio).toBe(false);
		const next = new VideoPlayer();
		attach(next, probedVideo('/remembered.mp4', { readyState: HAVE_NOTHING }));
		expect(next.hasAudio).toBe(false);
		const other = new VideoPlayer();
		attach(other, probedVideo('/other.mp4', { readyState: HAVE_NOTHING }));
		expect(other.hasAudio).toBeUndefined();
	});
});

describe('playback speed', () => {
	it('steps through the offered speeds, within range', () => {
		expect(stepRate(1, 1)).toBe(1.25);
		expect(stepRate(1, -1)).toBe(0.75);
		expect(stepRate(2, 1)).toBe(2);
		expect(stepRate(0.25, -1)).toBe(0.25);
		expect(stepRate(1.1, 1)).toBe(1.25);
	});

	it('formats speeds', () => {
		expect(formatRate(1)).toBe('1×');
		expect(formatRate(0.25)).toBe('0.25×');
		expect(formatRate(1.5)).toBe('1.5×');
	});

	it('applies to the video, and survives a reload of it', () => {
		const player = new VideoPlayer({ rate: 1.5 });
		const video = fakeVideo();
		attach(player, video);
		expect(video.playbackRate).toBe(1.5);
		player.setRate(0.5);
		flushSync();
		expect(video.playbackRate).toBe(0.5);
		expect(video.defaultPlaybackRate).toBe(0.5);
		player.setRate(0);
		expect(player.rate).toBe(0.5);
	});
});
