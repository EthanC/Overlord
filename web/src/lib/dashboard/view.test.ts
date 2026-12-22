import { afterEach, describe, expect, it } from 'vitest';

import { DEFAULT_VIEW_HEIGHT, initialViewHeight, saveViewHeight, VIEW_HEIGHT_COOKIE } from './view';

describe('initialViewHeight', () => {
	it('reads the saved height among other cookies', () => {
		expect(initialViewHeight('sidebar_state=true; view_height=1440')).toBe(1440);
		expect(initialViewHeight('view_height=937.5')).toBe(938);
	});

	it('assumes a 1080p window without a readable cookie', () => {
		expect(initialViewHeight('')).toBe(DEFAULT_VIEW_HEIGHT);
		expect(initialViewHeight('sidebar_state=true')).toBe(DEFAULT_VIEW_HEIGHT);
		expect(initialViewHeight('view_height=')).toBe(DEFAULT_VIEW_HEIGHT);
		expect(initialViewHeight('view_height=tall')).toBe(DEFAULT_VIEW_HEIGHT);
		expect(initialViewHeight('my_view_height=500')).toBe(DEFAULT_VIEW_HEIGHT);
	});

	it('keeps the height within bounds', () => {
		expect(initialViewHeight('view_height=1')).toBe(240);
		expect(initialViewHeight('view_height=-600')).toBe(240);
		expect(initialViewHeight('view_height=1e9')).toBe(4320);
	});
});

describe('saveViewHeight', () => {
	afterEach(() => {
		document.cookie = `${VIEW_HEIGHT_COOKIE}=; path=/; max-age=0`;
	});

	it('saves a height that initialViewHeight reads back', () => {
		saveViewHeight(1234.4);
		expect(initialViewHeight(document.cookie)).toBe(1234);
	});

	it('saves nothing for a window without a height', () => {
		saveViewHeight(0);
		expect(document.cookie).not.toContain(VIEW_HEIGHT_COOKIE);
	});
});
