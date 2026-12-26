// State of the mini player: a small player that floats over the dashboard and plays one video,
// broadcast, Space or animated image, whatever its post does meanwhile. The media viewer hands
// it what it shows ("Pop out"), and a video of sound alone (a Space) always plays in it. The
// page mounts the one `MiniPlayer` while it is open, so it outlives the feed row its item came
// from (rows far from the viewport unmount, and a feed trims its oldest).
//
// It owns the video's `VideoPlayer`: whoever shows the same item elsewhere (a Space's row) reads
// that, and the viewer takes the position from it when it takes the item back (`take`). An
// animated image's `AnimationPlayer` is its picture's (`AnimatedImage`), which hands it over
// once it has one (`adopt`).

import { browser } from '$app/env';

import type { FeedMedia } from '#lib/api/types.ts';
import type { AnimationPlayer } from './animation.svelte.ts';
import { RevealedMedia } from './explicit.svelte.ts';
import { animationBadge } from './gallery';
import { DEFAULT_BOX, type MiniBox, readBox } from './mini-geometry';
import { VideoPlayer } from './video.svelte.ts';

const STORAGE_KEY = 'overlord:mini-player';

/** Whether the mini player plays `item`: a video (a broadcast, sound alone) or an animated image. */
export const canPopOut = (item: FeedMedia): boolean =>
	item.type === 'video' || animationBadge(item) !== undefined;

/** Where an item goes on when it changes hands between the viewer and the mini player. */
export interface Handover {
	/** A video's position, in seconds. */
	time: number;
	/** An animated image's frame (its index, from 0). */
	frame: number;
	/** Whether it was paused. */
	paused: boolean;
	/** The playback speed; 1 is normal. */
	rate: number;
	/** Whether it was told to loop, or not to; `undefined` for one that does as it does by itself. */
	loop?: boolean;
}

interface ShowOptions extends Partial<Handover> {
	/** Link to the post the gallery belongs to, already checked (`httpUrl`). */
	postUrl?: string;
	/** What has been revealed of the gallery's explicit media where it is shown. */
	revealed?: RevealedMedia;
	/** Whether it takes the keyboard focus: the viewer, which had it, hands the item over. */
	focus?: boolean;
}

class MiniPlayerState {
	/** The gallery the item is of: the viewer opens it whole again. */
	media = $state.raw<FeedMedia[]>([]);
	/** Index of the item played. */
	index = $state(0);
	open = $state(false);
	/** Link to the post the gallery belongs to. */
	postUrl = $state<string | undefined>();
	/** The explicit media revealed where the gallery is shown; what is revealed here is revealed there. */
	revealed = $state.raw(new RevealedMedia());
	/** The player of the video played: a new one for every item shown. None for an image. */
	player = $state.raw<VideoPlayer | null>(null);
	/** Whether the animated image played plays. */
	animating = $state(true);
	/** Its player, once it has one: none where nothing can decode it, or for a video. */
	animation = $state.raw<AnimationPlayer | null>(null);
	/** The frame and speed the animated image goes on at, for its player to take. */
	#start = { frame: 0, rate: 1 };
	/** Whether the item was told to loop, or not to, where it came from. */
	#loop: boolean | undefined;
	/** Whether it is to take the keyboard focus, which it does once (`ShowOptions.focus`). */
	summoned = $state(false);
	/** Where the player sits and how large it is, kept in `localStorage`. */
	box = $state.raw<MiniBox>(DEFAULT_BOX);

	constructor() {
		// A page rendered on the server shows no mini player; the browser reads where it was.
		if (!browser) return;
		try {
			const saved = readBox(JSON.parse(globalThis.localStorage?.getItem(STORAGE_KEY) ?? 'null'));
			if (saved) this.box = saved;
		} catch {
			// No storage, or nothing valid saved: keep the default.
		}
	}

	/** The item played, while open. */
	get item(): FeedMedia | undefined {
		return this.open ? this.media[this.index] : undefined;
	}

	/**
	 * Plays item `index` of `media`, in place of what it played. A video goes on from `time`, an
	 * animated image from `frame`, at `rate`, and it plays unless it was `paused`, over and over
	 * or not if it was told so (`loop`). Does nothing for a still image.
	 */
	show(
		media: FeedMedia[],
		index = 0,
		{
			time = 0,
			frame = 0,
			paused = false,
			rate = 1,
			loop,
			postUrl,
			revealed,
			focus = false
		}: ShowOptions = {}
	) {
		const at = Math.max(0, Math.min(index, media.length - 1));
		const item = media[at];
		if (!item || !canPopOut(item)) return;
		this.player?.pause();
		this.media = media;
		this.index = at;
		this.postUrl = postUrl;
		this.revealed = revealed ?? new RevealedMedia();
		this.player =
			item.type === 'video'
				? new VideoPlayer({
						duration: item.duration,
						live: item.live,
						stream: item.stream,
						audio: item.audio,
						loop: item.loop,
						floating: true,
						autoplay: !paused,
						startTime: time,
						rate
					})
				: null;
		if (loop !== undefined) this.player?.setLoop(loop);
		this.#loop = loop;
		this.animating = !paused;
		this.animation = null;
		this.#start = { frame, rate };
		this.summoned = focus;
		this.open = true;
	}

	/** Takes the animated image's player from its picture, or lets go of it, and has it go on from where the image was. */
	adopt(animation: AnimationPlayer | null | undefined) {
		this.animation = animation ?? null;
		if (!animation) return;
		animation.setRate(this.#start.rate);
		if (this.#loop !== undefined) animation.setLoop(this.#loop);
		animation.seek(this.#start.frame);
	}

	/** Plays the animated image, or pauses it; once it has ended, plays it from the start. */
	toggleAnimation() {
		this.animating = this.animation ? this.animation.paused : !this.animating;
		if (this.animating) this.animation?.play();
		else this.animation?.pause();
	}

	close() {
		this.player?.pause();
		this.open = false;
		this.player = null;
		this.animation = null;
		this.media = [];
		this.index = 0;
	}

	/**
	 * Whether it plays `item` of the post at `postUrl`. By the post too: one file may be in many
	 * posts (the demo's clips), and as sound alone in one and a video in another.
	 */
	holds(item: { url: string; audio?: boolean }, postUrl?: string): boolean {
		const held = this.item;
		return (
			!!held &&
			held.url === item.url &&
			(held.type === 'video' && !!held.audio) === !!item.audio &&
			this.postUrl === postUrl
		);
	}

	/** Closes it and says where its item was, for whoever shows the item next (the viewer). */
	take(): Handover {
		const { player, animation } = this;
		const handover = player
			? { time: player.resumeTime, frame: 0, paused: player.paused, rate: player.rate }
			: {
					time: 0,
					frame: animation?.frameIndex ?? this.#start.frame,
					paused: !this.animating || !!animation?.ended,
					rate: animation?.rate ?? this.#start.rate
				};
		this.close();
		return { ...handover, loop: this.#loop };
	}

	/** Moves or resizes it, for this visit and the next. */
	setBox(box: MiniBox) {
		this.box = box;
		try {
			globalThis.localStorage?.setItem(STORAGE_KEY, JSON.stringify(box));
		} catch {
			// Storage full or blocked: it stays there for this page only.
		}
	}
}

export const miniPlayer = new MiniPlayerState();

/** Loads the mini player's component; it is only needed once something is popped out. */
export const loadMiniPlayer = () => import('./MiniPlayer.svelte');
