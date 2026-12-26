// Which names in posts (an author's, an `@mention`'s, the ones in the lines above and below a
// post, and the badge of an organization beside an author's) preview a profile, in the page's one card (`hover-preview.svelte.ts`): the source's
// say. `FeedWidget` provides the name of the resolver its source's profiles are asked of
// (`profiles` in the source's definition). Outside one (a List widget, a card itself) names
// have none.

import { createContext } from 'svelte';
import type { Attachment } from 'svelte/attachments';

import { profiles, type KnownAnswer } from './answers.svelte.ts';
import { hoverPreview, type Subject } from './hover-preview.svelte.ts';
import type { ShownUser } from './post-context';
import { profilePath, type ShownProfile } from './profile';

/** What the card shows of a person. */
export interface PreviewedProfile {
	kind: 'profile';
	/** What the post says of them: shown until the profile is known, and if it never is. */
	person: ShownUser;
	known: KnownAnswer<ShownProfile>;
}

/** The preview of `person`'s profile, asked of `resolver`; none where it can tell none. */
export function profileSubject(
	person: ShownUser | undefined,
	resolver: string | undefined,
	from = profiles
): Subject | undefined {
	const path = profilePath(resolver, person?.handle);
	if (!person || !path) return undefined;
	return () => ({ kind: 'profile', person, known: from.look(path) });
}

/** Loads the card's component; it is only needed once a name is rested on. */
export const loadProfilePreview = () => import('./ProfilePreview.svelte');

const [getResolver, setResolver, hasResolver] = createContext<() => string | undefined>();

/**
 * For what shows a source's items (`FeedWidget`), as it is created: the names in them preview
 * profiles asked of the resolver that `resolver` names, when it names one.
 */
export function provideProfiles(resolver: () => string | undefined): void {
	setResolver(resolver);
}

/**
 * For what shows people's names, as it is created: `{@attach preview(() => person)}` on a name
 * gives it a preview of `person`'s profile, where the source around has any.
 */
export function useProfilePreview(): (
	person: () => ShownUser | undefined
) => Attachment<HTMLElement> | undefined {
	if (!hasResolver()) return () => undefined;
	const resolver = getResolver();
	return (person) => hoverPreview.on(() => profileSubject(person(), resolver()));
}

/**
 * For what shows people's badges, as it is created: whether `person` has a preview here
 * (`useProfilePreview`), which then stands in for a tooltip.
 */
export function useHasProfile(): (person: ShownUser | undefined) => boolean {
	if (!hasResolver()) return () => false;
	const resolver = getResolver();
	return (person) => !!profilePath(resolver(), person?.handle);
}
