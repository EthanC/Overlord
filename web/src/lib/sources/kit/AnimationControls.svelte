<!--
	The media viewer's playback controls of an animated image: play/pause (replay once it has
	ended), one frame back and on, a seek slider with a position a frame, and the frame shown of
	how many. `children` adds buttons after them (loop and speed), before the format's badge. While the
	slider is dragged the image shows each frame it passes and playback holds; its arrow keys step
	a frame. In a narrow panel (a phone's) the slider has a line of its own, over the rest, and in
	the narrowest the badge gives way.

	`player` is the image's `AnimationPlayer`; while it is still being opened there is none, and
	only play/pause works, which the image does without it.
-->
<script lang="ts">
	import Pause from '@lucide/svelte/icons/pause';
	import Play from '@lucide/svelte/icons/play';
	import RotateCcw from '@lucide/svelte/icons/rotate-ccw';
	import StepBack from '@lucide/svelte/icons/step-back';
	import StepForward from '@lucide/svelte/icons/step-forward';
	import type { Snippet } from 'svelte';

	import SimpleTooltip from '#lib/components/SimpleTooltip.svelte';
	import { Button } from '#lib/components/ui/button/index.ts';
	import { Slider } from '#lib/components/ui/slider/index.ts';
	import type { IconComponent } from '#lib/widgets/types.ts';
	import type { AnimationPlayer } from './animation.svelte.ts';

	interface Props {
		player: AnimationPlayer | undefined;
		/** Whether the animation plays. */
		playing: boolean;
		/** Its format: "GIF". */
		badge: string;
		/** It is to play, or to pause. */
		ontoggle: () => void;
		/** It is to pause on the next (1) or previous (-1) frame. `repeat`: a key is held down. */
		onstep: (direction: 1 | -1, repeat?: boolean) => void;
		/** Buttons after the built-in ones. */
		children?: Snippet;
	}

	let { player, playing, badge, ontoggle, onstep, children }: Props = $props();

	const playLabel = $derived(player?.ended ? 'Replay' : playing ? 'Pause' : 'Play');
	const PlayIcon = $derived(player?.ended ? RotateCcw : playing ? Pause : Play);

	const frame = $derived((player?.frameIndex ?? 0) + 1);
	const count = $derived(player?.frameCount ?? 0);
	/** Room for the count at its longest, so that nothing beside it moves as it plays. */
	const countWidth = $derived(`${2 * String(count).length + 3}ch`);

	/** Arrow keys on the seek slider step a frame, as `,` and `.` do. */
	function stepKeys(event: KeyboardEvent) {
		if (event.altKey || event.ctrlKey || event.metaKey) return;
		const direction = ({ ArrowLeft: -1, ArrowDown: -1, ArrowRight: 1, ArrowUp: 1 } as const)[
			event.key as 'ArrowLeft'
		];
		if (!direction) return;
		event.preventDefault();
		event.stopPropagation();
		onstep(direction, event.repeat);
	}
</script>

<!-- The slider commits a drag that ends, but knows nothing of one the browser takes away. -->
<svelte:window onpointercancel={() => player?.release()} />

{#snippet button(label: string, onclick: () => void, Icon: IconComponent, disabled = false)}
	<SimpleTooltip content={label} {onclick} {disabled}>
		{#snippet child({ props })}
			<Button {...props} variant="ghost" size="icon" class="shrink-0" aria-label={label} {disabled}>
				<Icon aria-hidden="true" />
			</Button>
		{/snippet}
	</SimpleTooltip>
{/snippet}

<div class="@container">
	<div class="flex flex-wrap items-center gap-x-1 gap-y-2 @md:gap-x-2">
		{@render button(`${playLabel} animation`, ontoggle, PlayIcon)}
		{@render button('Previous frame', () => onstep(-1), StepBack, !player)}
		{@render button('Next frame', () => onstep(1), StepForward, !player)}
		<Slider
			type="single"
			min={0}
			max={Math.max(1, count - 1)}
			step={1}
			disabled={!player}
			aria-label="Seek"
			aria-valuetext={player ? `Frame ${frame} of ${count}` : 'Loading'}
			class="order-first w-full py-1 not-data-disabled:cursor-pointer @md:order-none @md:w-auto @md:min-w-0 @md:flex-1"
			bind:value={() => player?.frameIndex ?? 0, (index) => player?.seek(index)}
			onpointerdown={(event) => event.button === 0 && player?.hold()}
			onValueCommit={() => player?.release()}
			onkeydowncapture={stepKeys}
		/>
		<span
			class="ms-auto shrink-0 text-end text-muted-foreground type-figure @md:ms-0"
			style:min-width={countWidth}
			aria-hidden="true"
		>
			{player ? `${frame} / ${count}` : '– / –'}
		</span>
		{@render children?.()}
		<span
			class="hidden shrink-0 rounded-sm bg-muted px-1.5 py-0.5 text-xs font-semibold tracking-wide text-muted-foreground @xs:block"
		>
			{badge}
		</span>
	</div>
</div>
