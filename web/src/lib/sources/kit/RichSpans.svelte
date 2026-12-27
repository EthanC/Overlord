<!-- Inline formatted text (a paragraph's or heading's spans, from `feedText` in `rich-text.ts`):
     spans that are bold, italic, underlined, struck through, inline code and/or a link, in any
     mix, with emoji as Twemoji pictures (`EmojiText`; not in inline code). A span that its
     feed's search found (`match`, set by `markMatches` in `match.ts`) is marked
     (`Mark`). A span that states a time (`time`: "6 hours ago") is a `<time>` that tells the
     date and time in a tooltip, as a post's timestamp does; it looks like the text around
     it. A link that is an `@mention` (`mention`) previews the profile of whom it names when it is
     rested on (`profile-preview.svelte.ts`). A span with a picture (`icon`: a hashtag's
     hashflag) has it after its text (`TextIcon`), on the line its last character is on. A link to an email address (`mailto:`) is left to the
     browser, in a new tab like any other, so that webmail does not take the dashboard's. Text only, never HTML. The
     template has whitespace only at the edges of tags and blocks, where Svelte drops it: between two it would show
     between spans. -->
<script lang="ts">
	import SimpleTooltip from '#lib/components/SimpleTooltip.svelte';
	import EmojiText from '#lib/emoji/EmojiText.svelte';
	import { formatDateTime } from '#lib/time.svelte.ts';
	import { cn } from '#lib/utils.ts';
	import Mark from './Mark.svelte';
	import { mentionedUser } from './profile';
	import { useProfilePreview } from './profile-preview.svelte.ts';
	import type { ShownSpan } from './rich-text';
	import TextIcon from './TextIcon.svelte';

	interface Props {
		spans: readonly ShownSpan[];
	}

	let { spans }: Props = $props();

	const preview = useProfilePreview();

	/** The element for a span's strongest mark; its other marks are classes on it. */
	function tag(span: ShownSpan): string | undefined {
		if (span.code) return 'code';
		if (span.bold) return 'strong';
		if (span.italic) return 'em';
		if (span.strike) return 's';
		if (span.underline) return 'u';
		return undefined;
	}

	/** `text` cut before its last character, which a picture after it must not be parted from. */
	function lastApart(text: string): [string, string] {
		const last = /\P{M}\p{M}*$/u.exec(text)?.[0] ?? '';
		return [text.slice(0, text.length - last.length), last];
	}

	function classes(span: ShownSpan): string {
		return cn(
			span.bold && 'font-semibold',
			span.italic && 'italic',
			// Both lines in one `text-decoration-line`, which `underline` and `line-through` each set.
			span.underline && span.strike
				? '[text-decoration-line:underline_line-through]'
				: span.underline
					? 'underline'
					: span.strike && 'line-through',
			span.code &&
				'rounded-sm bg-muted px-1 py-px font-mono text-[0.875em] whitespace-pre-wrap [box-decoration-break:clone]'
		);
	}
</script>

{#snippet plain(span: ShownSpan, text: string)}
	{#if span.code}
		{text}
	{:else if span.match}
		<Mark {text} />
	{:else}
		<EmojiText {text} />
	{/if}
{/snippet}

{#snippet text(span: ShownSpan)}
	{#if span.icon}
		{const [start, last] = $derived(lastApart(span.text))}
		{#if start}{@render plain(span, start)}{/if}<span class="whitespace-nowrap">
			{@render plain(span, last)}<TextIcon icon={span.icon} />
		</span>
	{:else}
		{@render plain(span, span.text)}
	{/if}
{/snippet}

{#snippet marked(span: ShownSpan)}
	{const element = $derived(tag(span))}
	{#if element}
		<svelte:element this={element} class={classes(span)}>
			{@render text(span)}
		</svelte:element>
	{:else}
		{@render text(span)}
	{/if}
{/snippet}

<!-- No tab stop: the text already reads the time (as a post's timestamp without a link).
     `type` is meant for a <button> trigger; a <time> has none. -->
{#snippet timed(span: ShownSpan)}
	{#if span.time}
		<SimpleTooltip content={formatDateTime(span.time)} tabindex={-1}>
			{#snippet child({ props: { type: _button, ...props } })}
				<time {...props} datetime={span.time}>
					{@render marked(span)}
				</time>
			{/snippet}
		</SimpleTooltip>
	{:else}
		{@render marked(span)}
	{/if}
{/snippet}

{#each spans as span, index (index)}
	{#if span.link}
		<a
			href={span.link}
			target="_blank"
			rel="noopener noreferrer"
			class="rounded-xs font-medium text-info underline-offset-2 hover:underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
			{@attach preview(() => mentionedUser(span))}
		>
			{@render timed(span)}
		</a>
	{:else}
		{@render timed(span)}
	{/if}
{/each}
