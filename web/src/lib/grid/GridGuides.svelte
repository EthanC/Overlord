<!--
	Dotted lines along the grid's cell edges, behind the widgets. Hidden while no
	mouse is over the page; with one, they show faintly everywhere and brighten
	in a radius around the pointer. Drawn with CSS gradients: a faint layer that
	never changes, and a round "spot" of brighter lines that follows the pointer.
	Pointer moves only translate the spot (and counter-translate the lines inside
	it), which the compositor does without repainting anything. The cells are those of the
	grid it is rendered in: its `--grid-columns` and `--grid-rows` (`Grid.svelte`).
-->
<script lang="ts">
	interface Props {
		/** Radius, in pixels, of the brighter area around the pointer. */
		radius?: number;
	}

	let { radius = 240 }: Props = $props();

	/** Whether a mouse is over the page. Position updates bypass reactivity. */
	let active = $state(false);
	let width = $state(0);
	let height = $state(0);

	let spot = $state<HTMLElement>();
	let spotLines = $state<HTMLElement>();

	function track(guides: HTMLElement) {
		let frame = 0;
		let pointer: { x: number; y: number } | null = null;

		function update() {
			frame = 0;
			if (!pointer) {
				active = false;
				return;
			}
			const rect = guides.getBoundingClientRect();
			const x = Math.round(pointer.x - rect.left);
			const y = Math.round(pointer.y - rect.top);
			if (spot) spot.style.transform = `translate(${x - radius}px, ${y - radius}px)`;
			if (spotLines) spotLines.style.transform = `translate(${radius - x}px, ${radius - y}px)`;
			active = true;
		}

		function schedule(next: typeof pointer) {
			pointer = next;
			frame ||= requestAnimationFrame(update);
		}

		function move(event: PointerEvent) {
			if (event.pointerType === 'touch') return;
			schedule({ x: event.clientX, y: event.clientY });
		}

		/** The pointer left the window (`relatedTarget` is the element it went to, if any). */
		function out(event: PointerEvent) {
			if (!event.relatedTarget) schedule(null);
		}

		window.addEventListener('pointermove', move, { passive: true });
		window.addEventListener('pointerout', out);
		return () => {
			window.removeEventListener('pointermove', move);
			window.removeEventListener('pointerout', out);
			cancelAnimationFrame(frame);
		};
	}
</script>

{#snippet lines()}
	<div class="lines vertical"></div>
	<div class="lines horizontal"></div>
{/snippet}

<div
	class={['guides', { active }]}
	bind:clientWidth={width}
	bind:clientHeight={height}
	aria-hidden="true"
	{@attach track}
>
	<div class="faint">{@render lines()}</div>
	<div bind:this={spot} class="spot" style:width="{2 * radius}px" style:height="{2 * radius}px">
		<div bind:this={spotLines} class="spot-lines" style:width="{width}px" style:height="{height}px">
			{@render lines()}
		</div>
	</div>
</div>

<style>
	.guides {
		position: absolute;
		inset: 0;
		/* The spot reaches past the edges; it must not make the page scroll. */
		overflow: hidden;
		pointer-events: none;
		opacity: 0;
		transition: opacity 200ms ease-out;
	}

	.guides.active {
		opacity: 1;
	}

	.faint,
	.lines {
		position: absolute;
		inset: 0;
	}

	.faint {
		opacity: 0.12;
	}

	/*
	 * Drawn over the faint layer, so the lines reach 0.9 opacity under the pointer and fade
	 * linearly to the faint layer's 0.12 at `radius`: 0.12 + 0.886 x (1 - 0.12) = 0.9.
	 */
	.spot {
		position: absolute;
		top: 0;
		left: 0;
		overflow: hidden;
		mask-image: radial-gradient(closest-side, rgb(0 0 0 / 0.886), transparent);
		will-change: transform;
	}

	.spot-lines {
		position: absolute;
		top: 0;
		left: 0;
		will-change: transform;
	}

	/* A 1px line on the leading edge of every cell, cut into 2px dots every 6px. */
	.vertical {
		background-image: linear-gradient(to right, var(--border) 1px, transparent 1px);
		background-size: calc(100% / var(--grid-columns)) 100%;
		mask-image: linear-gradient(to bottom, #000 2px, transparent 2px);
		mask-size: 100% 6px;
	}

	.horizontal {
		background-image: linear-gradient(to bottom, var(--border) 1px, transparent 1px);
		background-size: 100% calc(100% / var(--grid-rows));
		mask-image: linear-gradient(to right, #000 2px, transparent 2px);
		mask-size: 6px 100%;
	}
</style>
