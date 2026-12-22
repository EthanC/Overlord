// How a feed widget tells of new items: not at all, with a sound, or with a desktop notification.

export type NotifyMode = 'off' | 'sound' | 'on';

export const NOTIFY_MODES: readonly NotifyMode[] = ['off', 'sound', 'on'];

/** Labels of the modes, as the menu shows them. */
export const NOTIFY_LABELS: Record<NotifyMode, string> = {
	off: 'Off',
	sound: 'Sound only',
	on: 'Desktop notification'
};

/** A stored setting read as a mode: anything unknown is `off`. */
export function notifyMode(value: unknown): NotifyMode {
	return NOTIFY_MODES.includes(value as NotifyMode) ? (value as NotifyMode) : 'off';
}

/** The stronger of two modes (`on` > `sound` > `off`), for widgets that share a feed. */
export function strongerMode(a: NotifyMode, b: NotifyMode): NotifyMode {
	return NOTIFY_MODES.indexOf(a) >= NOTIFY_MODES.indexOf(b) ? a : b;
}
