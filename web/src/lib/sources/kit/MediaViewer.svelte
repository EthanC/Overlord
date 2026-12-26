<!--
	The media viewer (lightbox) for `mediaViewer`'s gallery, over the whole screen: the picture or
	video as large as the screen allows (pictures: click or wheel to zoom, drag to pan,
	`ZoomableImage`; videos: click to play and pause, `ViewerVideo`; animated images play, paused
	under reduced motion), previous and next at the screen's sides, and a floating panel at the
	bottom centre with a video's or an animated image's playback controls (`VideoControls`,
	`AnimationControls`; play/pause alone where nothing can decode the animation), the item's
	description and the gallery's thumbnails, and Download, Copy link (to the post the
	gallery belongs to, when it has one) and Close at the top right, plus, for a video or an
	animated image, Save frame (the frame shown, as a PNG) and Pop out (or P), which hands it over
	to the mini player (`mini-player.svelte.ts`) where it is and closes the viewer.
	Arrow keys, Home/End and swipes change the item; Escape or a click beside it closes the viewer.
	For a video or an animated image, Space or K plays and pauses, comma and full stop step a frame
	back and on, and < and > change the speed (`SpeedMenu`, kept from one item to the next); each
	loops as it does by itself until told otherwise (`LoopButton`, kept for the item); for a
	video, J and L skip back and on, M mutes (unless it has no sound) and F toggles full screen,
	and while it plays the controls fade out until the pointer moves. The panel shows only while the mouse is
	on the item or on the panel itself (`viewer-hover.ts`): on the space beside the item, on a
	button there or out of the window, it fades out, so the picture shows whole. Mounted by the
	page while open; loaded on demand.

	An explicit item not revealed where its gallery is (`explicit.svelte.ts`: there or here) is
	blurred under the word "Explicit", as is its thumbnail: a click on it, the button over it,
	Space, K or Enter reveal it, and a video starts then. Until then it has no playback controls.
-->
<script lang="ts">
	import ChevronLeft from '@lucide/svelte/icons/chevron-left';
	import Check from '@lucide/svelte/icons/check';
	import Camera from '@lucide/svelte/icons/camera';
	import ChevronRight from '@lucide/svelte/icons/chevron-right';
	import Download from '@lucide/svelte/icons/download';
	import Pause from '@lucide/svelte/icons/pause';
	import ImageOff from '@lucide/svelte/icons/image-off';
	import Link from '@lucide/svelte/icons/link';
	import Maximize from '@lucide/svelte/icons/maximize';
	import Minimize from '@lucide/svelte/icons/minimize';
	import PictureInPicture2 from '@lucide/svelte/icons/picture-in-picture-2';
	import Play from '@lucide/svelte/icons/play';
	import X from '@lucide/svelte/icons/x';
	import { untrack } from 'svelte';
	import { on } from 'svelte/events';

	import SimpleTooltip from '#lib/components/SimpleTooltip.svelte';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Dialog from '#lib/components/ui/dialog/index.ts';
	import EmojiText from '#lib/emoji/EmojiText.svelte';
	import { toasts } from '#lib/toasts.ts';
	import { cn } from '#lib/utils.ts';
	import { getDashboard, hasDashboard } from '#lib/dashboard/store.svelte.ts';
	import type { IconComponent } from '#lib/widgets/types.ts';
	import AnimatedImage from './AnimatedImage.svelte';
	import { AnimationPlayback, type AnimationPlayer } from './animation.svelte.ts';
	import AnimationControls from './AnimationControls.svelte';
	import { copyText } from './clipboard';
	import { downloadMedia, imageFrameName, saveBlob, saveFrame } from './download';
	import { concealed } from './explicit.svelte.ts';
	import { animationBadge, isAudio, tileLabel } from './gallery';
	import LoopButton from './LoopButton.svelte';
	import { miniPlayer } from './mini-player.svelte.ts';
	import SpeedMenu from './SpeedMenu.svelte';
	import { pauseAll, SKIP_SECONDS, stepRate, type VideoPlayer } from './video.svelte.ts';
	import VideoControls from './VideoControls.svelte';
	import ViewerVideo from './ViewerVideo.svelte';
	import { mediaViewer } from './viewer.svelte.ts';
	import { trackHover } from './viewer-hover';
	import ZoomableImage from './ZoomableImage.svelte';

	/**
	 * Space, in pixels, kept free at the screen's sides for the previous/next buttons. Below
	 * `NARROW_PX` (phones) the item takes the width and the buttons float over it.
	 */
	const ARROW_GUTTER_PX = 72;
	const NARROW_PX = 640;
	/** Space, in pixels, kept free around the item otherwise. */
	const EDGE_PX = 16;
	/** How long the pointer rests before a playing video's controls fade, in milliseconds. */
	const IDLE_MS = 2500;
	/** How long Copy link shows a check mark after copying, in milliseconds. */
	const COPIED_MS = 2000;

	// The viewer takes over from any video playing inline. The mini player's plays on under it,
	// until a video starts here.
	pauseAll();

	const media = $derived(mediaViewer.media);
	const count = $derived(media.length);
	const index = $derived(mediaViewer.index);
	const item = $derived(media[index]);
	const noun = $derived(item?.type === 'video' ? 'video' : 'image');
	/** Whether the item is a stream: there is no file of it to save, and its host lets no page read it. */
	const stream = $derived(item?.type === 'video' && !!item.stream);
	/** "GIF" and the like for an animated image; `undefined` otherwise. */
	const badge = $derived(item?.type === 'image' ? animationBadge(item) : undefined);

	/** The dashboard the viewer is on, if any: it decides whether explicit media is blurred. */
	const dashboard = hasDashboard() ? getDashboard() : null;
	const blur = $derived(dashboard?.blurExplicit ?? true);
	/** What has been revealed where the gallery is; what is revealed here is revealed there. */
	const revealed = $derived(mediaViewer.revealed);
	/** Whether the item is explicit and still blurred. */
	const hidden = $derived(!!item && concealed(item, blur, revealed));

	/** Which animated images play, while the viewer is open. */
	const animations = new AnimationPlayback();
	const animationWanted = $derived(!!item && !!badge && !hidden && animations.playing(item.url));

	/** Where the animated image the mini player handed over goes on, until its player has it. */
	let handedFrame = untrack(() => {
		if (item?.type !== 'image') return null;
		const start = mediaViewer.takeStart(index);
		if (start) animations.set(item.url, !start.paused);
		return start && { url: item.url, frame: start.frame };
	});

	/**
	 * The shown animated image's player: `undefined` while it is being opened, `null` when it
	 * cannot have one, and only plays and pauses.
	 */
	let shownAnimation = $state.raw<{
		url: string;
		player: AnimationPlayer | null | undefined;
	} | null>(null);
	const animation = $derived(
		badge && !hidden && shownAnimation?.url === item?.url ? shownAnimation?.player : undefined
	);
	/** Whether the animation plays: its player knows of one that has ended. */
	const animationPlaying = $derived(animation ? !animation.paused : animationWanted);

	/** Takes the player of the animated image at `url`, or learns that it has none (yet). */
	function adoptAnimation(url: string, next: AnimationPlayer | null | undefined) {
		if (next) {
			next.setRate(mediaViewer.rate);
			const loop = mediaViewer.loops.get(url);
			if (loop !== undefined) next.setLoop(loop);
			if (handedFrame?.url === url) next.seek(handedFrame.frame);
			handedFrame = null;
		}
		shownAnimation = { url, player: next };
	}

	/** Plays or pauses the animated image; once it has ended, plays it from the start. */
	function toggleAnimation() {
		if (!item || !badge || hidden) return;
		animations.set(item.url, !animationPlaying);
		animation?.toggle();
	}

	/** Pauses the animated image on its next (1) or previous (-1) frame. */
	function stepAnimation(direction: 1 | -1, repeat = false) {
		if (!item || !animation) return;
		animations.set(item.url, false);
		animation.stepFrame(direction, repeat);
	}

	let innerWidth = $state(0);
	let innerHeight = $state(0);
	const viewport = $derived({ width: innerWidth, height: innerHeight });
	const area = $derived({
		width: Math.max(
			0,
			innerWidth - 2 * (count > 1 && innerWidth >= NARROW_PX ? ARROW_GUTTER_PX : EDGE_PX)
		),
		height: Math.max(0, innerHeight - 2 * EDGE_PX)
	});

	/** The shown video's player, once it has one. */
	let shownPlayer = $state.raw<{ url: string; player: VideoPlayer } | null>(null);
	const shownVideo = $derived(
		item?.type === 'video' && shownPlayer?.url === item.url ? shownPlayer.player : null
	);
	/** The player the controls and the keys drive: none while the video is blurred. */
	const player = $derived(hidden ? null : shownVideo);

	/** Reveals the explicit item shown, and starts it if it is a video. */
	function revealItem() {
		if (!item || !hidden) return;
		// The button that reveals it goes with the blur: the viewer keeps the focus it held.
		const active = document.activeElement;
		if (active instanceof HTMLElement && active.closest('[data-reveal]')) content?.focus();
		revealed.reveal(item.url);
		shownVideo?.play();
	}

	/** Whether the panel has a row of playback controls: it then takes the width it may. */
	const controlled = $derived(
		!hidden && (item?.type === 'video' || (!!badge && animation !== null))
	);

	/** Whether the picture or video is zoomed in. */
	let zoomed = $state(false);
	/** Whether the pointer and keyboard have rested a while. */
	let idle = $state(false);
	/** Whether a video plays on while the pointer and keyboard rest: the pointer hides too. */
	const idlePlaying = $derived(idle && !!player && !player.paused);
	/** Everything but Close makes way for a zoomed picture or video, or a playing video once idle. */
	const immersive = $derived(zoomed || idlePlaying);
	/** Fades out what makes way; `data-chrome` marks it for focus and the idle check. */
	const chromeHidden = $derived(
		cn(
			'transition-[opacity,visibility] duration-200',
			immersive && 'pointer-events-none invisible opacity-0'
		)
	);

	/** Whether the picture shown could not be loaded. */
	let imageFailed = $state(false);
	/** Whether the item could not be loaded: there is then nothing of it to point at. */
	const broken = $derived(item?.type === 'video' ? !!shownVideo?.failed : imageFailed);
	/** Whether the panel is to make way: the mouse rests off the item and the panel, and the keyboard is not in it. */
	let away = $state(false);
	/**
	 * The panel makes way for the item while the mouse is elsewhere. It is out of sight only: in
	 * its place, so pointing there brings it back, and with its controls, so Tab reaches them
	 * (which brings it back too).
	 */
	const panelAway = $derived(away && !broken && 'opacity-0');
	const hoverTracking = (element: HTMLElement) => trackHover(element, (value) => (away = value));

	let content = $state<HTMLElement | null>(null);

	// A control that hides would take the keyboard focus with it: the viewer keeps it.
	$effect(() => {
		if (!immersive || !content) return;
		const active = document.activeElement;
		if (active instanceof HTMLElement && active.closest('[data-chrome]')) content.focus();
	});

	/** Thumbnails that failed to load. */
	let failed = $state<Record<string, true>>({});

	/** Restarts the idle countdown. It does not run out over the controls or while one has keyboard focus. */
	function idleTracking(element: HTMLElement) {
		let timer: ReturnType<typeof setTimeout> | undefined;
		let overChrome = false;
		const rest = () => {
			const active = document.activeElement;
			const keyboardInChrome =
				active instanceof HTMLElement &&
				!!active.closest('[data-chrome]') &&
				active.matches(':focus-visible');
			// An open menu (the speed's) keeps the controls up.
			const menuOpen = !!element.querySelector('[data-flyout]');
			if (overChrome || keyboardInChrome || menuOpen) wake();
			else idle = true;
		};
		const wake = () => {
			idle = false;
			clearTimeout(timer);
			timer = setTimeout(rest, IDLE_MS);
		};
		const offs = [
			on(element, 'pointermove', (event) => {
				overChrome = event.target instanceof Element && !!event.target.closest('[data-chrome]');
				wake();
			}),
			on(element, 'pointerdown', wake),
			on(element, 'keydown', wake),
			on(element, 'pointerleave', () => (overChrome = false))
		];
		wake();
		return () => {
			clearTimeout(timer);
			offs.forEach((off) => off());
		};
	}

	let fullscreen = $state(false);
	const canFullscreen = typeof document !== 'undefined' && document.fullscreenEnabled;

	$effect(() => {
		const off = on(document, 'fullscreenchange', () => {
			fullscreen = !!content && document.fullscreenElement === content;
		});
		return () => {
			off();
			// Closing the viewer leaves full screen too.
			if (document.fullscreenElement && document.fullscreenElement === content) {
				void document.exitFullscreen().catch(() => {});
			}
		};
	});

	function toggleFullscreen() {
		if (!content || !canFullscreen) return;
		if (document.fullscreenElement) void document.exitFullscreen().catch(() => {});
		else void content.requestFullscreen().catch(() => {});
	}

	/** Sets the speed of the video or animated image shown, and of the ones shown after it. */
	function setRate(rate: number) {
		mediaViewer.rate = rate;
		player?.setRate(rate);
		animation?.setRate(rate);
	}

	/** Has the video or animated image shown loop, or not. The others are left as they are. */
	function setLoop(loop: boolean) {
		if (!item) return;
		mediaViewer.loops.set(item.url, loop);
		player?.setLoop(loop);
		animation?.setLoop(loop);
	}

	/** Whether `target` handles Space itself (a button, a slider, a field). */
	const handlesSpace = (target: EventTarget | null) =>
		target instanceof Element &&
		!!target.closest('button, a, input, textarea, select, [role="slider"]');

	function onkeydown(event: KeyboardEvent) {
		if (event.defaultPrevented || event.altKey || event.ctrlKey || event.metaKey) return;
		// Keys in a menu (the speed's) are the menu's.
		if (event.target instanceof Element && event.target.closest('[data-flyout]')) return;
		if (hidden) {
			// What would play it reveals it. A focused button keeps Space and Enter for itself.
			const key = event.key.toLowerCase();
			if (key === 'k' || ((key === ' ' || key === 'enter') && !handlesSpace(event.target))) {
				event.preventDefault();
				revealItem();
				return;
			}
		}
		const animationKeys: Record<string, () => void> =
			badge && !hidden
				? {
						k: toggleAnimation,
						...(handlesSpace(event.target) ? {} : { ' ': toggleAnimation }),
						...(animation
							? {
									',': () => stepAnimation(-1, event.repeat),
									'.': () => stepAnimation(1, event.repeat)
								}
							: {})
					}
				: {};
		const rateKeys: Record<string, () => void> =
			player || animation
				? {
						'<': () => setRate(stepRate(mediaViewer.rate, -1)),
						'>': () => setRate(stepRate(mediaViewer.rate, 1))
					}
				: {};
		const videoKeys: Record<string, () => void> = player
			? {
					k: () => player.toggle(),
					j: () => player.skip(-SKIP_SECONDS),
					l: () => player.skip(SKIP_SECONDS),
					',': () => player.stepFrame(-1, event.repeat),
					'.': () => player.stepFrame(1, event.repeat),
					m: () => player.toggleMuted(),
					f: toggleFullscreen,
					...(handlesSpace(event.target) ? {} : { ' ': () => player.toggle() })
				}
			: {};
		const moves: Record<string, () => void> =
			count > 1
				? {
						ArrowLeft: () => mediaViewer.step(-1),
						ArrowRight: () => mediaViewer.step(1),
						Home: () => mediaViewer.go(0),
						End: () => mediaViewer.go(count - 1)
					}
				: {};
		const popKeys: Record<string, () => void> = canPopOut ? { p: popOut } : {};
		const action =
			videoKeys[event.key.toLowerCase()] ??
			animationKeys[event.key.toLowerCase()] ??
			rateKeys[event.key] ??
			popKeys[event.key.toLowerCase()] ??
			moves[event.key];
		if (!action) return;
		event.preventDefault();
		action();
	}

	/**
	 * Moves `delta` items on. A button that this disables would drop the focus out of the
	 * viewer, so the viewer takes it.
	 */
	function stepBy(delta: 1 | -1) {
		mediaViewer.step(delta);
		if (!(delta < 0 ? mediaViewer.hasPrevious : mediaViewer.hasNext)) content?.focus();
	}

	const postUrl = $derived(mediaViewer.postUrl);
	let copied = $state(false);
	let copiedTimer: ReturnType<typeof setTimeout> | undefined;

	$effect(() => () => clearTimeout(copiedTimer));

	/** Copies the link to the post the gallery belongs to. */
	async function copyLink() {
		if (!postUrl) return;
		if (!(await copyText(postUrl))) {
			toasts.error('Could not copy the link.');
			return;
		}
		copied = true;
		clearTimeout(copiedTimer);
		copiedTimer = setTimeout(() => (copied = false), COPIED_MS);
	}

	/** The shown picture's viewer, for an animated image's frame. */
	let zoomable = $state<ReturnType<typeof ZoomableImage>>();
	let savingFrame = $state(false);
	/** Whether Save frame shows: for a video that is no stream, or an animated image. */
	const canSaveFrame = $derived(!stream && (!!shownVideo || (item?.type === 'image' && !!badge)));

	/** Saves the frame the video or animated image shows as a PNG. */
	async function saveShownFrame() {
		if (savingFrame || !item) return;
		const fallback = `${noun}-${index + 1}`;
		savingFrame = true;
		try {
			if (shownVideo?.element) await saveFrame(shownVideo.element, fallback);
			else if (zoomable) {
				const { blob, frame } = await zoomable.capture();
				saveBlob(blob, imageFrameName(item.url, fallback, frame));
			}
		} catch (error) {
			toasts.error(`Could not save the frame: ${error instanceof Error ? error.message : error}`);
		} finally {
			savingFrame = false;
		}
	}

	/** Whether the item can go on in the mini player: a video or an animated image, shown and working. */
	const canPopOut = $derived(!!item && !hidden && !broken && (item.type === 'video' || !!badge));

	/** Whether the item went to the mini player, which takes the focus then. */
	let popped = false;

	/** Hands the item over to the mini player, which goes on from where it is, and closes. */
	function popOut() {
		if (!item || !canPopOut) return;
		popped = true;
		miniPlayer.show(media, index, {
			postUrl,
			revealed,
			focus: true,
			time: shownVideo?.resumeTime ?? 0,
			frame: animation?.frameIndex ?? 0,
			paused: item.type === 'video' ? (shownVideo?.paused ?? false) : !animationPlaying,
			rate: mediaViewer.rate,
			loop: mediaViewer.loops.get(item.url)
		});
		mediaViewer.close();
	}

	let downloading = $state(false);

	/** Saves the item shown: the original file, under its own name. */
	async function download() {
		if (!item || downloading) return;
		downloading = true;
		try {
			await downloadMedia(item.url, `${noun}-${index + 1}`);
		} catch (error) {
			toasts.error(
				`Could not download the ${noun}: ${error instanceof Error ? error.message : error}`
			);
		} finally {
			downloading = false;
		}
	}

	/** Closes on a click on the backdrop itself (beside the item), as long as it began there. */
	function closeOnBackdrop(element: HTMLElement) {
		let pressed = false;
		const offs = [
			on(element, 'pointerdown', (event) => (pressed = event.target === element)),
			on(element, 'click', (event) => {
				if (pressed && event.target === element) mediaViewer.close();
				pressed = false;
			})
		];
		return () => offs.forEach((off) => off());
	}

	/** Scrolls the current thumbnail into view. */
	function reveal(element: HTMLElement) {
		element.scrollIntoView({ block: 'nearest', inline: 'nearest' });
	}
</script>

<svelte:window bind:innerWidth bind:innerHeight />

{#snippet control(
	label: string,
	onclick: () => void,
	Icon: IconComponent,
	className = '',
	disabled = false,
	hides = true
)}
	<SimpleTooltip content={label} {onclick} {disabled}>
		{#snippet child({ props })}
			<Button
				{...props}
				variant="secondary"
				size="icon"
				class={cn(
					// A disabled button must still catch its clicks: with the Button's
					// `pointer-events-none`, they would fall through to the backdrop and close the viewer.
					'rounded-full shadow-md disabled:pointer-events-auto',
					className,
					hides && chromeHidden
				)}
				aria-label={label}
				data-chrome={hides ? '' : undefined}
				{disabled}
			>
				<Icon aria-hidden="true" />
			</Button>
		{/snippet}
	</SimpleTooltip>
{/snippet}

<Dialog.Root bind:open={() => mediaViewer.open, (open) => !open && mediaViewer.close()}>
	<Dialog.Content
		bind:ref={content}
		showCloseButton={false}
		class={cn(
			'top-0 left-0 block h-dvh w-screen max-w-none translate-x-0 translate-y-0 overflow-hidden rounded-none bg-background/90 p-0 ring-0 supports-backdrop-filter:backdrop-blur-md sm:max-w-none',
			idlePlaying && 'cursor-none'
		)}
		onOpenAutoFocus={(event) => {
			// Focus the viewer itself, not its first button.
			event.preventDefault();
			content?.focus();
		}}
		onCloseAutoFocus={(event) => {
			// The mini player has the keyboard from here, not the tile the viewer was opened from.
			if (popped) event.preventDefault();
		}}
		{onkeydown}
		{@attach closeOnBackdrop}
		{@attach idleTracking}
		{@attach hoverTracking}
	>
		<span class="sr-only" aria-live="polite">{copied ? 'Link copied to the clipboard' : ''}</span>
		<Dialog.Title class="sr-only">
			{item ? tileLabel(index, count, item.type) : 'Media'}
		</Dialog.Title>

		{#if item?.type === 'video'}
			{#key item.url}
				<ViewerVideo
					bind:zoomed
					video={item}
					{index}
					{area}
					{viewport}
					hideCursor={idlePlaying}
					concealed={hidden}
					onreveal={revealItem}
					onplayer={(player) => (shownPlayer = { url: item.url, player })}
					onswipe={(direction) => mediaViewer.step(direction)}
				/>
			{/key}
		{:else if item}
			{#key item.url}
				<ZoomableImage
					bind:this={zoomable}
					bind:zoomed
					bind:failed={imageFailed}
					image={item}
					playing={!badge || animationWanted}
					animated={!!badge}
					concealed={hidden}
					onreveal={revealItem}
					onplayer={(player) => adoptAnimation(item.url, player)}
					{area}
					{viewport}
					onswipe={(direction) => mediaViewer.step(direction)}
				/>
			{/key}
		{/if}

		<!-- Top right: download, save frame and pop out (a video's or animated image's), copy link, close. While zoomed in (or a video plays on), only Close stays. -->
		<div class="absolute top-3 right-3 flex gap-2">
			{#if !stream}
				{@render control('Download', download, Download, '', downloading || !item)}
			{/if}
			{#if canSaveFrame}
				{@render control('Save frame', saveShownFrame, Camera, '', savingFrame)}
			{/if}
			{#if canPopOut}
				{@render control('Pop out', popOut, PictureInPicture2)}
			{/if}
			{#if postUrl}
				{@render control(
					copied ? 'Copied' : 'Copy link to post',
					copyLink,
					copied ? Check : Link,
					copied ? 'text-success' : ''
				)}
			{/if}
			{@render control('Close', () => mediaViewer.close(), X, '', false, false)}
		</div>

		{#if count > 1}
			{@render control(
				'Previous',
				() => stepBy(-1),
				ChevronLeft,
				'absolute inset-y-0 left-2 my-auto size-11 sm:left-4',
				!mediaViewer.hasPrevious
			)}
			{@render control(
				'Next',
				() => stepBy(1),
				ChevronRight,
				'absolute inset-y-0 right-2 my-auto size-11 sm:right-4',
				!mediaViewer.hasNext
			)}
		{/if}

		{#if item && (item.alt || count > 1 || ((item.type === 'video' || badge) && !hidden))}
			<!-- Floating panel over the item: playback controls, description and thumbnails. Hidden while immersive, and while the mouse is elsewhere. -->
			<div
				class={cn(
					'absolute bottom-4 left-1/2 flex max-w-[min(42rem,calc(100%-2rem))] -translate-x-1/2 flex-col gap-2 rounded-xl bg-popover/90 p-2 text-popover-foreground shadow-lg ring-1 ring-foreground/10 supports-backdrop-filter:backdrop-blur-md',
					controlled ? 'w-[min(42rem,calc(100%-2rem))]' : 'w-max',
					chromeHidden,
					panelAway
				)}
				data-chrome
				data-panel
			>
				{#if player}
					<VideoControls {player}>
						<!-- A broadcast has no end to start over from. -->
						{#if !player.live}
							<LoopButton loop={player.loop} onchange={setLoop} />
						{/if}
						<SpeedMenu rate={player.rate} onchange={setRate} container={content} />
						{#if canFullscreen}
							{const label = $derived(fullscreen ? 'Exit full screen' : 'Full screen')}
							<SimpleTooltip content={label} onclick={toggleFullscreen}>
								{#snippet child({ props })}
									<Button
										{...props}
										variant="ghost"
										size="icon"
										class="shrink-0"
										aria-label={label}
									>
										{#if fullscreen}
											<Minimize aria-hidden="true" />
										{:else}
											<Maximize aria-hidden="true" />
										{/if}
									</Button>
								{/snippet}
							</SimpleTooltip>
						{/if}
					</VideoControls>
				{:else if badge && controlled}
					<AnimationControls
						player={animation ?? undefined}
						playing={animationPlaying}
						{badge}
						ontoggle={toggleAnimation}
						onstep={stepAnimation}
					>
						<LoopButton loop={animation?.loop ?? false} onchange={setLoop} disabled={!animation} />
						<SpeedMenu rate={mediaViewer.rate} onchange={setRate} container={content} />
					</AnimationControls>
				{:else if badge && !hidden}
					{const label = $derived(animationPlaying ? 'Pause' : 'Play')}
					<div class="flex items-center justify-center gap-2">
						<SimpleTooltip content="{label} animation" onclick={toggleAnimation}>
							{#snippet child({ props })}
								<Button
									{...props}
									variant="ghost"
									size="icon"
									class="shrink-0"
									aria-label="{label} animation"
								>
									{#if animationPlaying}
										<Pause aria-hidden="true" />
									{:else}
										<Play aria-hidden="true" />
									{/if}
								</Button>
							{/snippet}
						</SimpleTooltip>
						<span
							class="rounded-sm bg-muted px-1.5 py-0.5 text-xs font-semibold tracking-wide text-muted-foreground"
						>
							{badge}
						</span>
					</div>
				{/if}
				{#if item.alt}
					<Dialog.Description class="line-clamp-3 px-1 text-sm break-words">
						<EmojiText text={item.alt} />
					</Dialog.Description>
				{/if}
				{#if count > 1}
					<!-- Centred; when the thumbnails overflow, they start at the left so all can be scrolled to. -->
					<div
						class="flex max-w-full justify-center-safe gap-1.5 overflow-x-auto p-1"
						role="group"
						aria-label="Gallery"
					>
						{#each media as thumb, i (i)}
							{const selected = $derived(i === index)}
							{const still = $derived(thumb.type === 'video' ? thumb.poster : thumb.url)}
							{const thumbBadge = $derived(
								thumb.type === 'image' ? animationBadge(thumb) : undefined
							)}
							{const thumbHidden = $derived(concealed(thumb, blur, revealed))}
							<button
								type="button"
								class={cn(
									'relative size-12 shrink-0 overflow-hidden rounded-md bg-muted outline-none focus-visible:ring-2 focus-visible:ring-ring',
									thumbHidden && 'explicit-box',
									selected
										? 'ring-2 ring-primary ring-offset-2 ring-offset-popover'
										: 'opacity-60 hover:opacity-100'
								)}
								aria-label={tileLabel(i, count, isAudio(thumb) ? 'audio' : thumb.type, thumb.alt)}
								aria-current={selected ? 'true' : undefined}
								onclick={() => mediaViewer.go(i)}
								{@attach selected && reveal}
							>
								{#if failed[thumb.url] || (still && failed[still])}
									<ImageOff class="m-auto size-4 text-muted-foreground" aria-hidden="true" />
								{:else if still}
									<!-- Animated thumbnails stay still. -->
									<AnimatedImage
										src={still}
										playing={!thumbBadge}
										stillSide={96}
										alt=""
										loading="lazy"
										decoding="async"
										referrerpolicy="no-referrer"
										draggable="false"
										class={['size-full object-cover', thumbHidden && 'scale-140 explicit-veil']}
										onerror={() => (failed[still] = true)}
									/>
								{:else if thumb.type === 'video' && !thumb.stream}
									<!-- A video without a poster: its first frame. Not a stream's, which is
									     asked for only when played. -->
									<video
										src={thumb.url}
										preload="metadata"
										muted
										playsinline
										class={['size-full object-cover', thumbHidden && 'scale-140 explicit-veil']}
										onerror={() => (failed[thumb.url] = true)}
									></video>
								{/if}
								{#if thumb.type === 'video'}
									<span
										class="absolute right-0.5 bottom-0.5 flex size-4 items-center justify-center rounded-full bg-popover/85 text-popover-foreground"
										aria-hidden="true"
									>
										<Play class="size-2.5 translate-x-px fill-current" />
									</span>
								{:else if thumbBadge}
									<span
										class="absolute right-0.5 bottom-0.5 rounded-sm bg-popover/85 px-0.5 text-[0.625rem] leading-tight font-semibold text-popover-foreground"
										aria-hidden="true"
									>
										{thumbBadge}
									</span>
								{/if}
							</button>
						{/each}
					</div>
				{/if}
			</div>
		{/if}
	</Dialog.Content>
</Dialog.Root>
