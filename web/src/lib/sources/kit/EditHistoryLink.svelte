<!--
	The pencil of a post that was edited: a button like the one that ends a "Replying to" line
	(`PostContext.svelte`), which opens the post's edit history in a new tab. Its tooltip says
	that the post was edited, and its name also where it leads; nothing else in the post does.
-->
<script lang="ts">
	import Pencil from '@lucide/svelte/icons/pencil';

	import SimpleTooltip from '#lib/components/SimpleTooltip.svelte';
	import { Button } from '#lib/components/ui/button/index.ts';

	interface Props {
		/** The page of the post's versions, `http(s)` only (`httpUrl` in `link.ts`). */
		href: string;
	}

	let { href }: Props = $props();
</script>

<SimpleTooltip content="Edited">
	{#snippet child({ props: { type: _button, ...props } })}
		<!-- `type` is meant for a <button> trigger; this one is a link. -->
		<Button
			{...props}
			{href}
			target="_blank"
			rel="noopener noreferrer"
			variant="ghost"
			size="icon-xs"
			class="text-muted-foreground"
			aria-label="Edited, open edit history"
		>
			<Pencil aria-hidden="true" />
		</Button>
	{/snippet}
</SimpleTooltip>
