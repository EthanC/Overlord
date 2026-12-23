import { describe, expect, it } from 'vitest';

import {
	feedStock,
	formatChange,
	formatPrice,
	MAX_CHART_POINTS,
	MAX_STOCK_NAME,
	payloadStock,
	quotePath,
	stockInitial,
	stockQuote,
	stockSymbol
} from './stock';

describe('stockSymbol', () => {
	it('reads a ticker symbol, in capitals', () => {
		expect(stockSymbol('SPCX')).toBe('SPCX');
		expect(stockSymbol('brk.b')).toBe('BRK.B');
		expect(stockSymbol('1INCH')).toBe('1INCH');
	});

	it('takes nothing else for one', () => {
		for (const value of [
			'',
			' SPCX',
			'$SPCX',
			'.B',
			'A/B',
			'../x',
			'A B',
			'ABCDEFGHIJKLM',
			7,
			null
		]) {
			expect(stockSymbol(value)).toBeUndefined();
		}
	});
});

describe('feedStock', () => {
	it('reads a full stock', () => {
		expect(
			feedStock({
				symbol: 'spcx',
				name: ' SpaceX\n  Holdings ',
				url: 'https://x.com/search?q=%24SPCX',
				logo: { url: 'https://abs.twimg.com/finance/v1/stock/SPCX.png' },
				quotes: 'x'
			})
		).toEqual({
			symbol: 'SPCX',
			name: 'SpaceX Holdings',
			url: 'https://x.com/search?q=%24SPCX',
			logo: 'https://abs.twimg.com/finance/v1/stock/SPCX.png',
			quotes: 'x'
		});
	});

	it('is none without a ticker symbol', () => {
		expect(feedStock(undefined)).toBeUndefined();
		expect(feedStock(null)).toBeUndefined();
		expect(feedStock('SPCX')).toBeUndefined();
		expect(feedStock({ name: 'SpaceX' })).toBeUndefined();
		expect(feedStock({ symbol: 'not a symbol' })).toBeUndefined();
	});

	it('drops what is unsafe or malformed, and keeps the asset', () => {
		expect(
			feedStock({
				symbol: 'LMNA',
				name: 7,
				url: 'javascript:alert(1)',
				logo: { url: 'javascript:alert(1)' },
				quotes: '../media'
			} as never)
		).toEqual({ symbol: 'LMNA' });
		expect(
			feedStock({ symbol: 'LMNA', name: '   ', logo: 'https://example.com/a.png' } as never)
		).toEqual({
			symbol: 'LMNA'
		});
	});

	it('takes an image data URL for a logo', () => {
		const logo = 'data:image/svg+xml;base64,PHN2Zy8+';
		expect(feedStock({ symbol: 'KELP', logo: { url: logo } })?.logo).toBe(logo);
	});

	it('cuts a long name short', () => {
		const name = feedStock({ symbol: 'LMNA', name: 'n'.repeat(MAX_STOCK_NAME + 20) })?.name;
		expect(name).toHaveLength(MAX_STOCK_NAME);
		expect(name?.endsWith('…')).toBe(true);
	});
});

describe('payloadStock', () => {
	it("reads a payload's stock field", () => {
		expect(payloadStock({ stock: { symbol: 'ORBT', name: 'Orbital Freight Corp' } })).toEqual({
			symbol: 'ORBT',
			name: 'Orbital Freight Corp'
		});
		expect(payloadStock({ body: 'No asset here' })).toBeUndefined();
		expect(payloadStock('text')).toBeUndefined();
	});
});

describe('quotePath', () => {
	it('is where the stock names its resolver', () => {
		expect(quotePath({ symbol: 'SPCX', quotes: 'x' })).toBe('/stocks/x/SPCX');
		expect(quotePath({ symbol: 'BRK.B', quotes: 'demo' })).toBe('/stocks/demo/BRK.B');
	});

	it('is nowhere for a stock nothing tells the price of', () => {
		expect(quotePath({ symbol: 'SPCX' })).toBeUndefined();
	});
});

describe('stockQuote', () => {
	it('reads a full quote', () => {
		expect(
			stockQuote({
				price: 150.35,
				currency: 'USD',
				change_percent: -0.94,
				points: [151.2, 150.9, 150.35],
				logo: { url: 'https://abs.twimg.com/finance/v1/stock/SPCX.png' }
			})
		).toEqual({
			price: 150.35,
			currency: 'USD',
			change: -0.94,
			points: [151.2, 150.9, 150.35],
			tone: 'down',
			logo: 'https://abs.twimg.com/finance/v1/stock/SPCX.png'
		});
	});

	it('is none when it tells nothing', () => {
		expect(stockQuote(undefined)).toBeUndefined();
		expect(stockQuote(null)).toBeUndefined();
		expect(stockQuote({})).toBeUndefined();
		expect(stockQuote({ points: [] })).toBeUndefined();
		expect(stockQuote({ price: -1, points: [3] })).toBeUndefined();
	});

	it('goes by the change for the way the day went, else by the ends of the chart', () => {
		expect(stockQuote({ change_percent: 1.2, points: [5, 4] })?.tone).toBe('up');
		expect(stockQuote({ change_percent: -1.2, points: [4, 5] })?.tone).toBe('down');
		expect(stockQuote({ change_percent: 0, points: [4, 5] })?.tone).toBe('flat');
		expect(stockQuote({ points: [4, 5] })?.tone).toBe('up');
		expect(stockQuote({ points: [5, 4] })?.tone).toBe('down');
		expect(stockQuote({ points: [5, 6, 5] })?.tone).toBe('flat');
		expect(stockQuote({ price: 5, points: [] })?.tone).toBe('flat');
	});

	it('keeps only prices that can be drawn, and none where they make no chart', () => {
		expect(
			stockQuote({ price: 2, points: [1, 0, -3, null, 'x', Infinity, 2] } as never)?.points
		).toEqual([1, 2]);
		expect(stockQuote({ price: 2, points: [1] })?.points).toEqual([]);
		expect(stockQuote({ price: 2, points: 'many' } as never)?.points).toEqual([]);
	});

	it('draws from the newest prices of a long day', () => {
		const points = Array.from({ length: MAX_CHART_POINTS + 10 }, (_, index) => index + 1);
		const shown = stockQuote({ points })?.points;
		expect(shown).toHaveLength(MAX_CHART_POINTS);
		expect(shown?.[0]).toBe(11);
		expect(shown?.at(-1)).toBe(MAX_CHART_POINTS + 10);
	});

	it('drops a currency that is no code, a change that is no number and an unsafe logo', () => {
		expect(
			stockQuote({
				price: 3,
				currency: 'dollars',
				change_percent: NaN,
				points: [],
				logo: { url: 'javascript:alert(1)' }
			})
		).toEqual({ price: 3, points: [], tone: 'flat' });
	});
});

describe('formatPrice', () => {
	it('gives a price two decimals, in its currency', () => {
		expect(formatPrice(150.35, 'USD')).toMatch(/150\.35/);
		expect(formatPrice(150.35, 'USD')).toMatch(/\$/);
		expect(formatPrice(62000, 'USD')).toMatch(/62,000\.00/);
	});

	it('keeps the digits that tell a price under 1', () => {
		expect(formatPrice(0.0421, 'USD')).toMatch(/0\.0421/);
		expect(formatPrice(0.5, 'USD')).toMatch(/0\.50/);
		expect(formatPrice(0.000012345, 'USD')).toMatch(/0\.00001235/);
	});

	it('is the number alone without a currency, or with one the browser does not know', () => {
		expect(formatPrice(12.5)).toBe('12.50');
		expect(formatPrice(12.5, '???')).toBe('12.50');
	});
});

describe('formatChange', () => {
	it('always says which way', () => {
		expect(formatChange(1.236)).toBe('+1.24%');
		expect(formatChange(-0.94)).toBe('-0.94%');
		expect(formatChange(0)).toBe('0.00%');
	});
});

describe('stockInitial', () => {
	it("is the symbol's first character", () => {
		expect(stockInitial('SPCX')).toBe('S');
		expect(stockInitial('1INCH')).toBe('1');
	});
});
