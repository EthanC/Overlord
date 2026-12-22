import { describe, expect, it } from 'vitest';

import { pickWindow, type WindowLike } from './clients';

const scope = 'https://overlord.example/';
const windowAt = (url: string, extra: Partial<WindowLike> = {}): WindowLike => ({
	url,
	focused: false,
	visibilityState: 'hidden',
	...extra
});

describe('pickWindow', () => {
	it('prefers the focused window, then a visible one, then any', () => {
		const hidden = windowAt(`${scope}`);
		const visible = windowAt(`${scope}?a`, { visibilityState: 'visible' });
		const focused = windowAt(`${scope}?b`, { focused: true, visibilityState: 'visible' });
		expect(pickWindow([hidden, visible, focused], scope)).toBe(focused);
		expect(pickWindow([hidden, visible], scope)).toBe(visible);
		expect(pickWindow([hidden], scope)).toBe(hidden);
	});

	it('skips windows outside the scope, and finds none without any', () => {
		const other = windowAt('https://elsewhere.example/', { focused: true });
		expect(pickWindow([other], scope)).toBeUndefined();
		expect(pickWindow([], scope)).toBeUndefined();
	});
});
