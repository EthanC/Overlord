<!--
	Text that turns into a field when clicked. Enter or leaving the field saves,
	Escape cancels. Both states share one box, so the text does not move when one
	replaces the other. The field shows the text as it is stored, in the type of any form
	value: a style that sets capitals (`type-title`) is a look of the text at rest. The
	button stays mounted (hidden) while editing, so code holding on to it, such as
	gridstack's drag handles, keeps working.
-->
<script lang="ts">
	import { tick } from 'svelte';
	import type { ClassValue } from 'svelte/elements';

	import SimpleTooltip from '#lib/components/SimpleTooltip.svelte';
	import { Button } from '#lib/components/ui/button/index.ts';
	import { Input } from '#lib/components/ui/input/index.ts';
	import EmojiText from '#lib/emoji/EmojiText.svelte';
	import { cn } from '#lib/utils.ts';

	interface Props {
		value: string;
		/** Accessible name of the field, e.g. "Widget title". */
		label: string;
		placeholder?: string;
		maxlength?: number;
		/** Refuse an empty value: clearing the field cancels the edit. */
		required?: boolean;
		/** Typography of the text at rest. On the text itself, so the button's own does not compete. */
		class?: ClassValue;
		/** Extra classes for the static button only (colour, drag handle, ...). */
		buttonClass?: ClassValue;
		/** Return `false` to ignore a click, e.g. one that ends a drag. */
		canEdit?: (event: MouseEvent) => boolean;
		onpointerdown?: (event: PointerEvent) => void;
		/** Saves the trimmed value. The new value is shown until this settles. */
		onsave: (value: string) => Promise<void>;
	}

	let {
		value,
		label,
		placeholder,
		maxlength,
		required = false,
		class: textClass,
		buttonClass,
		canEdit,
		onpointerdown,
		onsave
	}: Props = $props();

	let editing = $state(false);
	let draft = $state('');
	/** The value being saved, shown until the save settles. */
	let saving = $state<string | null>(null);
	const shown = $derived(saving ?? value);
	let button = $state<HTMLElement | null>(null);

	/** The negative margin cancels border + padding, so the text sits where plain text would. */
	const box = '-ml-[5px] h-7 rounded-md border px-1';

	function start(event: MouseEvent) {
		if (canEdit && !canEdit(event)) return;
		draft = shown;
		editing = true;
	}

	async function stop(refocus: boolean) {
		editing = false;
		if (!refocus) return;
		await tick();
		button?.focus();
	}

	/** Saves the draft and leaves the field (unfocused). */
	async function commit() {
		if (!editing) return;
		void stop(false);
		const next = draft.trim();
		if (next === shown || (required && !next)) return;
		saving = next || null;
		try {
			await onsave(next);
		} finally {
			saving = null;
		}
	}

	function focusAndSelect(input: HTMLInputElement) {
		input.focus();
		input.select();
	}
</script>

{#if editing}
	<Input
		class={cn(box, 'min-w-0 flex-1 py-0')}
		aria-label={label}
		{placeholder}
		{maxlength}
		bind:value={draft}
		onkeydown={(event) => {
			if (event.isComposing) return;
			if (event.key === 'Enter') void commit();
			else if (event.key === 'Escape') void stop(true);
		}}
		onblur={() => void commit()}
		{@attach focusAndSelect}
	/>
{/if}
<SimpleTooltip content="Rename" side="bottom" {onpointerdown} onclick={start}>
	{#snippet child({ props })}
		<Button
			{...props}
			variant="ghost"
			class={cn(
				box,
				buttonClass,
				// `shrink`: a button does not by itself (`shrink-0`), and the text would run past a
				// place narrower than it instead of being cut short there.
				'min-w-0 shrink justify-start text-left',
				editing ? 'hidden' : 'flex'
			)}
			bind:ref={button}
		>
			<span class={cn('truncate', textClass)}><EmojiText text={shown} /></span>
		</Button>
	{/snippet}
</SimpleTooltip>
