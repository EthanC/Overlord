import { createRawSnippet, flushSync, mount, unmount, type ComponentProps } from 'svelte';
import { afterEach, describe, expect, it } from 'vitest';

import type { FeedItem } from '#lib/api/types.ts';
import PostMenu from './PostMenu.svelte';

const item: FeedItem = {
	id: 1,
	external_id: 'e1',
	published_at: '2026-01-01T00:00:00Z',
	payload: { url: 'https://example.com/1', summary: 'starred engines/loom' }
};

let app: Record<string, unknown> | undefined;

/** The entries of the menu that a right click on the item's row opens. */
async function entries(linkTo?: ComponentProps<typeof PostMenu>['linkTo']) {
	const children = createRawSnippet<[{ props: Record<string, unknown> }]>((given) => ({
		render: () => '<ol><li data-id="1"><p>Loom</p></li></ol>',
		setup(list) {
			for (const [name, value] of Object.entries(given().props)) {
				if (typeof value !== 'function') continue;
				const capture = name.endsWith('capture');
				const type = name.slice(2, capture ? -'capture'.length : undefined);
				list.addEventListener(type, value as EventListener, { capture });
			}
		}
	}));
	app = mount(PostMenu, { target: document.body, props: { items: [item], linkTo, children } });
	flushSync();
	document.body
		.querySelector('p')!
		.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true }));
	await new Promise((resolve) => setTimeout(resolve));
	flushSync();
	return Array.from(document.body.querySelectorAll('[role="menuitem"]'), (entry) =>
		entry.textContent?.trim()
	);
}

afterEach(async () => {
	if (app) await unmount(app);
	app = undefined;
	document.body.replaceChildren();
});

describe('PostMenu', () => {
	it("copies a post's link and its text", async () => {
		expect(await entries()).toEqual(['Copy post link', 'Copy post text']);
	});

	it('copies the link alone of what is no post, named for what it is to', async () => {
		expect(await entries(() => 'repository')).toEqual(['Copy repository link']);
	});
});
