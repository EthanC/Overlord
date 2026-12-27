<!--
	The mini player (`mini-player.svelte.ts`): a small player afloat over the dashboard that goes
	on playing one item whatever its post does: a video or a broadcast, an animated image, or a
	video of sound alone (a Space), which is a bar with no picture. Mounted by the page while it
	holds an item, above the sidebar and the widgets and under menus, the viewer and toasts;
	loaded on demand.

	A press that moves drags it anywhere in the window; its four corners resize it, its shape
	kept (a bar only gets wider). Where it is left is kept (`MiniBox`): by the nearest corner of
	the window, so it stays there when the window is resized, and by its longer side, so a tall
	video is no larger than a wide one. A move changes `transform` only.

	A click on the picture plays and pauses it. Its controls show while the pointer is on it,
	the keyboard is in it, after a tap, and while it is paused: play/pause, the time or "Live",
	a seek slider (files only) and mute at its foot, "Open in viewer" (which hands the item
	back where it is) and Close at its top. A bar shows its controls always, with a link to its
	post in place of the viewer's button. Keys, while the focus is in it: Space or K play and
	pause, J and L skip, M mutes, Escape closes it; Alt and an arrow key move it, with Shift
	they resize it.

	An explicit item that is blurred again (it was hidden again in its gallery, or the dashboard's
	blur was turned on meanwhile) pauses under the word "Explicit" until it is clicked.
-->
<script lang="ts">
	import ArrowUpRight from '@lucide/svelte/icons/arrow-up-right';
	import GripVertical from '@lucide/svelte/icons/grip-vertical';
	import Maximize2 from '@lucide/svelte/icons/maximize-2';
	import Pause from '@lucide/svelte/icons/pause';
	import Play from '@lucide/svelte/icons/play';
	import RotateCcw from '@lucide/svelte/icons/rotate-ccw';
	import Volume2 from '@lucide/svelte/icons/volume-2';
	import VolumeX from '@lucide/svelte/icons/volume-x';
	import X from '@lucide/svelte/icons/x';
	import { on } from 'svelte/events';
	import { fade } from 'svelte/transition';

	import { browser } from '$app/env';

	import SimpleTooltip from '#lib/components/SimpleTooltip.svelte';
	import { Button } from '#lib/components/ui/button/index.ts';
	import { Slider } from '#lib/components/ui/slider/index.ts';
	import { Spinner } from '#lib/components/ui/spinner/index.ts';
	import { getDashboard, hasDashboard } from '#lib/dashboard/store.svelte.ts';
	import type { IconComponent } from '#lib/widgets/types.ts';
	import AnimatedImage from './AnimatedImage.svelte';
	import { concealed } from './explicit.svelte.ts';
	import ExplicitLabel from './ExplicitLabel.svelte';
	import { animationBadge, formatTime, isAudio, spokenTime } from './gallery';
	import {
		anchor,
		type Corner,
		grow,
		miniShape,
		move,
		place,
		type Rect,
		resize,
		STEP_PX
	} from './mini-geometry';
	import { miniPlayer } from './mini-player.svelte.ts';
	import { SKIP_SECONDS } from './video.svelte.ts';
	import { mediaViewer } from './viewer.svelte.ts';

	/** Movement, in pixels, after which a press is a drag rather than a click. */
	const DRAG_PX = 5;
	/** How long a tap shows the controls on a touch screen, in milliseconds. */
	const TAP_REVEAL_MS = 3000;
	/** Positions of the seek slider: its value is the fraction played, in thousandths. */
	const SEEK_STEPS = 1000;
	/** The corners it is resized by, with where each sits and the pointer it shows. */
	const HANDLES: readonly { corner: Corner; at: string; cursor: string }[] = [
		{ corner: 'tl', at: '-top-1.5 -left-1.5', cursor: 'cursor-nwse-resize' },
		{ corner: 'tr', at: '-top-1.5 -right-1.5', cursor: 'cursor-nesw-resize' },
		{ corner: 'bl', at: '-bottom-1.5 -left-1.5', cursor: 'cursor-nesw-resize' },
		{ corner: 'br', at: '-right-1.5 -bottom-1.5', cursor: 'cursor-nwse-resize' }
	];
	/** Where each arrow key points. */
	const ARROWS: Record<string, { x: number; y: number }> = {
		ArrowLeft: { x: -1, y: 0 },
		ArrowRight: { x: 1, y: 0 },
		ArrowUp: { x: 0, y: -1 },
		ArrowDown: { x: 0, y: 1 }
	};

	const item = $derived(miniPlayer.item);
	const player = $derived(miniPlayer.player);
	/** Whether it is sound alone: a bar, with no picture. */
	const audio = $derived(!!item && isAudio(item));
	/** "GIF" and the like for an animated image; `undefined` otherwise. */
	const badge = $derived(item?.type === 'image' ? animationBadge(item) : undefined);

	/** The dashboard it floats over, if any: it decides whether explicit media is blurred. */
	const dashboard = hasDashboard() ? getDashboard() : null;
	const blur = $derived(dashboard?.blurExplicit ?? true);
	/** Whether the item is explicit and blurred. */
	const hidden = $derived(!!item && concealed(item, blur, miniPlayer.revealed));

	/** URLs of the images that failed to load. */
	let imageFailed = $state<string | null>(null);
	const failed = $derived(player ? player.failed : !!item && imageFailed === item.url);
	/** An animated image's player, once it has one. */
	const animation = $derived(miniPlayer.animation);
	/** Whether it is at rest: paused, ended, or an animation that is still. */
	const stopped = $derived((player ?? animation)?.paused ?? !miniPlayer.animating);
	const ended = $derived(!!(player ?? animation)?.ended);
	const playLabel = $derived(ended ? 'Replay' : stopped ? 'Play' : 'Pause');
	const PlayIcon = $derived(ended ? RotateCcw : stopped ? Play : Pause);

	// Blurred while it plays, it pauses: nobody watches a blur.
	$effect(() => {
		if (hidden && player && !player.paused) player.pause();
	});

	/** Plays or pauses it; blurred, reveals it instead. */
	function toggle() {
		if (!item) return;
		if (hidden) {
			miniPlayer.revealed.reveal(item.url);
			miniPlayer.animating = true;
			player?.play();
		} else if (player) player.toggle();
		else miniPlayer.toggleAnimation();
	}

	/** Hands the item back to the viewer, which goes on from where it is here (`mediaViewer.show`). */
	function expand() {
		mediaViewer.show(miniPlayer.media, miniPlayer.index, {
			postUrl: miniPlayer.postUrl,
			revealed: miniPlayer.revealed
		});
	}

	let innerWidth = $state(browser ? window.innerWidth : 0);
	let innerHeight = $state(browser ? window.innerHeight : 0);
	const viewport = $derived({ width: innerWidth, height: innerHeight });

	/** The item's own size, once it has loaded: the payload's until then. */
	let loaded = $state.raw<{ url: string; width: number; height: number } | null>(null);
	const natural = $derived(item && loaded?.url === item.url ? loaded : item);
	const shape = $derived(miniShape({ audio, width: natural?.width, height: natural?.height }));

	/** Where a drag or a resize under way has it; otherwise it is where its box puts it. */
	let live = $state.raw<Rect | null>(null);
	const rect = $derived(live ?? place(miniPlayer.box, viewport, shape));

	/** Keeps it at `next`: by the corner nearest to it, at its size if it was resized. */
	function keep(next: Rect, resized: boolean) {
		const box = anchor(next, viewport);
		miniPlayer.setBox(resized ? box : { ...box, size: miniPlayer.box.size });
	}

	let root = $state<HTMLElement | null>(null);
	let hovered = $state(false);

	// Handed an item by the viewer, it takes the keyboard the viewer had: its keys go on working.
	$effect(() => {
		if (!root || !miniPlayer.summoned) return;
		miniPlayer.summoned = false;
		root.focus({ preventScroll: true });
	});
	/** Whether the keyboard is in it. */
	let focused = $state(false);
	let tapped = $state(false);
	let tapTimer: ReturnType<typeof setTimeout> | undefined;
	let dragging = $state(false);
	/** Whether the controls over a picture show. A bar's always do. */
	const active = $derived(hovered || focused || tapped || dragging || stopped);

	$effect(() => () => clearTimeout(tapTimer));

	function onfocusout(event: FocusEvent) {
		const next = event.relatedTarget;
		if (next instanceof Node) focused &&= !!root?.contains(next);
		// Focus that goes nowhere may be back at once: a control first focused is rendered anew
		// by its tooltip, which focuses it again. So look once that has had its turn.
		else setTimeout(() => (focused &&= !!root?.contains(document.activeElement)));
	}

	/** A press on it: a click on the picture, a drag that moves it or, by a corner, resizes it. */
	function interact(element: HTMLElement) {
		let press: {
			id: number;
			x: number;
			y: number;
			from: Rect;
			handle: Corner | undefined;
			moved: boolean;
		} | null = null;

		/** Ends the press, keeping it where it was moved to unless the press was called off. */
		const end = (kept = true) => {
			if (kept && press?.moved && live) keep(live, !!press.handle);
			press = null;
			live = null;
			dragging = false;
		};

		const offs = [
			on(element, 'pointerdown', (event) => {
				if (!event.isPrimary || event.button !== 0) return;
				const target = event.target instanceof Element ? event.target : null;
				const handle = target?.closest<HTMLElement>('[data-handle]')?.dataset.handle as
					| Corner
					| undefined;
				// A control takes its own presses.
				if (!handle && target?.closest('button, a, [data-slot="slider"]')) return;
				event.preventDefault();
				element.setPointerCapture(event.pointerId);
				// The keys are its own from here on. A pointer shows no focus ring.
				element.focus({ preventScroll: true });
				focused = false;
				if (event.pointerType !== 'mouse') {
					tapped = true;
					clearTimeout(tapTimer);
					tapTimer = setTimeout(() => (tapped = false), TAP_REVEAL_MS);
				}
				press = {
					id: event.pointerId,
					x: event.clientX,
					y: event.clientY,
					from: rect,
					handle,
					moved: false
				};
			}),
			on(element, 'pointermove', (event) => {
				if (!press || press.id !== event.pointerId) return;
				const dx = event.clientX - press.x;
				const dy = event.clientY - press.y;
				if (!press.moved && Math.hypot(dx, dy) < DRAG_PX) return;
				press.moved = true;
				dragging = true;
				const next = press.handle
					? resize(press.from, press.handle, dx, dy, viewport, shape)
					: move(press.from, dx, dy, viewport);
				// Only what changed is written.
				const now = live ?? press.from;
				if (next.x !== now.x || next.y !== now.y || next.width !== now.width) live = next;
			}),
			on(element, 'pointerup', (event) => {
				if (!press || press.id !== event.pointerId) return;
				const clicked = !press.moved && !press.handle;
				end();
				// A click on a picture plays and pauses it; a bar has its button for that.
				if (clicked && !audio && !failed) toggle();
			}),
			on(element, 'pointercancel', () => end(false)),
			on(element, 'lostpointercapture', () => end()),
			// Escape calls a drag off, before it would close the player.
			on(
				element,
				'keydown',
				(event) => {
					if (event.key !== 'Escape' || !press?.moved) return;
					event.preventDefault();
					event.stopPropagation();
					end(false);
				},
				{ capture: true }
			)
		];
		return () => offs.forEach((off) => off());
	}

	/** Whether `target` handles Space itself (a button, a link, a slider). */
	const handlesSpace = (target: EventTarget | null) =>
		target instanceof Element && !!target.closest('button, a, [role="slider"]');

	/** Alt and an arrow key move it; with Shift they resize it. Before a slider takes the arrow. */
	function onkeydowncapture(event: KeyboardEvent) {
		const arrow = ARROWS[event.key];
		if (!arrow || !event.altKey || event.ctrlKey || event.metaKey) return;
		event.preventDefault();
		event.stopPropagation();
		focused = true;
		if (event.shiftKey) {
			// Right and up make it larger, left and down smaller; its corner of the window stays.
			const delta = (arrow.x - arrow.y) * STEP_PX;
			keep(grow(rect, delta, miniPlayer.box.corner, viewport, shape), true);
		} else {
			keep(move(rect, arrow.x * STEP_PX, arrow.y * STEP_PX, viewport), false);
		}
	}

	function onkeydown(event: KeyboardEvent) {
		// The keyboard is in it: its controls show.
		focused = true;
		if (event.defaultPrevented || event.altKey || event.ctrlKey || event.metaKey) return;
		const video = hidden ? null : player;
		const keys: Record<string, (() => void) | undefined> = {
			escape: () => miniPlayer.close(),
			k: failed ? undefined : toggle,
			' ': failed || handlesSpace(event.target) ? undefined : toggle,
			j: video ? () => video.skip(-SKIP_SECONDS) : undefined,
			l: video ? () => video.skip(SKIP_SECONDS) : undefined,
			m: video && !audio ? () => video.toggleMuted() : undefined
		};
		const action = keys[event.key.toLowerCase()];
		if (!action) return;
		event.preventDefault();
		action();
	}

	/** Arrow keys on the seek slider skip a few seconds rather than a thousandth. */
	function skipKeys(event: KeyboardEvent) {
		if (event.altKey || event.ctrlKey || event.metaKey) return;
		const direction = { ArrowLeft: -1, ArrowDown: -1, ArrowRight: 1, ArrowUp: 1 }[event.key];
		if (!direction) return;
		event.preventDefault();
		event.stopPropagation();
		player?.skip(direction * SKIP_SECONDS);
	}

	/** What a failed item says where it would show. */
	const failure = $derived(
		audio
			? 'The audio could not be played.'
			: player
				? 'The video could not be played.'
				: 'The image could not be loaded.'
	);
</script>

<svelte:window bind:innerWidth bind:innerHeight />

{#snippet button(label: string, onclick: () => void, Icon: IconComponent)}
	<SimpleTooltip content={label} {onclick}>
		{#snippet child({ props })}
			<Button {...props} variant="ghost" size="icon-sm" class="shrink-0" aria-label={label}>
				<Icon aria-hidden="true" />
			</Button>
		{/snippet}
	</SimpleTooltip>
{/snippet}

{#snippet seek()}
	{#if player && !player.live && player.duration > 0}
		<Slider
			type="single"
			min={0}
			max={SEEK_STEPS}
			step={1}
			aria-label="Seek"
			aria-valuetext="{spokenTime(player.currentTime)} of {spokenTime(player.duration)}"
			class="min-w-8 flex-1 cursor-pointer"
			bind:value={
				() => Math.round(player.progress * SEEK_STEPS),
				(value) => player.seek((value / SEEK_STEPS) * player.duration)
			}
			onkeydowncapture={skipKeys}
		/>
	{/if}
{/snippet}

{#snippet time(className: string)}
	{#if player?.live}
		<span class={['shrink-0 type-figure', className]}>Live</span>
	{:else if player && player.duration > 0}
		<span class={['shrink-0 type-figure', className]} aria-hidden="true">
			{formatTime(player.currentTime)} / {formatTime(player.duration)}
		</span>
	{/if}
{/snippet}

{#if item}
	<!-- A region the keyboard can stop at: its keys work wherever the focus is in it, and with
	     its controls out of sight (a picture playing) it has no other stop. -->
	<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
	<div
		bind:this={root}
		role="region"
		aria-label="Mini player"
		tabindex="0"
		class={[
			'group/mini fixed top-0 left-0 z-40 touch-none outline-none select-none',
			dragging ? 'cursor-grabbing' : 'cursor-grab'
		]}
		style:width="{rect.width}px"
		style:height="{rect.height}px"
		style:transform="translate3d({rect.x}px, {rect.y}px, 0)"
		onpointerenter={(event) => event.pointerType === 'mouse' && (hovered = true)}
		onpointerleave={(event) => event.pointerType === 'mouse' && (hovered = false)}
		onfocusin={(event) =>
			(focused = event.target instanceof Element && event.target.matches(':focus-visible'))
		}
		{onfocusout}
		{onkeydowncapture}
		{onkeydown}
		{@attach interact}
	>
		<div
			class={[
				'relative size-full overflow-hidden rounded-lg border border-border bg-popover text-popover-foreground group-focus-visible/mini:ring-2 group-focus-visible/mini:ring-ring',
				// A size container answers the width queries below too.
				hidden ? 'explicit-box' : '@container'
			]}
		>
			{#if player}
				{#key player}
					<!-- Feeds carry no captions; the description names the video. -->
					<!-- svelte-ignore a11y_media_has_caption -->
					<video
						src={item.url}
						poster={item.type === 'video' ? item.poster : undefined}
						preload="auto"
						loop={player.loop}
						playsinline
						disablepictureinpicture
						aria-label={item.alt ?? (audio ? 'Audio' : 'Video')}
						class={
							audio || failed
								? 'hidden'
								: ['size-full object-contain', hidden && 'scale-140 explicit-veil']
						}
						onloadedmetadata={(event) => {
							const { videoWidth: width, videoHeight: height } = event.currentTarget;
							if (width > 0 && height > 0) loaded = { url: item.url, width, height };
						}}
						{@attach player.attach}
					></video>
				{/key}
			{:else if !failed}
				<AnimatedImage
					src={item.url}
					playing={miniPlayer.animating && !hidden}
					animated
					alt={item.alt ?? ''}
					decoding="async"
					referrerpolicy="no-referrer"
					draggable="false"
					class={['size-full object-contain', hidden && 'scale-140 explicit-veil']}
					onload={(event) => {
						const { naturalWidth: width, naturalHeight: height } =
							event.currentTarget as HTMLImageElement;
						if (width > 0 && height > 0) loaded = { url: item.url, width, height };
					}}
					onerror={() => (imageFailed = item.url)}
					onplayer={(player) => miniPlayer.adopt(player)}
				/>
			{/if}

			{#if audio}
				<!-- Sound alone: the bar is its controls. -->
				<div class="flex size-full items-center gap-1.5 pe-1.5">
					<!-- Where to hold it: the rest of the bar is controls. -->
					<span
						class="flex h-full w-5 shrink-0 items-center justify-end text-dim-foreground"
						aria-hidden="true"
					>
						<GripVertical class="size-4" />
					</span>
					{#if failed}
						<p class="min-w-0 flex-1 truncate px-1 type-report" role="status">{failure}</p>
					{:else}
						{#if player?.waiting && !player.paused}
							<span class="flex size-7 shrink-0 items-center justify-center">
								<Spinner class="size-4" />
							</span>
						{:else}
							{@render button(playLabel, toggle, PlayIcon)}
						{/if}
						{@render time('text-foreground')}
						<span class="flex min-w-0 flex-1 items-center">
							<span class="hidden min-w-0 flex-1 @[18rem]:flex">{@render seek()}</span>
						</span>
					{/if}
					{#if miniPlayer.postUrl}
						<SimpleTooltip content="Open post">
							{#snippet child({ props })}
								<Button
									{...props}
									variant="ghost"
									size="icon-sm"
									class="shrink-0"
									href={miniPlayer.postUrl}
									target="_blank"
									rel="noopener noreferrer"
									aria-label="Open post"
								>
									<ArrowUpRight aria-hidden="true" />
								</Button>
							{/snippet}
						</SimpleTooltip>
					{/if}
					{@render button('Close', () => miniPlayer.close(), X)}
				</div>
			{:else}
				{#if failed}
					<p
						class="absolute inset-0 flex items-center justify-center px-3 text-center type-report"
						role="status"
					>
						{failure}
					</p>
				{:else if hidden}
					<ExplicitLabel />
				{:else if player?.waiting && !player.paused}
					<Spinner
						class="pointer-events-none absolute inset-0 m-auto size-6 text-popover-foreground"
					/>
				{/if}

				{#if active || failed}
					<!-- Afloat over the picture, like a video tile's: no blur, so one layer. -->
					<div
						class="absolute top-1 right-1 z-10 flex rounded-md bg-popover/85 p-0.5 ring-1 ring-foreground/10"
						transition:fade={{ duration: 120 }}
					>
						{#if !failed}
							{@render button('Open in viewer', expand, Maximize2)}
						{/if}
						{@render button('Close', () => miniPlayer.close(), X)}
					</div>
				{/if}
				{#if active && !failed && !hidden}
					<div
						class={[
							'absolute bottom-1 left-1 z-10 flex min-w-0 items-center gap-1.5 rounded-md bg-popover/85 p-0.5 ring-1 ring-foreground/10',
							player ? 'right-1' : 'pe-1.5'
						]}
						transition:fade={{ duration: 120 }}
					>
						{@render button(playLabel, toggle, PlayIcon)}
						{#if player}
							{@render time('hidden text-muted-foreground @[18rem]:inline')}
							<span class="flex min-w-0 flex-1 items-center">{@render seek()}</span>
							{#if player.hasAudio !== false}
								{@render button(
									player.muted ? 'Unmute' : 'Mute',
									() => player.toggleMuted(),
									player.muted ? VolumeX : Volume2
								)}
							{/if}
						{:else if badge}
							<span class="type-label text-muted-foreground">{badge}</span>
						{/if}
					</div>
				{:else if player && !player.paused && !player.live}
					<!-- Progress while it plays, its controls out of sight: transform only. -->
					<span
						class="pointer-events-none absolute inset-x-0 bottom-0 h-0.5 bg-foreground/20"
						aria-hidden="true"
					>
						<span
							class="block h-full origin-left bg-primary"
							style:transform="scaleX({player.progress})"
						></span>
					</span>
				{/if}
			{/if}
		</div>

		<!-- The corners resize it: outside its frame's clip, under its controls. -->
		{#each HANDLES as handle (handle.corner)}
			<span
				class={[
					'absolute size-4 touch-none pointer-coarse:size-6',
					handle.at,
					audio ? 'cursor-ew-resize' : handle.cursor
				]}
				data-handle={handle.corner}
				aria-hidden="true"
			></span>
		{/each}
	</div>
{/if}
