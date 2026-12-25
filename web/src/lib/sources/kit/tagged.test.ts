import { describe, expect, it } from 'vitest';

import { MAX_TAGGED, taggedPeople } from './tagged';

const names = (value: Parameters<typeof taggedPeople>[0]) =>
	taggedPeople(value).map((user) => user.name);

describe('taggedPeople', () => {
	it('reads people in order, with their profiles', () => {
		const shown = taggedPeople([
			{ name: 'GREY FIVE NINE', handle: 'G59RECORDS', url: 'https://x.com/G59RECORDS' },
			{ name: 'Ada', url: 'javascript:alert(1)' }
		]);
		expect(shown.map(({ name, handle, url }) => ({ name, handle, url }))).toEqual([
			{ name: 'GREY FIVE NINE', handle: 'G59RECORDS', url: 'https://x.com/G59RECORDS' },
			{ name: 'Ada', handle: undefined, url: undefined }
		]);
	});

	it('has none without a list', () => {
		for (const value of [undefined, null, 'Ada', 7, { name: 'Ada' }, []]) {
			expect(taggedPeople(value)).toEqual([]);
		}
	});

	it('leaves out whoever has no name or is named already', () => {
		expect(
			names([
				null,
				'Ada',
				{},
				{ name: ' ' },
				{ name: 'Ada', handle: 'ada' },
				{ name: 'Ada again', handle: '@ADA' },
				{ name: 'Ada', handle: 'other_ada' },
				{ name: 'Grace' },
				{ name: 'Grace' }
			])
		).toEqual(['Ada', 'Ada', 'Grace']);
	});

	it('cuts long lists short', () => {
		const people = Array.from({ length: 50 }, (_, index) => ({ name: `Person ${index}` }));
		expect(taggedPeople(people)).toHaveLength(MAX_TAGGED);
	});
});
