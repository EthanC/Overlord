<!-- Wraps an author's name and handle in a link to their profile that opens in a new tab; in a
     plain <span> without one. Give the name and the handle each their own `hover:underline`, so
     only the one pointed at underlines (a `truncate`d handle in small text also needs `-mb-1 pb-1`,
     or its overflow clips the underline). With `person`, whoever they are, resting on it previews
     their profile (`profile-preview.svelte.ts`). A person's badges stand beside the link, not in it
     (`UserBadges`: one may be a link of its own), so a name and a handle with badges between them
     are a link each: give the second `tabindex={-1}`, since the keyboard needs one stop for both. -->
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
		/** `-1` where another link to the same profile is the keyboard's stop. */
		tabindex?: number;
		class?: string;
		children: Snippet;
	}

	let { href, person, tabindex, class: className, children }: Props = $props();

	const preview = useProfilePreview();
</script>

{#if href}
	<a
		{href}
		{tabindex}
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
