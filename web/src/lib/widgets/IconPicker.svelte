<!--
	Searchable grid of widget icons: Lucide icons, then emoji (Twemoji pictures). Without a
	search, the first choice is the widget's default icon (an empty override), and an emoji the
	widget uses that is not in the set leads the emoji. Any emoji typed or pasted into the search
	(e.g. from the system's emoji picker) is offered too.
-->
<script lang="ts">
	import SimpleTooltip from '#lib/components/SimpleTooltip.svelte';
	import { Button } from '#lib/components/ui/button/index.ts';
	import { Input } from '#lib/components/ui/input/index.ts';
	import Emoji from '#lib/emoji/Emoji.svelte';

	import {
		emojiIconName,
		emojiIn,
		iconEmoji,
		searchEmoji,
		WIDGET_EMOJI,
		withoutEmoji
	} from './icon-emoji';
	import { searchIcons } from './icons';
	import type { IconComponent } from './types';

	interface Props {
		/** The widget's icon override; empty when it uses the default icon. */
		value: string;
		defaultIcon: IconComponent;
		onselect: (name: string) => void;
	}

	let { value, defaultIcon: DefaultIcon, onselect }: Props = $props();

	const id = $props.id();

	interface EmojiChoice {
		emoji: string;
		label: string;
		name: string;
	}

	const COLUMNS = 8;
	const STEPS: Record<string, number> = {
		ArrowLeft: -1,
		ArrowRight: 1,
		ArrowUp: -COLUMNS,
		ArrowDown: COLUMNS
	};

	const known = new Set(WIDGET_EMOJI.map((entry) => entry.emoji));

	let query = $state('');
	const searching = $derived(query.trim() !== '');
	/** The emoji typed into the search, and the words around them. */
	const typed = $derived(emojiIn(query));
	const words = $derived(withoutEmoji(query).trim());
	/** A search of only emoji matches no names. */
	const nameSearch = $derived(typed.length === 0 || words !== '');

	const icons = $derived(nameSearch ? searchIcons(words) : []);
	const emoji = $derived.by(() => {
		const extra = searching ? typed : [iconEmoji(value)].filter((e) => e !== undefined);
		const listed = nameSearch ? searchEmoji(words) : [];
		const choices: EmojiChoice[] = [];
		// Local to this computation, so a plain Set.
		const seen = new Set<string>();
		for (const entry of [
			...extra.filter((e) => !known.has(e)).map((e) => ({ emoji: e, name: e })),
			...WIDGET_EMOJI.filter((item) => typed.includes(item.emoji)),
			...listed
		]) {
			const name = emojiIconName(entry.emoji);
			if (!name || seen.has(name)) continue;
			seen.add(name);
			choices.push({ emoji: entry.emoji, label: entry.name, name });
		}
		return choices;
	});

	let list = $state<HTMLElement>();

	/**
	 * Arrow keys move focus around a section's grid; up and down cross into the
	 * section above or below, keeping the column where it can.
	 */
	function navigate(event: KeyboardEvent) {
		const step = STEPS[event.key];
		if (step === undefined || !list) return;
		const current = event.currentTarget as HTMLButtonElement;
		const grids = Array.from(list.querySelectorAll<HTMLElement>('[data-icon-grid]'));
		const grid = grids.find((candidate) => candidate.contains(current));
		if (!grid) return;
		const gridIndex = grids.indexOf(grid);
		const buttons = Array.from(grid.querySelectorAll('button'));
		const index = buttons.indexOf(current);
		let next: HTMLButtonElement | undefined = buttons[index + step];
		if (!next && Math.abs(step) === COLUMNS) {
			const column = index % COLUMNS;
			const other = grids[gridIndex + Math.sign(step)];
			const otherButtons = other ? Array.from(other.querySelectorAll('button')) : [];
			if (step > 0) {
				// Only from the last row: elsewhere there is no button below in this grid.
				const lastRow = Math.floor((buttons.length - 1) / COLUMNS);
				if (Math.floor(index / COLUMNS) === lastRow)
					next = otherButtons[Math.min(column, otherButtons.length - 1)];
			} else if (otherButtons.length) {
				const lastRowStart = Math.floor((otherButtons.length - 1) / COLUMNS) * COLUMNS;
				next = otherButtons[Math.min(lastRowStart + column, otherButtons.length - 1)];
			}
		}
		if (!next) return;
		event.preventDefault();
		next.focus();
	}

	const optionClass =
		'text-muted-foreground aria-pressed:bg-primary aria-pressed:text-primary-foreground';
	const headingClass =
		'sticky top-0 z-10 bg-popover px-1 pt-1 pb-1 text-xs font-medium text-muted-foreground';
</script>

<!-- A fixed width, whatever the search finds. The grids have 8 columns of 2rem spread across
     what the scrollbar leaves (`justify-between`), so they never overflow sideways. -->
<div class="flex w-72 flex-col gap-2">
	<Input
		type="search"
		placeholder="Search icons and emoji"
		aria-label="Search icons and emoji"
		bind:value={query}
	/>
	<div
		bind:this={list}
		class="flex max-h-60 [scrollbar-gutter:stable] flex-col gap-1 overflow-y-auto"
	>
		{#if !searching || icons.length > 0}
			<section aria-labelledby="{id}-icons" class="flex flex-col">
				<h3 id="{id}-icons" class={headingClass}>Icons</h3>
				<div data-icon-grid class="grid grid-cols-[repeat(8,--spacing(8))] justify-between gap-y-1">
					{#if !searching}
						<SimpleTooltip content="Default" onclick={() => onselect('')} onkeydown={navigate}>
							{#snippet child({ props })}
								<Button
									{...props}
									variant="ghost"
									size="icon-sm"
									class={optionClass}
									aria-label="Default icon"
									aria-pressed={value === ''}
								>
									<DefaultIcon class="size-4" aria-hidden="true" />
								</Button>
							{/snippet}
						</SimpleTooltip>
					{/if}
					{#each icons as entry (entry.name)}
						<SimpleTooltip
							content={entry.name}
							onclick={() => onselect(entry.name)}
							onkeydown={navigate}
						>
							{#snippet child({ props })}
								<Button
									{...props}
									variant="ghost"
									size="icon-sm"
									class={optionClass}
									aria-label={entry.name.replaceAll('-', ' ')}
									aria-pressed={value === entry.name}
								>
									<entry.icon class="size-4" aria-hidden="true" />
								</Button>
							{/snippet}
						</SimpleTooltip>
					{/each}
				</div>
			</section>
		{/if}
		{#if emoji.length > 0}
			<section aria-labelledby="{id}-emoji" class="flex flex-col">
				<h3 id="{id}-emoji" class={headingClass}>Emoji</h3>
				<div data-icon-grid class="grid grid-cols-[repeat(8,--spacing(8))] justify-between gap-y-1">
					{#each emoji as entry (entry.name)}
						<SimpleTooltip
							content={entry.label}
							onclick={() => onselect(entry.name)}
							onkeydown={navigate}
						>
							{#snippet child({ props })}
								<Button
									{...props}
									variant="ghost"
									size="icon-sm"
									class={optionClass}
									aria-label={entry.label === entry.emoji ? entry.emoji : `${entry.label} emoji`}
									aria-pressed={value === entry.name}
								>
									<Emoji emoji={entry.emoji} class="size-[1.125rem]" />
								</Button>
							{/snippet}
						</SimpleTooltip>
					{/each}
				</div>
			</section>
		{/if}
	</div>
	{#if searching && icons.length === 0 && emoji.length === 0}
		<p class="py-3 text-center text-muted-foreground">No icons or emoji match.</p>
	{/if}
</div>
