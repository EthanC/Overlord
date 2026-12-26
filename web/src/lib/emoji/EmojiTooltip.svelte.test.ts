import { mount, unmount, type Component } from 'svelte';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import * as Tooltip from '#lib/components/ui/tooltip/index.ts';
import EmojiTooltip from './EmojiTooltip.svelte';

let app: Record<string, unknown> | undefined;

/** Mounts the page's tooltip inside a provider, over a page of `html`. */
function show(html: string) {
	document.body.innerHTML = html;
	const Page = ((anchor: never) =>
		Tooltip.Provider(anchor, {
			children: ((inner: never) => EmojiTooltip(inner, { delay: 0 })) as never
		})) as unknown as Component;
	app = mount(Page, { target: document.body });
}

function pointAt(selector: string, init: PointerEventInit = {}) {
	document
		.querySelector(selector)!
		.dispatchEvent(
			new PointerEvent('pointerover', { bubbles: true, pointerType: 'mouse', ...init })
		);
}

const tooltip = () =>
	document.querySelector('[data-slot="tooltip-content"]:not([data-state="closed"])')?.textContent;
const settled = () => new Promise((resolve) => setTimeout(resolve, 50));

beforeEach(() => {
	// jsdom has none; the tooltip's arrow is measured with one.
	vi.stubGlobal(
		'ResizeObserver',
		class {
			observe() {}
			unobserve() {}
			disconnect() {}
		}
	);
});

afterEach(async () => {
	if (app) await unmount(app);
	app = undefined;
	document.body.replaceChildren();
	vi.unstubAllGlobals();
});

const POST = '<p id="text">Ship it <img id="a" data-emoji="🚀"><img id="b" data-emoji="🎉"></p>';

describe('EmojiTooltip', () => {
	it('names the emoji pointed at, then the next, and goes with the pointer', async () => {
		show(POST);
		pointAt('#a');
		await vi.waitFor(() => expect(tooltip()?.trim()).toBe('rocket'));
		pointAt('#b');
		await vi.waitFor(() => expect(tooltip()?.trim()).toBe('party popper'));
		pointAt('#text');
		await vi.waitFor(() => expect(tooltip()).toBeUndefined());
	});

	it('goes over what was opened since the page loaded, such as a profile preview', async () => {
		show(POST);
		pointAt('#a');
		await vi.waitFor(() => expect(tooltip()?.trim()).toBe('rocket'));
		const card = document.createElement('div');
		card.innerHTML = '<img id="c" data-emoji="🧵">';
		document.body.append(card);
		pointAt('#c');
		await vi.waitFor(() => expect(tooltip()?.trim()).toBe('thread'));
		const content = document.querySelector('[data-slot="tooltip-content"]')!;
		expect(card.compareDocumentPosition(content)).toBe(Node.DOCUMENT_POSITION_FOLLOWING);
	});

	it('goes on a press, and stays away until the emoji is left', async () => {
		show(POST);
		pointAt('#a');
		await vi.waitFor(() => expect(tooltip()?.trim()).toBe('rocket'));
		document.querySelector('#a')!.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true }));
		await vi.waitFor(() => expect(tooltip()).toBeUndefined());
		pointAt('#a');
		await settled();
		expect(tooltip()).toBeUndefined();
	});

	it('leaves a touch, a drag and what has a tooltip of its own alone', async () => {
		show('<img id="a" data-emoji="🚀"><b data-tooltip-id="t"><img id="b" data-emoji="🎉"></b>');
		pointAt('#a', { pointerType: 'touch' });
		await settled();
		expect(tooltip()).toBeUndefined();
		pointAt('#a', { buttons: 1 });
		await settled();
		expect(tooltip()).toBeUndefined();
		pointAt('#b');
		await settled();
		expect(tooltip()).toBeUndefined();
	});
});
