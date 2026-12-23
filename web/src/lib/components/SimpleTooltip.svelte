<!--
	A text tooltip built from shadcn's Tooltip parts. Use it instead of the `title`
	attribute. `child` renders the trigger: spread its `props` onto the element
	(or Bits UI trigger component) that shows the tooltip. Other props, such as
	event handlers, are merged into those `props`; a handler that calls
	`preventDefault()` stops the tooltip's own handling of that event.
	Needs the `Tooltip.Provider` in `routes/+layout.svelte`.

	The tooltip itself mounts only once its trigger is first pointed at or focused: feed rows
	hold many tooltips (timestamps, metrics, badges, gallery tiles), and setting each one up as
	the row renders made rendering (and hydrating) a row several times slower. Until then the
	trigger gets the props a closed tooltip gives it; once armed, the trigger is rendered anew
	by the tooltip, which then opens as it would have (the new trigger is refocused, or sent the
	pointer's move).
-->
<script lang="ts">
	import { mergeProps } from 'bits-ui';
	import { tick, type ComponentProps, type Snippet } from 'svelte';
	import type { ClassValue } from 'svelte/elements';

	import EmojiText from '#lib/emoji/EmojiText.svelte';
	import * as Tooltip from '#lib/components/ui/tooltip/index.ts';
	import { cn } from '#lib/utils.ts';

	type Props = Omit<ComponentProps<typeof Tooltip.Trigger>, 'child' | 'children'> & {
		/** Tooltip text. */
		content: string;
		/** For the tooltip itself. */
		contentClass?: ClassValue;
		side?: 'top' | 'right' | 'bottom' | 'left';
		/** Never show the tooltip, e.g. while the trigger's label is visible. */
		disabled?: boolean;
		child: Snippet<[{ props: Record<string, unknown> }]>;
	};

	let {
		content,
		contentClass,
		side = 'top',
		disabled = false,
		tabindex,
		child: childSnippet,
		...triggerProps
	}: Props = $props();

	/** Finds the trigger again once the tooltip renders it anew. */
	const triggerId = $props.id();
	/** Whether the tooltip is mounted. */
	let armed = $state(false);

	function arm(event: Event) {
		if (armed || disabled) return;
		const focused = event.type === 'focus';
		armed = true;
		void tick().then(() => {
			const trigger = document.querySelector<HTMLElement>(`[data-tooltip-id="${triggerId}"]`);
			if (!trigger) return;
			if (focused) {
				trigger.focus();
			} else if (trigger.matches(':hover')) {
				// The tooltip opens on the pointer's first move over its trigger.
				trigger.dispatchEvent(
					new PointerEvent('pointermove', { bubbles: true, pointerType: 'mouse' })
				);
			}
		});
	}

	/** What a closed tooltip's trigger gets (`Tooltip.Trigger`), plus what arms it. */
	const restingProps = $derived(
		mergeProps(triggerProps, {
			'data-tooltip-id': triggerId,
			'data-state': 'closed',
			tabindex: disabled ? undefined : (tabindex ?? 0),
			onpointerenter: arm,
			onfocus: arm
		})
	);
</script>

{#if armed}
	<!-- No whitespace between the trigger and the content: it would stay behind the trigger as
	     a space, which shows after one set in a line of text (a time in `RichSpans`). -->
	<Tooltip.Root {disabled}>
		<Tooltip.Trigger {...triggerProps} {tabindex} data-tooltip-id={triggerId}>
			{#snippet child({ props })}
				{@render childSnippet({ props })}
			{/snippet}
		</Tooltip.Trigger><Tooltip.Content
			{side}
			sideOffset={6}
			collisionPadding={8}
			class={cn(contentClass)}
		>
			<EmojiText text={content} />
		</Tooltip.Content>
	</Tooltip.Root>
{:else}
	{@render childSnippet({ props: restingProps })}
{/if}
