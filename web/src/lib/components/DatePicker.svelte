<script lang="ts" module>
	import type { DateValue } from '@internationalized/date';

	// Dates are calendar days, shown as written (no time zone shifts them).
	const format = new Intl.DateTimeFormat(undefined, { dateStyle: 'medium', timeZone: 'UTC' });

	function label(date: DateValue): string {
		return format.format(date.toDate('UTC'));
	}
</script>

<!--
	A date field: a button that shows the date and opens a calendar in a popover, and a
	button that clears it. The value is a calendar date as `YYYY-MM-DD`, or empty.
-->
<script lang="ts">
	import { parseDate } from '@internationalized/date';
	import CalendarIcon from '@lucide/svelte/icons/calendar';
	import X from '@lucide/svelte/icons/x';

	import { cn } from '#lib/utils.ts';
	import SimpleTooltip from './SimpleTooltip.svelte';
	import { buttonVariants } from './ui/button/index.ts';
	import { Calendar } from './ui/calendar/index.ts';
	import * as Popover from './ui/popover/index.ts';

	interface Props {
		/** `YYYY-MM-DD`, or empty. */
		value: string;
		id?: string;
		placeholder?: string;
		'aria-describedby'?: string;
	}

	let {
		value = $bindable(),
		id,
		placeholder = 'Pick a date',
		'aria-describedby': describedBy
	}: Props = $props();

	let open = $state(false);

	const date = $derived.by(() => {
		try {
			return value ? parseDate(value) : undefined;
		} catch {
			return undefined;
		}
	});

	function pick(next: DateValue | undefined) {
		value = next ? next.toString() : '';
		open = false;
	}
</script>

<div class="flex items-center gap-1">
	<Popover.Root bind:open>
		<Popover.Trigger
			{id}
			aria-describedby={describedBy}
			class={cn(
				buttonVariants({ variant: 'outline' }),
				'min-w-0 flex-1 justify-start font-normal',
				!date && 'text-muted-foreground'
			)}
		>
			<CalendarIcon aria-hidden="true" />
			<span class="truncate">{date ? label(date) : placeholder}</span>
		</Popover.Trigger>
		<Popover.Content class="w-auto p-0" align="start">
			<Calendar
				type="single"
				value={date}
				onValueChange={pick}
				captionLayout="dropdown"
				initialFocus
			/>
		</Popover.Content>
	</Popover.Root>
	{#if date}
		<SimpleTooltip content="Clear the date">
			{#snippet child({ props })}
				<button
					{...props}
					type="button"
					class={cn(buttonVariants({ variant: 'ghost', size: 'icon' }), 'shrink-0')}
					aria-label="Clear the date"
					onclick={() => pick(undefined)}
				>
					<X aria-hidden="true" />
				</button>
			{/snippet}
		</SimpleTooltip>
	{/if}
</div>
