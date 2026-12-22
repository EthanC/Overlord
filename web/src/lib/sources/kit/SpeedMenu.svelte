<!--
	The media viewer's playback speed: a button showing the speed ("1.5×") that opens a menu of
	`PLAYBACK_RATES`. The menu renders into `container` (the viewer), so it also shows in full
	screen, where only the viewer's own elements do.
-->
<script lang="ts">
	import SimpleTooltip from '#lib/components/SimpleTooltip.svelte';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.ts';
	import { formatRate, PLAYBACK_RATES } from './video.svelte.ts';

	interface Props {
		/** The speed; 1 is normal. */
		rate: number;
		onchange: (rate: number) => void;
		/** Where the menu renders. */
		container?: HTMLElement | null;
	}

	let { rate, onchange, container }: Props = $props();
</script>

<DropdownMenu.Root>
	<DropdownMenu.Trigger>
		{#snippet child({ props: menuProps })}
			<SimpleTooltip content="Playback speed" {...menuProps}>
				{#snippet child({ props })}
					<Button
						{...props}
						variant="ghost"
						size="sm"
						class="min-w-12 shrink-0 px-2 tabular-nums"
						aria-label="Playback speed: {formatRate(rate)}"
					>
						{formatRate(rate)}
					</Button>
				{/snippet}
			</SimpleTooltip>
		{/snippet}
	</DropdownMenu.Trigger>
	<DropdownMenu.Content
		side="top"
		align="center"
		class="w-auto min-w-24"
		portalProps={{ to: container ?? undefined }}
		data-chrome
		data-flyout
	>
		<DropdownMenu.Label class="text-xs text-muted-foreground">Speed</DropdownMenu.Label>
		<DropdownMenu.RadioGroup
			value={String(rate)}
			onValueChange={(value) => onchange(Number(value))}
		>
			{#each PLAYBACK_RATES.toReversed() as option (option)}
				<DropdownMenu.RadioItem
					value={String(option)}
					closeOnSelect
					class="cursor-pointer tabular-nums"
				>
					{option === 1 ? 'Normal' : formatRate(option)}
				</DropdownMenu.RadioItem>
			{/each}
		</DropdownMenu.RadioGroup>
	</DropdownMenu.Content>
</DropdownMenu.Root>
