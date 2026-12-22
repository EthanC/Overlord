import { describe, expect, it } from 'vitest';

import { initialSidebarOpen } from './state';

describe('initialSidebarOpen', () => {
	it('starts collapsed without the cookie', () => {
		expect(initialSidebarOpen('')).toBe(false);
		expect(initialSidebarOpen('theme=dark; other=1')).toBe(false);
	});

	it('restores the state the provider saved', () => {
		expect(initialSidebarOpen('sidebar_state=true')).toBe(true);
		expect(initialSidebarOpen('a=1; sidebar_state=false; b=2')).toBe(false);
		expect(initialSidebarOpen('a=1;sidebar_state=true')).toBe(true);
	});

	it('treats an unknown value as collapsed', () => {
		expect(initialSidebarOpen('sidebar_state=expanded')).toBe(false);
	});
});
