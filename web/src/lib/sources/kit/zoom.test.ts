import { describe, expect, it } from 'vitest';

import {
	clampOffset,
	fitScale,
	MAX_ZOOM,
	MIN_ZOOM,
	wheelPixels,
	wheelZoom,
	zoomAt,
	zoomScale
} from './zoom';

describe('fitScale', () => {
	it('fits the limiting side, scaling up or down', () => {
		expect(fitScale({ width: 2000, height: 1000 }, { width: 1000, height: 1000 })).toBe(0.5);
		expect(fitScale({ width: 100, height: 200 }, { width: 1000, height: 800 })).toBe(4);
	});

	it('leaves degenerate sizes alone', () => {
		expect(fitScale({ width: 0, height: 100 }, { width: 100, height: 100 })).toBe(1);
		expect(fitScale({ width: 100, height: 100 }, { width: 0, height: 0 })).toBe(1);
	});
});

describe('zoomScale', () => {
	it('zooms to the picture’s own pixels within the limits', () => {
		expect(zoomScale(0.25)).toBe(4);
		expect(zoomScale(0.8)).toBe(MIN_ZOOM);
		expect(zoomScale(3)).toBe(MIN_ZOOM);
		expect(zoomScale(0.01)).toBe(MAX_ZOOM);
		expect(zoomScale(0)).toBe(MIN_ZOOM);
	});
});

describe('wheelPixels', () => {
	it('converts lines and pages to pixels', () => {
		expect(wheelPixels({ deltaY: 100, deltaMode: 0 }, 800)).toBe(100);
		expect(wheelPixels({ deltaY: 3, deltaMode: 1 }, 800)).toBe(48);
		expect(wheelPixels({ deltaY: -1, deltaMode: 2 }, 800)).toBe(-800);
	});
});

describe('wheelZoom', () => {
	it('zooms in on wheel up and out on wheel down', () => {
		const zoomedIn = wheelZoom(1, -100);
		expect(zoomedIn).toBeGreaterThan(1.2);
		expect(wheelZoom(zoomedIn, 100)).toBe(1);
		expect(wheelZoom(4, 100)).toBeLessThan(4);
	});

	it('stays between the fitted size and the maximum', () => {
		expect(wheelZoom(1, 1000)).toBe(1);
		expect(wheelZoom(MAX_ZOOM, -1000)).toBe(MAX_ZOOM);
	});

	it('snaps back to the fitted size when close', () => {
		expect(wheelZoom(1.05, 20)).toBe(1);
	});
});

describe('clampOffset', () => {
	const viewport = { width: 1000, height: 800 };

	it('centres an axis the image fits on', () => {
		expect(clampOffset({ x: 50, y: -30 }, { width: 900, height: 600 }, viewport)).toEqual({
			x: 0,
			y: 0
		});
	});

	it('stops the edges at the viewport’s', () => {
		const scaled = { width: 2000, height: 1600 };
		expect(clampOffset({ x: 900, y: -900 }, scaled, viewport)).toEqual({ x: 500, y: -400 });
		expect(clampOffset({ x: -120, y: 30 }, scaled, viewport)).toEqual({ x: -120, y: 30 });
	});
});

describe('zoomAt', () => {
	it('keeps the point under the pointer in place', () => {
		const pointer = { x: 100, y: -50 };
		const offset = zoomAt(pointer, { x: 0, y: 0 }, 1, 2);
		expect(offset).toEqual({ x: -100, y: 50 });
		// The picture point that was under the pointer: (pointer - offset) / scale.
		expect((pointer.x - offset.x) / 2).toBe(100);
		expect((pointer.y - offset.y) / 2).toBe(-50);
	});

	it('zooming back out at the same point undoes it', () => {
		const pointer = { x: -40, y: 70 };
		const zoomed = zoomAt(pointer, { x: 0, y: 0 }, 1, 3);
		const back = zoomAt(pointer, zoomed, 3, 1);
		expect(back.x).toBeCloseTo(0);
		expect(back.y).toBeCloseTo(0);
	});
});
