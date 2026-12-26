<script lang="ts">
	import '../app.css';

	import { onMount } from 'svelte';

	import { realtime } from '#lib/api/realtime.svelte.ts';
	import { Toaster } from '#lib/components/ui/sonner/index.ts';
	import * as Tooltip from '#lib/components/ui/tooltip/index.ts';
	import EmojiTooltip from '#lib/emoji/EmojiTooltip.svelte';
	import type { LayoutProps } from './$types';

	let { children }: LayoutProps = $props();

	/** How long something is pointed at before its tooltip opens, in ms. */
	const TOOLTIP_DELAY_MS = 400;

	onMount(() => {
		realtime.start();
		return () => realtime.stop();
	});
</script>

<svelte:head>
	<link rel="icon" href="/favicon.svg" type="image/svg+xml" />
	<link rel="apple-touch-icon" href="/apple-touch-icon.png" />
</svelte:head>

<Tooltip.Provider delayDuration={TOOLTIP_DELAY_MS} disableHoverableContent>
	{@render children()}
	<EmojiTooltip delay={TOOLTIP_DELAY_MS} />
	<Toaster closeButton position="bottom-right" />
</Tooltip.Provider>
