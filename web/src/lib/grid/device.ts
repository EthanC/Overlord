/**
 * Whether a request probably comes from a phone, so a page rendered on the server can start
 * with the layout it will show (the mobile deck, below `DESKTOP_MEDIA_QUERY`'s width) instead
 * of switching to it once the page runs. A guess: the browser checks the width itself.
 * Chromium says so in `Sec-CH-UA-Mobile`; other browsers name the device in `User-Agent`.
 * Tablets count as desktops, as their width usually does.
 */
export function probablyPhone(headers: Headers): boolean {
	const hint = headers.get('sec-ch-ua-mobile');
	if (hint !== null) return hint.trim() === '?1';
	const agent = headers.get('user-agent') ?? '';
	return /\b(iPhone|iPod)\b|\bAndroid\b.*\bMobile\b|\bMobile\b.*\bFirefox\b|\bWindows Phone\b/i.test(
		agent
	);
}
