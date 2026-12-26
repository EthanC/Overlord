<!--
	The media viewer's playback controls of a `VideoPlayer`: play/pause (replay at the end), the
	time, a seek slider and a speaker that mutes, with a volume flyout on hover (`VolumeMenu`;
	none for a video known to have no sound). `children` adds buttons at the end (loop, speed and
	full screen). The seek slider's arrow keys skip `SKIP_SECONDS`. A gallery tile has its own,
	fewer (`GalleryVideo`). A live video has no times and nowhere to seek: it says "Live". In a
	narrow panel (a phone's) the time and the slider have a line of their own, over the buttons.
-->
<script lang="ts">
	import Pause from '@lucide/svelte/icons/pause';
	import Play from '@lucide/svelte/icons/play';
	import RotateCcw from '@lucide/svelte/icons/rotate-ccw';
	import type { Snippet } from 'svelte';

	import SimpleTooltip from '#lib/components/SimpleTooltip.svelte';
	import { Button } from '#lib/components/ui/button/index.ts';
	import { Slider } from '#lib/components/ui/slider/index.ts';
	import type { IconComponent } from '#lib/widgets/types.ts';
	import { formatTime, spokenTime } from './gallery';
	import { SKIP_SECONDS, type VideoPlayer } from './video.svelte.ts';
	import VolumeMenu from './VolumeMenu.svelte';

	interface Props {
		player: VideoPlayer;
		/** Buttons after the built-in ones. */
		children?: Snippet;
	}

	let { player, children }: Props = $props();

	/** Positions of the seek slider: its value is the fraction played, in thousandths. */
	const SEEK_STEPS = 1000;

	const playLabel = $derived(player.ended ? 'Replay' : player.paused ? 'Play' : 'Pause');
	const PlayIcon = $derived(player.ended ? RotateCcw : player.paused ? Play : Pause);

	/** Arrow keys on the seek slider skip a few seconds rather than a thousandth. */
	function skipKeys(event: KeyboardEvent) {
		if (event.altKey || event.ctrlKey || event.metaKey) return;
		const direction = { ArrowLeft: -1, ArrowDown: -1, ArrowRight: 1, ArrowUp: 1 }[event.key];
		if (!direction) return;
		event.preventDefault();
		event.stopPropagation();
		player.skip(direction * SKIP_SECONDS);
	}
</script>

{#snippet button(label: string, onclick: () => void, Icon: IconComponent)}
	<SimpleTooltip content={label} {onclick}>
		{#snippet child({ props })}
			<Button {...props} variant="ghost" size="icon" class="shrink-0" aria-label={label}>
				<Icon aria-hidden="true" />
			</Button>
		{/snippet}
	</SimpleTooltip>
{/snippet}

<div class="@container">
	<div class="flex flex-wrap items-center gap-2">
		{@render button(playLabel, () => player.toggle(), PlayIcon)}
		<div
			class="order-first flex w-full items-center gap-2 @md:order-none @md:w-auto @md:min-w-0 @md:flex-1"
		>
			{#if player.live}
				<span class="shrink-0 text-muted-foreground type-figure">Live</span>
			{:else}
				<span class="shrink-0 text-muted-foreground type-figure" aria-hidden="true">
					{formatTime(player.currentTime)} / {formatTime(player.duration)}
				</span>
			{/if}
			<Slider
				type="single"
				min={0}
				max={SEEK_STEPS}
				step={1}
				disabled={player.duration <= 0}
				aria-label="Seek"
				aria-valuetext={
					player.live
						? 'Live'
						: `${spokenTime(player.currentTime)} of ${spokenTime(player.duration)}`
				}
				class="min-w-0 flex-1 py-1 not-data-disabled:cursor-pointer @md:py-0"
				bind:value={
					() => Math.round(player.progress * SEEK_STEPS),
					(value) => player.seek((value / SEEK_STEPS) * player.duration)
				}
				onkeydowncapture={skipKeys}
			/>
		</div>
		<div class="ms-auto flex items-center gap-2 @md:ms-0">
			{#if player.hasAudio !== false}
				<VolumeMenu {player} />
			{/if}
			{@render children?.()}
		</div>
	</div>
</div>
