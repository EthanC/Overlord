<!--
	A small button in the corner of a gallery's tile whose explicit item has been revealed
	(`explicit.svelte.ts`): it blurs the item again. Drawn as the tile's other badges are, and
	there all along, so that a touch screen has it too. The tile lays it over itself (`class`,
	`style`: a positioned box of the tile's size).
	It goes as it is used: the keyboard's place is then the tile's own button (`tile`), which
	reveals the item once more.
-->
<script lang="ts">
	import EyeOff from '@lucide/svelte/icons/eye-off';
	import { tick } from 'svelte';
	import type { ClassValue } from 'svelte/elements';

	import SimpleTooltip from '#lib/components/SimpleTooltip.svelte';
	import type { MediaKind } from './gallery';

	interface Props {
		kind: MediaKind;
		/** Accessible name (`hideLabel`). */
		label: string;
		/** The tile's own button. */
		tile: HTMLElement | null | undefined;
		/** The item is to be blurred again. */
		onhide: () => void;
		class?: ClassValue;
		style?: string;
	}

	let { kind, label, tile, onhide, class: className, style }: Props = $props();

	async function hide(event: MouseEvent) {
		const button = event.currentTarget as HTMLElement;
		const next = button.matches(':focus-visible') ? tile : null;
		// Only the keyboard's place is kept, as when a video stops (`GalleryVideo`).
		if (!next) button.blur();
		onhide();
		// Once the tile is blurred: before that, the focus would open its description.
		await tick();
		next?.focus();
	}
</script>

<!-- As large as the tile, so the button can go by the tile's size: in a small one it gives way to
     what else is there. Only the button takes the pointer. -->
<span class={['pointer-events-none @container', className]} {style}>
	<SimpleTooltip content="Hide {kind}" onclick={hide}>
		{#snippet child({ props })}
			<!-- The area around it, out to the tile's edges, is its own as well: it is small to hit. -->
			<button
				{...props}
				type="button"
				class="pointer-events-auto absolute top-1.5 right-1.5 flex size-5 cursor-pointer items-center justify-center rounded-sm bg-popover/85 text-popover-foreground shadow-sm ring-1 ring-foreground/10 outline-none after:absolute after:-inset-1.5 hover:bg-popover focus-visible:ring-2 focus-visible:ring-ring @max-[5rem]:top-0.5 @max-[5rem]:right-0.5 @max-[5rem]:size-4 @max-[5rem]:after:-inset-0.5"
				aria-label={label}
			>
				<EyeOff class="size-3 @max-[5rem]:size-2.5" aria-hidden="true" />
			</button>
		{/snippet}
	</SimpleTooltip>
</span>
