import { readFileSync } from 'node:fs';

import { describe, expect, it } from 'vitest';

import {
	feedAnimation,
	isPlayable,
	MAX_SECONDS,
	PlaySlots,
	type Release
} from './metric-animation';

describe('feedAnimation', () => {
	it('reads an address and an end', () => {
		expect(feedAnimation({ url: ' https://a.example/like.json ' })).toEqual({
			url: 'https://a.example/like.json'
		});
		expect(feedAnimation({ url: '/demo/like.json', until: '2027-01-10T00:00:00Z' })).toEqual({
			url: '/demo/like.json',
			until: Date.UTC(2027, 0, 10)
		});
	});

	it('is none without a safe address, or with an end that is no date', () => {
		for (const url of [
			'',
			'javascript:alert(1)',
			'//a.example/like.json',
			'data:text/json,{}',
			5
		]) {
			expect(feedAnimation({ url })).toBeUndefined();
		}
		expect(feedAnimation({ url: '/a.json', until: 'soon' })).toBeUndefined();
		for (const value of [undefined, null, 'https://a.example/like.json', []]) {
			expect(feedAnimation(value)).toBeUndefined();
		}
	});
});

describe('isPlayable', () => {
	const file = { fr: 60, ip: 0, op: 60, w: 132, h: 132, layers: [{}] };

	it('takes a few seconds of shapes', () => {
		expect(isPlayable(file)).toBe(true);
		expect(isPlayable({ ...file, assets: [{ id: 'comp_0', layers: [] }] })).toBe(true);
		expect(isPlayable({ ...file, assets: [{ p: 'data:image/png;base64,AA' }] })).toBe(true);
		const demo: unknown = JSON.parse(readFileSync('static/demo/like.json', 'utf8'));
		expect(isPlayable(demo)).toBe(true);
	});

	it('refuses what is no animation, or too long a one', () => {
		for (const other of [
			null,
			[],
			{},
			{ ...file, layers: [] },
			{ ...file, fr: 0 },
			{ ...file, w: 'wide' },
			{ ...file, op: 0 },
			{ ...file, op: 60 * MAX_SECONDS + 1 }
		]) {
			expect(isPlayable(other)).toBe(false);
		}
	});

	it('refuses one that needs a file from elsewhere', () => {
		expect(isPlayable({ ...file, assets: [{ u: 'https://b.example/', p: 'a.png' }] })).toBe(false);
		expect(isPlayable({ ...file, fonts: { list: [{ fPath: 'https://b.example/a' }] } })).toBe(
			false
		);
	});
});

describe('PlaySlots', () => {
	it('hands out its places, and one given back to who waited longest', () => {
		const slots = new PlaySlots(1);
		const first = slots.take();
		expect(first).toBeDefined();
		expect(slots.take()).toBeUndefined();

		const started: string[] = [];
		const given: Release[] = [];
		const wait = (name: string) =>
			slots.whenFree((release) => {
				started.push(name);
				given.push(release);
			});
		wait('a');
		const stop = wait('b');
		wait('c');
		expect(started).toEqual([]);
		first?.();
		// Given back once, however often it is said.
		first?.();
		expect(started).toEqual(['a']);
		stop();
		given[0]?.();
		expect(started).toEqual(['a', 'c']);
		given[1]?.();
		expect(slots.take()).toBeDefined();
	});

	it('starts at once when a place is free', () => {
		const started: Release[] = [];
		new PlaySlots(1).whenFree((release) => started.push(release));
		expect(started).toHaveLength(1);
	});
});
