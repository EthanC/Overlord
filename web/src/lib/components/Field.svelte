<!--
	A labelled form control with optional help text (`{id}-help`, for `aria-describedby`). The
	label has the id `{id}-label`, for a `group` of controls to name with `aria-labelledby`.
-->
<script lang="ts">
	import type { Snippet } from 'svelte';

	import { Label } from '#lib/components/ui/label/index.ts';
	import { cn } from '#lib/utils.ts';

	interface Props {
		/** Id of the control the label points at. */
		id: string;
		label: string;
		help?: string | null;
		required?: boolean;
		/** The control is a group (such as `ChoiceCards`) named by `{id}-label`, not one control. */
		group?: boolean;
		/** One of several fields on a line headed by its row: a smaller, muted label. */
		sub?: boolean;
		children: Snippet;
	}

	let { id, label, help, required = false, group = false, sub = false, children }: Props = $props();
</script>

<div class={cn('flex flex-col', sub ? 'min-w-0 gap-1.5' : 'gap-2')}>
	<Label
		id="{id}-label"
		for={group ? undefined : id}
		class={sub ? 'text-xs font-normal text-muted-foreground' : undefined}
	>
		{label}{#if required}<span class="text-destructive" aria-hidden="true">*</span>{/if}
	</Label>
	{@render children()}
	{#if help}
		<p id="{id}-help" class="text-xs text-muted-foreground">{help}</p>
	{/if}
</div>
