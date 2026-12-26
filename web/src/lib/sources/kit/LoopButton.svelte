<!--
	The media viewer's loop button, of a video or an animated image: whether it starts over when it
	ends. The icon says which (crossed out while it does not), the tooltip what a press does.
-->
<script lang="ts">
	import Repeat from '@lucide/svelte/icons/repeat';
	import RepeatOff from '@lucide/svelte/icons/repeat-off';

	import SimpleTooltip from '#lib/components/SimpleTooltip.svelte';
	import { Button } from '#lib/components/ui/button/index.ts';

	interface Props {
		/** Whether the item starts over when it ends. */
		loop: boolean;
		onchange: (loop: boolean) => void;
		/** Whether there is nothing to loop yet. */
		disabled?: boolean;
	}

	let { loop, onchange, disabled = false }: Props = $props();
</script>

<SimpleTooltip
	content={loop ? 'Turn loop off' : 'Turn loop on'}
	onclick={() => onchange(!loop)}
	{disabled}
>
	{#snippet child({ props })}
		<Button
			{...props}
			variant="ghost"
			size="icon"
			class="shrink-0"
			aria-label="Loop"
			aria-pressed={loop}
			{disabled}
		>
			{#if loop}
				<Repeat aria-hidden="true" />
			{:else}
				<RepeatOff aria-hidden="true" />
			{/if}
		</Button>
	{/snippet}
</SimpleTooltip>
