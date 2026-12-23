import { describe, expect, it } from 'vitest';

import {
	anchor,
	BAR_HEIGHT,
	BAR_MAX_WIDTH,
	BAR_MIN_WIDTH,
	contain,
	DEFAULT_BOX,
	grow,
	MIN_WIDTH,
	miniShape,
	move,
	place,
	readBox,
	resize,
	widthRange
} from './mini-geometry';

const WINDOW = { width: 1600, height: 900 };
const WIDE = { aspect: 16 / 9 };
const TALL = { aspect: 9 / 16 };
const BAR = { height: BAR_HEIGHT };

describe('miniShape', () => {
	it("is the picture's own aspect, 16:9 without a size", () => {
		expect(miniShape({ width: 1920, height: 1080 })).toEqual(WIDE);
		expect(miniShape({})).toEqual(WIDE);
		expect(miniShape({ width: 0, height: 100 })).toEqual(WIDE);
	});

	it('keeps a strip within limits', () => {
		expect(miniShape({ width: 100, height: 1000 })).toEqual({ aspect: 0.5 });
		expect(miniShape({ width: 1000, height: 100 })).toEqual({ aspect: 3 });
	});

	it('is a bar for sound alone, whatever its size', () => {
		expect(miniShape({ audio: true, width: 1920, height: 1080 })).toEqual(BAR);
	});
});

describe('widthRange', () => {
	it("stops at a share of the window's width and height", () => {
		expect(widthRange(WINDOW, WIDE)).toEqual({ min: MIN_WIDTH, max: 1280 });
		// A tall picture is as wide as its height allows.
		expect(widthRange(WINDOW, { aspect: 0.5 })).toEqual({ min: MIN_WIDTH, max: 360 });
	});

	it('keeps a bar between its own widths', () => {
		expect(widthRange(WINDOW, BAR)).toEqual({ min: BAR_MIN_WIDTH, max: BAR_MAX_WIDTH });
	});

	it('has one width in a window too small for the least', () => {
		expect(widthRange({ width: 200, height: 900 }, WIDE)).toEqual({ min: 160, max: 160 });
	});
});

describe('place', () => {
	it('starts at the bottom right', () => {
		expect(place(DEFAULT_BOX, WINDOW, WIDE)).toEqual({
			x: 1600 - 16 - 360,
			y: 900 - 16 - 202.5,
			width: 360,
			height: 202.5
		});
	});

	it('measures from the corner it is kept by, so it stays there in another window', () => {
		const box = { corner: 'tr' as const, dx: 24, dy: 40, size: 320 };
		expect(place(box, WINDOW, WIDE)).toMatchObject({ x: 1600 - 24 - 320, y: 40 });
		expect(place(box, { width: 1000, height: 700 }, WIDE)).toMatchObject({ x: 656, y: 40 });
		expect(place({ ...box, corner: 'bl' }, WINDOW, WIDE)).toMatchObject({
			x: 24,
			y: 900 - 40 - 180
		});
	});

	it('fits a window too small for where and how wide it was', () => {
		const box = { corner: 'tl' as const, dx: 900, dy: 500, size: 1200 };
		const small = { width: 800, height: 600 };
		const rect = place(box, small, WIDE);
		expect(rect.width).toBe(640);
		expect(rect.x + rect.width).toBeLessThanOrEqual(small.width);
		expect(rect.y + rect.height).toBeLessThanOrEqual(small.height);
	});

	it('gives a bar its height at any width', () => {
		expect(place({ ...DEFAULT_BOX, size: 1000 }, WINDOW, BAR)).toMatchObject({
			width: BAR_MAX_WIDTH,
			height: BAR_HEIGHT
		});
	});

	it('makes a tall picture as tall as a wide one is wide', () => {
		expect(place(DEFAULT_BOX, WINDOW, TALL)).toMatchObject({
			width: 203,
			height: 203 / TALL.aspect
		});
		expect(place({ ...DEFAULT_BOX, size: 640 }, WINDOW, TALL)).toMatchObject({
			width: 360,
			height: 640
		});
		// Never narrower than the least.
		expect(place({ ...DEFAULT_BOX, size: 240 }, WINDOW, TALL).width).toBe(MIN_WIDTH);
		expect(place(DEFAULT_BOX, WINDOW, { aspect: 1 })).toMatchObject({ width: 360, height: 360 });
	});
});

describe('anchor', () => {
	it('keeps it by the corner its centre is nearest to', () => {
		const size = { width: 320, height: 180 };
		expect(anchor({ x: 30, y: 20, ...size }, WINDOW)).toEqual({
			corner: 'tl',
			dx: 30,
			dy: 20,
			size: 320
		});
		expect(anchor({ x: 1200, y: 20, ...size }, WINDOW)).toMatchObject({ corner: 'tr', dx: 80 });
		expect(anchor({ x: 30, y: 700, ...size }, WINDOW)).toMatchObject({ corner: 'bl', dy: 20 });
		expect(anchor({ x: 1200, y: 700, ...size }, WINDOW)).toMatchObject({
			corner: 'br',
			dx: 80,
			dy: 20
		});
	});

	it("keeps a tall picture's height, and a bar's width", () => {
		expect(anchor({ x: 30, y: 20, width: 225, height: 400 }, WINDOW).size).toBe(400);
		expect(anchor({ x: 30, y: 20, width: 320, height: BAR_HEIGHT }, WINDOW).size).toBe(320);
	});

	it('puts it back where it was', () => {
		for (const rect of [
			{ x: 30, y: 20, width: 320, height: 180 },
			{ x: 1111, y: 603, width: 400, height: 225 }
		]) {
			expect(place(anchor(rect, WINDOW), WINDOW, WIDE)).toEqual(rect);
		}
		const tall = { x: 40, y: 60, width: 270, height: 480 };
		expect(place(anchor(tall, WINDOW), WINDOW, TALL)).toEqual(tall);
	});
});

describe('move', () => {
	const rect = { x: 100, y: 100, width: 320, height: 180 };

	it('follows the pointer within the window', () => {
		expect(move(rect, 50, -30, WINDOW)).toMatchObject({ x: 150, y: 70 });
		expect(move(rect, -500, -500, WINDOW)).toMatchObject({ x: 0, y: 0 });
		expect(move(rect, 5000, 5000, WINDOW)).toMatchObject({ x: 1280, y: 720 });
	});

	it('stays at the top left of a window smaller than it', () => {
		expect(contain(rect, { width: 200, height: 100 })).toMatchObject({ x: 0, y: 0 });
	});
});

describe('resize', () => {
	const rect = { x: 400, y: 300, width: 320, height: 180 };

	it('keeps the opposite corner and the shape', () => {
		expect(resize(rect, 'br', 160, 0, WINDOW, WIDE)).toEqual({
			x: 400,
			y: 300,
			width: 480,
			height: 270
		});
		// By the top left corner, the bottom right one stays.
		expect(resize(rect, 'tl', -160, 0, WINDOW, WIDE)).toEqual({
			x: 240,
			y: 210,
			width: 480,
			height: 270
		});
		expect(resize(rect, 'tr', 160, 0, WINDOW, WIDE)).toMatchObject({ x: 400, y: 210 });
		expect(resize(rect, 'bl', -160, 0, WINDOW, WIDE)).toMatchObject({ x: 240, y: 300 });
	});

	it('follows the pointer along whichever axis it went further', () => {
		expect(resize(rect, 'br', 10, 90, WINDOW, WIDE)).toMatchObject({ width: 480, height: 270 });
		expect(resize(rect, 'br', -80, 0, WINDOW, WIDE)).toMatchObject({ width: 240 });
	});

	it('stops at the least and the most it may be, and at the window', () => {
		expect(resize(rect, 'br', -5000, 0, WINDOW, WIDE)).toMatchObject({ width: MIN_WIDTH });
		// 500 px of room below it: no taller than that, so it does not move.
		expect(resize({ ...rect, y: 400 }, 'br', 5000, 0, WINDOW, WIDE)).toMatchObject({
			x: 400,
			y: 400,
			width: 888,
			height: 499.5
		});
		expect(resize({ ...rect, x: 0, y: 0 }, 'br', 5000, 0, WINDOW, WIDE).width).toBe(1280);
	});

	it('only makes a bar wider or narrower', () => {
		const bar = { x: 400, y: 300, width: 320, height: BAR_HEIGHT };
		expect(resize(bar, 'br', 100, 400, WINDOW, BAR)).toEqual({ ...bar, width: 420 });
		expect(resize(bar, 'tl', -100, -400, WINDOW, BAR)).toEqual({ ...bar, x: 300, width: 420 });
		expect(resize(bar, 'br', 5000, 0, WINDOW, BAR).width).toBe(BAR_MAX_WIDTH);
	});
});

describe('grow', () => {
	const rect = { x: 1264, y: 704, width: 320, height: 180 };

	it('keeps the corner it is anchored by', () => {
		expect(grow(rect, 16, 'br', WINDOW, WIDE)).toEqual({
			x: 1248,
			y: 695,
			width: 336,
			height: 189
		});
		expect(grow(rect, -16, 'br', WINDOW, WIDE)).toMatchObject({ x: 1280, width: 304 });
		expect(grow({ ...rect, x: 16, y: 16 }, 16, 'tl', WINDOW, WIDE)).toMatchObject({
			x: 16,
			y: 16,
			width: 336
		});
	});
});

describe('readBox', () => {
	it('reads a saved box and nothing else', () => {
		const box = { corner: 'tl', dx: 4, dy: 0, size: 300 };
		expect(readBox(box)).toEqual(box);
		expect(readBox(null)).toBeNull();
		expect(readBox('br')).toBeNull();
		expect(readBox({ ...box, corner: 'middle' })).toBeNull();
		expect(readBox({ ...box, dx: -1 })).toBeNull();
		expect(readBox({ ...box, size: '300' })).toBeNull();
		expect(readBox({ ...box, dy: Infinity })).toBeNull();
	});
});
