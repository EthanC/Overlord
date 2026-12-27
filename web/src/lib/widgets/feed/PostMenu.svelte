<!--
	The context menu of a feed's posts, in place of the browser's: copy the post's link, copy its
	text (the one it shows: its translation, or the text as written). An item that is no post (its
	source's `linkTo` says what its link is to) has its link alone, named for that: "Copy
	repository link". One menu serves the whole list (a menu per row would cost every row a Bits
	UI state): the list is its trigger, and the row under the pointer, found as the menu opens, is
	the post it acts on. On a link in a post (a mention, a hashtag, a person's name), on a picture
	or video, and outside a row (the list's footer), the browser's own menu shows, so a link opens
	in a new tab from it and media is copied and saved. It opens on a right click, the keyboard's
	context menu key and a long press on touch screens.
-->
<script lang="ts">
	import Copy from '@lucide/svelte/icons/copy';
	import Link from '@lucide/svelte/icons/link';
	import type { Snippet } from 'svelte';

	import type { FeedItem } from '#lib/api/types.ts';
	import * as ContextMenu from '#lib/components/ui/context-menu/index.ts';
	import { copyText } from '#lib/sources/kit/clipboard.ts';
	import { useTranslations } from '#lib/sources/kit/translated.svelte.ts';
	import type { SourceDefinition } from '#lib/sources/types.ts';
	import { toasts } from '#lib/toasts.ts';
	import { postCopy, rowIdAt, type PostCopy } from './post-menu';

	interface Props {
		/** The list's items, to find the one a row shows. */
		items: readonly FeedItem[];
		/** What an item's link is to, when the source's items are not posts (`SourceDefinition`). */
		linkTo?: SourceDefinition['linkTo'];
		/** The list; spread `props` onto its element, which becomes the menu's trigger. */
		children: Snippet<[{ props: Record<string, unknown> }]>;
	}

	let { items, linkTo, children }: Props = $props();

	/** Which text each post of the widget shows: its translation, or the text as written. */
	const translations = useTranslations();

	/** The item the menu was opened on; `null` on a link or media and outside a post. */
	let item = $state.raw<FeedItem | null>(null);
	/** What the menu copies of it: its text as it shows when the menu's entry is picked. */
	const post = $derived<PostCopy | null>(item ? postCopy(item, translations.shows(item.id)) : null);
	/** The element focused before the menu opened, to return to when it closes. */
	let returnFocus: HTMLElement | null = null;
	let open = $state(false);
	let content = $state<HTMLElement | null>(null);

	// The trigger focuses the menu as it opens, before the menu's first mount: focus it once it
	// is there, so the arrow keys move through it (and Enter does not follow a focused link).
	$effect(() => {
		if (open && content && !content.contains(document.activeElement)) {
			content.focus({ preventScroll: true });
		}
	});

	/**
	 * Finds the post the menu is about to open on. Runs in the capture phase, before the trigger
	 * reads `disabled`: without a post the menu stays shut and the browser's shows.
	 */
	function target(event: Event) {
		const list = event.currentTarget;
		if (!(list instanceof Element)) return;
		const id = rowIdAt(event.target, list);
		item = (id === null ? undefined : items.find((candidate) => candidate.id === id)) ?? null;
		returnFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null;
	}

	/** A touch or pen press may be a long press, which opens the menu without a `contextmenu`. */
	function onpointerdown(event: PointerEvent) {
		if (event.pointerType !== 'mouse') target(event);
	}

	async function copy(text: string, what: 'Link' | 'Text') {
		if (await copyText(text)) toasts.success(`${what} copied`);
		else toasts.error(`Could not copy the ${what.toLowerCase()}.`);
	}

	/** Gives focus back to where it was (a link in the post, say) rather than to the list. */
	function restoreFocus(event: Event) {
		event.preventDefault();
		if (returnFocus?.isConnected) returnFocus.focus({ preventScroll: true });
		returnFocus = null;
	}
</script>

<ContextMenu.Root bind:open>
	<ContextMenu.Trigger
		disabled={!post}
		oncontextmenucapture={target}
		onpointerdowncapture={onpointerdown}
	>
		{#snippet child({ props })}
			<!-- The shadcn trigger's `select-none` would keep the posts' text from being selected. -->
			{@render children({ props: { ...props, class: undefined } })}
		{/snippet}
	</ContextMenu.Trigger>
	<ContextMenu.Content bind:ref={content} class="min-w-44" onCloseAutoFocus={restoreFocus}>
		<ContextMenu.Item disabled={!post?.link} onSelect={() => post?.link && copy(post.link, 'Link')}>
			<Link aria-hidden="true" />
			Copy {(item && linkTo?.(item)) ?? 'post'} link
		</ContextMenu.Item>
		{#if !linkTo}
			<ContextMenu.Item
				disabled={!post?.text}
				onSelect={() => post?.text && copy(post.text, 'Text')}
			>
				<Copy aria-hidden="true" />
				Copy post text
			</ContextMenu.Item>
		{/if}
	</ContextMenu.Content>
</ContextMenu.Root>
