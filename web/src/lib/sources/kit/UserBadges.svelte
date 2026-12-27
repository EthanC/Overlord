<!-- The badges after a person's name (`ShownBadge`s, read with `feedBadges` in `badge.ts`), such
     as a verified check. A badge shows its picture, else its icon in its tone, else its label as a
     small tag; each names itself in a tooltip and to screen readers. One that stands for an
     account (the organization a person belongs to) previews its profile in place of the tooltip,
     where the source around tells profiles (`profile-preview.svelte.ts`). A picture (an organization's
     logo or avatar) is cropped to a square inside a hairline, which keeps one the colour of the
     surface apart from it. One with that account's page (`url`) is a link to it, in a new
     tab. Place it beside the author's `ProfileLink`, never inside (a link holds no other), between
     the name and the handle, with `self-center` in a baseline row, and give the name a minimum
     width. In a container (`@container`) narrower than 18rem only the first
     badge shows, so the badges never squeeze the name out. -->
<script lang="ts">
	import BadgeCheck from '@lucide/svelte/icons/badge-check';
	import Bot from '@lucide/svelte/icons/bot';
	import Building2 from '@lucide/svelte/icons/building-2';
	import Crown from '@lucide/svelte/icons/crown';
	import Lock from '@lucide/svelte/icons/lock';
	import ShieldCheck from '@lucide/svelte/icons/shield-check';
	import Star from '@lucide/svelte/icons/star';
	import { createAttachmentKey } from 'svelte/attachments';
	import { SvelteSet } from 'svelte/reactivity';

	import type { FeedBadgeIcon, FeedBadgeTone } from '#lib/api/types.ts';
	import SimpleTooltip from '#lib/components/SimpleTooltip.svelte';
	import EmojiText from '#lib/emoji/EmojiText.svelte';
	import { cn } from '#lib/utils.ts';
	import type { IconComponent } from '#lib/widgets/types.ts';
	import type { ShownBadge } from './badge';
	import { badgeUser } from './profile';
	import { useHasProfile, useProfilePreview } from './profile-preview.svelte.ts';

	interface Props {
		badges: ShownBadge[];
		/** `sm` beside the smaller name of a quoted post. */
		size?: 'default' | 'sm';
		class?: string;
	}

	let { badges, size = 'default', class: className }: Props = $props();

	const preview = useProfilePreview();
	const hasProfile = useHasProfile();

	const ICONS: Record<FeedBadgeIcon, IconComponent> = {
		check: BadgeCheck,
		bot: Bot,
		shield: ShieldCheck,
		star: Star,
		crown: Crown,
		lock: Lock,
		building: Building2
	};

	/**
	 * Solid icons: the check and the shield are filled with their check knocked out (drawn in the
	 * background colour), the star and the crown filled; the others stay outlines.
	 */
	const ICON_FILL: Partial<Record<FeedBadgeIcon, string>> = {
		check: 'fill-current [&>path:last-child]:stroke-background',
		shield: 'fill-current [&>path:last-child]:stroke-background',
		star: 'fill-current',
		crown: 'fill-current'
	};

	const ICON_TONE: Record<FeedBadgeTone, string> = {
		muted: 'text-muted-foreground',
		info: 'text-info',
		success: 'text-success',
		warning: 'text-warning',
		destructive: 'text-destructive'
	};

	const TAG_TONE: Record<FeedBadgeTone, string> = {
		muted: 'border-border bg-muted text-muted-foreground',
		info: 'border-info/30 bg-info/10 text-info',
		success: 'border-success/30 bg-success/10 text-success',
		warning: 'border-warning/30 bg-warning/10 text-warning',
		destructive: 'border-destructive/30 bg-destructive/10 text-destructive'
	};

	/** Pictures that failed to load: their badges fall back to the icon or the label. */
	const failed = new SvelteSet<string>();

	const iconSize = $derived(size === 'sm' ? 'size-3.5' : 'size-4');
</script>

<!-- What the badge shows. `rest` is what its trigger gets, where that is no link around it. -->
{#snippet face(badge: ShownBadge, rest: Record<string, unknown>, narrow: string | false)}
	{#if badge.image && !failed.has(badge.image)}
		{const image = $derived(badge.image)}
		<img
			{...rest}
			src={image}
			alt={badge.label}
			draggable="false"
			decoding="async"
			class={cn('rounded-[3px] border border-border object-cover', iconSize, narrow)}
			onerror={() => failed.add(image)}
		/>
	{:else if badge.icon}
		{const Icon = $derived(ICONS[badge.icon])}
		<span
			{...rest}
			role="img"
			aria-label={badge.label}
			class={cn('inline-flex', ICON_TONE[badge.tone], narrow)}
		>
			<Icon class={cn(iconSize, ICON_FILL[badge.icon])} aria-hidden="true" />
		</span>
	{:else}
		<span
			{...rest}
			class={cn(
				'max-w-24 truncate rounded-sm border px-1 text-[0.625rem]/3.5 font-medium',
				TAG_TONE[badge.tone],
				narrow
			)}
		>
			<EmojiText text={badge.label} />
		</span>
	{/if}
{/snippet}

<!-- `data-badges`: pointing at a badge tells of the badge, not of the person whose name it is
     beside (`profile-preview.svelte.ts`). -->
<span data-badges class={cn('inline-flex shrink-0 items-center gap-0.5', className)}>
	{#each badges as badge, index (badge.label)}
		{const previews = $derived(hasProfile(badgeUser(badge)))}
		<!-- The badge is read when it is pointed at, so a post that is updated keeps its card. -->
		{const profile = $derived(
			previews ? { [createAttachmentKey()]: preview(() => badgeUser(badge)) } : {}
		)}
		<SimpleTooltip content={badge.label} tabindex={badge.url ? undefined : -1} disabled={previews}>
			{#snippet child({ props: { type: _button, ...props } })}
				{const narrow = $derived(index > 0 && 'hidden @2xs:inline-flex')}
				<!-- `type` is meant for a <button> trigger; these elements have none. -->
				{#if badge.url}
					<a
						{...props}
						{...profile}
						href={badge.url}
						target="_blank"
						rel="noopener noreferrer"
						class={cn('inline-flex rounded-[3px]', narrow)}
					>
						{@render face(badge, {}, false)}
					</a>
				{:else}
					{@render face(badge, { ...props, ...profile }, narrow)}
				{/if}
			{/snippet}
		</SimpleTooltip>
	{/each}
</span>
