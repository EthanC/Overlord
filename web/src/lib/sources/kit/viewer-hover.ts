/**
 * Where the mouse rests in the media viewer: its bottom panel shows only while the mouse is on
 * the item or on the panel, so a picture can be seen whole without zooming it.
 */
import { on } from 'svelte/events';

/**
 * What the mouse rests on with the panel showing: the item (`data-media`), the panel
 * (`data-panel`, shown or not, so a panel beside a wide picture can be reached) and a menu of
 * the panel's that renders outside it (`data-flyout`).
 */
const HOLDS = '[data-media], [data-panel], [data-flyout]';

/** How long the mouse is off the item before the panel goes, in milliseconds: the time to cross from a wide picture to the panel below it. */
export const AWAY_MS = 250;

/** Whether `target` is the item, the panel, or a menu of the panel's. */
export function onMedia(target: EventTarget | null): boolean {
	return target instanceof Element && !!target.closest(HOLDS);
}

/** Whether `target` is the panel or a control of it. */
const inPanel = (target: EventTarget | null) =>
	target instanceof Element && !!target.closest('[data-panel]');

/**
 * Tells `onchange` whether the panel is to make way: the mouse is known to rest on something of
 * `element` (the viewer) that is neither the item nor the panel, or to have left the window,
 * and the keyboard is not in the panel. Returns what stops it.
 *
 * Nothing is told before the mouse first moves, so a viewer opened by a click beside where
 * its picture shows starts with its panel, as one driven by the keyboard does. From then on
 * it follows `pointerover`, which comes when what is under the pointer changes (a new item
 * laid out under a resting mouse too), not with every move. Away is told `AWAY_MS` late and
 * back at once; an open menu of the panel's holds it. A touch or a pen is never away, and
 * brings the panel back.
 *
 * The keyboard is in the panel while a control of it has the focus a key press moved there
 * (Tab, or the key that closed its menu). Not `:focus-visible`, which a browser also gives a
 * control the mouse focused once any key is pressed: a thumbnail clicked would then keep the
 * panel up for as long as the arrow keys change the item. A control that goes with the focus
 * (a video's, when the next item is a picture) tells nothing, so while the keyboard alone
 * holds the panel, the focus is looked at every `AWAY_MS`.
 */
export function trackHover(element: HTMLElement, onchange: (away: boolean) => void): () => void {
	let timer: ReturnType<typeof setTimeout> | undefined;
	let moved = false;
	/** Whether the mouse is known to rest elsewhere. */
	let elsewhere = false;
	/** Whether the last press was a key's, so the focus that moves next is the keyboard's. */
	let keyed = false;
	/** Whether the keyboard is in the panel. */
	let keyboard = false;
	const leave = () => {
		if (keyboard && !inPanel(document.activeElement)) keyboard = false;
		// The panel also stays under its open menu, wherever the mouse went.
		if (keyboard || element.querySelector('[data-flyout]')) timer = setTimeout(leave, AWAY_MS);
		else {
			timer = undefined;
			onchange(true);
		}
	};
	const settle = () => {
		if (elsewhere && !keyboard) {
			timer ??= setTimeout(leave, AWAY_MS);
			return;
		}
		clearTimeout(timer);
		// Held by the keyboard alone, the panel goes once the focus has.
		timer = elsewhere ? setTimeout(leave, AWAY_MS) : undefined;
		onchange(false);
	};
	const rest = (held: boolean) => {
		elsewhere = !held;
		settle();
	};
	const focused = (held: boolean) => {
		if (keyboard === held) return;
		keyboard = held;
		settle();
	};
	const offMove = on(element, 'pointermove', (event) => {
		if (event.pointerType !== 'mouse') return;
		moved = true;
		offMove();
		rest(onMedia(event.target));
	});
	const offs = [
		offMove,
		on(element, 'pointerover', (event) => {
			if (moved && event.pointerType === 'mouse') rest(onMedia(event.target));
		}),
		on(element, 'pointerleave', (event) => {
			// Out of the window. Onto something outside the viewer (a tooltip) changes nothing.
			if (moved && event.pointerType === 'mouse' && !event.relatedTarget) rest(false);
		}),
		on(element, 'pointerdown', (event) => {
			keyed = false;
			if (event.pointerType !== 'mouse') rest(true);
		}),
		on(element, 'keydown', () => (keyed = true)),
		on(element, 'focusin', (event) => {
			focused(keyed && inPanel(event.target));
		}),
		on(element, 'focusout', (event) => {
			// Out of the viewer; to another of its controls, `focusin` tells.
			if (!event.relatedTarget) focused(false);
		})
	];
	return () => {
		clearTimeout(timer);
		offs.forEach((off) => off());
	};
}
