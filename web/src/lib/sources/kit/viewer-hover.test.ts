import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { AWAY_MS, onMedia, trackHover } from './viewer-hover';

const get = (id: string) => document.getElementById(id)!;

/** A viewer with an item, Next, a panel holding a thumbnail, and a tooltip outside it. */
function renderViewer() {
	document.body.innerHTML = `
		<div id="viewer">
			<div id="item" data-media><img id="picture" /></div>
			<button id="next"><svg id="chevron"></svg></button>
			<div id="panel" data-panel><button id="thumbnail"></button></div>
		</div>
		<div id="tooltip"></div>`;
	return get('viewer');
}

/** Opens a menu of the panel's, which renders beside it. */
function openMenu() {
	const menu = document.createElement('div');
	menu.id = 'menu';
	menu.setAttribute('data-flyout', '');
	menu.innerHTML = '<div id="option"></div>';
	get('viewer').append(menu);
	return menu;
}

function send(type: string, id: string, init: PointerEventInit = {}) {
	get(id).dispatchEvent(
		new PointerEvent(type, { bubbles: type !== 'pointerleave', pointerType: 'mouse', ...init })
	);
}

/** Presses a key with the focus on the element with `id`. */
function key(id: string) {
	get(id).dispatchEvent(new KeyboardEvent('keydown', { bubbles: true, key: 'Tab' }));
}

/** Moves the focus to the element with `id`. */
function focus(id: string) {
	get(id).focus();
	expect(document.activeElement).toBe(get(id));
}

/** Moves the mouse onto the element with `id`, as a browser tells it. */
function point(id: string) {
	send('pointerover', id);
	send('pointermove', id);
}

describe('onMedia', () => {
	beforeEach(renderViewer);

	it('holds the item, the panel and what is in them', () => {
		expect(onMedia(get('item'))).toBe(true);
		expect(onMedia(get('picture'))).toBe(true);
		expect(onMedia(get('panel'))).toBe(true);
		expect(onMedia(get('thumbnail'))).toBe(true);
	});

	it('holds a menu of the panel that renders outside it', () => {
		openMenu();
		expect(onMedia(get('option'))).toBe(true);
	});

	it('holds nothing else', () => {
		expect(onMedia(get('viewer'))).toBe(false);
		expect(onMedia(get('next'))).toBe(false);
		expect(onMedia(get('chevron'))).toBe(false);
		expect(onMedia(get('tooltip'))).toBe(false);
		expect(onMedia(document)).toBe(false);
		expect(onMedia(null)).toBe(false);
	});
});

describe('trackHover', () => {
	let away: boolean | undefined;
	let stop: () => void;

	beforeEach(() => {
		vi.useFakeTimers();
		away = undefined;
		stop = trackHover(renderViewer(), (value) => (away = value));
	});

	afterEach(() => {
		stop();
		vi.useRealTimers();
	});

	it('tells nothing before the mouse first moves', () => {
		// What a browser sends when the viewer is laid out under a resting mouse.
		send('pointerover', 'viewer');
		send('pointerleave', 'viewer');
		vi.advanceTimersByTime(AWAY_MS * 2);
		expect(away).toBeUndefined();
	});

	it('is away once the mouse has rested off the item', () => {
		point('viewer');
		vi.advanceTimersByTime(AWAY_MS - 1);
		expect(away).toBeUndefined();
		vi.advanceTimersByTime(1);
		expect(away).toBe(true);
	});

	it('is away on a button beside the item', () => {
		point('item');
		send('pointerover', 'chevron');
		vi.advanceTimersByTime(AWAY_MS);
		expect(away).toBe(true);
	});

	it('is back at once on the item and on the panel', () => {
		point('viewer');
		vi.advanceTimersByTime(AWAY_MS);
		send('pointerover', 'picture');
		expect(away).toBe(false);
		send('pointerover', 'viewer');
		vi.advanceTimersByTime(AWAY_MS);
		expect(away).toBe(true);
		send('pointerover', 'thumbnail');
		expect(away).toBe(false);
	});

	it('stays on a mouse that crosses from the item to the panel in time', () => {
		point('item');
		send('pointerover', 'viewer');
		vi.advanceTimersByTime(AWAY_MS - 1);
		send('pointerover', 'panel');
		vi.advanceTimersByTime(AWAY_MS * 2);
		expect(away).toBe(false);
	});

	it('counts the time away from when the mouse left, whatever it crosses', () => {
		point('item');
		send('pointerover', 'viewer');
		vi.advanceTimersByTime(AWAY_MS - 1);
		send('pointerover', 'next');
		vi.advanceTimersByTime(1);
		expect(away).toBe(true);
	});

	it('is away when the mouse leaves the window, not when it goes onto a tooltip', () => {
		point('item');
		send('pointerleave', 'viewer', { relatedTarget: get('tooltip') });
		vi.advanceTimersByTime(AWAY_MS);
		expect(away).toBe(false);
		send('pointerleave', 'viewer');
		vi.advanceTimersByTime(AWAY_MS);
		expect(away).toBe(true);
	});

	it('waits for an open menu of the panel to close', () => {
		point('item');
		const menu = openMenu();
		send('pointerover', 'option');
		send('pointerover', 'viewer');
		vi.advanceTimersByTime(AWAY_MS * 4);
		expect(away).toBe(false);
		menu.remove();
		vi.advanceTimersByTime(AWAY_MS);
		expect(away).toBe(true);
	});

	it('is never away for a touch or a pen, which bring the panel back', () => {
		send('pointerover', 'viewer', { pointerType: 'touch' });
		send('pointermove', 'viewer', { pointerType: 'touch' });
		send('pointerleave', 'viewer', { pointerType: 'pen' });
		vi.advanceTimersByTime(AWAY_MS);
		expect(away).toBeUndefined();

		point('viewer');
		vi.advanceTimersByTime(AWAY_MS);
		expect(away).toBe(true);
		send('pointerdown', 'viewer', { pointerType: 'touch' });
		expect(away).toBe(false);
	});

	it('stays for a control of the panel that a key gave the focus', () => {
		point('viewer');
		vi.advanceTimersByTime(AWAY_MS);
		expect(away).toBe(true);
		key('next');
		focus('thumbnail');
		expect(away).toBe(false);
		vi.advanceTimersByTime(AWAY_MS * 2);
		expect(away).toBe(false);
		// Keys pressed there keep it; the focus going on to Next lets it go.
		key('thumbnail');
		key('thumbnail');
		focus('next');
		vi.advanceTimersByTime(AWAY_MS);
		expect(away).toBe(true);
	});

	it('goes from a control the mouse gave the focus, whatever keys follow', () => {
		point('thumbnail');
		send('pointerdown', 'thumbnail');
		focus('thumbnail');
		send('pointerover', 'viewer');
		vi.advanceTimersByTime(AWAY_MS);
		expect(away).toBe(true);
		key('thumbnail');
		vi.advanceTimersByTime(AWAY_MS);
		expect(away).toBe(true);
	});

	it('goes when the focus a key gave leaves the viewer', () => {
		point('viewer');
		key('next');
		focus('thumbnail');
		expect(away).toBe(false);
		get('thumbnail').blur();
		vi.advanceTimersByTime(AWAY_MS);
		expect(away).toBe(true);
	});

	it('goes when the control a key gave the focus is removed', () => {
		point('viewer');
		key('next');
		focus('thumbnail');
		vi.advanceTimersByTime(AWAY_MS * 2);
		expect(away).toBe(false);
		// As a video's controls go when the next item is a picture: no event tells.
		const gone = vi.fn<() => void>();
		get('viewer').addEventListener('focusout', gone);
		get('thumbnail').remove();
		expect(gone).not.toHaveBeenCalled();
		vi.advanceTimersByTime(AWAY_MS);
		expect(away).toBe(true);
	});

	it('keeps the panel a key holds while the mouse moves about beside the item', () => {
		point('viewer');
		key('next');
		focus('thumbnail');
		send('pointerover', 'next');
		vi.advanceTimersByTime(AWAY_MS * 2);
		send('pointerover', 'viewer');
		vi.advanceTimersByTime(AWAY_MS * 2);
		expect(away).toBe(false);
	});

	it('tells nothing once stopped', () => {
		point('viewer');
		stop();
		vi.advanceTimersByTime(AWAY_MS);
		send('pointerover', 'item');
		expect(away).toBeUndefined();
	});
});
