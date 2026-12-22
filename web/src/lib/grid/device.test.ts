import { describe, expect, it } from 'vitest';

import { probablyPhone } from './device';

const phone = (headers: Record<string, string>) => probablyPhone(new Headers(headers));

describe('probablyPhone', () => {
	it('trusts the client hint when there is one', () => {
		expect(phone({ 'sec-ch-ua-mobile': '?1' })).toBe(true);
		expect(phone({ 'sec-ch-ua-mobile': '?0', 'user-agent': 'iPhone' })).toBe(false);
	});

	it.each([
		'Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 Mobile/15E148',
		'Mozilla/5.0 (Linux; Android 15; Pixel 9) AppleWebKit/537.36 Chrome/140.0 Mobile Safari/537.36',
		'Mozilla/5.0 (Android 15; Mobile; rv:140.0) Gecko/140.0 Firefox/140.0'
	])('recognizes a phone by its user agent: %s', (agent) => {
		expect(phone({ 'user-agent': agent })).toBe(true);
	});

	it.each([
		'Mozilla/5.0 (Linux; Android 15; SM-X910) AppleWebKit/537.36 Chrome/140.0 Safari/537.36',
		'Mozilla/5.0 (iPad; CPU OS 18_0 like Mac OS X) AppleWebKit/605.1.15 Mobile/15E148',
		'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/140.0 Safari/537.36',
		''
	])('takes tablets, desktops and unknown clients for desktops: %s', (agent) => {
		expect(phone({ 'user-agent': agent })).toBe(false);
	});
});
