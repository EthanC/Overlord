<!--
	The body of a widget that shows a feed's data, around what the widget draws of it: every
	state in which there is nothing to draw, each a `Report`. No store: the widget has no data
	source (or `missing`, when it has one it cannot show). Nothing loaded yet: the spinner.
	Nothing to show: `emptyText`, or why loading failed, with Retry. A failing source, or a
	failed reload, is reported above what the store still holds, which stays; so is what stalls a
	source (a rate limit), as a plain line: nothing failed. With something to show, `children`
	draws it, in a column as tall as the widget.
-->
<script lang="ts" generics="S extends LiveStore">
	import type { Snippet } from 'svelte';
	import type { ClassValue } from 'svelte/elements';

	import { Button } from '#lib/components/ui/button/index.ts';
	import { Spinner } from '#lib/components/ui/spinner/index.ts';
	import type { LiveStore } from '#lib/feeds/live.svelte.ts';
	import { formatZonedTime } from '#lib/time.svelte.ts';
	import { cn } from '#lib/utils.ts';
	import Report from './Report.svelte';

	interface Props {
		/** The store of the widget's feed; `null` when it has no feed it can show. */
		store: S | null;
		/** Whether the store holds nothing the widget shows. */
		empty: boolean;
		/** What the widget says while its feed has nothing to show. */
		emptyText: string;
		/** What it says without a store, when that is not for want of a data source. */
		missing?: string;
		/** For the column around `children`. */
		class?: ClassValue;
		/** What the widget draws of the store, which has something to show. */
		children: Snippet<[S]>;
	}

	let { store, empty, emptyText, missing, class: className, children }: Props = $props();

	const failing = $derived(store?.status?.state === 'error');
	/** The status of a stalled source. */
	const stalled = $derived(store?.status?.state === 'warning' ? store.status : null);
</script>

{#if !store}
	<Report>{missing ?? 'This widget has no data source. Open its settings to choose one.'}</Report>
{:else}
	<div class={cn('flex h-full flex-col', className)}>
		{#if failing || (store.error && !empty)}
			<!-- Above what the store holds, which stays. -->
			<Report tone="error" at={failing ? store.status?.updated_at : null} class="shrink-0">
				{failing ? (store.status?.message ?? 'The source is failing.') : store.error}
				{#if failing}Retrying automatically.{/if}
			</Report>
		{/if}
		{#if stalled}
			<Report class="shrink-0">
				{stalled.message ?? 'The source is stalled.'}
				{#if stalled.due_at}Expected to reset at {formatZonedTime(Date.parse(stalled.due_at))}.{/if}
			</Report>
		{/if}

		{#if store.loading && empty}
			<div class="flex min-h-0 flex-1 items-center justify-center" role="status">
				<Spinner class="size-5 text-muted-foreground" />
			</div>
		{:else if empty}
			{#if store.error}
				<Report tone="error">
					{store.error}
					{#snippet action()}
						<Button variant="outline" size="sm" onclick={() => store.refresh()}>Retry</Button>
					{/snippet}
				</Report>
			{:else}
				<Report>{emptyText}</Report>
			{/if}
		{:else}
			{@render children(store)}
		{/if}
	</div>
{/if}
