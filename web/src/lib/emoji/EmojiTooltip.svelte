<!-- The tooltip that names the emoji pointed at in a text ("party popper"). One serves the page
     (`routes/+layout.svelte`), listening on the document for the `data-emoji` that `EmojiText`
     puts on each emoji: a feed's rows hold far too many for each to have a tooltip of its own.
     An emoji inside what has a tooltip already (a badge, a widget's title) is left to that one.
     Like every tooltip it needs a mouse or a pen, and goes on a press, a scroll or Escape. For
     screen readers the emoji is its picture's `alt`, which they name themselves. -->
<script lang="ts">
	import * as Tooltip from '#lib/components/ui/tooltip/index.ts';

	import { emojiName } from './names';

	interface Props {
		/** How long an emoji is pointed at before its tooltip opens, in ms. */
		delay: number;
	}

	let { delay }: Props = $props();

	/** Going from one emoji to another within this long of the last tooltip skips the delay. */
	const SKIP_DELAY_MS = 300;

	let open = $state(false);
	let shown = $state.raw<{ anchor: HTMLElement; name: string }>();

	/** The emoji under the pointer. */
	let pointed: HTMLElement | undefined;
	let timer: ReturnType<typeof setTimeout> | undefined;
	let closedAt = -Infinity;

	function close() {
		clearTimeout(timer);
		if (open) closedAt = performance.now();
		open = false;
	}

	/** The emoji an event is on, if it is this tooltip's to name. */
	function emojiAt({ target, pointerType, buttons }: PointerEvent): HTMLElement | undefined {
		if (pointerType === 'touch' || buttons !== 0 || !(target instanceof Element)) return undefined;
		const emoji = target.closest<HTMLElement>('[data-emoji]');
		if (!emoji || emoji.closest('[data-tooltip-id], [data-slot="tooltip-trigger"]')) {
			return undefined;
		}
		return emoji;
	}

	function point(emoji: HTMLElement | undefined) {
		if (emoji === pointed) return;
		pointed = emoji;
		const warm = open || performance.now() - closedAt < SKIP_DELAY_MS;
		if (!emoji) {
			close();
			return;
		}
		clearTimeout(timer);
		const naming = emojiName(emoji.dataset.emoji ?? '');
		timer = setTimeout(
			async () => {
				const pending = timer;
				const name = await naming;
				// Left, pressed or scrolled away while the names were loading.
				if (pointed !== emoji || timer !== pending) return;
				if (name && emoji.isConnected) {
					shown = { anchor: emoji, name };
					open = true;
				} else {
					close();
				}
			},
			warm ? 0 : delay
		);
	}

	/** Closes the tooltip, and has the emoji under the pointer open none until it is left. */
	function dismiss() {
		close();
		timer = undefined;
	}

	$effect(() => () => clearTimeout(timer));
</script>

<svelte:document
	onpointerovercapture={(event) => point(emojiAt(event))}
	onpointeroutcapture={(event) => {
		// Out of the window.
		if (!event.relatedTarget) point(undefined);
	}}
	onpointerdowncapture={dismiss}
	onscrollcapture={(event) => {
		if (pointed && event.target instanceof Node && event.target.contains(pointed)) dismiss();
	}}
/>

<Tooltip.Root bind:open>
	<!-- Mounted anew for each emoji, which puts it last in the page: cards, dialogs and the media
	     viewer share its layer, and one opened after it was mounted would cover it. -->
	{#key shown}
		{#if shown}
			<Tooltip.Content customAnchor={shown.anchor} sideOffset={6} collisionPadding={8}>
				{shown.name}
			</Tooltip.Content>
		{/if}
	{/key}
</Tooltip.Root>
