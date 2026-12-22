import { afterEach, describe, expect, it, vi } from 'vitest';

import { copyText } from './clipboard';

/** Sets `window.isSecureContext` and `navigator.clipboard.writeText` for one test. */
function stubClipboard(secure: boolean, writeText?: (text: string) => Promise<void>) {
	vi.stubGlobal('isSecureContext', secure);
	Object.defineProperty(navigator, 'clipboard', {
		value: writeText ? { writeText } : undefined,
		configurable: true
	});
}

/** Stubs `document.execCommand`, recording the text selected when it runs. */
function stubExecCommand(result: boolean | 'throw') {
	const selected: string[] = [];
	const execCommand = vi.fn<(command: string) => boolean>((command) => {
		const area = document.activeElement;
		if (area instanceof HTMLTextAreaElement) selected.push(`${command}:${area.value}`);
		if (result === 'throw') throw new Error('not supported');
		return result;
	});
	Object.defineProperty(document, 'execCommand', { value: execCommand, configurable: true });
	return { execCommand, selected };
}

afterEach(() => {
	vi.unstubAllGlobals();
	Reflect.deleteProperty(navigator, 'clipboard');
	Reflect.deleteProperty(document, 'execCommand');
	document.body.replaceChildren();
});

describe('copyText', () => {
	it('uses the Clipboard API in a secure context', async () => {
		const writeText = vi.fn<(text: string) => Promise<void>>(async () => {});
		stubClipboard(true, writeText);
		const { execCommand } = stubExecCommand(true);
		expect(await copyText('let x = 1;')).toBe(true);
		expect(writeText).toHaveBeenCalledWith('let x = 1;');
		expect(execCommand).not.toHaveBeenCalled();
	});

	it('copies a hidden selection without a secure context, and cleans up', async () => {
		const writeText = vi.fn<(text: string) => Promise<void>>(async () => {});
		stubClipboard(false, writeText);
		const { selected } = stubExecCommand(true);
		const button = document.createElement('button');
		document.body.append(button);
		button.focus();
		expect(await copyText('a\n  b')).toBe(true);
		expect(writeText).not.toHaveBeenCalled();
		expect(selected).toEqual(['copy:a\n  b']);
		expect(document.querySelector('textarea')).toBeNull();
		expect(document.activeElement).toBe(button);
	});

	it('falls back when the Clipboard API refuses', async () => {
		stubClipboard(true, async () => {
			throw new Error('denied');
		});
		const { selected } = stubExecCommand(true);
		expect(await copyText('x')).toBe(true);
		expect(selected).toEqual(['copy:x']);
	});

	it('reports failure when nothing works', async () => {
		stubClipboard(false);
		stubExecCommand(false);
		expect(await copyText('x')).toBe(false);
		stubExecCommand('throw');
		expect(await copyText('x')).toBe(false);
		expect(document.querySelector('textarea')).toBeNull();
	});
});
