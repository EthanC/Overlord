import { describe, expect, it } from 'vitest';

import { notifyMode, strongerMode } from './mode';

describe('notifyMode', () => {
	it('reads the three modes and anything else as off', () => {
		expect(notifyMode('off')).toBe('off');
		expect(notifyMode('sound')).toBe('sound');
		expect(notifyMode('on')).toBe('on');
		expect(notifyMode(undefined)).toBe('off');
		expect(notifyMode('loud')).toBe('off');
		expect(notifyMode(true)).toBe('off');
	});
});

describe('strongerMode', () => {
	it('prefers a notification to a sound to nothing', () => {
		expect(strongerMode('off', 'sound')).toBe('sound');
		expect(strongerMode('on', 'sound')).toBe('on');
		expect(strongerMode('sound', 'on')).toBe('on');
		expect(strongerMode('off', 'off')).toBe('off');
	});
});
