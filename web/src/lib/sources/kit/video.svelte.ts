// Video playback shared by the gallery's inline players (`GalleryVideo.svelte`), the media
// viewer (`ViewerVideo.svelte`) and the mini player (`MiniPlayer.svelte`): one `VideoPlayer` per
// `<video>`, attached with `{@attach player.attach}`, and the sound settings every player
// shares (`playback`). One video plays at a time: starting one pauses the other. A looping clip
// (a GIF delivered as a video) takes no part in that.

import { browser } from '$app/env';
import { untrack } from 'svelte';
import { on } from 'svelte/events';

const STORAGE_KEY = 'overlord:video';

/** Seconds the skip keys move. */
export const SKIP_SECONDS = 5;
/** Seconds the viewer's skip buttons move. */
export const SKIP_BUTTON_SECONDS = 15;

/** Playback speeds the viewer offers, slowest first. 1 is normal. */
export const PLAYBACK_RATES = [0.25, 0.5, 0.75, 1, 1.25, 1.5, 1.75, 2] as const;

/** The offered speed `delta` steps from `rate` (or from the nearest one), within the range. */
export function stepRate(rate: number, delta: number): number {
	const nearest = PLAYBACK_RATES.reduce<number>(
		(best, r, i) => (Math.abs(r - rate) < Math.abs((PLAYBACK_RATES[best] ?? 1) - rate) ? i : best),
		0
	);
	const index = Math.max(0, Math.min(PLAYBACK_RATES.length - 1, nearest + delta));
	return PLAYBACK_RATES[index] ?? 1;
}

/** A speed as shown: "1×", "0.25×", "1.5×". */
export function formatRate(rate: number): string {
	return `${Number(rate.toFixed(2))}×`;
}

/** A frame's length, in seconds, assumed until the video shows its own (30 fps). */
export const DEFAULT_FRAME_SECONDS = 1 / 30;
/** Frame lengths outside this range (240 fps to 5 fps) are taken for noise, not frames. */
const FRAME_SECONDS_RANGE = [1 / 240, 1 / 5] as const;

/**
 * What the frames a video presents say about it: how long a frame lasts and where the one shown
 * starts. Browsers expose neither; `requestVideoFrameCallback` reports each frame presented, with
 * its media time and a count of frames presented. Two frames presented one after the other lie at
 * least a frame apart (more when frames are dropped or the video seeks), so the shortest gap seen
 * is the frame's length.
 */
export class FrameClock {
	#shortest = Infinity;
	#lastTime: number | undefined;
	#lastCount: number | undefined;

	/** A frame's length, in seconds: measured, else `DEFAULT_FRAME_SECONDS`. */
	get duration() {
		return Number.isFinite(this.#shortest) ? this.#shortest : DEFAULT_FRAME_SECONDS;
	}

	/** Where the frame shown starts, in seconds, if a frame has been presented. */
	get shown() {
		return this.#lastTime;
	}

	/** Records a frame presented: its media time and the count of frames presented so far. */
	observe(mediaTime: number, presentedFrames: number) {
		if (!Number.isFinite(mediaTime) || !Number.isFinite(presentedFrames)) return;
		if (this.#lastTime !== undefined && presentedFrames - (this.#lastCount ?? 0) === 1) {
			const gap = mediaTime - this.#lastTime;
			if (gap >= FRAME_SECONDS_RANGE[0] && gap <= FRAME_SECONDS_RANGE[1]) {
				this.#shortest = Math.min(this.#shortest, gap);
			}
		}
		this.#lastTime = mediaTime;
		this.#lastCount = presentedFrames;
	}

	/** Forgets everything, for a new video. */
	reset() {
		this.#shortest = Infinity;
		this.#lastTime = undefined;
		this.#lastCount = undefined;
	}

	/**
	 * Where to seek, from position `time`, to show the frame `direction` frames away. From the
	 * start of the frame shown when `time` lies in it, the middle of the next frame, so a length
	 * slightly off still lands in it; else (no frame reported yet, or a seek not yet presented)
	 * one frame's length from `time`.
	 */
	target(time: number, direction: number) {
		const frame = this.duration;
		const start = this.#lastTime;
		const from =
			start !== undefined && time >= start && time - start < frame ? start + frame / 2 : time;
		return from + direction * frame;
	}
}

/** Sound settings of every video, kept in `localStorage`. Videos start muted. */
class PlaybackSettings {
	muted = $state(true);
	/** 0 to 1. */
	volume = $state(1);

	constructor() {
		// A page rendered on the server starts muted; the browser reads the saved settings.
		if (!browser) return;
		try {
			const saved: unknown = JSON.parse(globalThis.localStorage?.getItem(STORAGE_KEY) ?? 'null');
			if (saved && typeof saved === 'object') {
				const { muted, volume } = saved as Record<string, unknown>;
				if (typeof muted === 'boolean') this.muted = muted;
				if (typeof volume === 'number' && volume >= 0 && volume <= 1) this.volume = volume;
			}
		} catch {
			// No storage, or nothing valid saved: keep the defaults.
		}
	}

	#save() {
		try {
			globalThis.localStorage?.setItem(
				STORAGE_KEY,
				JSON.stringify({ muted: this.muted, volume: this.volume })
			);
		} catch {
			// Storage full or blocked: the settings last for this page only.
		}
	}

	/** Mutes or unmutes; unmuting at no volume turns it up again. */
	setMuted(muted: boolean) {
		this.muted = muted;
		if (!muted && this.volume === 0) this.volume = 1;
		this.#save();
	}

	/** Sets the volume (0 to 1); none mutes, any unmutes. */
	setVolume(volume: number) {
		this.volume = Math.max(0, Math.min(1, Number.isFinite(volume) ? volume : 1));
		this.muted = this.volume === 0;
		this.#save();
	}
}

export const playback = new PlaybackSettings();

interface AudioProbe {
	/** Standard; Safari (Chromium and Firefox only behind a flag). */
	audioTracks?: { length: number };
	/** Firefox. */
	mozHasAudio?: boolean;
	/** Chromium. */
	webkitAudioDecodedByteCount?: number;
}

/**
 * Whether `video` has a sound track: `undefined` until the browser can tell. Safari and Firefox
 * say so once the metadata has loaded. Chromium only counts the sound it has decoded, but it
 * decodes some before it can play: none by then means none at all.
 */
export function detectAudio(video: HTMLVideoElement): boolean | undefined {
	const probe = video as HTMLVideoElement & AudioProbe;
	if (video.readyState < HTMLMediaElement.HAVE_METADATA) return undefined;
	if (probe.audioTracks) return probe.audioTracks.length > 0;
	if (typeof probe.mozHasAudio === 'boolean') return probe.mozHasAudio;
	if (typeof probe.webkitAudioDecodedByteCount === 'number') {
		if (probe.webkitAudioDecodedByteCount > 0) return true;
		if (video.readyState >= HTMLMediaElement.HAVE_FUTURE_DATA) return false;
	}
	return undefined;
}

/** Videos known to have sound (or not), by URL: a row scrolled back or the viewer knows at once. */
const audioByUrl = new Map<string, boolean>();
/** URLs `audioByUrl` keeps, oldest dropped first. */
const AUDIO_CACHE_SIZE = 500;

function rememberAudio(url: string, audio: boolean) {
	audioByUrl.delete(url);
	audioByUrl.set(url, audio);
	if (audioByUrl.size > AUDIO_CACHE_SIZE) {
		const oldest = audioByUrl.keys().next().value;
		if (oldest !== undefined) audioByUrl.delete(oldest);
	}
}

/** What an HLS playlist is served as, which a browser with a player of its own says it plays. */
const HLS_TYPES = ['application/vnd.apple.mpegurl', 'application/x-mpegURL'] as const;

/**
 * Whether the browser plays a stream (an HLS playlist) in a `<video>` by itself: Safari and
 * Chromium do, Firefox does not. Reads the document: not while rendering.
 */
export function canPlayStreams(): boolean {
	const probe = document.createElement('video');
	return HLS_TYPES.some((type) => probe.canPlayType(type) !== '');
}

/** The video playing in its turn, if any. */
let playing: HTMLVideoElement | null = null;
/**
 * The looping clips playing (`VideoPlayerOptions.loop`: a GIF delivered as a video). They take
 * no turn: one pauses no other video, and none pauses it.
 */
const clips = new Set<HTMLVideoElement>();
/** The videos that play on under the viewer (`VideoPlayerOptions.floating`): the mini player's. */
const floatingVideos = new WeakSet<HTMLVideoElement>();

/** Lets `video` play alone: pauses whichever other video plays in its turn. */
function claim(video: HTMLVideoElement) {
	if (playing && playing !== video && !playing.paused) playing.pause();
	playing = video;
}

/**
 * Pauses what plays in the page, looping clips too, before the viewer takes over. Not the mini
 * player's video, which plays on under the viewer until another video starts.
 */
export function pauseAll() {
	for (const video of [playing, ...clips]) {
		if (video && !video.paused && !floatingVideos.has(video)) video.pause();
	}
}

export interface VideoPlayerOptions {
	/** Length from the payload, in seconds, until the video says. */
	duration?: number;
	/** Whether the payload says it is being broadcast now, until the video says. */
	live?: boolean;
	/**
	 * Whether it is a stream, not a file. One has sound: what Chromium has decoded of a stream by
	 * the time it can play says nothing of it.
	 */
	stream?: boolean;
	/** Whether it is sound alone: it then plays at the shared volume but is never muted. */
	audio?: boolean;
	/**
	 * Whether it starts over when it ends (a GIF delivered as a video). Such a clip takes no part
	 * in "one video plays at a time": starting it pauses nothing, and nothing started pauses it,
	 * whatever `setLoop` then makes of it.
	 */
	loop?: boolean;
	/** Whether it plays on when the viewer opens (`pauseAll`): the mini player's video. */
	floating?: boolean;
	/** Start playing as soon as attached. */
	autoplay?: boolean;
	/** Playback speed; 1 is normal. */
	rate?: number;
	/** Where to start, in seconds. */
	startTime?: number;
	/**
	 * Follow the frames presented, so `stepFrame` steps by the video's own frame. A callback per
	 * frame: only the viewer, which has frame keys, asks for it.
	 */
	trackFrames?: boolean;
}

/** `requestVideoFrameCallback`, which not every browser (nor jsdom) has. */
interface FrameCallbacks {
	requestVideoFrameCallback?: (
		callback: (now: number, metadata: { mediaTime: number; presentedFrames: number }) => void
	) => number;
	cancelVideoFrameCallback?: (handle: number) => void;
}

/** The state of one `<video>`, and its controls. */
export class VideoPlayer {
	element = $state.raw<HTMLVideoElement | null>(null);
	paused = $state(true);
	ended = $state(false);
	/** Playback stalled for data. */
	waiting = $state(false);
	/** The video could not be loaded or played. */
	failed = $state(false);
	/** Whether it has played at all. */
	started = $state(false);
	/** Position, in seconds. Follows playback every frame. */
	currentTime = $state(0);
	/** Length, in seconds; 0 while unknown (or for a live stream). */
	duration = $state(0);
	/** Whether it is being broadcast now: it has no length, and nowhere to seek. */
	live = $state(false);
	/** Playback speed; 1 is normal. */
	rate = $state(1);
	/** Whether it starts over when it ends: for the `<video>`'s own `loop`. */
	loop = $state(false);
	/** Whether the video has sound: `undefined` until known. Without, it shows no volume controls. */
	hasAudio = $state<boolean | undefined>(undefined);

	#autoplay: boolean;
	#stream: boolean;
	#audio: boolean;
	/** Whether it is a looping clip, which takes no turn. */
	#clip: boolean;
	#floating: boolean;
	#startTime: number;
	#trackFrames: boolean;
	#frame = 0;
	/**
	 * Where to seek once the seek under way is done. Seeks asked for meanwhile (a key held down)
	 * replace each other here instead of queueing behind the decoder, so the video shows the
	 * newest position as soon as it can and never falls behind the keys.
	 */
	#pendingSeek: number | undefined;
	/** The frames presented, with `trackFrames`. */
	readonly frames = new FrameClock();

	constructor({
		duration = 0,
		live = false,
		stream = false,
		audio = false,
		loop = false,
		floating = false,
		autoplay = false,
		startTime = 0,
		rate = 1,
		trackFrames = false
	}: VideoPlayerOptions = {}) {
		this.duration = Number.isFinite(duration) && duration > 0 ? duration : 0;
		this.live = live && this.duration === 0;
		this.#stream = stream;
		this.#audio = audio;
		this.loop = loop;
		this.#clip = loop;
		this.#floating = floating;
		this.rate = rate > 0 && Number.isFinite(rate) ? rate : 1;
		this.#autoplay = autoplay;
		this.#trackFrames = trackFrames;
		this.#startTime = Math.max(0, startTime);
		this.currentTime = this.#startTime;
	}

	get muted() {
		return !this.#audio && (playback.muted || playback.volume === 0);
	}

	/** Fraction played, 0 to 1. */
	get progress() {
		return this.duration > 0 ? Math.min(1, this.currentTime / this.duration) : 0;
	}

	/**
	 * Where another player of the same video goes on from this one, in seconds (the viewer, the
	 * mini player): its position, or 0 in a live video, which starts where the broadcast is.
	 */
	get resumeTime() {
		return this.live ? 0 : this.currentTime;
	}

	/** Follows `currentTime` every frame while playing, so sliders move smoothly. */
	#follow = () => {
		const video = this.element;
		if (!video) return;
		this.currentTime = this.#position(video);
		this.#frame = requestAnimationFrame(this.#follow);
	};

	/** The position: the seek waiting to be made, else the video's own. */
	#position(video: HTMLVideoElement) {
		return this.#pendingSeek ?? video.currentTime;
	}

	#stopFollowing() {
		cancelAnimationFrame(this.#frame);
		this.#frame = 0;
	}

	/** Drives `video` with this player: `{@attach player.attach}`. */
	attach = (video: HTMLVideoElement) =>
		untrack(() => {
			this.element = video;
			if (this.#floating) floatingVideos.add(video);
			this.hasAudio = this.#stream || this.#audio ? true : audioByUrl.get(video.src);
			// Until it is known to have sound; a guess of none is checked again as it plays.
			const checkAudio = () => {
				if (this.hasAudio) return;
				const audio = detectAudio(video);
				if (audio === undefined) return;
				this.hasAudio = audio;
				rememberAudio(video.currentSrc || video.src, audio);
			};
			const sync = () => {
				this.paused = video.paused;
				this.ended = video.ended;
			};
			const offs = [
				on(video, 'play', () => {
					if (this.#clip) clips.add(video);
					else claim(video);
					this.started = true;
					this.failed = false;
					sync();
				}),
				on(video, 'playing', () => {
					this.waiting = false;
					sync();
					if (!this.#frame) this.#frame = requestAnimationFrame(this.#follow);
				}),
				on(video, 'pause', () => {
					clips.delete(video);
					this.#stopFollowing();
					this.currentTime = this.#position(video);
					sync();
				}),
				on(video, 'ended', () => {
					clips.delete(video);
					this.#stopFollowing();
					this.currentTime = this.#position(video);
					sync();
				}),
				on(video, 'waiting', () => (this.waiting = true)),
				on(video, 'canplay', () => {
					this.waiting = false;
					checkAudio();
				}),
				on(video, 'timeupdate', () => {
					if (!this.#frame) this.currentTime = this.#position(video);
					checkAudio();
				}),
				on(video, 'loadeddata', checkAudio),
				on(video, 'loadedmetadata', () => {
					checkAudio();
					if (this.#startTime > 0 && this.#startTime < video.duration) {
						video.currentTime = this.#startTime;
					}
				}),
				on(video, 'durationchange', () => {
					if (Number.isFinite(video.duration) && video.duration > 0) {
						this.duration = video.duration;
						this.live = false;
					} else if (video.duration === Infinity) {
						// A stream still being broadcast: whatever length the payload gave is not its.
						this.duration = 0;
						this.live = true;
					}
				}),
				on(video, 'error', () => {
					this.#stopFollowing();
					this.failed = true;
					this.waiting = false;
					sync();
				}),
				on(video, 'seeked', () => {
					const pending = this.#pendingSeek;
					this.#pendingSeek = undefined;
					if (pending !== undefined && pending !== video.currentTime) video.currentTime = pending;
				}),
				// A new source is another video, with frames of its own.
				on(video, 'emptied', () => {
					this.#pendingSeek = undefined;
					this.frames.reset();
				})
			];
			const frames = video as HTMLVideoElement & FrameCallbacks;
			let frameRequest: number | undefined;
			if (this.#trackFrames && frames.requestVideoFrameCallback) {
				const watch = () => {
					frameRequest = frames.requestVideoFrameCallback?.((_, metadata) => {
						this.frames.observe(metadata.mediaTime, metadata.presentedFrames);
						watch();
					});
				};
				watch();
			}
			// The shared sound settings apply to every video, now and when they change.
			$effect(() => {
				// Sound alone is never muted: there is nothing else of it to play.
				video.muted = !this.#audio && playback.muted;
				video.volume = this.#audio && playback.volume === 0 ? 1 : playback.volume;
			});
			// The default rate too, which survives the browser reloading the video.
			$effect(() => {
				video.defaultPlaybackRate = this.rate;
				video.playbackRate = this.rate;
			});
			if (this.#autoplay) this.play();
			return () => {
				offs.forEach((off) => off());
				if (frameRequest !== undefined) frames.cancelVideoFrameCallback?.(frameRequest);
				this.#stopFollowing();
				this.#pendingSeek = undefined;
				if (playing === video) playing = null;
				clips.delete(video);
				floatingVideos.delete(video);
				this.element = null;
			};
		});

	play() {
		const video = untrack(() => this.element);
		if (!video) return;
		// At its end, where it stopped before it was told to loop: not every browser goes back.
		if (video.loop && video.currentTime >= video.duration) video.currentTime = 0;
		// Refused (autoplay rules) or interrupted (a pause, a new source): it stays paused.
		video.play()?.catch(() => {});
	}

	pause() {
		untrack(() => this.element)?.pause();
	}

	/** Plays or pauses; at the end, plays from the start. */
	toggle() {
		if (untrack(() => this.paused)) this.play();
		else this.pause();
	}

	/** Moves to `seconds`, kept within the video. Nowhere in a live one. */
	seek(seconds: number) {
		if (untrack(() => this.live)) return;
		const video = untrack(() => this.element);
		const duration = untrack(() => this.duration);
		const time = Math.max(0, duration > 0 ? Math.min(seconds, duration) : seconds);
		if (!Number.isFinite(time)) return;
		this.currentTime = time;
		this.ended = false;
		if (!video) return;
		if (video.seeking) this.#pendingSeek = time;
		else video.currentTime = time;
	}

	/** Moves `seconds` on (or back, if negative). */
	skip(seconds: number) {
		this.seek(untrack(() => this.currentTime) + seconds);
	}

	/**
	 * Pauses and shows the next frame (`1`) or the previous one (`-1`). A `repeat` (a key held
	 * down) does nothing while the last frame is still being sought, so a held key steps through
	 * every frame, no faster than the browser can show them, instead of skipping ahead.
	 */
	stepFrame(direction: 1 | -1, repeat = false) {
		const video = untrack(() => this.element);
		if (!video || untrack(() => this.live)) return;
		if (repeat && (video.seeking || this.#pendingSeek !== undefined)) return;
		if (!untrack(() => this.paused)) this.pause();
		// The video's own position: `currentTime` trails it by up to a frame while playing.
		this.seek(this.frames.target(this.#position(video), direction));
	}

	/** Sets the playback speed (1 is normal). */
	setRate(rate: number) {
		if (rate > 0 && Number.isFinite(rate)) this.rate = rate;
	}

	/** Has it start over when it ends, or stop there. One that has ended waits to be played. */
	setLoop(loop: boolean) {
		this.loop = loop;
	}

	/** Mutes or unmutes every video; nothing for a video without sound. */
	toggleMuted() {
		if (untrack(() => this.hasAudio) === false) return;
		playback.setMuted(!untrack(() => this.muted));
	}
}
