// What `MetricAnimation.svelte` plays with: the Lottie player and the animations' files, each
// loaded when a post in view first needs it; what is in view; and the pointer coming to it.

import type { LottiePlayer } from 'lottie-web';

import {
	isPlayable,
	MAX_FILE_LENGTH,
	MAX_PLAYING,
	PlaySlots,
	type LottieFile
} from './metric-animation';

/** A file, and the player to play it with. */
export interface LoadedAnimation {
	player: LottiePlayer;
	file: LottieFile;
}

/** The places for animations that play by themselves, shared by the page's feeds. */
export const slots = new PlaySlots(MAX_PLAYING);

let player: Promise<LottiePlayer> | undefined;
/** The files asked for, by address. One that could not be had is not asked for again. */
const files = new Map<string, Promise<LottieFile>>();

/**
 * Loads the player, once: lottie-web's light build, which has no part that runs expressions
 * (scripts in a file), and the one that draws on a canvas. Its SVG had the browser go over all
 * that is painted on the page again for every frame. A load that failed is tried again by the
 * next animation.
 */
function loadPlayer(): Promise<LottiePlayer> {
	player ??= import('lottie-web/build/player/lottie_light_canvas').then(
		(module) => module.default,
		(error: unknown) => {
			player = undefined;
			throw error;
		}
	);
	return player;
}

async function readFile(url: string): Promise<LottieFile> {
	const response = await fetch(url, { credentials: 'omit' });
	if (!response.ok) throw new Error(`The animation answered ${response.status}`);
	const text = await response.text();
	if (text.length > MAX_FILE_LENGTH) throw new Error('The animation is too large');
	const file: unknown = JSON.parse(text);
	if (!isPlayable(file)) throw new Error('The animation cannot be played');
	return file;
}

/** Loads the animation at `url` and what plays it; fails when either cannot be had. */
export async function loadAnimation(url: string): Promise<LoadedAnimation> {
	let file = files.get(url);
	if (!file) {
		file = readFile(url);
		files.set(url, file);
	}
	// The file first: one that cannot be played needs no player.
	return { file: await file, player: await loadPlayer() };
}

/** Share of a metric that must show for it to be in view; short of 1, which rounding can miss. */
const IN_VIEW = 0.9;
const listeners = new WeakMap<Element, (inView: boolean) => void>();
let observer: IntersectionObserver | undefined;

/**
 * Tells `listener` when `element` comes into view and goes out of it, in its feed and in the
 * window alike; a page in the background tells nothing until it shows. Returns how to stop.
 */
export function watchInView(element: Element, listener: (inView: boolean) => void): () => void {
	observer ??= new IntersectionObserver(
		(entries) => {
			for (const entry of entries) {
				listeners.get(entry.target)?.(entry.intersectionRatio >= IN_VIEW);
			}
		},
		{ threshold: IN_VIEW }
	);
	listeners.set(element, listener);
	observer.observe(element);
	return () => {
		listeners.delete(element);
		observer?.unobserve(element);
	};
}

/** Where the pointer last moved to; none before it has. */
let pointer: { x: number; y: number } | undefined;

/**
 * Tells `listener` when the pointer comes to `element` by its own move: not when the element
 * slides in under a still one, which counts once the pointer moves on it. A touch never does.
 * Returns how to stop.
 */
export function watchPointer(element: Element, listener: () => void): () => void {
	// Kept from the first element on: one listener for the page.
	document.addEventListener('pointermove', track, { capture: true, passive: true });
	const listening = new AbortController();
	const { signal } = listening;
	/** Whether the pointer is on the element and has not been told of. */
	let came = false;
	const tell = (event: PointerEvent) => {
		came = false;
		if (event.pointerType !== 'touch') listener();
	};
	const enter = (event: PointerEvent) => {
		came = true;
		// Told before the move that brought it. That move may never come here: `SimpleTooltip`
		// renders its trigger anew as the pointer enters it.
		if (pointer && (event.clientX !== pointer.x || event.clientY !== pointer.y)) tell(event);
	};
	const move = (event: PointerEvent) => {
		if (came && moved(event)) tell(event);
	};
	element.addEventListener('pointerenter', enter as EventListener, { signal });
	element.addEventListener('pointermove', move as EventListener, { signal });
	element.addEventListener('pointerleave', () => (came = false), { signal });
	return () => listening.abort();
}

/** Whether the pointer went anywhere: `SimpleTooltip` sends a move that does not. */
const moved = (event: PointerEvent) => !!event.movementX || !!event.movementY;

function track(event: PointerEvent) {
	if (moved(event)) pointer = { x: event.clientX, y: event.clientY };
}
