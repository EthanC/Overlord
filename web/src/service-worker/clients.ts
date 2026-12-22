// Which window a click on a notification brings forward.

/** What `pickWindow` reads of a window client (`WindowClient`). */
export interface WindowLike {
	url: string;
	focused: boolean;
	visibilityState: DocumentVisibilityState;
}

/**
 * The window of the app (a page under `scope`) to focus: the focused one, else a visible one,
 * else any; `undefined` when none is open.
 */
export function pickWindow<W extends WindowLike>(
	windows: readonly W[],
	scope: string
): W | undefined {
	const ours = windows.filter((client) => client.url.startsWith(scope));
	return (
		ours.find((client) => client.focused) ??
		ours.find((client) => client.visibilityState === 'visible') ??
		ours[0]
	);
}
