// Which "Replying to" lines above posts preview the post replied to, in the page's one card
// (`hover-preview.svelte.ts`): the source's say. `FeedWidget` provides the name of the resolver
// its source's posts are asked of (`posts` in the source's definition). The whole line
// opens it but for the name, which previews the person; for the keyboard its button does.

import { createContext } from 'svelte';
import type { Attachment } from 'svelte/attachments';

import { parentPosts, type KnownAnswer } from './answers.svelte.ts';
import { hoverPreview, type PreviewOptions, type Subject } from './hover-preview.svelte.ts';
import { postPath, type ShownParentPost } from './parent-post';
import type { ShownPostContext, ShownUser } from './post-context';
import { useTranslation } from './translated.svelte.ts';

/** What the card shows of the post a reply is to. */
export interface PreviewedPost {
	kind: 'post';
	/** Whom the line says it is by: shown until the post is known, and if it never is. */
	person: ShownUser;
	/** The link to it, `http(s)` only. */
	url: string;
	known: KnownAnswer<ShownParentPost>;
}

/**
 * The preview of the post `context` says its own is a reply to, asked of `resolver`, with its
 * translation where posts are translated.
 */
export function postSubject(
	{ kind, people: [person], url }: ShownPostContext,
	resolver: string | undefined,
	translate: boolean,
	from = parentPosts
): Subject | undefined {
	const path = kind === 'reply' ? postPath(resolver, url, translate) : undefined;
	if (!url || !path) return undefined;
	return () => ({ kind: 'post', person, url, known: from.look(path) });
}

/** Loads the card's component; it is only needed once such a line is rested on. */
export const loadPostPreview = () => import('./PostPreview.svelte');

const [getResolver, setResolver, hasResolver] = createContext<() => string | undefined>();

/**
 * For what shows a source's items (`FeedWidget`), as it is created: the lines above them preview
 * posts asked of the resolver that `resolver` names, when it names one.
 */
export function providePosts(resolver: () => string | undefined): void {
	setResolver(resolver);
}

/**
 * For the line above a post, as it is created: `{@attach preview(() => context)}` gives what
 * carries it a preview of the post replied to, where the source around tells any.
 */
export function usePostPreview(): (
	context: () => ShownPostContext,
	options?: PreviewOptions
) => Attachment<HTMLElement> | undefined {
	if (!hasResolver()) return () => undefined;
	const resolver = getResolver();
	const post = useTranslation();
	return (context, options) =>
		hoverPreview.on(() => postSubject(context(), resolver(), post.offered), options);
}
