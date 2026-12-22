import { describe, expect, it } from 'vitest';

import type { ConfigField, SourceMeta } from '#lib/api/types.ts';
import {
	fieldRows,
	fieldSections,
	initialSource,
	initialValues,
	isSet,
	missingRequired,
	overBudget,
	rangeProblems,
	sliderScale,
	toConfig
} from './config';

const fields: ConfigField[] = [
	{
		key: 'query',
		label: 'Query',
		help: null,
		required: true,
		default: null,
		group: null,
		row: null,
		input: { type: 'text', placeholder: null, multiline: false, max_length: 100 }
	},
	{
		key: 'interval',
		label: 'Interval',
		help: null,
		required: false,
		default: 5,
		group: 'Timing',
		row: null,
		input: {
			type: 'number',
			min: 1,
			max: 60,
			step: 1,
			integer: true,
			slider: false,
			at_least: null,
			zero: null
		}
	},
	{
		key: 'flag',
		label: 'Flag',
		help: null,
		required: false,
		default: null,
		group: null,
		row: null,
		input: { type: 'boolean' }
	}
];

describe('initialValues', () => {
	it('uses stored config, then defaults', () => {
		expect(initialValues(fields, { query: 'rust' })).toEqual({
			query: 'rust',
			interval: 5,
			flag: false
		});
	});
});

describe('toConfig', () => {
	it('drops empty values and trims text', () => {
		expect(toConfig(fields, { query: '  x ', interval: null, flag: true })).toEqual({
			query: 'x',
			flag: true
		});
	});

	it('leaves out values equal to the default', () => {
		expect(toConfig(fields, { query: 'x', interval: 5, flag: false })).toEqual({
			query: 'x',
			flag: false
		});
		expect(toConfig(fields, { query: 'x', interval: 6, flag: false })).toMatchObject({
			interval: 6
		});
	});
});

describe('isSet', () => {
	it('is true for anything but the default or empty value', () => {
		const [query, interval, flag] = fields as [ConfigField, ConfigField, ConfigField];
		expect(isSet(query, '  ')).toBe(false);
		expect(isSet(query, 'x')).toBe(true);
		expect(isSet(interval, 5)).toBe(false);
		expect(isSet(interval, 6)).toBe(true);
		expect(isSet(interval, null)).toBe(true);
		expect(isSet(flag, false)).toBe(false);
		expect(isSet(flag, true)).toBe(true);
	});
});

describe('fieldSections', () => {
	it('groups neighbouring fields with the same group', () => {
		const [query, interval, flag] = fields as [ConfigField, ConfigField, ConfigField];
		expect(fieldSections(fields)).toEqual([
			{ group: null, fields: [query] },
			{ group: 'Timing', fields: [interval] },
			{ group: null, fields: [flag] }
		]);
		expect(fieldSections([])).toEqual([]);
	});
});

describe('fieldRows', () => {
	it('puts neighbours with the same row on one line', () => {
		const [query, interval, flag] = fields as [ConfigField, ConfigField, ConfigField];
		const min = { ...interval, key: 'min', row: 'Likes' };
		const max = { ...interval, key: 'max', row: 'Likes' };
		const other = { ...interval, key: 'other', row: 'Replies' };
		expect(fieldRows([query, min, max, other, flag])).toEqual([
			{ row: null, fields: [query] },
			{ row: 'Likes', fields: [min, max] },
			{ row: 'Replies', fields: [other] },
			{ row: null, fields: [flag] }
		]);
		expect(fieldRows([query, flag])).toEqual([
			{ row: null, fields: [query] },
			{ row: null, fields: [flag] }
		]);
	});
});

const numberField = (key: string, label: string, at_least: string | null = null): ConfigField => ({
	key,
	label,
	help: null,
	required: false,
	default: null,
	group: null,
	row: 'Likes',
	input: {
		type: 'number',
		min: 0,
		max: 9,
		step: 1,
		integer: true,
		slider: false,
		at_least,
		zero: null
	}
});

describe('rangeProblems', () => {
	const range = [numberField('min', 'Minimum'), numberField('max', 'Maximum', 'min')];

	it('reports a field below its floor, as the server words it', () => {
		expect(rangeProblems(range, { min: 5, max: 4 })).toEqual([
			{
				key: 'max',
				other: 'min',
				message: 'Likes: Maximum must be at least Minimum',
				local: 'Maximum must be at least Minimum'
			}
		]);
	});

	it('takes equal values and fields left empty', () => {
		expect(rangeProblems(range, { min: 5, max: 5 })).toEqual([]);
		expect(rangeProblems(range, { min: 5, max: null })).toEqual([]);
		expect(rangeProblems(range, { min: null, max: 0 })).toEqual([]);
	});
});

const slider = (zero: string | null, min = 30, step = 30) =>
	sliderScale({
		type: 'number',
		min,
		max: 3600,
		step,
		integer: true,
		slider: true,
		at_least: null,
		zero
	});

describe('sliderScale', () => {
	it('runs from the minimum to the maximum', () => {
		const scale = slider(null);
		expect(scale).toMatchObject({ min: 30, max: 3600, step: 30 });
		expect(scale.position(120)).toBe(120);
		expect(scale.value(30)).toBe(30);
		expect(scale.label(120)).toBe('120');
		// A 0 is a number like any other.
		expect(scale.label(0)).toBe('0');
	});

	it('has a position before the minimum for a 0 with a meaning', () => {
		const scale = slider('Auto');
		expect(scale).toMatchObject({ min: 0, max: 3600, step: 30 });
		expect(scale.position(0)).toBe(0);
		expect(scale.value(0)).toBe(0);
		expect(scale.label(0)).toBe('Auto');
		expect(scale.position(30)).toBe(30);
		expect(scale.value(30)).toBe(30);
		expect(scale.label(30)).toBe('30');
	});

	it('puts it one step below the minimum, wherever that is', () => {
		const scale = slider('Auto', 100, 25);
		expect(scale).toMatchObject({ min: 75, max: 3600, step: 25 });
		expect(scale.position(0)).toBe(75);
		expect(scale.value(75)).toBe(0);
		expect(scale.position(100)).toBe(100);
		expect(scale.value(100)).toBe(100);
	});
});

describe('overBudget', () => {
	it('counts the characters past the limit', () => {
		const budget = { label: 'Search', text: '', used: 510, limit: 500, editable: true };
		expect(overBudget(budget)).toBe(10);
		expect(overBudget({ ...budget, used: 500 })).toBe(0);
		expect(overBudget(null)).toBe(0);
	});
});

describe('missingRequired', () => {
	it('reports required fields without defaults', () => {
		expect(missingRequired(fields, { query: ' ', interval: 5, flag: false })).toBe(
			'Query is required'
		);
		expect(missingRequired(fields, { query: 'x', interval: null, flag: false })).toBeNull();
	});
});

function source(id: string, sourceFields: ConfigField[] = []): SourceMeta {
	return { id, name: id, description: '', fields: sourceFields, output: 'feed' };
}

describe('initialSource', () => {
	const needsSetup = source('search', fields);
	const demo = source('demo');
	const other = source('other');

	it('prefers the named source', () => {
		expect(initialSource([other, demo], 'demo')).toBe(demo);
	});

	it('falls back to the first source that needs no setup', () => {
		expect(initialSource([needsSetup, other, demo], 'missing')).toBe(other);
		expect(initialSource([needsSetup, other])).toBe(other);
	});

	it('skips a preferred source that needs setup', () => {
		expect(initialSource([needsSetup, other], 'search')).toBe(other);
	});

	it('is undefined when no source can be added with defaults', () => {
		expect(initialSource([needsSetup], 'search')).toBeUndefined();
		expect(initialSource([], 'demo')).toBeUndefined();
	});
});
