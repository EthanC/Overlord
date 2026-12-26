<!-- A code block of formatted text (`RichText`): a header with the language (if labelled) and a
     copy button, then the code, whitespace kept, scrolling sideways and past 20rem down. Code in a
     language lowlight knows is highlighted (`highlight.ts`) once lowlight has loaded; until then,
     and for other code, it is plain. The text, and so the block's size, is the same either way. -->
<script lang="ts">
	import Check from '@lucide/svelte/icons/check';
	import Copy from '@lucide/svelte/icons/copy';

	import SimpleTooltip from '#lib/components/SimpleTooltip.svelte';
	import { Button } from '#lib/components/ui/button/index.ts';
	import { toasts } from '#lib/toasts.ts';
	import { copyText } from './clipboard';
	import { highlightCode, highlighterLoaded, loadHighlighter } from './highlight';

	interface Props {
		text: string;
		language?: string;
	}

	let { text, language }: Props = $props();

	/** How long the button shows a check mark after copying. */
	const COPIED_MS = 2000;

	let copied = $state(false);
	let timer: ReturnType<typeof setTimeout> | undefined;

	$effect(() => () => clearTimeout(timer));

	let highlighter = $state(highlighterLoaded());
	const tokens = $derived(highlighter && language ? highlightCode(text, language) : undefined);

	$effect(() => {
		if (highlighter || !language) return;
		let live = true;
		void loadHighlighter().then((loaded) => {
			if (live && loaded) highlighter = true;
		});
		return () => {
			live = false;
		};
	});

	async function copy() {
		if (!(await copyText(text))) {
			toasts.error('Could not copy the code.');
			return;
		}
		copied = true;
		clearTimeout(timer);
		timer = setTimeout(() => (copied = false), COPIED_MS);
	}
</script>

<div class="min-w-0 overflow-hidden rounded-md bg-muted text-foreground">
	<div class="flex h-7 items-center gap-2 border-b border-border ps-3 pe-0.5">
		<span class="min-w-0 flex-1 truncate font-mono text-xs text-muted-foreground">
			{language ?? ''}
		</span>
		<SimpleTooltip content={copied ? 'Copied' : 'Copy code'} onclick={copy}>
			{#snippet child({ props })}
				<Button
					{...props}
					variant="ghost"
					size="icon-xs"
					class="text-muted-foreground"
					aria-label={copied ? 'Copied' : 'Copy code'}
				>
					{#if copied}
						<Check class="text-success" aria-hidden="true" />
					{:else}
						<Copy aria-hidden="true" />
					{/if}
				</Button>
			{/snippet}
		</SimpleTooltip>
		<span class="sr-only" aria-live="polite">{copied ? 'Copied to the clipboard' : ''}</span>
	</div>
	<!-- Focusable so that the keyboard can scroll a wide or long block. -->
	<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
	<pre
		tabindex="0"
		role="region"
		aria-label={language ? `${language} code` : 'Code'}
		class="max-h-80 overflow-auto px-3 py-2 font-mono text-[0.8125em] leading-relaxed outline-none focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:ring-inset"
	><code
			>{#if tokens}{#each tokens as token, index (index)}{#if token.class}<span class={token.class}
							>{token.text}</span
						>{:else}{token.text}{/if}{/each}{:else}{text}{/if}</code
		></pre>
</div>
