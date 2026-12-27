import { flushSync, mount, unmount, type Component } from 'svelte';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import type { Dashboard } from '#lib/api/types.ts';
import { DashboardStore, setDashboard } from '#lib/dashboard/store.svelte.ts';
import RollingCount from './RollingCount.svelte';
import { provideRowView } from './row-view';

interface FakeAnimation {
	keyframes: Keyframe[];
	duration: number;
	onfinish: (() => void) | null;
	cancel: () => void;
}

let app: Record<string, unknown> | undefined;
let animations: FakeAnimation[] = [];
const original = Element.prototype.animate;

/** Shows a count on a dashboard that animates new items or not; returns how to change it. */
function show(value: number, animate: boolean, drawn = true) {
	const dashboard = new DashboardStore();
	dashboard.dashboard = { id: 'd1', animate_arrivals: animate, arrival_ms: 700 } as Dashboard;
	const props = $state({ value });
	const Counted = ((anchor: never, own: never) => {
		setDashboard(dashboard);
		provideRowView(() => drawn);
		return RollingCount(anchor, own);
	}) as unknown as Component<{ value: number }>;
	app = mount(Counted, { target: document.body, props });
	flushSync();
	return (next: number) => {
		props.value = next;
		flushSync();
	};
}

const leaving = () => document.body.querySelector('[aria-hidden]')?.textContent;

beforeEach(() => {
	animations = [];
	Element.prototype.animate = ((keyframes: Keyframe[], options: { duration: number }) => {
		const animation: FakeAnimation = {
			keyframes,
			duration: options.duration,
			onfinish: null,
			cancel: () => {}
		};
		animations.push(animation);
		return animation;
	}) as never;
});

afterEach(async () => {
	if (app) await unmount(app);
	app = undefined;
	document.body.replaceChildren();
	Element.prototype.animate = original;
});

describe('RollingCount', () => {
	it('rolls nothing in a row out of view', () => {
		const change = show(1200, true, false);
		change(1300);
		expect(animations).toHaveLength(0);
		expect(document.body.textContent).toBe('1.3K');
	});

	it('rolls what changed over the dashboard’s arrival time, then is plain text', () => {
		const change = show(1200, true);
		expect(animations).toHaveLength(0);
		change(1300);
		expect(leaving()).toBe('2');
		expect(animations.map((a) => a.duration)).toEqual([700, 700]);
		// Up: the new text comes from below.
		expect(animations.map((a) => a.keyframes[0]?.transform).toSorted()).toEqual([
			'translateY(0%)',
			'translateY(100%)'
		]);
		animations.find((a) => a.onfinish)?.onfinish?.();
		flushSync();
		expect(document.body.textContent).toBe('1.3K');
		expect(document.body.querySelector('span')).toBeNull();
	});

	it('rolls the other way when the count falls, and anew when it changes meanwhile', () => {
		const change = show(5, true);
		change(4);
		expect(animations.some((a) => a.keyframes[0]?.transform === 'translateY(-100%)')).toBe(true);
		change(6);
		expect(leaving()).toBe('4');
		expect(animations).toHaveLength(4);
	});

	it('does not roll for a change that does not show', () => {
		const change = show(34_110, true);
		change(34_120);
		expect(animations).toHaveLength(0);
	});

	it('changes at once when the dashboard does not animate new items', () => {
		const change = show(5, false);
		change(6);
		expect(animations).toHaveLength(0);
		expect(document.body.textContent).toBe('6');
	});
});
