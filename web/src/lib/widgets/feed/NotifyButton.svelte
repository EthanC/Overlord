<!--
	The feed widget's notification button, in its header: its icon shows how new items are
	announced (`settings.notify`: off, a sound, or a desktop notification) and it opens a menu to
	pick another. Picking "Sound only" plays the chime; picking "Desktop notification" asks the
	browser's permission first and is refused when it is not given. With "Desktop notification"
	picked but no permission in this browser (set on another device, or revoked), the icon is
	`bell-minus`, at rest like the bell of a feed that is off, and the menu offers to ask again.
	It is told by its shape, not a colour: amber means live (`brand/style-guide.md`, "Colour").
-->
<script lang="ts">
	import Bell from '@lucide/svelte/icons/bell';
	import BellMinus from '@lucide/svelte/icons/bell-minus';
	import BellOff from '@lucide/svelte/icons/bell-off';
	import BellRing from '@lucide/svelte/icons/bell-ring';
	import Volume2 from '@lucide/svelte/icons/volume-2';

	import SimpleTooltip from '#lib/components/SimpleTooltip.svelte';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.ts';
	import {
		NOTIFY_LABELS,
		NOTIFY_MODES,
		notifyMode,
		type NotifyMode
	} from '#lib/notifications/mode.ts';
	import { notifier, type NotifyPermission } from '#lib/notifications/notifier.svelte.ts';
	import { playChime, unlockAudio } from '#lib/notifications/sound.ts';
	import { toasts } from '#lib/toasts.ts';
	import type { WidgetHeaderActionProps } from '../types';

	let { settings, title, onsettings }: WidgetHeaderActionProps = $props();

	const ICONS = { off: BellOff, sound: Volume2, on: BellRing } as const;

	/** Why desktop notifications cannot be turned on in this browser, if they cannot. */
	const UNAVAILABLE: Partial<Record<NotifyPermission, string>> = {
		denied: 'Notifications are blocked for this site in the browser’s settings.',
		unsupported: 'This browser does not show desktop notifications.',
		insecure: 'Desktop notifications need HTTPS (or localhost).'
	};

	$effect(() => notifier.watchPermission());

	/** The mode being saved, shown until the save settles. */
	let saving = $state<NotifyMode | null>(null);
	const mode = $derived(saving ?? notifyMode(settings.notify));
	const permission = $derived(notifier.permission);
	const unavailable = $derived(permission ? UNAVAILABLE[permission] : undefined);
	/** "Desktop notification" is picked, but this browser will not show them. */
	const blocked = $derived(mode === 'on' && permission !== null && permission !== 'granted');
	const Icon = $derived(blocked ? BellMinus : ICONS[mode]);
	const tooltip = $derived(
		blocked
			? `Notifications: ${NOTIFY_LABELS.on} (not allowed in this browser)`
			: `Notifications: ${NOTIFY_LABELS[mode]}`
	);

	async function allow(): Promise<boolean> {
		const result = await notifier.requestPermission();
		if (result === 'granted') return true;
		toasts.error(
			UNAVAILABLE[result] ?? 'Allow notifications for this site to get desktop notifications.'
		);
		return false;
	}

	async function choose(value: string) {
		const next = notifyMode(value);
		if (next === mode) return;
		// Both run in the click: browsers allow sound and permission prompts only there.
		if (next === 'sound') {
			unlockAudio();
			playChime(true);
		}
		if (next === 'on' && !(await allow())) return;
		saving = next;
		try {
			await onsettings({ ...settings, notify: next });
		} finally {
			saving = null;
		}
	}
</script>

<DropdownMenu.Root>
	<DropdownMenu.Trigger>
		{#snippet child({ props: menuProps })}
			<SimpleTooltip content={tooltip} side="bottom" {...menuProps}>
				{#snippet child({ props })}
					<Button
						{...props}
						variant="ghost"
						size="icon-sm"
						class={[
							'size-7 text-muted-foreground data-[state=open]:bg-accent',
							mode !== 'off' && !blocked && 'text-foreground'
						]}
						aria-label="Notifications for {title}: {NOTIFY_LABELS[mode]}"
					>
						<Icon />
					</Button>
				{/snippet}
			</SimpleTooltip>
		{/snippet}
	</DropdownMenu.Trigger>
	<DropdownMenu.Content align="end" class="w-60">
		<DropdownMenu.Label class="text-xs text-muted-foreground">
			Notify on new items
		</DropdownMenu.Label>
		<DropdownMenu.RadioGroup value={mode} onValueChange={(value) => void choose(value)}>
			{#each NOTIFY_MODES as option (option)}
				{const OptionIcon = $derived(ICONS[option])}
				<DropdownMenu.RadioItem
					value={option}
					closeOnSelect
					disabled={option === 'on' && unavailable !== undefined && mode !== 'on'}
				>
					<OptionIcon class="text-muted-foreground" aria-hidden="true" />
					{NOTIFY_LABELS[option]}
				</DropdownMenu.RadioItem>
			{/each}
		</DropdownMenu.RadioGroup>
		{#if blocked && permission === 'default'}
			<DropdownMenu.Separator />
			<DropdownMenu.Item onSelect={() => void allow()}>
				<Bell aria-hidden="true" />
				Allow notifications in this browser
			</DropdownMenu.Item>
		{:else if unavailable}
			<!-- Why "Desktop notification" is disabled, or does nothing here. -->
			<DropdownMenu.Separator />
			<p class="px-2 py-1.5 text-xs text-muted-foreground">{unavailable}</p>
		{/if}
	</DropdownMenu.Content>
</DropdownMenu.Root>
