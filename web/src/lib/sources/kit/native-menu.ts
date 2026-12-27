// The browser's own context menu on pictures and videos ("Save image as", "Copy image", ...). It
// goes by the element under the pointer, which in a tile may not be the media: a button lies over
// a video, and a paused animation's `<img>` is hidden behind its still frame.

import type { Attachment } from 'svelte/attachments';

/** Marks a box whose media alone takes the pointer (`app.css`). */
const ATTRIBUTE = 'data-native-menu';

/** Whether a press is about to open a context menu: the right button, or Control on a Mac. */
function opensMenu(event: PointerEvent): boolean {
	if (event.pointerType !== 'mouse') return false;
	return (
		event.button === 2 || (event.button === 0 && event.ctrlKey && /mac/i.test(navigator.platform))
	);
}

/**
 * For the box of a picture or video: a right press on it hands the pointer to the media itself,
 * past whatever covers it, until the menu has opened. The browser looks for what is under the
 * pointer after the press, so its menu is the media's. Other presses are left alone.
 */
export const nativeMenu: Attachment<HTMLElement> = (box) => {
	const end = () => {
		box.removeAttribute(ATTRIBUTE);
		window.removeEventListener('contextmenu', ended, true);
	};
	// Once the event has been handled: the menu's target is settled by then.
	const ended = () => setTimeout(end);
	const press = (event: PointerEvent) => {
		if (!opensMenu(event)) return end();
		box.setAttribute(ATTRIBUTE, '');
		window.addEventListener('contextmenu', ended, true);
	};
	box.addEventListener('pointerdown', press, true);
	// A press that opened no menu (it was dragged away) ends here.
	box.addEventListener('pointerleave', end);
	return () => {
		end();
		box.removeEventListener('pointerdown', press, true);
		box.removeEventListener('pointerleave', end);
	};
};
