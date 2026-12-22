<!-- Wraps an author's name and handle in a link to their profile that opens in a new tab; in a
     plain <span> without one. Give the name and the handle each their own `hover:underline`, so
     only the one pointed at underlines (a `truncate`d handle in small text also needs `-mb-1 pb-1`,
     or its overflow clips the underline). -->
<script lang="ts">
	import type { Snippet } from 'svelte';

	import { cn } from '#lib/utils.ts';

	interface Props {
		/** `http(s)` only (`httpUrl` in `link.ts`). */
		href?: string;
		class?: string;
		children: Snippet;
	}

	let { href, class: className, children }: Props = $props();
</script>

{#if href}
	<a {href} target="_blank" rel="noopener noreferrer" class={cn('rounded-sm', className)}>
		{@render children()}
	</a>
{:else}
	<span class={className}>{@render children()}</span>
{/if}
