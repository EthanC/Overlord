// Twemoji pictures that failed to load (offline, blocked), by URL: their emoji show as text
// instead, everywhere they appear (`EmojiText.svelte`, `Emoji.svelte`).

import { SvelteSet } from 'svelte/reactivity';

export const failedEmoji = new SvelteSet<string>();
