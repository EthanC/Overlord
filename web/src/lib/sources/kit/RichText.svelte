<!-- Formatted text (read with `feedText` in `rich-text.ts`): paragraphs, headings, bulleted and
     numbered lists (nested), block quotes and code blocks (`CodeBlock`), their text formatted
     inline by `RichSpans`. Text only, never HTML. -->
<script lang="ts">
	import { cn } from '#lib/utils.ts';
	import CodeBlock from './CodeBlock.svelte';
	import type { HeadingLevel, ShownBlock } from './rich-text';
	import RichSpans from './RichSpans.svelte';

	interface Props {
		blocks: readonly ShownBlock[];
		/** The language the text is in (a BCP 47 tag), where it is known and not the page's. */
		lang?: string;
		class?: string;
	}

	let { blocks, lang, class: className }: Props = $props();

	/** Widget titles are `<h2>`, so a post's headings start at `<h3>`. */
	const headingTag = (level: HeadingLevel) => `h${Math.min(level + 2, 6)}`;

	/** Sizes relative to the text around, so headings in a quoted post stay small. */
	const HEADING_SIZE: Record<HeadingLevel, string> = {
		1: 'text-[1.25em] leading-snug',
		2: 'text-[1.125em] leading-snug',
		3: '',
		4: '',
		5: '',
		6: ''
	};

	/** Bullets by depth: disc, circle, then square. */
	const BULLETS = ['list-disc', 'list-[circle]', 'list-[square]'];
</script>

{#snippet blockList(blocks: readonly ShownBlock[], depth: number)}
	{#each blocks as block, index (index)}
		{#if block.type === 'paragraph'}
			<p class="whitespace-pre-line"><RichSpans spans={block.spans} /></p>
		{:else if block.type === 'heading'}
			<svelte:element
				this={headingTag(block.level)}
				class={cn('font-semibold whitespace-pre-line', HEADING_SIZE[block.level])}
			>
				<RichSpans spans={block.spans} />
			</svelte:element>
		{:else if block.type === 'list'}
			<svelte:element
				this={block.ordered ? 'ol' : 'ul'}
				start={block.ordered ? block.start : undefined}
				class={cn(
					'space-y-1 ps-5 marker:text-muted-foreground',
					block.ordered ? 'list-decimal' : BULLETS[Math.min(depth, BULLETS.length - 1)]
				)}
			>
				{#each block.items as item, itemIndex (itemIndex)}
					<li class="space-y-1 ps-0.5">{@render blockList(item, depth + 1)}</li>
				{/each}
			</svelte:element>
		{:else if block.type === 'blockquote'}
			<blockquote
				class="space-y-2 border-s-2 border-muted-foreground/40 ps-3 text-muted-foreground"
			>
				{@render blockList(block.blocks, depth)}
			</blockquote>
		{:else}
			<CodeBlock text={block.text} language={block.language} />
		{/if}
	{/each}
{/snippet}

<div {lang} class={cn('min-w-0 space-y-2', className)}>{@render blockList(blocks, 0)}</div>
