<!--
	The media viewer's volume: a speaker button that mutes and unmutes, and a flyout above it,
	shown while the pointer is on either (or keyboard focus is in them), with the volume as a
	percentage and a vertical slider. The flyout is part of the controls rather than a popover:
	Tab reaches its slider right after the button, and it shows in full screen. The wheel over
	either turns the volume up and down.
-->
<script lang="ts">
	import Volume1 from '@lucide/svelte/icons/volume-1';
	import Volume2 from '@lucide/svelte/icons/volume-2';
	import VolumeX from '@lucide/svelte/icons/volume-x';
	import { on } from 'svelte/events';

	import { Button } from '#lib/components/ui/button/index.ts';
	import { Slider } from '#lib/components/ui/slider/index.ts';
	import { playback, type VideoPlayer } from './video.svelte.ts';
	import { VOLUME_STEP, volumeWheel } from './volume.ts';

	interface Props {
		player: VideoPlayer;
	}

	let { player }: Props = $props();

	/** The volume as heard, in percent: 0 while muted. */
	const percent = $derived(player.muted ? 0 : Math.round(playback.volume * 100));
	const Icon = $derived(player.muted ? VolumeX : playback.volume < 0.5 ? Volume1 : Volume2);

	/** Wheel up for louder, down for quieter. */
	function wheel(element: HTMLElement) {
		const steps = volumeWheel();
		return on(
			element,
			'wheel',
			(event) => {
				event.preventDefault();
				// A trackpad pinch comes as a wheel event with `ctrlKey`.
				if (event.ctrlKey) return;
				const step = steps(event, window.innerHeight);
				const next = Math.min(100, Math.max(0, percent + step * VOLUME_STEP));
				// Turning down what is muted must not forget the volume it was muted at.
				if (next !== percent) playback.setVolume(next / 100);
			},
			{ passive: false }
		);
	}
</script>

<div class="group/volume relative shrink-0" {@attach wheel}>
	<Button
		variant="ghost"
		size="icon"
		aria-label={player.muted ? 'Unmute' : 'Mute'}
		onclick={() => player.toggleMuted()}
	>
		<Icon aria-hidden="true" />
	</Button>
	<!-- The padding bridges the gap to the button, so the pointer can travel to the slider. The
	     card's width fits "100%", so it does not change with the percentage. -->
	<div
		class="invisible absolute bottom-full left-1/2 z-10 -translate-x-1/2 pb-2 opacity-0 transition-[opacity,visibility] duration-150 group-hover/volume:visible group-hover/volume:opacity-100 group-has-focus-visible/volume:visible group-has-focus-visible/volume:opacity-100"
	>
		<div
			class="flex w-13 flex-col items-center gap-3 rounded-md bg-popover p-2 pt-3 text-popover-foreground shadow-md ring-1 ring-foreground/10"
		>
			<span class="text-muted-foreground type-figure" aria-hidden="true">{percent}%</span>
			<Slider
				type="single"
				orientation="vertical"
				min={0}
				max={100}
				step={VOLUME_STEP}
				aria-label="Volume"
				aria-valuetext="{percent} percent"
				class="h-28 min-h-28 cursor-pointer"
				bind:value={() => percent, (value) => playback.setVolume(value / 100)}
			/>
		</div>
	</div>
</div>
