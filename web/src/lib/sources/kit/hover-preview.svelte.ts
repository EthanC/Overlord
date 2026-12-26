// When the card that previews what a line of a post points to opens and closes: a person's
// profile at their name (`ProfilePreview.svelte`), the post a reply is to at the rest of the
// line that name is in (`PostPreview.svelte`). Either is `{@attach hoverPreview.on(...)}`
// (`useProfilePreview`, `usePostPreview`), which costs what carries it nothing at rest but its
// listeners. One card serves the page, mounted by `+page.svelte` while it shows, so one of
// either kind shows at a time.

import type { Attachment } from 'svelte/attachments';

import type { PreviewedPost } from './post-preview.svelte.ts';
import type { PreviewedProfile } from './profile-preview.svelte.ts';

/** How long the pointer (or the focus) is on what has a preview before its card opens. */
export const OPEN_DELAY_MS = 500;
/** How long the card stays once the pointer has left both: the time to cross to it. */
export const CLOSE_DELAY_MS = 300;

/** What a card shows: whose, and what is known of it. */
export type Previewed = PreviewedProfile | PreviewedPost;

/** A card's content, called for as it opens: only then is the server asked. */
export type Subject = () => Previewed;

/** Where a card belongs. */
interface Place {
	/** What was rested on: the card describes it. */
	trigger: HTMLElement;
	/** What the card opens beside: the trigger, unless it named another. */
	anchor: HTMLElement;
}

export interface PreviewOptions {
	/** What the card opens beside, in place of what is rested on. */
	anchor?: () => HTMLElement | null | undefined;
	/** Whether only the keyboard's focus opens it, and the pointer does not. */
	keyboard?: boolean;
}

/** The page's one card. */
export class HoverPreviewState {
	/** Set from the card's opening until it has faded out. */
	shown = $state.raw<Previewed & Place>();
	open = $state(false);

	#waiting: { trigger: HTMLElement; timer: ReturnType<typeof setTimeout> } | undefined;
	#closing: ReturnType<typeof setTimeout> | undefined;
	/** Whether the pointer is on the card, which then stays whatever its trigger does. */
	#held = false;
	/** The trigger whose card was dismissed while it was pointed at: it opens none until left. */
	#dismissed: HTMLElement | undefined;
	/** Events taken by a trigger inside another (a name in a line): they are not the outer one's. */
	#taken = new WeakSet<Event>();

	/**
	 * The attachment of what previews `subject` (nothing, while that gives nothing). It is read
	 * when the trigger is pointed at, so a post that is updated keeps its card. Touches are left
	 * alone: a tap opens what is previewed itself.
	 */
	on(
		subject: () => Subject | undefined,
		{ anchor, keyboard = false }: PreviewOptions = {}
	): Attachment<HTMLElement> {
		return (trigger) => {
			const listeners = new AbortController();
			const on = <K extends keyof HTMLElementEventMap>(
				type: K,
				listener: (event: HTMLElementEventMap[K]) => void
			) => trigger.addEventListener(type, listener, { signal: listeners.signal });

			/** Whether there is anything to preview: its card is then on its way, or stays. */
			const intend = () => {
				const look = subject();
				if (look) this.#intend(look, trigger, anchor?.() ?? trigger);
				return !!look;
			};
			if (!keyboard) {
				// A move, not `pointerenter`: what slides in under a still pointer opens nothing.
				on('pointermove', (event) => {
					// Nor does a drag across it.
					if (event.pointerType === 'touch' || event.buttons !== 0) return;
					// A badge beside a name has a tooltip or a card of its own, and a name in a line
					// its own card.
					const badges = event.target instanceof Element && event.target.closest('[data-badges]');
					const elsewhere = this.#taken.has(event) || (!!badges && trigger.contains(badges));
					if (elsewhere) this.#leave(trigger);
					else if (intend()) this.#taken.add(event);
				});
				on('pointerleave', () => this.#leave(trigger));
				// Come to again, what had its card dismissed opens one as before.
				on('pointerenter', () => this.#reached(trigger));
			}
			on('focus', () => {
				if (!trigger.matches(':focus-visible')) return;
				this.#reached(trigger);
				intend();
			});
			on('blur', () => this.#leave(trigger));
			// A press opens what is previewed itself.
			const press = (event: Event) => {
				if (this.#taken.has(event)) return;
				// A button's press is its line's too: both preview the same.
				if (!keyboard && subject()) this.#taken.add(event);
				this.#drop(trigger);
				this.#dismissed = trigger;
			};
			on('pointerdown', press);
			on('click', press);
			return () => {
				listeners.abort();
				this.#drop(trigger);
				this.#reached(trigger);
			};
		};
	}

	/** The pointer is on the card: it stays. */
	hold() {
		this.#held = true;
		this.#stay();
	}

	/** The pointer has left the card. */
	release() {
		this.#held = false;
		this.#closing ??= setTimeout(() => this.close(), CLOSE_DELAY_MS);
	}

	close() {
		this.#held = false;
		this.#stay();
		this.open = false;
	}

	/** Closes the card, which then stays closed for as long as its trigger is pointed at. */
	dismiss() {
		this.#dismissed = this.shown?.trigger;
		this.close();
	}

	/** The card has faded out. */
	closed() {
		if (!this.open) this.shown = undefined;
	}

	/** Calls off a card's closing. */
	#stay() {
		clearTimeout(this.#closing);
		this.#closing = undefined;
	}

	#reached(trigger: HTMLElement) {
		if (this.#dismissed === trigger) this.#dismissed = undefined;
	}

	/** Closes `trigger`'s card, or has it not open. */
	#drop(trigger: HTMLElement) {
		if (this.#waiting?.trigger === trigger) this.#forget();
		if (this.shown?.trigger === trigger) this.close();
	}

	#forget() {
		clearTimeout(this.#waiting?.timer);
		this.#waiting = undefined;
	}

	#intend(look: Subject, trigger: HTMLElement, anchor: HTMLElement) {
		if (this.#dismissed === trigger || this.#waiting?.trigger === trigger) return;
		this.#forget();
		if (this.open && this.shown?.trigger === trigger) {
			this.#stay();
			return;
		}
		const timer = setTimeout(() => this.#show(look, trigger, anchor), OPEN_DELAY_MS);
		this.#waiting = { trigger, timer };
	}

	#leave(trigger: HTMLElement) {
		if (this.#waiting?.trigger === trigger) this.#forget();
		if (this.open && this.shown?.trigger === trigger && !this.#held) this.release();
	}

	#show(look: Subject, trigger: HTMLElement, anchor: HTMLElement) {
		this.#waiting = undefined;
		this.#held = false;
		this.#stay();
		this.shown = { ...look(), trigger, anchor };
		this.open = true;
	}
}

export const hoverPreview = new HoverPreviewState();
