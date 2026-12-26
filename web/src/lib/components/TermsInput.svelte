<!--
	Edits a `terms` config field (`terms.ts`) one term at a time: a text box and an Add button
	(or Enter) add what is typed, each term shows as a chip with a button that removes it, and
	`OR` or `AND` (the field's `join`) shows between them. Leaving the text box adds what it
	holds, so a term typed but not added is not lost on Save. A term the list has already (in any
	case) is not added again: a line under the text box names it and its chip is outlined, until
	the text box is typed in or the list changes.

	Chips are dragged to reorder them: the chip follows the pointer (a transform) and a bar marks
	where it will go, found from the chips' boxes read once as the drag starts (`dropIndex`).
	Escape cancels a drag. The keyboard reaches the chips as one tab stop (a roving tabindex):
	arrow keys, Home and End move between them, Alt and an arrow key moves the chip, Delete or
	Backspace removes it (the chips' remove buttons are for the mouse), and Backspace in the empty
	text box goes to the last chip. The chips are a listbox of options, whose position screen
	readers announce. Additions, moves and removals are announced.
-->
<script lang="ts">
	import Plus from '@lucide/svelte/icons/plus';
	import X from '@lucide/svelte/icons/x';
	import { tick } from 'svelte';
	import { flip } from 'svelte/animate';
	import { cubicOut } from 'svelte/easing';
	import { prefersReducedMotion } from 'svelte/motion';

	import type { TermsJoin } from '#lib/api/types.ts';
	import EmojiText from '#lib/emoji/EmojiText.svelte';
	import { cn } from '#lib/utils.ts';
	import SimpleTooltip from './SimpleTooltip.svelte';
	import {
		JOIN_WORD,
		addTerms,
		dropIndex,
		joinTerms,
		moveTerm,
		repeatedTerms,
		splitTerms,
		staysPut,
		type Box
	} from './terms.ts';
	import { Button } from './ui/button/index.ts';
	import { Input } from './ui/input/index.ts';

	interface Props {
		/** Id of the text box, which the field's label points at. */
		id: string;
		/** The field's label, naming the list of terms. */
		label: string;
		join: TermsJoin;
		value: string;
		placeholder?: string;
		/** Put before every term that lacks it (`@` for account names). */
		prefix?: string | null;
		'aria-describedby'?: string;
	}

	let {
		id,
		label,
		join,
		value = $bindable(),
		placeholder,
		prefix,
		'aria-describedby': describedBy
	}: Props = $props();

	const terms = $derived(splitTerms(value, join, prefix));
	// Keys that survive reordering, unique even when a stored value repeats a term.
	const items = $derived.by(() => {
		const seen = new Map<string, number>();
		return terms.map((term) => {
			const n = seen.get(term) ?? 0;
			seen.set(term, n + 1);
			return { term, key: `${term}\u0000${n}` };
		});
	});
	const word = $derived(JOIN_WORD[join]);

	let draft = $state('');
	let announcement = $state('');
	/**
	 * The terms of the list that the last addition typed again, as the list spells them, and the
	 * value they were said `of`.
	 */
	let typedAgain = $state<{ terms: string[]; of: string } | null>(null);
	/** Said only of the list as it was: a change to it, made here or outside, ends it. */
	const repeated = $derived(typedAgain !== null && typedAgain.of === value ? typedAgain.terms : []);
	const inputDescribedBy = $derived(
		[describedBy, repeated.length > 0 ? `${id}-repeated` : null].filter(Boolean).join(' ') ||
			undefined
	);
	/** The chip that takes the list's tab stop. */
	let focusIndex = $state(0);
	const tabIndex = $derived(Math.min(focusIndex, Math.max(0, terms.length - 1)));

	let list = $state<HTMLUListElement>();
	let inputRef = $state<HTMLInputElement | null>(null);

	function set(next: string[]) {
		value = joinTerms(next);
	}

	function add() {
		if (!draft.trim()) return;
		const repeats = repeatedTerms(terms, draft, join, prefix)
			.map((index) => terms[index])
			.filter((term) => term !== undefined);
		const next = addTerms(terms, draft, join, prefix);
		const added = next.length - terms.length;
		draft = '';
		if (added > 0) set(next);
		typedAgain = repeats.length > 0 ? { terms: repeats, of: value } : null;
		announcement = [
			added > 0 ? `Added ${next.slice(-added).join(', ')}.` : null,
			repeats.length > 0 ? `Already in the list: ${repeats.join(', ')}.` : null
		]
			.filter((line) => line !== null)
			.join(' ');
	}

	function chip(index: number): HTMLElement | null {
		return list?.querySelector<HTMLElement>(`[data-term-index="${index}"]`) ?? null;
	}

	async function focusChip(index: number) {
		focusIndex = index;
		await tick();
		chip(index)?.focus();
	}

	async function remove(index: number, refocus: boolean) {
		const term = terms[index];
		const next = terms.filter((_, i) => i !== index);
		set(next);
		announcement = `Removed ${term}.`;
		if (!refocus) return;
		if (next.length === 0) {
			await tick();
			inputRef?.focus();
		} else {
			await focusChip(Math.min(index, next.length - 1));
		}
	}

	async function move(from: number, before: number) {
		const term = terms[from];
		if (term === undefined || staysPut(from, before)) return;
		const next = moveTerm(terms, from, before);
		const to = next.indexOf(term);
		set(next);
		announcement = `Moved ${term} to position ${to + 1} of ${next.length}.`;
		await focusChip(to);
	}

	function onChipKeydown(event: KeyboardEvent, index: number) {
		const last = terms.length - 1;
		const earlier = event.key === 'ArrowLeft' || event.key === 'ArrowUp';
		const later = event.key === 'ArrowRight' || event.key === 'ArrowDown';
		if (event.key === 'Escape' && drag) {
			cancelDrag();
		} else if ((earlier || later) && event.altKey) {
			const to = earlier ? Math.max(0, index - 1) : Math.min(last, index + 1);
			if (to !== index) move(index, to > index ? to + 1 : to);
		} else if (earlier || later) {
			focusChip(earlier ? Math.max(0, index - 1) : Math.min(last, index + 1));
		} else if (event.key === 'Home' || event.key === 'End') {
			focusChip(event.key === 'Home' ? 0 : last);
		} else if (event.key === 'Delete' || event.key === 'Backspace') {
			remove(index, true);
		} else {
			return;
		}
		event.preventDefault();
	}

	function onInputKeydown(event: KeyboardEvent) {
		if (event.key === 'Enter') {
			// Not the form's submit: Enter adds the term.
			event.preventDefault();
			add();
		} else if (event.key === 'Backspace' && draft === '' && terms.length > 0) {
			event.preventDefault();
			focusChip(terms.length - 1);
		}
	}

	// Dragging. `press` is the pointer down on a chip, before it has moved far enough to drag.
	const DRAG_THRESHOLD = 4;
	let press: { index: number; x: number; y: number; pointerId: number } | null = null;
	let boxes: Box[] = [];
	let drag = $state<{ index: number; dx: number; dy: number; before: number } | null>(null);
	/** The key of the chip just dropped, which lands without sliding from where it was. */
	let dropped: string | null = null;

	function onPointerDown(event: PointerEvent, index: number) {
		if (event.button !== 0 || (event.target as Element).closest('button')) return;
		press = { index, x: event.clientX, y: event.clientY, pointerId: event.pointerId };
		(event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
	}

	function onPointerMove(event: PointerEvent) {
		if (!press || event.pointerId !== press.pointerId) return;
		const dx = event.clientX - press.x;
		const dy = event.clientY - press.y;
		if (!drag) {
			if (Math.hypot(dx, dy) < DRAG_THRESHOLD) return;
			// The chips' boxes, read once: nothing moves in the layout while dragging.
			boxes = terms.map((_, i) => chip(i)?.getBoundingClientRect() ?? new DOMRect());
			focusIndex = press.index;
		}
		drag = {
			index: press.index,
			dx,
			dy,
			before: dropIndex(boxes, event.clientX, event.clientY)
		};
	}

	function onPointerUp(event: PointerEvent) {
		if (!press || event.pointerId !== press.pointerId) return;
		const done = drag;
		press = null;
		drag = null;
		if (done && !staysPut(done.index, done.before)) {
			dropped = items[done.index]?.key ?? null;
			move(done.index, done.before);
		}
	}

	function cancelDrag() {
		press = null;
		drag = null;
	}

	const indicator = $derived.by(() => {
		if (!drag || staysPut(drag.index, drag.before)) return null;
		return drag.before < terms.length
			? { index: drag.before, side: 'before' as const }
			: { index: terms.length - 1, side: 'after' as const };
	});

	const flipParams = (key: string) => {
		const instant = prefersReducedMotion.current || key === dropped;
		if (key === dropped) dropped = null;
		return { duration: instant ? 0 : 150, easing: cubicOut };
	};
</script>

<svelte:window
	onkeydown={(event) => {
		if (event.key === 'Escape' && drag) {
			event.preventDefault();
			event.stopPropagation();
			cancelDrag();
		}
	}}
/>

<div class="flex flex-col gap-2">
	{#if items.length > 0}
		<ul
			bind:this={list}
			role="listbox"
			aria-orientation="horizontal"
			class="flex flex-wrap items-center gap-1.5"
			aria-label="{label}, joined by {word}"
			aria-describedby="{id}-keys"
		>
			{#each items as item, index (item.key)}
				{const dragging = $derived(drag?.index === index)}
				<li
					role="none"
					class="flex max-w-full min-w-0 items-center gap-1.5"
					animate:flip={flipParams(item.key)}
				>
					{#if index > 0}
						<span
							class="text-[0.625rem] font-semibold tracking-wide text-muted-foreground"
							aria-hidden="true"
						>
							{word}
						</span>
					{/if}
					<span
						data-term-index={index}
						role="option"
						aria-selected={index === tabIndex}
						tabindex={index === tabIndex ? 0 : -1}
						class={cn(
							'relative flex max-w-full min-w-0 cursor-grab touch-none items-start gap-1 rounded-md border border-border bg-muted py-0.5 pr-0.5 pl-2 text-sm select-none',
							'outline-none focus-visible:ring-3 focus-visible:ring-ring/50',
							repeated.includes(item.term) && 'border-foreground',
							dragging &&
								'z-10 cursor-grabbing bg-accent shadow-md ring-1 ring-ring/40 motion-safe:scale-105',
							indicator?.index === index &&
								'before:absolute before:inset-y-0 before:w-0.5 before:rounded-full before:bg-primary',
							indicator?.index === index &&
								(indicator.side === 'before' ? 'before:-left-1.5' : 'before:-right-1.5')
						)}
						style:transform={dragging && drag ? `translate(${drag.dx}px, ${drag.dy}px)` : undefined}
						onpointerdown={(event) => onPointerDown(event, index)}
						onpointermove={onPointerMove}
						onpointerup={onPointerUp}
						onpointercancel={cancelDrag}
						onlostpointercapture={cancelDrag}
						onkeydown={(event) => onChipKeydown(event, index)}
						onfocus={() => (focusIndex = index)}
					>
						<span class="min-w-0 py-px break-words"><EmojiText text={item.term} /></span>
						<!-- Mouse only: the keyboard removes a term with Delete. -->
						<button
							type="button"
							tabindex={-1}
							aria-hidden="true"
							class="flex size-5 shrink-0 cursor-pointer items-center justify-center rounded-sm text-muted-foreground hover:bg-background hover:text-foreground"
							aria-label="Remove {item.term}"
							onclick={() => remove(index, false)}
						>
							<X class="size-3.5" aria-hidden="true" />
						</button>
					</span>
				</li>
			{/each}
		</ul>
		<p id="{id}-keys" class="sr-only">
			Arrow keys move between them, Alt and an arrow key moves one, Delete removes one.
		</p>
	{/if}
	<div class="flex items-center gap-2">
		<Input
			{id}
			type="text"
			class="min-w-0 flex-1"
			{placeholder}
			aria-describedby={inputDescribedBy}
			bind:ref={inputRef}
			bind:value={draft}
			oninput={() => (typedAgain = null)}
			onkeydown={onInputKeydown}
			onblur={add}
		/>
		<SimpleTooltip content="Add">
			{#snippet child({ props })}
				<Button {...props} variant="outline" size="icon" aria-label="Add to {label}" onclick={add}>
					<Plus aria-hidden="true" />
				</Button>
			{/snippet}
		</SimpleTooltip>
	</div>
	{#if repeated.length > 0}
		<!-- Not a failure, so not `destructive`; the live region below is what announces it. -->
		<p id="{id}-repeated" class="text-xs text-muted-foreground">
			Already in the list: <EmojiText text={repeated.join(', ')} />.
		</p>
	{/if}
	<p class="sr-only" aria-live="polite">{announcement}</p>
</div>
