// Overlord's service worker. It shows the feed widgets' desktop notifications
// (`notifications/notifier.svelte.ts` calls `registration.showNotification`, which works where
// `new Notification` does not, such as Chrome on Android) and brings the app forward when one is
// clicked. It caches nothing and handles no requests: every request goes to the network as
// without it. SvelteKit builds it to `/service-worker.js` and registers it on page load.

import { self } from '$app/service-worker';

import { pickWindow } from './clients';

// A new version takes over at once: there is no cache to keep consistent with open pages.
self.addEventListener('install', () => {
	void self.skipWaiting();
});

self.addEventListener('activate', (event) => {
	event.waitUntil(self.clients.claim());
});

self.addEventListener('notificationclick', (event) => {
	event.notification.close();
	event.waitUntil(showApp());
});

/** Focuses a window of the app, or opens one. */
async function showApp(): Promise<void> {
	const scope = self.registration.scope;
	const windows = await self.clients.matchAll({ type: 'window', includeUncontrolled: true });
	const open = pickWindow(windows, scope);
	if (open) await open.focus();
	else await self.clients.openWindow(scope);
}
