<!--
	A count of a post's metrics whose source gave it an animation (`FeedAnimation`: the one X
	gives the likes of a campaign's posts), played once over the count's icon, which gives way to
	it (`children` is told). It plays when the post is first seen in its widget (its count in
	view), when the count changes while it is in view, both only while the dashboard animates new
	items, and when the pointer comes to the count, whatever the dashboard says. A
	trigger while it plays changes nothing. A post that goes out of view stops it. Under reduced
	motion and past its end (`until`) it never plays.

	It takes no room and no pointer events. When it ends it fades into the icon as it was: nobody
	liked anything. An animation that cannot be loaded leaves the icon alone.
-->
<script lang="ts">
	import { untrack, type Snippet } from 'svelte';
	import type { Attachment } from 'svelte/attachments';
	import { prefersReducedMotion } from 'svelte/motion';

	import { getDashboard, hasDashboard } from '#lib/dashboard/store.svelte.ts';
	import type { Release, ShownAnimation } from './metric-animation';
	import {
		loadAnimation,
		slots,
		watchInView,
		watchPointer,
		type LoadedAnimation
	} from './metric-animation-player';
	import { useRowView } from './row-view';

	interface Props {
		animation: ShownAnimation;
		/** The count: a change of it plays the animation. */
		value: number;
		/** The metric; `playing` is whether the animation shows in its icon's place. */
		children: Snippet<[playing: boolean]>;
	}

	let { animation, value, children }: Props = $props();

	/** How long the animation's last frame takes to give way to the icon: `motion-fast`. */
	const FADE_MS = 150;

	const dashboard = hasDashboard() ? getDashboard() : null;
	const row = useRowView();

	/** What is being played; none at rest, when nothing of it is in the page. */
	let loaded = $state.raw<LoadedAnimation | null>(null);
	/** Whether it shows: from its first frame until it fades. */
	let playing = $state(false);

	let busy = false;
	let inView = false;
	/** Gives back the place the animation plays in, if it took one. */
	let release: Release | undefined;
	let stopWaiting: (() => void) | undefined;
	/** Counts plays and stops, so what loads for a play that was stopped is not shown. */
	let turns = 0;

	const canPlay = () =>
		!prefersReducedMotion.current &&
		(animation.until === undefined || Date.now() < animation.until);
	/** Whether it may play without the pointer. */
	const canPlayAlone = () => !!dashboard?.animateArrivals && canPlay();

	async function play(place?: Release) {
		if (busy) {
			place?.();
			return;
		}
		busy = true;
		release = place;
		const turn = ++turns;
		const ready = await loadAnimation(animation.url).catch(() => null);
		// Stopped while it loaded: the post went out of view.
		if (turn !== turns) return;
		if (ready) loaded = ready;
		else stop();
	}

	function stop() {
		turns++;
		loaded = null;
		playing = false;
		busy = false;
		release?.();
		release = undefined;
	}

	/** The post came into view, or went out of it. */
	function show(visible: boolean) {
		inView = visible;
		stopWaiting?.();
		stopWaiting = undefined;
		// Nothing is drawn for a post nobody sees.
		if (!visible) stop();
		if (!visible || row.seen) return;
		// A post seen while nothing may play has appeared all the same.
		if (!canPlayAlone()) {
			row.seen = true;
			return;
		}
		// Seen once it shows (`perform`): one gone while it waited or loaded has yet to appear.
		stopWaiting = slots.whenFree((place) => void play(place));
	}

	let last = untrack(() => value);
	$effect(() => {
		if (value === last) return;
		last = value;
		untrack(() => {
			if (busy || !inView || document.hidden || !canPlayAlone()) return;
			const place = slots.take();
			if (place) void play(place);
		});
	});

	/** On the metric: whether it is in view, and the pointer coming to it. */
	function watch(element: HTMLElement) {
		const leavePointer = watchPointer(element, () => {
			if (canPlay()) void play();
		});
		const unwatch = watchInView(element, show);
		return () => {
			leavePointer();
			unwatch();
			stopWaiting?.();
			stop();
		};
	}

	/** Plays `player`'s `file` in the element, once. */
	function perform({ player, file }: LoadedAnimation): Attachment<HTMLElement> {
		return (element) => {
			let fade: Animation | undefined;
			const performance = player.loadAnimation({
				container: element,
				renderer: 'canvas',
				loop: false,
				autoplay: false,
				// The player writes in what it is given.
				animationData: structuredClone(file)
			});
			performance.addEventListener('DOMLoaded', () => {
				row.seen = true;
				playing = true;
				performance.play();
			});
			performance.addEventListener('complete', () => {
				playing = false;
				fade = element.animate([{ opacity: 1 }, { opacity: 0 }], {
					duration: FADE_MS,
					fill: 'forwards'
				});
				fade.onfinish = stop;
			});
			performance.addEventListener('data_failed', stop);
			performance.addEventListener('error', stop);
			return () => {
				fade?.cancel();
				performance.destroy();
			};
		};
	}
</script>

<!-- The animation is under the count, which it may reach. X draws it at 224.5% of the icon,
     whose size (`size-3.5`) and middle these are. -->
<span class="relative inline-flex" {@attach watch}>
	{#if loaded}
		<span
			class="pointer-events-none absolute -start-[calc(0.875rem*0.6225)] top-1/2 size-[calc(0.875rem*2.245)] -translate-y-1/2"
			aria-hidden="true"
			{@attach perform(loaded)}
		></span>
	{/if}
	{@render children(playing)}
</span>
