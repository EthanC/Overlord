// Validation and wording of what someone did on GitHub (`ActivityItem.svelte`), what
// its link is to and which stars and follows share a header. Pure, so it is unit-tested.

import type { GitHubAction } from '#lib/api/bindings/GitHubAction.ts';
import type { FeedItem } from '#lib/api/types.ts';
import { isSafeImageUrl } from '../kit/gallery';
import { httpUrl } from '../kit/link';
import { clamp } from '../kit/note';
import { UNKNOWN_AUTHOR } from '../kit/post';
import { feedUser, hueFor, type ShownPostContext, type ShownUser } from '../kit/post-context';

/** Longest description of a repository or an account shown (two lines of it are); longer ones are cut short. */
const MAX_DESCRIPTION = 350;

/** Longest title of an issue, a pull request or a release shown. */
const MAX_TITLE = 300;

/** Longest name of a repository or a language shown. */
const MAX_NAME = 140;

/** The most time between two stars or follows that share a header: it tells the age of the newest alone. */
export const TOGETHER_MS = 24 * 60 * 60 * 1000;

/** What was done, in the place of a post's text. */
const DONE: Record<GitHubAction, string> = {
	starred: 'Starred a repository',
	created: 'Created a repository',
	forked: 'Forked a repository',
	followed: 'Followed a user',
	released: 'Published a release',
	issue_opened: 'Opened an issue',
	issue_closed: 'Closed an issue',
	issue_reopened: 'Reopened an issue',
	pull_request_opened: 'Opened a pull request',
	pull_request_closed: 'Closed a pull request',
	pull_request_merged: 'Merged a pull request',
	pull_request_reopened: 'Reopened a pull request'
};

/** A repository ready to show. */
export interface ShownRepository {
	/** Its owner and name: `rust-lang/rust`. */
	name: string;
	/** `http(s)` only. */
	url?: string;
	description?: string;
	language?: { name: string; color?: string };
	stars?: number;
	/** The address of its owner's picture. */
	avatar?: string;
	/** Whether its owner is an organization, whose picture is square. */
	organization: boolean;
}

/** A person or an organization that was followed, ready to show. */
export interface ShownAccount {
	user: ShownUser;
	/** Whether it is an organization, whose picture is square. */
	organization: boolean;
	bio?: string;
	repositories?: number;
	followers?: number;
}

/** What someone did, ready to show. */
export interface ShownActivity {
	author: ShownUser;
	/** What they did, when there is a word for it. */
	action?: GitHubAction;
	/** It in words (`DONE`). */
	done: string;
	/** The page of the `subject`, else of the repository or the account, `http(s)` only. */
	url?: string;
	/** The issue, pull request or release it was done to; none when it was the repository. */
	subject?: { title: string; number?: number };
	/** The repository it was done to or in; when one was forked, the fork. */
	repository?: ShownRepository;
	/** The account that was followed. */
	followed?: ShownAccount;
	/** The line above a fork, "Forked from engines/loom", which links to the original. */
	forkedFrom?: ShownPostContext;
}

const isRecord = (value: unknown): value is Record<string, unknown> =>
	!!value && typeof value === 'object' && !Array.isArray(value);

const whole = (value: unknown): number | undefined =>
	typeof value === 'number' && Number.isSafeInteger(value) && value >= 0 ? value : undefined;

/** A name or title on one line. */
const line = (value: unknown, max: number): string | undefined =>
	typeof value === 'string' ? clamp(value.replace(/\s+/g, ' '), max) : undefined;

/** A colour as GitHub writes them. Anything else, which could be any CSS, is none. */
const COLOR = /^#(?:[0-9a-f]{3}|[0-9a-f]{6})$/i;

function shownRepository(value: unknown): ShownRepository | undefined {
	if (!isRecord(value)) return undefined;
	const name = line(value.name, MAX_NAME);
	if (!name) return undefined;
	const repository: ShownRepository = { name, organization: value.organization === true };
	const url = httpUrl(value.url);
	if (url) repository.url = url;
	const description = line(value.description, MAX_DESCRIPTION);
	if (description) repository.description = description;
	const language = isRecord(value.language) ? value.language : {};
	const spoken = line(language.name, MAX_NAME);
	if (spoken) {
		repository.language = { name: spoken };
		if (typeof language.color === 'string' && COLOR.test(language.color)) {
			repository.language.color = language.color;
		}
	}
	const stars = whole(value.stars);
	if (stars !== undefined) repository.stars = stars;
	const avatar = typeof value.avatar === 'string' ? value.avatar.trim() : '';
	if (avatar && isSafeImageUrl(avatar)) repository.avatar = avatar;
	return repository;
}

function shownAccount(value: unknown): ShownAccount | undefined {
	if (!isRecord(value)) return undefined;
	const user = feedUser(value.user);
	if (!user) return undefined;
	const account: ShownAccount = { user, organization: value.organization === true };
	const bio = line(value.bio, MAX_DESCRIPTION);
	if (bio) account.bio = bio;
	const repositories = whole(value.repositories);
	if (repositories !== undefined) account.repositories = repositories;
	const followers = whole(value.followers);
	if (followers !== undefined) account.followers = followers;
	return account;
}

/** The line that names the repository a fork is of, drawn as a "Replying to" line is. */
function forkedFrom(value: unknown): ShownPostContext | undefined {
	const original = shownRepository(value);
	if (!original) return undefined;
	const { name, url, avatar } = original;
	const named: ShownUser = { name, hue: hueFor(name) };
	if (url) named.url = url;
	if (avatar) named.avatar = avatar;
	return { kind: 'fork', people: [named], ...(url && { url }) };
}

/**
 * What a `GitHubActivity` shows. Accepts anything: what is malformed or unsafe is left out, and
 * an action there is no word for says only that something was done.
 */
export function shownActivity(payload: unknown): ShownActivity {
	const told = isRecord(payload) ? payload : {};
	const action = typeof told.action === 'string' ? told.action : '';
	const activity: ShownActivity = {
		author: feedUser(told.author) ?? UNKNOWN_AUTHOR,
		done: Object.hasOwn(DONE, action) ? DONE[action as GitHubAction] : 'Was active'
	};
	if (Object.hasOwn(DONE, action)) activity.action = action as GitHubAction;
	const url = httpUrl(told.url);
	if (url) activity.url = url;
	const repository = shownRepository(told.repository);
	if (repository) activity.repository = repository;
	const followed = shownAccount(told.followed);
	if (followed) {
		activity.followed = followed;
		if (followed.organization && action === 'followed') activity.done = 'Followed an organization';
	}
	const original = forkedFrom(told.forked_from);
	if (original) activity.forkedFrom = original;
	if (isRecord(told.subject)) {
		const title = line(told.subject.title, MAX_TITLE);
		const number = whole(told.subject.number);
		if (title) activity.subject = number === undefined ? { title } : { title, number };
	}
	return activity;
}

/** What an item's link is to, as the feed's context menu names it ("Copy repository link"). */
export function linkTo(item: FeedItem): string {
	const action = shownActivity(item.payload).action;
	if (action === 'followed') return 'profile';
	if (action === 'released') return 'release';
	if (action?.startsWith('issue_')) return 'issue';
	if (action?.startsWith('pull_request_')) return 'pull request';
	return 'repository';
}

/** What the header over `count` things like `activity`, a star or a follow, says was done. */
export function doneTimes({ action, followed }: ShownActivity, count: number): string {
	if (action !== 'followed') return `Starred ${count} repositories`;
	return `Followed ${count} ${followed?.organization ? 'organizations' : 'users'}`;
}

/**
 * What an item shares a header by: who did it, by handle in lower case, and whether they starred
 * a repository, followed a user or followed an organization. None when it is something else.
 */
function sharedBy(item: FeedItem): string | undefined {
	const payload = item.payload;
	if (!isRecord(payload)) return undefined;
	let kind: string;
	if (payload.action === 'starred') kind = 'star';
	else if (payload.action !== 'followed') return undefined;
	else {
		const followed = payload.followed;
		kind = isRecord(followed) && followed.organization === true ? 'organization' : 'user';
	}
	const handle = feedUser(payload.author)?.handle?.toLowerCase();
	return handle && `${kind} ${handle}`;
}

/**
 * Whether two items next to each other in a feed share a header: one person's stars, or their
 * follows of users or of organizations, at most a day apart.
 */
export function doneTogether(newer: FeedItem, older: FeedItem): boolean {
	const by = sharedBy(newer);
	if (!by || by !== sharedBy(older)) return false;
	return Date.parse(newer.published_at) - Date.parse(older.published_at) <= TOGETHER_MS;
}
