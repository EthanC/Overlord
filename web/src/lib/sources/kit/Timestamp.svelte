<!-- Compact, self-updating relative time ("5m") with the full date on hover. With `href` (the
     post's link), a link that opens the post in a new tab. -->
<script lang="ts">
	import SimpleTooltip from '#lib/components/SimpleTooltip.svelte';
	import { clock, formatAge, formatDateTime, formatRelative } from '#lib/time.svelte.ts';

	interface Props {
		iso: string;
		/** The post's link, `http(s)` only (`httpUrl` in `link.ts`). */
		href?: string;
		class?: string;
	}

	let { iso, href, class: className }: Props = $props();

	const full = $derived(formatDateTime(iso));
	const classes = $derived(['shrink-0 type-figure text-dim-foreground', className]);
</script>

<!-- Not a tab stop without a link: a feed has many timestamps, and the label already reads the
     time. With one it is the keyboard's way to the post. -->
<SimpleTooltip content={full} tabindex={href ? 0 : -1}>
	{#snippet child({ props: { type: _button, ...props } })}
		<!-- `type` is meant for a <button> trigger; this element has none. -->
		{#if href}
			<a
				{...props}
				{href}
				target="_blank"
				rel="noopener noreferrer"
				aria-label="Open post, {formatRelative(iso, clock.now)}"
				class={[classes, 'rounded-sm hover:text-muted-foreground']}
			>
				<time datetime={iso}>{formatAge(iso, clock.now)}</time>
			</a>
		{:else}
			<time {...props} datetime={iso} aria-label={formatRelative(iso, clock.now)} class={classes}>
				{formatAge(iso, clock.now)}
			</time>
		{/if}
	{/snippet}
</SimpleTooltip>
