<!-- Wraps an author's name and handle in a link to their profile that opens in a new tab; in a
     plain <span> without one. Give the name and the handle each their own `hover:underline`, so
     only the one pointed at underlines (a `truncate`d handle in small text also needs `-mb-1 pb-1`,
     or its overflow clips the underline). With `person`, whoever they are, resting on it previews
     their profile (`profile-preview.svelte.ts`). -->
<script lang="ts">
	import type { Snippet } from 'svelte';

	import { cn } from '#lib/utils.ts';
	import type { ShownUser } from './post-context';
	import { useProfilePreview } from './profile-preview.svelte.ts';

	interface Props {
		/** `http(s)` only (`httpUrl` in `link.ts`). */
		href?: string;
		/** Whose profile resting on it previews; none without it. */
		person?: ShownUser;
		class?: string;
		children: Snippet;
	}

	let { href, person, class: className, children }: Props = $props();

	const preview = useProfilePreview();
</script>

{#if href}
	<a
		{href}
		target="_blank"
		rel="noopener noreferrer"
		class={cn('rounded-sm', className)}
		{@attach preview(() => person)}
	>
		{@render children()}
	</a>
{:else}
	<span class={className} {@attach preview(() => person)}>{@render children()}</span>
{/if}
