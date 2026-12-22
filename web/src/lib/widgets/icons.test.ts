import { describe, expect, it } from 'vitest';

import { searchIcons, WIDGET_ICONS, widgetIcon } from './icons';

describe('widget icons', () => {
	it('has unique kebab-case names the server accepts', () => {
		const names = WIDGET_ICONS.map((entry) => entry.name);
		expect(new Set(names).size).toBe(names.length);
		for (const name of names) expect(name).toMatch(/^[a-z0-9][a-z0-9-]{0,63}$/);
	});

	it('looks icons up by name', () => {
		expect(widgetIcon('rocket')).toBeDefined();
		expect(widgetIcon('')).toBeUndefined();
		expect(widgetIcon('no-such-icon')).toBeUndefined();
	});

	it('matches every word of the query', () => {
		expect(searchIcons('').length).toBe(WIDGET_ICONS.length);
		expect(searchIcons('chart').map((e) => e.name)).toEqual([
			'chart-line',
			'chart-column',
			'chart-pie'
		]);
		expect(searchIcons('CLOUD sun').map((e) => e.name)).toEqual(['cloud-sun']);
		expect(searchIcons('zzz')).toEqual([]);
	});
});
