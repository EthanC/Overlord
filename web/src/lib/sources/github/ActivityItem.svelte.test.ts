import { flushSync, mount, unmount, type ComponentProps, type Snippet } from 'svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';

import type { GitHubActivity } from '#lib/api/bindings/GitHubActivity.ts';
import type { Feed, FeedItem } from '#lib/api/types.ts';
import * as Tooltip from '#lib/components/ui/tooltip/index.ts';
import { mediaViewer } from '../kit/viewer.svelte.ts';
import ActivityItem from './ActivityItem.svelte';

const STAR: GitHubActivity = {
	author: { name: 'Ada Byte', handle: 'ada', url: 'https://github.com/ada' },
	action: 'starred',
	url: 'https://github.com/engines/loom',
	summary: 'starred engines/loom',
	repository: {
		name: 'engines/loom',
		url: 'https://github.com/engines/loom',
		description: 'Weaves threads.',
		language: { name: 'Rust', color: '#dea584' },
		stars: 1200
	}
};

let app: Record<string, unknown> | undefined;

function show(
	payload: GitHubActivity,
	place: Pick<ComponentProps<typeof ActivityItem>, 'thread' | 'count'> = {}
) {
	const item: FeedItem = {
		id: 1,
		external_id: '1',
		published_at: '2026-12-01T12:00:00Z',
		payload: payload as unknown as FeedItem['payload']
	};
	const props = { item, payload, feed: {} as Feed, options: {}, ...place };
	const children = ((anchor: never) => {
		ActivityItem(anchor, props);
	}) as unknown as Snippet;
	app = mount(Tooltip.Provider, { target: document.body, props: { children } });
	flushSync();
}

const text = () => document.body.textContent?.replace(/\s+/g, ' ') ?? '';
const linkNamed = (name: string) =>
	[...document.querySelectorAll('a')].find((link) => link.textContent?.trim() === name);
const links = () => [...document.querySelectorAll('a')].map((link) => link.getAttribute('href'));

afterEach(async () => {
	if (app) await unmount(app);
	app = undefined;
	mediaViewer.close();
	vi.restoreAllMocks();
	document.body.innerHTML = '';
});

describe('ActivityItem', () => {
	it('shows a starred repository as a card that links to it', () => {
		show(STAR);
		expect(text()).toContain('Starred a repository');
		const card = document.querySelector('[data-slot="item"]')!;
		expect(card.querySelector('a')?.getAttribute('href')).toBe('https://github.com/engines/loom');
		expect(card.textContent).toContain('engines/loom');
		expect(card.textContent).toContain('Weaves threads.');
		expect(card.textContent).toContain('Rust');
		expect(card.textContent).toContain('1.2K');
	});

	it("opens the owner's picture in the media viewer, not the repository", () => {
		const opened = vi.spyOn(window, 'open').mockReturnValue(null);
		const avatar = 'https://avatars.example.com/u/9';
		show({ ...STAR, repository: { ...STAR.repository!, avatar } });
		const card = document.querySelector('[data-slot="item"]')!;
		const picture = card.querySelector('button')!;
		expect(picture.getAttribute('aria-label')).toBe("View engines's avatar");
		picture.click();
		expect(mediaViewer.open).toBe(true);
		expect(mediaViewer.media).toEqual([{ type: 'image', url: avatar, alt: "engines's avatar" }]);
		expect(opened).not.toHaveBeenCalled();
		// Anywhere else on the card opens the repository.
		card.querySelector<HTMLElement>('[data-slot="item-description"]')!.click();
		expect(opened.mock.calls.map(([url]) => url)).toEqual(['https://github.com/engines/loom']);
	});

	it('names people as a post does', () => {
		show(STAR);
		expect(text()).toContain('Ada Byte @ada');
	});

	it('names someone who has set no name by their handle', () => {
		show({ ...STAR, author: { ...STAR.author, name: '' } });
		expect(text().match(/@?ada\b/g)).toEqual(['@ada']);
	});

	it('is no link itself: GitHub has no page for what someone did', () => {
		const opened = vi.spyOn(window, 'open').mockReturnValue(null);
		show(STAR);
		const done = [...document.querySelectorAll('p')].find(
			(line) => line.textContent?.trim() === 'Starred a repository'
		)!;
		done.click();
		expect(opened).not.toHaveBeenCalled();
		expect(document.querySelector('time')?.closest('a')).toBeNull();
	});

	it('shows a fork as its card, under a line that links to the original', () => {
		const url = 'https://github.com/ada/loom';
		const fork = { ...STAR.repository!, name: 'ada/loom', url };
		show({ ...STAR, action: 'forked', url, repository: fork, forked_from: STAR.repository });
		expect(text()).toContain('Forked from engines/loom');
		expect(text()).toContain('Forked a repository');
		const [line, card] = document.querySelectorAll('[data-slot="item"]');
		expect(line?.querySelector('a')?.getAttribute('href')).toBe('https://github.com/engines/loom');
		expect(line?.querySelector('[aria-label="Open original repository"]')).toBeTruthy();
		expect(card?.querySelector('a')?.getAttribute('href')).toBe(url);
	});

	it.each([
		['starred', 'star'],
		['created', 'folder-plus'],
		['forked', 'git-fork'],
		['followed', 'user-plus'],
		['released', 'tag'],
		['issue_opened', 'circle-dot'],
		['issue_closed', 'circle-check'],
		['pull_request_opened', 'git-pull-request'],
		['pull_request_closed', 'git-pull-request-closed'],
		['pull_request_merged', 'git-merge']
	] as const)('has an icon for what was done: %s', (action, icon) => {
		show({ ...STAR, action });
		expect(document.querySelector('p > svg')?.classList).toContain(`lucide-${icon}`);
	});

	it('counts the stars that share its header', () => {
		show(STAR, { thread: 'start', count: 3 });
		expect(text()).toContain('Starred 3 repositories');
	});

	it('is its card alone under the header of another', () => {
		show(STAR, { thread: 'end' });
		expect(links()).toEqual(['https://github.com/engines/loom']);
		expect(document.querySelector('time')).toBeNull();
		// A screen reader still hears whose it is.
		expect(document.querySelector('.sr-only')?.textContent).toBe('Ada Byte: Starred a repository');
	});

	it('shows whom someone followed as a card that links to them', () => {
		const url = 'https://github.com/lin';
		const user = { name: 'Lin Ker', handle: 'lin', url };
		const { repository: _, ...rest } = STAR;
		const followed = { user, bio: 'Weaver.', repositories: 6, followers: 1 };
		show({ ...rest, action: 'followed', url, followed });
		expect(text()).toContain('Followed a user');
		const card = document.querySelector('[data-slot="item"]')!;
		expect(card.querySelector('a')?.getAttribute('href')).toBe(url);
		expect(card.textContent?.replace(/\s+/g, ' ')).toContain('Lin Ker @lin');
		expect(card.textContent).toContain('Weaver.');
		expect(card.querySelector('[aria-label="6 repositories"]')).toBeTruthy();
		expect(card.querySelector('[aria-label="1 follower"]')).toBeTruthy();
	});

	it('shows an issue by its title, under the repository', () => {
		const url = 'https://github.com/engines/loom/issues/12';
		const subject = { title: 'Threads tangle', number: 12 };
		show({ ...STAR, action: 'issue_opened', url, subject });
		expect(text()).toContain('Opened an issue');
		expect(document.querySelector('[data-slot="item"]')).toBeNull();
		expect(linkNamed('Threads tangle')?.getAttribute('href')).toBe(url);
		expect(linkNamed('#12')?.getAttribute('href')).toBe(url);
		expect(text()).toMatch(/Opened an issue\s*engines\/loom\s*#12\s*Threads tangle/);
	});
});
