<!--
	What a source configuration uses of its source's limit (`ConfigBudget`, from
	`POST /sources/{id}/check`): the count against the limit, a bar, and what the
	configuration comes to (for X Search, the search string) in a code block. When the
	budget is `editable`, the code block is a text area: `onedit` gets each change and
	`ondone` the end of editing (blur, or Enter, which adds no line break). While editing,
	it shows `draft` instead of the budget's text. Spell checkers keep out of it: the browser's
	(`spellcheck`), and Grammarly's and Harper's (`data-enable-grammarly`, the one opt-out
	Harper reads on a text area).
-->
<script lang="ts">
	import type { ConfigBudget } from '#lib/api/types.ts';
	import { overBudget } from '#lib/sources/config.ts';
	import { cn } from '#lib/utils.ts';

	interface Props {
		budget: ConfigBudget;
		/** The text being edited; `null` shows the budget's own. */
		draft?: string | null;
		onedit?: (text: string) => void;
		ondone?: () => void;
		class?: string;
	}

	let { budget, draft = null, onedit, ondone, class: className }: Props = $props();

	const uid = $props.id();
	const over = $derived(overBudget(budget));
	const fraction = $derived(budget.limit > 0 ? Math.min(budget.used / budget.limit, 1) : 1);
	const editable = $derived(budget.editable && onedit !== undefined);

	function keydown(event: KeyboardEvent) {
		if (event.key !== 'Enter' || event.isComposing) return;
		event.preventDefault();
		ondone?.();
	}
</script>

<div class={cn('flex flex-col gap-2 rounded-md bg-muted/60 px-3 py-2', className)}>
	<div class="flex items-baseline justify-between gap-2 text-xs">
		<span id="{uid}-label" class="font-medium">{budget.label}</span>
		<span class={cn('text-muted-foreground type-figure', over > 0 && 'text-destructive')}>
			{budget.used} / {budget.limit} characters
		</span>
	</div>
	<div class="h-1 overflow-hidden rounded-full bg-muted-foreground/15" aria-hidden="true">
		<div
			class={cn(
				'h-full origin-left rounded-full transition-transform motion-reduce:transition-none',
				over > 0 ? 'bg-destructive' : 'bg-primary'
			)}
			style:transform="scaleX({fraction})"
		></div>
	</div>
	{#if editable}
		<textarea
			class="field-sizing-content min-h-9 w-full resize-none rounded-md border border-input bg-background px-2.5 py-2 font-mono text-xs wrap-anywhere outline-none placeholder:text-muted-foreground focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/50 aria-invalid:border-destructive"
			aria-labelledby="{uid}-label"
			aria-describedby="{uid}-status"
			aria-invalid={over > 0}
			spellcheck="false"
			autocomplete="off"
			data-enable-grammarly="false"
			placeholder="Type a search, or fill in the fields above"
			value={draft ?? budget.text}
			oninput={(event) => onedit?.(event.currentTarget.value)}
			onblur={() => ondone?.()}
			onkeydown={keydown}
		></textarea>
	{:else if budget.text}
		<code class="block rounded-md bg-background px-2.5 py-2 font-mono text-xs wrap-anywhere">
			{budget.text}
		</code>
	{/if}
	<p
		id="{uid}-status"
		role="status"
		class={cn('text-xs text-destructive', over === 0 && 'sr-only')}
	>
		{#if over > 0}
			{over}
			{over === 1 ? 'character' : 'characters'} over the limit. Shorten the search to save.
		{/if}
	</p>
</div>
