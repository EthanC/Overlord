<script lang="ts" module>
	import { hoverPreview } from '#lib/sources/kit/hover-preview.svelte.ts';
	import { loadMiniPlayer, miniPlayer } from '#lib/sources/kit/mini-player.svelte.ts';
	import { loadPostPreview } from '#lib/sources/kit/post-preview.svelte.ts';
	import { loadProfilePreview } from '#lib/sources/kit/profile-preview.svelte.ts';
	import { loadMediaViewer, mediaViewer } from '#lib/sources/kit/viewer.svelte.ts';
	import { loadWidgetSettings } from '#lib/widgets/WidgetHost.svelte';

	// The add-widget menu, the dashboard and widget settings, the media viewer, the mini player
	// and the previews of profiles and parent posts (and the form controls only they use) load on
	// demand, keeping them out of the code the dashboard needs to first render. They are fetched
	// once the page is idle.
	const loadAddWidgetMenu = () => import('#lib/components/AddWidgetMenu.svelte');
	const loadDashboardSettings = () => import('#lib/sidebar/DashboardSettings.svelte');

	function preloadDialogs() {
		void loadAddWidgetMenu();
		void loadDashboardSettings();
		void loadWidgetSettings();
		void loadMediaViewer();
		void loadMiniPlayer();
		void loadProfilePreview();
		void loadPostPreview();
	}
</script>

<script lang="ts">
	import Plus from '@lucide/svelte/icons/plus';
	import { onMount, untrack } from 'svelte';
	import { on } from 'svelte/events';
	import { MediaQuery } from 'svelte/reactivity';

	import { errorMessage } from '#lib/api/client.ts';
	import type { UpdateWidget, Widget } from '#lib/api/types.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import Wordmark from '#lib/brand/Wordmark.svelte';
	import * as SidebarUI from '#lib/components/ui/sidebar/index.ts';
	import { Spinner } from '#lib/components/ui/spinner/index.ts';
	import { DashboardStore, setDashboard } from '#lib/dashboard/store.svelte.ts';
	import { themeInfo } from '#lib/dashboard/theme.ts';
	import { saveViewHeight } from '#lib/dashboard/view.ts';
	import EmojiText from '#lib/emoji/EmojiText.svelte';
	import { DESKTOP_MEDIA_QUERY, WIDGET_MARGIN_PX, WIDGET_RADIUS } from '#lib/grid/constants.ts';
	import Grid from '#lib/grid/Grid.svelte';
	import type { AddRequest } from '#lib/grid/layout.ts';
	import MobileDeck from '#lib/grid/MobileDeck.svelte';
	import Sidebar from '#lib/sidebar/Sidebar.svelte';
	import { SIDEBAR_COLLAPSED_WIDTH } from '#lib/sidebar/state.ts';
	import { toasts } from '#lib/toasts.ts';
	import { widgetMinSize } from '#lib/widgets/registry.ts';
	import Report from '#lib/widgets/Report.svelte';
	import WidgetHost from '#lib/widgets/WidgetHost.svelte';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const dashboard = setDashboard(new DashboardStore());
	dashboard.reportError = (message) => toasts.error(message);
	dashboard.minSizeOf = widgetMinSize;
	// The page is rendered on the server with this, and hydrated with the same (`+page.server.ts`).
	dashboard.initialView = untrack(() => ({ height: data.viewHeight, deck: data.phone }));
	dashboard.start(untrack(() => data.initial));

	/** The server guesses (`fallback`); the browser goes by the width. */
	const desktop = new MediaQuery(
		DESKTOP_MEDIA_QUERY,
		untrack(() => !data.phone)
	);
	/** Whether the desktop sidebar is expanded; `Sidebar.Provider` saves it in a cookie. */
	let sidebarOpen = $state(untrack(() => data.sidebarOpen));

	/** The sidebar shows the dashboard settings; it is expanded meanwhile (see `sidebarOpen`). */
	let configuring = $state(false);

	// The server rendered `<html>` with the theme (`hooks.server.ts`); keep it current.
	$effect(() => {
		document.documentElement.dataset.theme = dashboard.theme;
	});

	// Tell the server the window's height, for its next render of the page (`dashboard/view.ts`).
	// Not while the page is being set up or the window is being resized.
	$effect(() => {
		let timer: ReturnType<typeof setTimeout>;
		const save = () => {
			clearTimeout(timer);
			timer = setTimeout(() => saveViewHeight(window.innerHeight), 500);
		};
		save();
		const off = on(window, 'resize', save, { passive: true });
		return () => {
			off();
			clearTimeout(timer);
		};
	});

	// Changes saved in another tab show here at once.
	const dashboardId = $derived(dashboard.dashboard?.id);
	$effect(() => {
		if (dashboardId) return dashboard.sync(dashboardId);
	});

	async function renameDashboard(name: string) {
		try {
			await dashboard.renameDashboard(name);
		} catch (error) {
			toasts.error(`Could not rename the dashboard: ${errorMessage(error)}`);
		}
	}

	async function setLocked(locked: boolean) {
		try {
			await dashboard.setLocked(locked);
		} catch (error) {
			toasts.error(`Could not ${locked ? 'lock' : 'unlock'} the dashboard: ${errorMessage(error)}`);
		}
	}

	async function update(widget: Widget, patch: UpdateWidget) {
		try {
			await dashboard.updateWidget(widget.id, patch);
		} catch (error) {
			toasts.error(`Could not update the widget: ${errorMessage(error)}`);
		}
	}

	async function remove(widget: Widget) {
		try {
			await dashboard.removeWidget(widget.id);
		} catch (error) {
			toasts.error(`Could not remove the widget: ${errorMessage(error)}`);
		}
	}

	onMount(() => {
		dashboard.hydrated();
		// The server could not load the dashboard; try again from here.
		if (dashboard.status === 'error') void dashboard.load();
		if (typeof requestIdleCallback === 'function') {
			const idle = requestIdleCallback(preloadDialogs, { timeout: 5000 });
			return () => cancelIdleCallback(idle);
		}
		const timer = setTimeout(preloadDialogs, 2000);
		return () => clearTimeout(timer);
	});
</script>

<svelte:head>
	<title>{dashboard.dashboard ? `${dashboard.dashboard.name} · Overlord` : 'Overlord'}</title>
	{#each themeInfo(dashboard.theme).browserColors as { color, media } (color)}
		<meta name="theme-color" content={color} {media} />
	{/each}
</svelte:head>

<svelte:window onpagehide={() => void dashboard.flushLayout(true)} />
<svelte:document
	onvisibilitychange={() => {
		if (document.visibilityState === 'hidden') void dashboard.flushLayout(true);
	}}
/>

{#snippet widgetItem(widget: Widget)}
	<WidgetHost
		{widget}
		source={dashboard.source(widget.feed?.source)}
		draggable={desktop.current && !dashboard.locked}
		locked={dashboard.locked}
		onremove={remove}
		onupdate={update}
	/>
{/snippet}

{#snippet addMenu({ area, columns, anchor, close }: AddRequest)}
	{#await loadAddWidgetMenu() then { default: AddWidgetMenu }}
		<AddWidgetMenu {anchor} {area} {columns} onclose={close} />
	{/await}
{/snippet}

{#snippet addButton(props: Record<string, unknown>)}
	<Button {...props}>
		<Plus class="size-4" aria-hidden="true" />
		Add widget
	</Button>
{/snippet}

{#snippet addFirstWidget()}
	{#await loadAddWidgetMenu()}
		{@render addButton({ disabled: true })}
	{:then { default: AddWidgetMenu }}
		<AddWidgetMenu trigger={addButton} />
	{/await}
{/snippet}

{#snippet dashboardSettings()}
	{#await loadDashboardSettings()}
		<div class="flex justify-center py-6">
			<Spinner class="size-5 text-muted-foreground" />
		</div>
	{:then { default: DashboardSettings }}
		<DashboardSettings />
	{/await}
{/snippet}

<!-- The settings expand the sidebar without touching `sidebarOpen` (or the cookie), so closing
	them restores it. Collapsing the sidebar closes them. -->
<SidebarUI.Provider
	class="h-dvh min-h-0"
	bind:open={
		() => sidebarOpen || configuring,
		(open) => {
			if (!open) configuring = false;
			sidebarOpen = open;
		}
	}
>
	<Sidebar
		title={dashboard.dashboard?.name ?? ''}
		onrename={renameDashboard}
		locked={dashboard.dashboard ? dashboard.locked : undefined}
		onlock={setLocked}
		settings={dashboard.dashboard && !dashboard.locked ? dashboardSettings : undefined}
		bind:settingsOpen={configuring}
	/>

	<SidebarUI.Inset
		class={[
			'min-h-0 min-w-0',
			desktop.current ? 'overflow-x-auto overflow-y-hidden' : 'overflow-hidden'
		]}
		style="--widget-radius: {WIDGET_RADIUS[dashboard.widgetRadius]}"
	>
		{#if !desktop.current}
			<!-- Phones: the sidebar is a sheet, opened from here. -->
			<header class="flex h-12 shrink-0 items-center gap-2 border-b px-2">
				<SidebarUI.Trigger />
				<h1 class="truncate type-title">
					<EmojiText text={dashboard.dashboard?.name ?? ''} />
				</h1>
				<Wordmark class="ml-auto h-3.5 w-auto shrink-0" />
			</header>
		{/if}
		<div class="min-h-0 flex-1">
			{#if dashboard.status === 'loading'}
				<div class="flex h-full items-center justify-center">
					<Spinner class="size-6 text-muted-foreground" />
				</div>
			{:else if dashboard.status === 'error'}
				<div class="flex h-full items-center justify-center p-6">
					<Report tone="error" class="m-0 max-w-full">
						{dashboard.error}
						{#snippet action()}
							<Button variant="outline" onclick={() => dashboard.load()}>Try again</Button>
						{/snippet}
					</Report>
				</div>
			{:else if dashboard.widgets.length === 0}
				<!-- Where the grid would be, so in the middle of it. No picture: the line says it. -->
				<div class="flex h-full items-center justify-center p-6">
					<Report
						class="m-0 max-w-full items-center gap-2 text-center"
						action={dashboard.locked ? undefined : addFirstWidget}
					>
						Your dashboard is empty.
						{dashboard.locked
							? 'Unlock the dashboard to add widgets.'
							: 'Add a widget to start following a live feed.'}
					</Report>
				</div>
			{:else if desktop.current}
				<Grid
					widgets={dashboard.widgets}
					locked={dashboard.locked}
					margin={WIDGET_MARGIN_PX[dashboard.widgetMargin]}
					inset={SIDEBAR_COLLAPSED_WIDTH}
					onlayout={(items) => dashboard.applyLayout(items)}
					{addMenu}
					item={widgetItem}
				/>
			{:else}
				<MobileDeck widgets={dashboard.widgets} item={widgetItem} />
			{/if}
		</div>
	</SidebarUI.Inset>
</SidebarUI.Provider>

{#if mediaViewer.open}
	<!-- Opened from an item's gallery; mounted here so it outlives the feed row it came from. -->
	{#await loadMediaViewer() then { default: MediaViewer }}
		<MediaViewer />
	{/await}
{/if}

{#if miniPlayer.open}
	<!-- What was popped out of the viewer, or a Space: afloat over the dashboard, and mounted
	     here so it plays on whatever becomes of the feed row it came from. -->
	{#await loadMiniPlayer() then { default: MiniPlayer }}
		<MiniPlayer />
	{/await}
{/if}

{#if hoverPreview.shown?.kind === 'profile'}
	<!-- Opened by a person's name in a post, or by the "Replying to" line above one; one card of
	     either kind serves the page. -->
	{#await loadProfilePreview() then { default: ProfilePreview }}
		<ProfilePreview />
	{/await}
{:else if hoverPreview.shown?.kind === 'post'}
	{#await loadPostPreview() then { default: PostPreview }}
		<!-- Each card anew: which text its post shows is that card's own. -->
		{#key hoverPreview.shown}
			<PostPreview />
		{/key}
	{/await}
{/if}
