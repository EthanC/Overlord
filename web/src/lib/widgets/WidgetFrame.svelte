<!--
	Chrome shared by every widget: header (drag handle, icon, title, live light, settings
	and remove buttons) and a body that fills the remaining height. Its hairline and gold
	corner ticks are drawn by `.widget-frame` in `app.css`, and an overlay over it lights the
	frame when the widget announces an arrival (`tally.ts`). Clicking the
	title renames the widget in place; clicking the icon picks another one. While
	the dashboard is locked, the title and icon are plain and the buttons hidden, and a click
	on the header, which then drags nothing, scrolls the body back to its top (`jumpToTop`).

	The settings button swaps the body for the `settings` panel. The body stays mounted
	underneath (hidden and inert), so closing the panel returns it as it was. Escape, the
	settings button again or locking the dashboard close the panel.

	`actions` (the widget type's `headerAction`) sit before the settings button, also while the
	dashboard is locked, but not while the settings panel is open or a removal is confirmed.

	The remove button asks first: it swaps the header's buttons for Remove and Cancel. Cancel,
	Escape, moving focus out of them or locking the dashboard back out.
-->
<script lang="ts">
	import Settings2 from '@lucide/svelte/icons/settings-2';
	import X from '@lucide/svelte/icons/x';
	import Trash2 from '@lucide/svelte/icons/trash-2';
	import { mergeProps } from 'bits-ui';
	import { type Snippet, tick, untrack } from 'svelte';

	import type { FeedStatus } from '#lib/api/types.ts';
	import EditableText from '#lib/components/EditableText.svelte';
	import SimpleTooltip from '#lib/components/SimpleTooltip.svelte';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Card from '#lib/components/ui/card/index.ts';
	import * as Popover from '#lib/components/ui/popover/index.ts';
	import Emoji from '#lib/emoji/Emoji.svelte';
	import EmojiText from '#lib/emoji/EmojiText.svelte';

	import { iconEmoji } from './icon-emoji';
	import { widgetIcon } from './icons';
	import IconPicker from './IconPicker.svelte';
	import LiveLight from './LiveLight.svelte';
	import { lightTally, settleTally } from './tally';
	import type { IconComponent } from './types';

	interface Props {
		title: string;
		/** Shown while renaming; an empty title falls back to it. */
		defaultTitle: string;
		/** The widget's icon override (see `icons.ts`); empty uses `defaultIcon`. */
		iconName: string;
		/** The widget type's (or source's) icon. */
		defaultIcon: IconComponent;
		/** Whether the header acts as the grid drag handle. */
		draggable: boolean;
		/** Whether the dashboard is locked: no renaming, icon picking, settings or removing. */
		locked: boolean;
		/**
		 * The status of the widget's feed, for the live light after the title: `null` until it is
		 * known. Absent for a widget without a feed, which has no light.
		 */
		live?: FeedStatus | null;
		/** How many arrivals the widget has announced: the frame lights each time it grows. */
		arrivals?: number;
		/** Scrolls the body to its top, on a click on a locked header; `null` while it is there. */
		jumpToTop?: (() => void) | null;
		/** The widget's settings, shown in place of the body; absent hides the button. */
		settings?: Snippet;
		/** Controls of the widget type, before the settings button. */
		actions?: Snippet;
		/** Whether the settings replace the body. */
		settingsOpen?: boolean;
		onremove: () => void;
		/** Saves a new title; an empty string clears the custom title. */
		onrename: (title: string) => Promise<void>;
		/** Saves a new icon override; an empty string restores the default icon. */
		onicon: (name: string) => Promise<void>;
		children: Snippet;
	}

	let {
		title,
		defaultTitle,
		iconName,
		defaultIcon,
		draggable,
		locked,
		live,
		arrivals = 0,
		jumpToTop = null,
		settings,
		actions,
		settingsOpen = $bindable(false),
		onremove,
		onrename,
		onicon,
		children
	}: Props = $props();

	/** Pointer travel, in pixels, beyond which a press on a handle was a drag, not a click. */
	const CLICK_SLOP = 4;
	/** Must match `MAX_TITLE_CHARS` in `server/src/api/widgets.rs`. */
	const MAX_TITLE_LENGTH = 200;

	let pickingIcon = $state(false);
	/** The icon override being saved, shown until the save settles. */
	let savingIcon = $state<string | null>(null);
	const shownIconName = $derived(savingIcon ?? iconName);
	const Icon = $derived(widgetIcon(shownIconName) ?? defaultIcon);
	/** An emoji icon (`icon-emoji.ts`), drawn instead of `Icon`. */
	const emoji = $derived(iconEmoji(shownIconName));

	let pressedAt: { x: number; y: number } | null = null;
	function press(event: PointerEvent) {
		pressedAt = { x: event.clientX, y: event.clientY };
	}

	/**
	 * The icon and title are also drag handles: a drag that started on one ends in
	 * a click there. Keyboard clicks (`detail === 0`) have no pointer travel.
	 */
	function wasDrag(event: MouseEvent): boolean {
		return (
			event.detail > 0 &&
			pressedAt !== null &&
			Math.hypot(event.clientX - pressedAt.x, event.clientY - pressedAt.y) > CLICK_SLOP
		);
	}

	const headerJump = $derived(locked ? jumpToTop : null);

	function jumpOnClick(event: MouseEvent) {
		// A press that moved was selecting the title, not a click.
		if (!wasDrag(event)) headerJump?.();
	}

	const showSettings = $derived(settingsOpen && !locked && settings !== undefined);

	/** Whether the header asks to confirm the removal. */
	let confirmingRemove = $state(false);

	$effect(() => {
		// The dashboard got locked: the panel and the confirmation are gone.
		if (settingsOpen && (locked || settings === undefined)) settingsOpen = false;
		if (confirmingRemove && locked) confirmingRemove = false;
	});

	let removeButton = $state<HTMLButtonElement | null>(null);

	/** Cancel sits where the remove button was, so a second click or Enter backs out. */
	function focusCancel(group: HTMLElement) {
		group.querySelector<HTMLElement>('[data-cancel-remove]')?.focus();
	}

	/** Backs out of the removal and gives focus back to the remove button. */
	async function cancelRemove() {
		confirmingRemove = false;
		await tick();
		removeButton?.focus();
	}

	function cancelRemoveOnEscape(event: KeyboardEvent) {
		if (event.key !== 'Escape' || event.defaultPrevented) return;
		event.preventDefault();
		event.stopPropagation();
		void cancelRemove();
	}

	function cancelRemoveOnBlur(event: FocusEvent) {
		const group = event.currentTarget as HTMLElement;
		if (event.relatedTarget instanceof Node && group.contains(event.relatedTarget)) return;
		// A control rendered anew loses focus with no target and gets it back at once: Cancel's
		// tooltip, which mounts on its first focus (`focusCancel`), renders it anew. Only focus
		// that stays outside the group cancels.
		setTimeout(() => {
			if (group.isConnected && !group.contains(document.activeElement)) confirmingRemove = false;
		});
	}

	/** The overlay that lights the frame. */
	let overlay = $state<HTMLElement>();
	let seenArrivals = untrack(() => arrivals);

	// Lights the frame when the widget announces an arrival. The count it starts with is not
	// one: a frame mounted anew (another grid size) does not light for what came before.
	$effect(() => {
		if (arrivals === seenArrivals) return;
		seenArrivals = arrivals;
		if (overlay) lightTally(overlay);
	});

	let settingsButton = $state<HTMLButtonElement | null>(null);

	/**
	 * Focuses the settings panel when it opens, and gives focus back to the
	 * settings button when the panel closes with focus inside it.
	 */
	function manageFocus(panel: HTMLElement) {
		panel.focus();
		return () => {
			// The panel may already be detached here, which leaves focus on <body>.
			const active = document.activeElement;
			if (active && active !== document.body && !panel.contains(active)) return;
			settingsButton?.focus();
		};
	}

	function closeOnEscape(event: KeyboardEvent) {
		if (event.key !== 'Escape' || event.defaultPrevented) return;
		event.preventDefault();
		event.stopPropagation();
		settingsOpen = false;
	}

	async function chooseIcon(name: string) {
		pickingIcon = false;
		if (name === shownIconName) return;
		savingIcon = name;
		try {
			await onicon(name);
		} finally {
			savingIcon = null;
		}
	}
</script>

<div class="relative h-full">
	<Card.Root
		role="region"
		aria-label={title}
		class="widget-frame h-full gap-0 rounded-(--widget-radius) border py-0 ring-0"
	>
		<Card.Header
			class="flex h-10 shrink-0 items-center gap-1 border-b pr-1.5 pl-3 [.border-b]:pb-0"
		>
			<!-- The click is a shortcut for the mouse and touch: the keyboard scrolls the body itself. -->
			<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
			<div
				class={[
					'flex min-w-0 flex-1 items-center gap-2 self-stretch',
					draggable && 'widget-drag-handle cursor-grab active:cursor-grabbing',
					headerJump && 'cursor-pointer'
				]}
				onpointerdown={headerJump ? press : undefined}
				onclick={headerJump ? jumpOnClick : undefined}
			>
				{#if locked}
					<!-- Same boxes as the icon button and title below, so nothing moves on (un)lock. -->
					<span
						class="-mx-1 inline-flex size-6 shrink-0 items-center justify-center text-muted-foreground"
					>
						{#if emoji}
							<Emoji {emoji} class="size-4" />
						{:else}
							<Icon class="size-4" aria-hidden="true" />
						{/if}
					</span>
					<!-- The padding is the rename button's (`EditableText`), so the light does not move. -->
					<h2 class="min-w-0 truncate pr-[5px] type-title">
						<EmojiText text={title} />
					</h2>
				{:else}
					<Popover.Root bind:open={pickingIcon}>
						<!-- The popover's trigger wraps the tooltip, not the other way round: the tooltip
						renders its trigger anew when it first mounts, and a Popover.Trigger rendered
						anew leaves the popover without its anchor (it opened off screen). -->
						<Popover.Trigger>
							{#snippet child({ props: popoverProps })}
								<SimpleTooltip
									content="Change icon"
									side="bottom"
									{...mergeProps(
										{
											onpointerdown: press,
											onclick: (event: MouseEvent) => {
												// Stops the popover from toggling after a drag.
												if (wasDrag(event)) event.preventDefault();
											}
										},
										popoverProps
									)}
								>
									{#snippet child({ props })}
										<!-- Negative margins keep the glyph and the title where a bare icon would be. -->
										<button
											{...props}
											type="button"
											class={[
												'-mx-1 inline-flex size-6 shrink-0 items-center justify-center rounded-md text-muted-foreground hover:bg-accent hover:text-foreground data-[state=open]:bg-accent',
												draggable && 'widget-drag-handle'
											]}
											aria-label="Change icon"
										>
											{#if emoji}
												<Emoji {emoji} class="size-4" />
											{:else}
												<Icon class="size-4" aria-hidden="true" />
											{/if}
										</button>
									{/snippet}
								</SimpleTooltip>
							{/snippet}
						</Popover.Trigger>
						<Popover.Content align="start" sideOffset={6} class="w-auto p-2">
							<IconPicker value={shownIconName} {defaultIcon} onselect={chooseIcon} />
						</Popover.Content>
					</Popover.Root>
					<!-- As wide as its text, so the light follows it; the whole width while renaming. -->
					<h2 class="flex min-w-0 has-[input]:flex-1">
						<EditableText
							value={title}
							label="Widget title"
							placeholder={defaultTitle}
							maxlength={MAX_TITLE_LENGTH}
							class="type-title"
							buttonClass={[draggable && 'widget-drag-handle']}
							canEdit={(event) => !wasDrag(event)}
							onpointerdown={press}
							onsave={onrename}
						/>
					</h2>
				{/if}
				{#if live !== undefined}
					<LiveLight status={live} />
				{/if}
			</div>
			{#if !locked && confirmingRemove}
				<Card.Action
					role="group"
					aria-label="Remove {title}?"
					class="flex items-center gap-0.5 self-center"
					onkeydown={cancelRemoveOnEscape}
					onfocusout={cancelRemoveOnBlur}
					{@attach focusCancel}
				>
					<Button
						variant="destructive"
						size="xs"
						class="h-7"
						aria-label="Confirm removing {title}"
						onclick={() => {
							confirmingRemove = false;
							onremove();
						}}
					>
						<Trash2 aria-hidden="true" />
						Remove
					</Button>
					<SimpleTooltip content="Cancel" side="bottom" onclick={cancelRemove}>
						{#snippet child({ props })}
							<Button
								{...props}
								data-cancel-remove
								variant="ghost"
								size="icon-sm"
								class="size-7 text-muted-foreground"
								aria-label="Cancel removing {title}"
							>
								<X />
							</Button>
						{/snippet}
					</SimpleTooltip>
				</Card.Action>
			{:else if !locked || (actions && !showSettings)}
				<Card.Action class="flex items-center gap-0.5 self-center">
					{#if actions && !showSettings}
						{@render actions()}
					{/if}
					{#if !locked}
						{#if settings}
							<SimpleTooltip
								content={showSettings ? 'Close settings' : 'Settings'}
								side="bottom"
								onclick={() => (settingsOpen = !showSettings)}
							>
								{#snippet child({ props })}
									<Button
										{...props}
										bind:ref={settingsButton}
										variant="ghost"
										size="icon-sm"
										class={[
											'size-7 text-muted-foreground',
											showSettings && 'bg-accent text-foreground'
										]}
										aria-label="Settings for {title}"
										aria-expanded={showSettings}
									>
										<Settings2 />
									</Button>
								{/snippet}
							</SimpleTooltip>
						{/if}
						<SimpleTooltip content="Remove" side="bottom" onclick={() => (confirmingRemove = true)}>
							{#snippet child({ props })}
								<Button
									{...props}
									bind:ref={removeButton}
									variant="ghost"
									size="icon-sm"
									class="size-7 text-muted-foreground hover:bg-destructive/10 hover:text-destructive dark:hover:bg-destructive/20"
									aria-label="Remove {title}"
								>
									<Trash2 />
								</Button>
							{/snippet}
						</SimpleTooltip>
					{/if}
				</Card.Action>
			{/if}
		</Card.Header>
		<Card.Content class="relative min-h-0 flex-1 px-0">
			<!-- Hidden, not unmounted, so a feed keeps its scroll position and subscription. -->
			<div class={['h-full', showSettings && 'invisible']} inert={showSettings}>
				{@render children()}
			</div>
			{#if showSettings && settings}
				<!-- Focusable, so opening the panel moves focus here and announces its name; Escape
				anywhere inside closes it (as in the sidebar's dashboard settings). -->
				<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
				<div
					role="region"
					aria-label="Settings for {title}"
					tabindex={-1}
					class="absolute inset-0 bg-card outline-none"
					onkeydown={closeOnEscape}
					{@attach manageFocus}
				>
					{@render settings()}
				</div>
			{/if}
		</Card.Content>
	</Card.Root>
	<!-- Over the frame, not in it: the card clips what it holds, its border included. -->
	<div
		bind:this={overlay}
		class="widget-tally"
		aria-hidden="true"
		onanimationend={(event) => settleTally(event.currentTarget)}
	></div>
</div>
