// Writes `src/lib/emoji/names.json`, the English (CLDR) name of every emoji, from emojibase.
// Run it after `@twemoji/api` is updated, with a version that has the same Unicode emoji or
// newer ones: `node scripts/emoji-names.js && pnpm fmt`.

import { writeFile } from 'node:fs/promises';

const SOURCE = 'https://cdn.jsdelivr.net/npm/emojibase-data@18.0.0/en/compact.json';

/** The key `emojiKey` (`src/lib/emoji/names.ts`) makes of the emoji. */
const key = (/** @type {string} */ hexcode) =>
	hexcode
		.split('-')
		.map((point) => Number.parseInt(point, 16).toString(16))
		.filter((point) => point !== 'fe0f')
		.join('-');

const response = await fetch(SOURCE);
if (!response.ok) throw new Error(`${SOURCE}: ${response.status}`);

/** @type {Record<string, string>} */
const names = {};
for (const emoji of await response.json()) {
	for (const { hexcode, label } of [emoji, ...(emoji.skins ?? [])]) names[key(hexcode)] = label;
}
await writeFile(
	new URL('../src/lib/emoji/names.json', import.meta.url),
	`${JSON.stringify(names, null, '\t')}\n`
);
