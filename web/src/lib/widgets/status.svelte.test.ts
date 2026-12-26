import { flushSync } from 'svelte';
import { describe, expect, it } from 'vitest';

import type { FeedStatus } from '#lib/api/types.ts';

import { WidgetStatus } from './status.svelte';

const status = (state: FeedStatus['state']): FeedStatus => ({
	state,
	message: null,
	due_at: null,
	updated_at: '2026-01-01T00:00:00Z'
});

const jump = () => {};

describe('WidgetStatus', () => {
	it('is unknown until a body reports, and again once it is gone', () => {
		const frame = new WidgetStatus();
		expect(frame.current).toBeNull();

		const forget = frame.report(() => status('ok'));
		expect(frame.current?.state).toBe('ok');

		forget();
		expect(frame.current).toBeNull();
	});

	it('reads a status that is not known yet as unknown', () => {
		const frame = new WidgetStatus();
		frame.report(() => undefined);
		expect(frame.current).toBeNull();
	});

	it('follows the status the body reads', () => {
		const frame = new WidgetStatus();
		let feed = $state.raw<FeedStatus | null>(null);
		frame.report(() => feed);

		const seen: (string | null)[] = [];
		const stop = $effect.root(() => {
			$effect(() => {
				seen.push(frame.current?.state ?? null);
			});
		});
		flushSync();
		feed = status('starting');
		flushSync();
		feed = status('error');
		flushSync();
		stop();

		expect(seen).toEqual([null, 'starting', 'error']);
	});

	it('keeps a newer body when an older one is destroyed after it', () => {
		const frame = new WidgetStatus();
		const forgetOld = frame.report(() => status('error'));
		frame.report(() => status('ok'));

		forgetOld();
		expect(frame.current?.state).toBe('ok');
	});

	it('offers a jump to the top only while the body gives one', () => {
		const frame = new WidgetStatus();
		expect(frame.jumpToTop).toBeNull();

		let scrolledDown = $state(false);
		const forget = frame.reportJump(() => (scrolledDown ? jump : null));
		expect(frame.jumpToTop).toBeNull();
		scrolledDown = true;
		expect(frame.jumpToTop).toBe(jump);

		forget();
		expect(frame.jumpToTop).toBeNull();
	});
});
