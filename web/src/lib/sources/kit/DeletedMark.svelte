<!--
	The trash can of a post that was deleted at its source and that the feed still holds: the icon
	of a "Replying to" or "Reposted by" line (`PostContext.svelte`), in the same square. It links
	nowhere, there being nothing left to open. Its tooltip says what it means.
-->
<script lang="ts">
	import Trash2 from '@lucide/svelte/icons/trash-2';

	import SimpleTooltip from '#lib/components/SimpleTooltip.svelte';
</script>

<SimpleTooltip content="Deleted" tabindex={-1}>
	{#snippet child({ props: { type: _button, ...props } })}
		<!-- `type` is meant for a <button> trigger; this one is an image. -->
		<span
			{...props}
			role="img"
			aria-label="Deleted"
			class="flex size-6 items-center justify-center text-muted-foreground"
		>
			<Trash2 class="size-3" aria-hidden="true" />
		</span>
	{/snippet}
</SimpleTooltip>
