import { afterEach, describe, expect, it, vi } from 'vitest';

import { httpUrl, opensPost, postLink } from './link';

describe('httpUrl', () => {
	it('keeps trimmed http(s) URLs only', () => {
		expect(httpUrl(' https://example.com/a ')).toBe('https://example.com/a');
		expect(httpUrl('http://example.com')).toBe('http://example.com');
		expect(httpUrl('javascript:alert(1)')).toBeUndefined();
		expect(httpUrl('/posts/1')).toBeUndefined();
		expect(httpUrl('')).toBeUndefined();
		expect(httpUrl(42)).toBeUndefined();
		expect(httpUrl(undefined)).toBeUndefined();
	});
});

const get = (id: string) => document.getElementById(id)!;

/**
 * A post with a paragraph, a link, a button, a gallery tile and a quoted post inside it, which
 * holds the post it quotes in turn.
 */
function renderPost() {
	document.body.innerHTML = `
		<article id="post" data-post-link>
			<p id="text">Hello <strong id="bold">there</strong></p>
			<a id="link" href="https://example.com">a link</a>
			<button id="button"><svg id="icon"></svg></button>
			<div role="group"><span id="tile"></span></div>
			<section id="quote" data-post-link>
				<p id="quoted">Quoted</p>
				<section id="nested" data-post-link><p id="innermost">Quoted by the quoted</p></section>
			</section>
		</article>`;
	return get('post');
}

/** A click event dispatched on `target`, as `opensPost` sees it at `post`. */
function clickOn(target: Element, post: Element, init: MouseEventInit = {}): boolean {
	let result: boolean | undefined;
	const listener = (event: Event) => (result = opensPost(event as MouseEvent, post));
	post.addEventListener('click', listener);
	target.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true, ...init }));
	post.removeEventListener('click', listener);
	return result!;
}

describe('opensPost', () => {
	afterEach(() => {
		document.getSelection()?.removeAllRanges();
		document.body.innerHTML = '';
	});

	it('opens on the post and its text', () => {
		const post = renderPost();
		expect(clickOn(post, post)).toBe(true);
		expect(clickOn(get('text'), post)).toBe(true);
		expect(clickOn(get('bold'), post)).toBe(true);
	});

	it('leaves links, controls and galleries alone', () => {
		const post = renderPost();
		expect(clickOn(get('link'), post)).toBe(false);
		expect(clickOn(get('icon'), post)).toBe(false);
		expect(clickOn(get('tile'), post)).toBe(false);
	});

	it('leaves a linked post inside the post to itself', () => {
		const post = renderPost();
		expect(clickOn(get('quoted'), post)).toBe(false);
		expect(clickOn(get('quoted'), get('quote'))).toBe(true);
	});

	it('opens only the innermost of three linked posts', () => {
		const post = renderPost();
		expect(clickOn(get('innermost'), post)).toBe(false);
		expect(clickOn(get('innermost'), get('quote'))).toBe(false);
		expect(clickOn(get('innermost'), get('nested'))).toBe(true);
	});

	it('does not open a handled click or after selecting text', () => {
		const post = renderPost();
		get('text').addEventListener('click', (event) => event.preventDefault());
		expect(clickOn(get('text'), post)).toBe(false);

		const range = document.createRange();
		range.selectNodeContents(get('quoted'));
		document.getSelection()!.addRange(range);
		expect(clickOn(post, post)).toBe(false);
	});
});

describe('postLink', () => {
	afterEach(() => {
		vi.restoreAllMocks();
		document.body.innerHTML = '';
	});

	it('opens the link in a new tab on a primary or middle click', () => {
		const open = vi.spyOn(window, 'open').mockReturnValue(null);
		const node = document.createElement('div');
		const child = document.createElement('p');
		node.append(child);
		document.body.append(node);
		const cleanup = postLink('https://example.com/p/1')(node);
		expect(node.hasAttribute('data-post-link')).toBe(true);

		child.dispatchEvent(new MouseEvent('click', { bubbles: true, button: 0 }));
		child.dispatchEvent(new MouseEvent('auxclick', { bubbles: true, button: 1 }));
		child.dispatchEvent(new MouseEvent('auxclick', { bubbles: true, button: 2 }));
		expect(open).toHaveBeenCalledTimes(2);
		expect(open).toHaveBeenCalledWith('https://example.com/p/1', '_blank', 'noopener,noreferrer');

		if (typeof cleanup === 'function') cleanup();
		expect(node.hasAttribute('data-post-link')).toBe(false);
		child.dispatchEvent(new MouseEvent('click', { bubbles: true, button: 0 }));
		expect(open).toHaveBeenCalledTimes(2);
	});

	it('does nothing without a link', () => {
		const node = document.createElement('div');
		expect(postLink(undefined)(node)).toBeUndefined();
		expect(node.hasAttribute('data-post-link')).toBe(false);
	});
});
