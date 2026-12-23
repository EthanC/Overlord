<!--
	Dashboard-wide display settings, shown in the sidebar (`Sidebar.svelte`). Changes apply
	and save at once, so the grid beside the sidebar previews them; a change the server
	rejects is reverted with a toast.
-->
<script lang="ts">
	import { prefersReducedMotion } from 'svelte/motion';

	import { errorMessage } from '#lib/api/client.ts';
	import type { DashboardTheme, WidgetMargin, WidgetRadius } from '#lib/api/types.ts';
	import {
		ARRIVAL_MS,
		arrivalDuration,
		shakeAnimation,
		speedFraction,
		speedPosition
	} from '#lib/dashboard/arrival.ts';
	import { getDashboard } from '#lib/dashboard/store.svelte.ts';
	import { DASHBOARD_THEMES } from '#lib/dashboard/theme.ts';
	import { WIDGET_MARGIN_OPTIONS, WIDGET_RADIUS_OPTIONS } from '#lib/grid/constants.ts';
	import { toasts } from '#lib/toasts.ts';
	import ChoiceCards from '#lib/components/ChoiceCards.svelte';
	import Field from '#lib/components/Field.svelte';
	import { Label } from '#lib/components/ui/label/index.ts';
	import { Separator } from '#lib/components/ui/separator/index.ts';
	import { Slider } from '#lib/components/ui/slider/index.ts';
	import { Switch } from '#lib/components/ui/switch/index.ts';
	import RadiusPreview from './previews/RadiusPreview.svelte';
	import SpacingPreview from './previews/SpacingPreview.svelte';
	import ThemePreview from './previews/ThemePreview.svelte';

	const dashboard = getDashboard();

	async function setTheme(theme: DashboardTheme) {
		if (theme === dashboard.theme) return;
		try {
			await dashboard.setTheme(theme);
		} catch (error) {
			toasts.error(`Could not change the theme: ${errorMessage(error)}`);
		}
	}

	async function setMargin(margin: WidgetMargin) {
		if (margin === dashboard.widgetMargin) return;
		try {
			await dashboard.setWidgetMargin(margin);
		} catch (error) {
			toasts.error(`Could not change the widget spacing: ${errorMessage(error)}`);
		}
	}

	async function setRadius(radius: WidgetRadius) {
		if (radius === dashboard.widgetRadius) return;
		try {
			await dashboard.setWidgetRadius(radius);
		} catch (error) {
			toasts.error(`Could not change the corner rounding: ${errorMessage(error)}`);
		}
	}

	async function setAnimate(animate: boolean) {
		if (animate === dashboard.animateArrivals) return;
		try {
			await dashboard.setAnimateArrivals(animate);
		} catch (error) {
			toasts.error(
				`Could not ${animate ? 'turn on' : 'turn off'} the animation: ${errorMessage(error)}`
			);
		}
	}

	async function setAutoplay(autoplay: boolean) {
		if (autoplay === dashboard.autoplayAnimations) return;
		try {
			await dashboard.setAutoplayAnimations(autoplay);
		} catch (error) {
			toasts.error(
				`Could not ${autoplay ? 'turn on' : 'turn off'} autoplay: ${errorMessage(error)}`
			);
		}
	}

	async function setBlur(blur: boolean) {
		if (blur === dashboard.blurExplicit) return;
		try {
			await dashboard.setBlurExplicit(blur);
		} catch (error) {
			toasts.error(
				`Could not ${blur ? 'turn on' : 'turn off'} the blur of explicit media: ${errorMessage(error)}`
			);
		}
	}

	async function setTranslate(translate: boolean) {
		if (translate === dashboard.translatePosts) return;
		try {
			await dashboard.setTranslatePosts(translate);
		} catch (error) {
			toasts.error(
				`Could not ${translate ? 'turn on' : 'turn off'} the translation of posts: ${errorMessage(error)}`
			);
		}
	}

	/** The speed while the slider is dragged; saved only when it is released. */
	let draftMs = $state<number | null>(null);
	const duration = $derived(draftMs ?? arrivalDuration(dashboard.arrivalMs));
	/** The fill's end colour: redder the faster the animation. */
	const speedColor = $derived(
		`color-mix(in oklch, var(--destructive) ${Math.round(speedFraction(duration) * 100)}%, var(--primary))`
	);

	/** The "N ms" readout, shaken on every step of the slider. */
	let readout = $state<HTMLElement>();

	function dragSpeed(position: number) {
		const ms = arrivalDuration(speedPosition(position));
		if (ms === duration) return;
		draftMs = ms;
		if (!readout || prefersReducedMotion.current) return;
		const { keyframes, duration: length } = shakeAnimation(speedFraction(ms));
		// A new step replaces the running shake rather than stacking on it.
		for (const running of readout.getAnimations()) running.cancel();
		readout.animate(keyframes, { duration: length, easing: 'ease-out' });
	}

	async function commitSpeed(position: number) {
		const ms = arrivalDuration(speedPosition(position));
		const saving = ms === dashboard.arrivalMs ? null : dashboard.setArrivalMs(ms);
		// The store already holds the new value, so the draft can go.
		draftMs = null;
		try {
			await saving;
		} catch (error) {
			toasts.error(`Could not change the animation speed: ${errorMessage(error)}`);
		}
	}
</script>

<div class="flex flex-col gap-4">
	<Field id="dashboard-theme" group label="Theme">
		<ChoiceCards
			id="dashboard-theme"
			aria-labelledby="dashboard-theme-label"
			options={DASHBOARD_THEMES}
			bind:value={() => dashboard.theme, (theme) => void setTheme(theme)}
		>
			{#snippet preview(value)}<ThemePreview theme={value} />{/snippet}
		</ChoiceCards>
	</Field>

	<Separator />

	<Field id="dashboard-widget-margin" group label="Widget Spacing">
		<ChoiceCards
			id="dashboard-widget-margin"
			aria-labelledby="dashboard-widget-margin-label"
			options={WIDGET_MARGIN_OPTIONS}
			bind:value={() => dashboard.widgetMargin, (margin) => void setMargin(margin)}
		>
			{#snippet preview(value)}<SpacingPreview margin={value} />{/snippet}
		</ChoiceCards>
	</Field>

	<Separator />

	<Field id="dashboard-widget-radius" group label="Corner Rounding">
		<ChoiceCards
			id="dashboard-widget-radius"
			aria-labelledby="dashboard-widget-radius-label"
			options={WIDGET_RADIUS_OPTIONS}
			bind:value={() => dashboard.widgetRadius, (radius) => void setRadius(radius)}
		>
			{#snippet preview(value)}<RadiusPreview radius={value} />{/snippet}
		</ChoiceCards>
	</Field>

	<Separator />

	<div class="flex flex-col gap-4">
		<div class="flex items-center justify-between gap-4">
			<Label for="dashboard-animate">Animate New Items</Label>
			<Switch
				id="dashboard-animate"
				bind:checked={() => dashboard.animateArrivals, (animate) => void setAnimate(animate)}
			/>
		</div>

		{#if dashboard.animateArrivals}
			<div class="flex flex-col gap-3">
				<div class="flex items-baseline justify-between gap-4">
					<span id="dashboard-speed-label" class="text-sm leading-none font-medium">
						Animation Speed
					</span>
					<span bind:this={readout} class="inline-block text-xs text-dim-foreground tabular-nums">
						{duration} ms
					</span>
				</div>
				<Slider
					type="single"
					min={ARRIVAL_MS.min}
					max={ARRIVAL_MS.max}
					step={ARRIVAL_MS.step}
					aria-labelledby="dashboard-speed-label"
					aria-valuetext="{duration} milliseconds"
					style="--speed-color: {speedColor}"
					rangeClass="bg-transparent bg-linear-to-r/oklch from-primary to-(--speed-color)"
					thumbClass="cursor-pointer border-(--speed-color)"
					bind:value={() => speedPosition(duration), dragSpeed}
					onValueCommit={(v) => void commitSpeed(v)}
				/>
				<div class="flex justify-between text-xs text-dim-foreground" aria-hidden="true">
					<span>Slow</span>
					<span>Fast</span>
				</div>
			</div>
		{/if}
	</div>

	<Separator />

	<div class="flex items-center justify-between gap-4">
		<Label for="dashboard-autoplay">Autoplay Animated Images</Label>
		<Switch
			id="dashboard-autoplay"
			bind:checked={() => dashboard.autoplayAnimations, (autoplay) => void setAutoplay(autoplay)}
		/>
	</div>

	<div class="flex items-center justify-between gap-4">
		<Label for="dashboard-blur-explicit">Blur Explicit Media</Label>
		<Switch
			id="dashboard-blur-explicit"
			bind:checked={() => dashboard.blurExplicit, (blur) => void setBlur(blur)}
		/>
	</div>

	<div class="flex items-center justify-between gap-4">
		<Label for="dashboard-translate-posts">Translate Posts</Label>
		<Switch
			id="dashboard-translate-posts"
			bind:checked={() => dashboard.translatePosts, (translate) => void setTranslate(translate)}
		/>
	</div>
</div>
