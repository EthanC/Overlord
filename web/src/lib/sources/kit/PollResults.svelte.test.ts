import { flushSync, mount, unmount, type Component } from 'svelte';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import type { Dashboard } from '#lib/api/types.ts';
import { DashboardStore, setDashboard } from '#lib/dashboard/store.svelte.ts';
import { formatNumber } from '#lib/time.svelte.ts';
import { feedPoll, type ShownPoll } from './poll';
import PollResults from './PollResults.svelte';

let app: Record<string, unknown> | undefined;
const original = Element.prototype.animate;

/** A poll of two options with those votes, as a payload's is read. */
const poll = (tabs: number, spaces: number) =>
	feedPoll({
		options: [
			{ label: 'Tabs', votes: tabs },
			{ label: 'Spaces', votes: spaces }
		],
		total_votes: tabs + spaces
	}) as ShownPoll;

/** Shows a poll on a dashboard that animates new items or not; returns how to change it. */
function show(first: ShownPoll, animate: boolean) {
	const dashboard = new DashboardStore();
	dashboard.dashboard = { id: 'd1', animate_arrivals: animate, arrival_ms: 300 } as Dashboard;
	const props = $state({ poll: first });
	const Shown = ((anchor: never, own: never) => {
		setDashboard(dashboard);
		return PollResults(anchor, own);
	}) as unknown as Component<{ poll: ShownPoll }>;
	app = mount(Shown, { target: document.body, props });
	flushSync();
	return (next: ShownPoll) => {
		props.poll = next;
		flushSync();
	};
}

/** The figures rolling out, in the page's order. */
const leaving = () =>
	[...document.querySelectorAll('.select-none')].map((figure) => figure.textContent);
const total = () => document.querySelector('section > p')?.textContent.trim();

beforeEach(() => {
	Element.prototype.animate = (() => ({ onfinish: null, cancel: () => {} })) as never;
});

afterEach(async () => {
	if (app) await unmount(app);
	app = undefined;
	document.body.replaceChildren();
	Element.prototype.animate = original;
});

describe('PollResults', () => {
	it('rolls the votes that changed and their total', () => {
		const change = show(poll(12, 30), true);
		expect(leaving()).toEqual([]);
		change(poll(15, 30));
		expect(leaving()).toEqual(['2', '2']);
	});

	it('rolls a change of the total that its options’ compact votes do not show', () => {
		const change = show(poll(1200, 3000), true);
		change(poll(1201, 3000));
		expect(leaving()).toEqual(['0']);
	});

	it('changes at once when the dashboard does not animate new items', () => {
		const change = show(poll(12, 30), false);
		change(poll(1500, 30));
		expect(leaving()).toEqual([]);
		expect(total()).toBe(`${formatNumber(1530)} votes`);
	});

	it('names a single vote', () => {
		show(poll(1, 0), true);
		expect(total()).toBe('1 vote');
	});
});
