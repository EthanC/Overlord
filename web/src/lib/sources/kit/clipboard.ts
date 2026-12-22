// Copying text to the clipboard (`CodeBlock.svelte`'s copy button, the media viewer's Copy link).

/**
 * Copies `text` to the clipboard; resolves whether it worked. The Clipboard API needs a secure
 * context (HTTPS or localhost). Elsewhere, such as Overlord served over plain HTTP on a LAN
 * address, or when the API refuses, it copies the selection of a hidden text area instead.
 */
export async function copyText(text: string): Promise<boolean> {
	if (globalThis.isSecureContext && navigator.clipboard) {
		try {
			await navigator.clipboard.writeText(text);
			return true;
		} catch {
			// Fall back to the selection below.
		}
	}
	return copySelection(text);
}

/** Copies `text` by selecting it in a hidden text area; focus returns where it was. */
function copySelection(text: string): boolean {
	const area = document.createElement('textarea');
	area.value = text;
	area.readOnly = true;
	area.setAttribute('aria-hidden', 'true');
	Object.assign(area.style, { position: 'fixed', top: '0', left: '0', opacity: '0' });
	const focused = document.activeElement instanceof HTMLElement ? document.activeElement : null;
	document.body.append(area);
	area.focus({ preventScroll: true });
	area.select();
	let copied = false;
	try {
		copied = typeof document.execCommand === 'function' && document.execCommand('copy');
	} catch {
		copied = false;
	}
	area.remove();
	focused?.focus({ preventScroll: true });
	return copied;
}
