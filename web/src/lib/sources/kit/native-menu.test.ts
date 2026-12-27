import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { nativeMenu } from './native-menu';

describe('nativeMenu', () => {
	let box: HTMLElement;
	let detach: () => void;
	const press = (init: PointerEventInit) =>
		box.firstElementChild?.dispatchEvent(
			new PointerEvent('pointerdown', { bubbles: true, pointerType: 'mouse', ...init })
		);
	const handed = () => box.hasAttribute('data-native-menu');

	beforeEach(() => {
		vi.useFakeTimers();
		box = document.createElement('div');
		box.innerHTML = '<button></button><video></video>';
		document.body.append(box);
		detach = nativeMenu(box) as () => void;
	});
	afterEach(() => {
		detach();
		box.remove();
		vi.useRealTimers();
	});

	it('hands the pointer to the media from a right press until the menu has opened', () => {
		press({ button: 2 });
		expect(handed()).toBe(true);
		box.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true }));
		expect(handed()).toBe(true);
		vi.runAllTimers();
		expect(handed()).toBe(false);
	});

	it('leaves other presses alone', () => {
		press({ button: 0 });
		expect(handed()).toBe(false);
		press({ button: 2, pointerType: 'touch' });
		expect(handed()).toBe(false);
	});

	it('ends when the pointer leaves without a menu', () => {
		press({ button: 2 });
		box.dispatchEvent(new PointerEvent('pointerleave'));
		expect(handed()).toBe(false);
	});
});
