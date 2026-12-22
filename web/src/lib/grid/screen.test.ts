import { readFileSync } from 'node:fs';

import { describe, expect, it } from 'vitest';

import { widgetDefinitions, widgetMinSize } from '#lib/widgets/registry.ts';
import {
	CELLS_PER_SLOT,
	DEFAULT_SCREEN_COLUMNS,
	GRID_ROWS,
	MAX_COLUMNS,
	screenColumns,
	screenSlots
} from './screen';

describe('screenSlots', () => {
	it('gives a larger screen room for more default widgets side by side', () => {
		expect(screenSlots(1920)).toBe(4);
		expect(screenSlots(2560)).toBe(5);
		expect(screenSlots(3440)).toBe(7);
		expect(screenSlots(3840)).toBe(8);
	});

	it('keeps a slot about as wide on every common screen', () => {
		// Widths in CSS pixels: laptops, scaled and unscaled monitors, ultrawides.
		for (const width of [1280, 1366, 1440, 1536, 1600, 1920, 2048, 2560, 3440, 3840, 5120]) {
			const slot = width / screenSlots(width);
			expect(slot, `${width}`).toBeGreaterThanOrEqual(400);
			expect(slot, `${width}`).toBeLessThanOrEqual(560);
		}
	});

	it('shows at least two slots, and no more than a layout can reach', () => {
		expect(screenSlots(0)).toBe(2);
		expect(screenSlots(768)).toBe(2);
		expect(screenSlots(100_000)).toBe(MAX_COLUMNS / CELLS_PER_SLOT);
	});
});

describe('screenColumns', () => {
	it('gives 12 columns a slot', () => {
		expect(screenColumns(1920)).toBe(48);
		expect(screenColumns(2560)).toBe(60);
		expect(screenColumns(3840)).toBe(96);
		expect(screenColumns(1920)).toBe(DEFAULT_SCREEN_COLUMNS);
	});

	it('splits every screen evenly into 2, 3, 4 or 6 widgets, as the rows do', () => {
		for (let width = 320; width <= 8000; width += 16) {
			const columns = screenColumns(width);
			expect(columns).toBeLessThanOrEqual(MAX_COLUMNS);
			for (const across of [2, 3, 4, 6]) expect(columns % across, `${width}`).toBe(0);
		}
		for (const across of [2, 3, 4, 6]) expect(GRID_ROWS % across).toBe(0);
	});

	it('fills every screen with widgets at their default width', () => {
		expect(widgetDefinitions.length).toBeGreaterThan(0);
		for (const { kind, defaultSize } of widgetDefinitions) {
			// Whole slots, or a share of one that fills it.
			const fills = defaultSize.w % CELLS_PER_SLOT === 0 || CELLS_PER_SLOT % defaultSize.w === 0;
			expect(fills, `${kind}`).toBe(true);
		}
		for (const kind of ['feed', 'list']) {
			expect(widgetDefinitions.find((d) => d.kind === kind)?.defaultSize.w).toBe(CELLS_PER_SLOT);
		}
	});

	it('fills every screen with widgets at their smallest width', () => {
		const minimums = [
			...widgetDefinitions.map(({ kind, minSize }) => ({ kind, w: minSize.w })),
			{ kind: 'unknown', w: widgetMinSize('no-such-widget').w }
		];
		for (const { kind, w } of minimums) {
			expect(CELLS_PER_SLOT % w, `${kind}`).toBe(0);
			// What that rule is for: none cut off and no room left over, on any screen.
			for (let width = 320; width <= 8000; width += 16) {
				expect(screenColumns(width) % w, `${kind} at ${width}`).toBe(0);
			}
		}
		expect(screenColumns(1920) / widgetMinSize('feed').w).toBe(8);
		expect(screenColumns(2560) / widgetMinSize('feed').w).toBe(10);
		expect(screenColumns(3840) / widgetMinSize('feed').w).toBe(16);
	});
});

describe('app.html', () => {
	const html = readFileSync('src/app.html', 'utf8');
	const script = /<script>([\s\S]*?)<\/script>/.exec(html)?.[1] ?? '';

	/** Runs the page's inline script on a screen and in a window of the given widths. */
	function run(availWidth: number, innerWidth: number): Map<string, string> {
		const set = new Map<string, string>();
		const style = { setProperty: (name: string, value: string) => set.set(name, value) };
		new Function('screen', 'innerWidth', 'document', script)({ availWidth }, innerWidth, {
			documentElement: { style }
		});
		return set;
	}

	it('gives the page the screen width and the columns `screenColumns` counts', () => {
		expect(script).not.toBe('');
		for (let width = 320; width <= 8000; width += 16) {
			const set = run(width, width - 16);
			expect(set.get('--screen-width')).toBe(`${width}px`);
			expect(set.get('--screen-columns'), `${width}`).toBe(String(screenColumns(width)));
		}
	});

	it('counts the columns of a window wider than the screen (zoomed out)', () => {
		expect(run(1920, 2560).get('--screen-columns')).toBe('60');
		expect(run(1920, 2560).get('--screen-width')).toBe('1920px');
	});
});
