// Video playback shared by the gallery's inline players (`GalleryVideo.svelte`) and the media
// viewer (`ViewerVideo.svelte`): one `VideoPlayer` per `<video>`, attached with
// `{@attach player.attach}`, and the sound settings every player shares (`playback`). One video
// plays at a time: starting one pauses the other.

import { browser } from '$app/env';
import { untrack } from 'svelte';
import { on } from 'svelte/events';

const STORAGE_KEY = 'overlord:video';

/** Seconds the skip keys (and buttons) move. */
export const SKIP_SECONDS = 5;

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

/** The video playing, if any. */
let playing: HTMLVideoElement | null = null;

/** Lets `video` play alone: pauses whichever other video plays. */
function claim(video: HTMLVideoElement) {
	if (playing && playing !== video && !playing.paused) playing.pause();
	playing = video;
}

/** Pauses whichever video plays, e.g. before the viewer takes over. */
export function pauseAll() {
	if (playing && !playing.paused) playing.pause();
}

export interface VideoPlayerOptions {
	/** Length from the payload, in seconds, until the video says. */
	duration?: number;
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
	/** Playback speed; 1 is normal. */
	rate = $state(1);
	/** Whether the video has sound: `undefined` until known. Without, it shows no volume controls. */
	hasAudio = $state<boolean | undefined>(undefined);

	#autoplay: boolean;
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
		autoplay = false,
		startTime = 0,
		rate = 1,
		trackFrames = false
	}: VideoPlayerOptions = {}) {
		this.duration = Number.isFinite(duration) && duration > 0 ? duration : 0;
		this.rate = rate > 0 && Number.isFinite(rate) ? rate : 1;
		this.#autoplay = autoplay;
		this.#trackFrames = trackFrames;
		this.#startTime = Math.max(0, startTime);
		this.currentTime = this.#startTime;
	}

	get muted() {
		return playback.muted || playback.volume === 0;
	}

	/** Fraction played, 0 to 1. */
	get progress() {
		return this.duration > 0 ? Math.min(1, this.currentTime / this.duration) : 0;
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
			this.hasAudio = audioByUrl.get(video.src);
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
					claim(video);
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
					this.#stopFollowing();
					this.currentTime = this.#position(video);
					sync();
				}),
				on(video, 'ended', () => {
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
				video.muted = playback.muted;
				video.volume = playback.volume;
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
				this.element = null;
			};
		});

	play() {
		const video = untrack(() => this.element);
		if (!video) return;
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

	/** Moves to `seconds`, kept within the video. */
	seek(seconds: number) {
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
		if (!video || (repeat && (video.seeking || this.#pendingSeek !== undefined))) return;
		if (!untrack(() => this.paused)) this.pause();
		// The video's own position: `currentTime` trails it by up to a frame while playing.
		this.seek(this.frames.target(this.#position(video), direction));
	}

	/** Sets the playback speed (1 is normal). */
	setRate(rate: number) {
		if (rate > 0 && Number.isFinite(rate)) this.rate = rate;
	}

	/** Mutes or unmutes every video; nothing for a video without sound. */
	toggleMuted() {
		if (untrack(() => this.hasAudio) === false) return;
		playback.setMuted(!untrack(() => this.muted));
	}
}
