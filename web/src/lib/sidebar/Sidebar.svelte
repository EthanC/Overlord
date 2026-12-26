<!--
	The app's navigation, built from shadcn-svelte's Sidebar. On desktop it collapses
	to a rail of icons (labels as tooltips) and slides open; on phones it is a sheet
	opened from the page header. Needs `Sidebar.Provider` (`routes/+page.svelte`),
	which also toggles it with Ctrl/⌘+B.

	"Dashboard Settings" swaps the sidebar's content for the `settings` panel. The page keeps
	the desktop sidebar expanded while `settingsOpen` is set (without saving that in the
	cookie), so closing the panel returns it to how it was. Collapsing the sidebar, closing
	the phone sheet or losing `settings` (the dashboard got locked) closes the panel too.
-->
<script lang="ts">
	import LayoutDashboard from '@lucide/svelte/icons/layout-dashboard';
	import Lock from '@lucide/svelte/icons/lock';
	import LockOpen from '@lucide/svelte/icons/lock-open';
	import PanelLeftClose from '@lucide/svelte/icons/panel-left-close';
	import PanelLeftOpen from '@lucide/svelte/icons/panel-left-open';
	import SlidersHorizontal from '@lucide/svelte/icons/sliders-horizontal';
	import X from '@lucide/svelte/icons/x';
	import type { Snippet } from 'svelte';

	import EditableText from '#lib/components/EditableText.svelte';
	import SimpleTooltip from '#lib/components/SimpleTooltip.svelte';
	import { Button } from '#lib/components/ui/button/index.ts';
	import Lockup from '#lib/brand/Lockup.svelte';
	import * as Sidebar from '#lib/components/ui/sidebar/index.ts';
	import EmojiText from '#lib/emoji/EmojiText.svelte';

	interface Props {
		/** Name of the dashboard; empty while it loads. */
		title: string;
		/** Saves a new (non-empty) dashboard name. */
		onrename: (name: string) => Promise<void>;
		/** Whether the dashboard is locked (no renaming); `undefined` hides the lock button. */
		locked?: boolean;
		onlock?: (locked: boolean) => void;
		/** The dashboard settings, shown in place of the menu; absent hides the button. */
		settings?: Snippet;
		/** Whether the settings replace the menu. The page must keep the sidebar open meanwhile. */
		settingsOpen?: boolean;
	}

	let {
		title,
		onrename,
		locked,
		onlock,
		settings,
		settingsOpen = $bindable(false)
	}: Props = $props();

	/** Must match `MAX_NAME_CHARS` in `server/src/api/dashboards.rs`. */
	const MAX_NAME_LENGTH = 100;

	const sidebar = Sidebar.useSidebar();
	/** Labels are visible: the desktop sidebar is expanded, or the phone sheet is open. */
	const expanded = $derived(sidebar.open || sidebar.isMobile);

	/** Whether the sidebar's content can be seen: expanded on desktop, or the phone sheet open. */
	const visible = $derived(sidebar.isMobile ? sidebar.openMobile : sidebar.open);

	$effect(() => {
		// The sidebar collapsed, the sheet closed or the dashboard got locked: the panel is gone.
		if (settingsOpen && (settings === undefined || !visible)) settingsOpen = false;
	});

	let settingsItem = $state<HTMLLIElement | null>(null);

	/**
	 * Focuses the settings panel when it opens, and gives focus back to the
	 * "Dashboard Settings" button when the panel closes with focus inside it.
	 */
	function manageFocus(panel: HTMLElement) {
		panel.focus();
		return () => {
			// The panel may already be detached here, which leaves focus on <body>.
			const active = document.activeElement;
			if (active && active !== document.body && !panel.contains(active)) return;
			// After the menu has rendered again.
			queueMicrotask(() => settingsItem?.querySelector('button')?.focus());
		};
	}

	function closeOnEscape(event: KeyboardEvent) {
		if (event.key !== 'Escape' || event.defaultPrevented) return;
		// Handled here, so the phone sheet stays open and shows the menu again.
		event.preventDefault();
		event.stopPropagation();
		settingsOpen = false;
	}
</script>

{#snippet titleTooltip()}<EmojiText text={title} />{/snippet}

<Sidebar.Root collapsible="icon">
	<Sidebar.Header>
		<!-- The lockup; collapsed to the rail, the mark alone. -->
		<div class="flex h-8 items-center overflow-hidden px-1">
			<Lockup class="h-6" nameClass="group-data-[collapsible=icon]:hidden" />
		</div>
	</Sidebar.Header>

	{#if settingsOpen && settings}
		<!-- Focusable, so opening the panel moves focus here and announces its name. -->
		<Sidebar.Content
			role="region"
			aria-labelledby="sidebar-settings-title"
			tabindex={-1}
			class="overflow-x-hidden outline-none"
			onkeydown={closeOnEscape}
			{@attach manageFocus}
		>
			<!-- Near full width while the sidebar slides open, so the text does not reflow. -->
			<div class="flex min-w-60 flex-col gap-4 p-4 pt-2">
				<div class="flex items-center justify-between gap-2">
					<h2 id="sidebar-settings-title" class="truncate type-title">Dashboard Settings</h2>
					<SimpleTooltip
						content="Close Settings"
						side="bottom"
						onclick={() => (settingsOpen = false)}
					>
						{#snippet child({ props })}
							<Button
								{...props}
								variant="ghost"
								size="icon-sm"
								class="-me-1.5 size-7 text-muted-foreground"
								aria-label="Close Settings"
							>
								<X aria-hidden="true" />
							</Button>
						{/snippet}
					</SimpleTooltip>
				</div>
				{@render settings()}
			</div>
		</Sidebar.Content>
	{:else}
		<Sidebar.Content>
			<Sidebar.Group>
				<Sidebar.Menu>
					{#if title}
						<Sidebar.MenuItem>
							{#if expanded}
								<svelte:element
									this={sidebar.isMobile ? 'div' : 'h1'}
									class="flex h-8 min-w-0 items-center gap-2 px-2 text-sm"
								>
									<LayoutDashboard class="size-4 shrink-0" aria-hidden="true" />
									{#if locked}
										<!-- Where EditableText puts its text, so nothing moves on (un)lock. -->
										<span class="min-w-0 truncate type-title"><EmojiText text={title} /></span>
									{:else}
										<EditableText
											value={title}
											label="Dashboard name"
											maxlength={MAX_NAME_LENGTH}
											required
											class="type-title"
											onsave={onrename}
										/>
									{/if}
								</svelte:element>
							{:else}
								<!-- Not a button: the name is only renamed from the expanded sidebar. -->
								<h1>
									<Sidebar.MenuButton
										tooltipContent={titleTooltip}
										class="cursor-default hover:bg-transparent hover:text-sidebar-foreground active:bg-transparent active:text-sidebar-foreground"
									>
										{#snippet child({ props })}
											<!-- svelte-ignore a11y_no_noninteractive_tabindex (it is -1: a tooltip trigger) -->
											<div {...props} tabindex={-1}>
												<LayoutDashboard />
												<span><EmojiText text={title} /></span>
											</div>
										{/snippet}
									</Sidebar.MenuButton>
								</h1>
							{/if}
						</Sidebar.MenuItem>
					{/if}
				</Sidebar.Menu>
			</Sidebar.Group>
		</Sidebar.Content>

		<Sidebar.Footer>
			<Sidebar.Menu>
				{#if settings}
					<Sidebar.MenuItem bind:ref={settingsItem}>
						<Sidebar.MenuButton
							tooltipContent="Dashboard Settings"
							onclick={() => (settingsOpen = true)}
						>
							<SlidersHorizontal />
							<span>Dashboard Settings</span>
						</Sidebar.MenuButton>
					</Sidebar.MenuItem>
				{/if}
				{#if locked !== undefined && onlock}
					{const label = $derived(locked ? 'Unlock dashboard' : 'Lock dashboard')}
					<Sidebar.MenuItem>
						<Sidebar.MenuButton
							tooltipContent={label}
							isActive={locked}
							onclick={() => onlock(!locked)}
						>
							{#if locked}<Lock />{:else}<LockOpen />{/if}
							<span>{label}</span>
						</Sidebar.MenuButton>
					</Sidebar.MenuItem>
				{/if}
				{#if !sidebar.isMobile}
					{const label = $derived(sidebar.open ? 'Collapse sidebar' : 'Expand sidebar')}
					<Sidebar.MenuItem>
						<Sidebar.MenuButton
							tooltipContent={label}
							aria-expanded={sidebar.open}
							onclick={() => sidebar.toggle()}
						>
							{#if sidebar.open}<PanelLeftClose />{:else}<PanelLeftOpen />{/if}
							<span>{label}</span>
						</Sidebar.MenuButton>
					</Sidebar.MenuItem>
				{/if}
			</Sidebar.Menu>
		</Sidebar.Footer>
	{/if}
	<Sidebar.Rail />
</Sidebar.Root>
