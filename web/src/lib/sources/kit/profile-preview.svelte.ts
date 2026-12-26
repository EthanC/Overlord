// When the card that previews a person's profile (`ProfilePreview.svelte`) opens and closes.
// Names in posts (an author's, an `@mention`'s, the ones in the lines above and below a post)
// carry `{@attach preview(() => person)}`, which costs a name at rest nothing but its
// listeners; one card serves the page, mounted by `+page.svelte` while it shows.
//
// Which names have a preview is the source's say: `FeedWidget` provides the name of the
// resolver its source's profiles are asked of (`profiles` in the source's definition). Outside
// one (a List widget, the card itself) names have none.

import { createContext } from 'svelte';
import type { Attachment } from 'svelte/attachments';

import type { ShownUser } from './post-context';
import { profilePath } from './profile';
import { profiles, type KnownProfile, type Profiles } from './profiles.svelte.ts';

/** How long the pointer (or the focus) is on a name before its card opens. */
export const OPEN_DELAY_MS = 500;
/** How long the card stays once the pointer has left both: the time to cross to it. */
export const CLOSE_DELAY_MS = 300;

/** What the card shows, and where. */
export interface Previewed {
	/** The name the card belongs to. */
	anchor: HTMLElement;
	/** What the post says of them: shown until the profile is known, and if it never is. */
	person: ShownUser;
	known: KnownProfile;
}

/** Someone to preview: who, and where the server tells their profile. */
interface Subject {
	anchor: HTMLElement;
	person: ShownUser;
	path: string;
}

/** The page's one card. */
export class ProfilePreviewState {
	/** Set from the card's opening until it has faded out. */
	shown = $state.raw<Previewed>();
	open = $state(false);

	#profiles: Profiles;
	#waiting: { anchor: HTMLElement; timer: ReturnType<typeof setTimeout> } | undefined;
	#closing: ReturnType<typeof setTimeout> | undefined;
	/** The name whose card was dismissed while it was pointed at: it opens none until left. */
	#dismissed: HTMLElement | undefined;

	constructor(from: Profiles) {
		this.#profiles = from;
	}

	/**
	 * The attachment of a name that previews `person`'s profile, asked of `resolver`. Both are
	 * read when the name is pointed at, so a post that is updated keeps its card. Touches are
	 * left alone: a tap opens the profile itself.
	 */
	on(
		person: () => ShownUser | undefined,
		resolver: () => string | undefined
	): Attachment<HTMLElement> {
		return (anchor) => {
			const listeners = new AbortController();
			const on = <K extends keyof HTMLElementEventMap>(
				type: K,
				listener: (event: HTMLElementEventMap[K]) => void
			) => anchor.addEventListener(type, listener, { signal: listeners.signal });

			const intend = () => {
				const who = person();
				const path = profilePath(resolver(), who?.handle);
				if (who && path) this.#intend({ anchor, person: who, path });
			};
			// A move, not `pointerenter`: a name that slides in under a still pointer opens nothing.
			on('pointermove', (event) => {
				// Nor does a drag across it.
				if (event.pointerType === 'touch' || event.buttons !== 0) return;
				// A badge beside the name has a tooltip of its own.
				if (event.target instanceof Element && event.target.closest('[data-badges]')) {
					this.#leave(anchor);
				} else {
					intend();
				}
			});
			on('pointerleave', () => this.#leave(anchor));
			// Come to again, a name whose card was dismissed opens one as before.
			on('pointerenter', () => this.#reached(anchor));
			on('focus', () => {
				if (!anchor.matches(':focus-visible')) return;
				this.#reached(anchor);
				intend();
			});
			on('blur', () => this.#leave(anchor));
			// The link opens the profile itself.
			on('pointerdown', () => this.#pressed(anchor));
			on('click', () => this.#pressed(anchor));
			return () => {
				listeners.abort();
				this.#drop(anchor);
				this.#reached(anchor);
			};
		};
	}

	/** The pointer is on the card: it stays. */
	hold() {
		clearTimeout(this.#closing);
		this.#closing = undefined;
	}

	/** The pointer has left the card. */
	release() {
		this.#closing ??= setTimeout(() => this.close(), CLOSE_DELAY_MS);
	}

	close() {
		this.hold();
		this.open = false;
	}

	/** Closes the card, which then stays closed for as long as its name is pointed at. */
	dismiss() {
		this.#dismissed = this.shown?.anchor;
		this.close();
	}

	/** The card has faded out. */
	closed() {
		if (!this.open) this.shown = undefined;
	}

	#reached(anchor: HTMLElement) {
		if (this.#dismissed === anchor) this.#dismissed = undefined;
	}

	#pressed(anchor: HTMLElement) {
		this.#drop(anchor);
		this.#dismissed = anchor;
	}

	/** Closes `anchor`'s card, or has it not open. */
	#drop(anchor: HTMLElement) {
		if (this.#waiting?.anchor === anchor) this.#forget();
		if (this.shown?.anchor === anchor) this.close();
	}

	#forget() {
		clearTimeout(this.#waiting?.timer);
		this.#waiting = undefined;
	}

	#intend(subject: Subject) {
		const { anchor } = subject;
		if (this.#dismissed === anchor || this.#waiting?.anchor === anchor) return;
		this.#forget();
		if (this.open && this.shown?.anchor === anchor) {
			this.hold();
			return;
		}
		const timer = setTimeout(() => this.#show(subject), OPEN_DELAY_MS);
		this.#waiting = { anchor, timer };
	}

	#leave(anchor: HTMLElement) {
		if (this.#waiting?.anchor === anchor) this.#forget();
		if (this.open && this.shown?.anchor === anchor) this.release();
	}

	#show({ anchor, person, path }: Subject) {
		this.#waiting = undefined;
		this.hold();
		this.shown = { anchor, person, known: this.#profiles.look(path) };
		this.open = true;
	}
}

export const profilePreview = new ProfilePreviewState(profiles);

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
	return (person) => profilePreview.on(person, resolver);
}
