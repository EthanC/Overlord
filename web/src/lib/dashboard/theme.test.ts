import { describe, expect, it } from 'vitest';

import { DASHBOARD_THEMES, DEFAULT_THEME, knownTheme, themeInfo } from './theme';

describe('knownTheme', () => {
	it('keeps a known theme', () => {
		for (const { value } of DASHBOARD_THEMES) expect(knownTheme(value)).toBe(value);
	});

	it('falls back to the default for anything else', () => {
		for (const theme of [undefined, null, 1, '', 'Obsidian', '"><script>', 'dark']) {
			expect(knownTheme(theme)).toBe(DEFAULT_THEME);
		}
	});
});

describe('themeInfo', () => {
	it('gives the browser one colour per scheme for the system theme, one for Obsidian', () => {
		expect(themeInfo('system').browserColors.map((c) => c.media)).toEqual([
			'(prefers-color-scheme: dark)',
			'(prefers-color-scheme: light)'
		]);
		expect(themeInfo('obsidian').browserColors).toEqual([{ color: '#000000' }]);
		expect(themeInfo('nope').value).toBe(DEFAULT_THEME);
	});
});
