<!--
	Makes one empty grid cell a button that adds a widget there. Only the "+" in
	its middle carries the "Add widget" tooltip, so it shows when that is hovered,
	not as soon as the pointer crosses the cell. Pointer presses are handled by the
	grid (a click or a drag picks the cells); the button itself handles the keyboard. It stays mounted: it glides from
	cell to cell and fades in and out, instead of popping. Its place comes from the grid's
	`--grid-columns` and `--grid-rows` (`Grid.svelte`), which it is rendered in.
-->
<script lang="ts">
	import Plus from '@lucide/svelte/icons/plus';

	import SimpleTooltip from '#lib/components/SimpleTooltip.svelte';
	import { Button } from '#lib/components/ui/button/index.ts';
	import { cn } from '#lib/utils.ts';

	import type { Cell } from './layout';

	interface Props {
		/** The cell to cover; kept while hidden, so it fades out in place. */
		cell: Cell;
		visible: boolean;
		onadd: (cell: Cell) => void;
	}

	let { cell, visible, onadd }: Props = $props();

	/**
	 * Whether moves animate. Off while hidden and for the first frame after showing, so
	 * the button appears where the pointer is instead of gliding over from the last cell.
	 */
	let glide = $state(false);

	$effect(() => {
		if (!visible) {
			glide = false;
			return;
		}
		const frame = requestAnimationFrame(() => (glide = true));
		return () => cancelAnimationFrame(frame);
	});
</script>

<Button
	variant="ghost"
	class={cn(
		'group absolute size-auto rounded-(--widget-radius) p-0 text-dim-foreground transition-opacity duration-150 ease-out hover:bg-accent/40',
		glide && 'transition-[left,top,opacity] [transition-duration:120ms,120ms,150ms]',
		!visible && 'pointer-events-none opacity-0'
	)}
	inert={!visible}
	style="left: calc({cell.x} * 100% / var(--grid-columns)); top: calc({cell.y} * 100% / var(--grid-rows)); width: calc(100% / var(--grid-columns)); height: calc(100% / var(--grid-rows));"
	aria-label="Add widget here"
	onclick={(event) => {
		// A pointer click was already handled by the grid on release.
		if (event.detail === 0) onadd(cell);
	}}
>
	<!-- Not a tab stop: the button itself is the control. -->
	<SimpleTooltip content="Add widget" tabindex={-1}>
		{#snippet child({ props: { type: _button, ...props } })}
			<span
				{...props}
				class="flex size-6 items-center justify-center rounded-full transition-colors group-hover:text-foreground"
			>
				<Plus class="size-4" aria-hidden="true" />
			</span>
		{/snippet}
	</SimpleTooltip>
</Button>
