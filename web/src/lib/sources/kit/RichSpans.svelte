<!-- Inline formatted text (a paragraph's or heading's spans, from `feedText` in `rich-text.ts`):
     spans that are bold, italic, underlined, struck through, inline code and/or a link, in any
     mix, with emoji as Twemoji pictures (`EmojiText`; not in inline code). A span that its
     feed's search found (`match`, set by `markMatches` in `match.ts`) is marked
     (`Mark`). Text only, never HTML. The
     template is kept on few lines on purpose: whitespace between tags would show between
     spans. -->
<script lang="ts">
	import EmojiText from '#lib/emoji/EmojiText.svelte';
	import { cn } from '#lib/utils.ts';
	import Mark from './Mark.svelte';
	import type { ShownSpan } from './rich-text';

	interface Props {
		spans: readonly ShownSpan[];
	}

	let { spans }: Props = $props();

	/** The element for a span's strongest mark; its other marks are classes on it. */
	function tag(span: ShownSpan): string | undefined {
		if (span.code) return 'code';
		if (span.bold) return 'strong';
		if (span.italic) return 'em';
		if (span.strike) return 's';
		if (span.underline) return 'u';
		return undefined;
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

{#snippet text(span: ShownSpan)}{#if span.code}{span.text}{:else if span.match}<Mark
			text={span.text}
		/>{:else}<EmojiText text={span.text} />{/if}{/snippet}

{#snippet marked(span: ShownSpan)}{@const element = tag(span)}{#if element}<svelte:element
			this={element}
			class={classes(span)}
		>
			{@render text(span)}
		</svelte:element>{:else}{@render text(span)}{/if}{/snippet}

{#each spans as span, index (index)}{#if span.link}<a
			href={span.link}
			target="_blank"
			rel="noopener noreferrer"
			class="rounded-xs font-medium underline decoration-current/40 underline-offset-2 transition-colors hover:decoration-current focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring"
		>
			{@render marked(span)}
		</a>{:else}{@render marked(span)}{/if}{/each}
