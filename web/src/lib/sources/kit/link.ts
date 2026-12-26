// Links on posts: a payload's `http(s)` URL, and the attachment that opens a post's link when
// it is clicked anywhere outside its own links and controls (`{@attach postLink(url)}`).

import type { Attachment } from 'svelte/attachments';

/** Whether `url` is `http(s)`. */
export function isHttp(url: string): boolean {
	try {
		const { protocol } = new URL(url);
		return protocol === 'https:' || protocol === 'http:';
	} catch {
		return false;
	}
}

/** `value` trimmed when it is an `http(s)` URL, else `undefined`. */
export function httpUrl(value: unknown): string | undefined {
	const url = typeof value === 'string' ? value.trim() : '';
	return url && isHttp(url) ? url : undefined;
}

/**
 * Elements that handle a click themselves, so it does not open the post: links, controls,
 * players and groups of them (galleries and their tiles' controls).
 */
const INTERACTIVE = [
	'a[href]',
	'button',
	'input',
	'select',
	'textarea',
	'summary',
	'label',
	'video',
	'audio',
	'[role="button"]',
	'[role="link"]',
	'[role="slider"]',
	'[role="group"]',
	'[contenteditable]:not([contenteditable="false"])'
].join(',');

/** Marks the element a post link is attached to, so a post inside a post opens its own. */
const POST_ATTRIBUTE = 'data-post-link';

/**
 * Whether `event`, a click inside `post`, should open the post's link: not on something that
 * handles clicks, not inside another linked post within it, not already handled, and not the
 * end of selecting text.
 */
export function opensPost(event: MouseEvent, post: Element): boolean {
	if (event.defaultPrevented) return false;
	const target = event.target;
	if (!(target instanceof Element) || !post.contains(target)) return false;
	const control = target.closest(INTERACTIVE);
	if (control && post.contains(control)) return false;
	const inner = target.closest(`[${POST_ATTRIBUTE}]`);
	if (inner && inner !== post) return false;
	const selection = post.ownerDocument.getSelection();
	return !selection || selection.isCollapsed || !post.contains(selection.anchorNode);
}

/**
 * Opens `url` in a new tab when the element is clicked (or middle-clicked) where `opensPost`
 * allows. Not reachable by keyboard: give the post a real link to the same URL too (its
 * timestamp). Does nothing without a URL.
 */
export function postLink(url: string | undefined): Attachment<HTMLElement> {
	return (node) => {
		if (!url) return;
		node.setAttribute(POST_ATTRIBUTE, '');
		const open = (event: MouseEvent) => {
			// The primary button for `click`, the middle one for `auxclick`.
			if (event.button !== (event.type === 'click' ? 0 : 1)) return;
			if (!opensPost(event, node)) return;
			window.open(url, '_blank', 'noopener,noreferrer');
		};
		node.addEventListener('click', open);
		node.addEventListener('auxclick', open);
		return () => {
			node.removeAttribute(POST_ATTRIBUTE);
			node.removeEventListener('click', open);
			node.removeEventListener('auxclick', open);
		};
	};
}
