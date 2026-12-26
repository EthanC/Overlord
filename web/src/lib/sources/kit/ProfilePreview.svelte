<!-- The card that previews a person's profile while their name in a post is rested on: see
     `HoverPreviewCard`. What it shows is a `FeedProfile`, asked of the server as it opens
     (`answers.svelte.ts`): the banner, avatar, name, badges, handle, bio, location, the month
     the account was made, and how many it follows and is followed by.

     What the post says of the person shows at once, and still skeletons hold the rest. A lookup
     that fails leaves that much, with one line saying why. The banner's place is always held at
     3:1, a plain band for an account without one. A click on the banner or the avatar opens
     it in the media viewer, which closes the card. The two counts link to the pages that list
     whom they count, where the profile names them. -->
<script lang="ts">
	import CalendarDays from '@lucide/svelte/icons/calendar-days';
	import MapPin from '@lucide/svelte/icons/map-pin';

	import { Skeleton } from '#lib/components/ui/skeleton/index.ts';
	import EmojiText from '#lib/emoji/EmojiText.svelte';
	import { formatCount, formatMonth } from '#lib/time.svelte.ts';
	import { troubleLine } from './answers.svelte.ts';
	import { hoverPreview } from './hover-preview.svelte.ts';
	import HoverPreviewCard from './HoverPreviewCard.svelte';
	import { isNamed } from './profile';
	import ProfileLink from './ProfileLink.svelte';
	import RichSpans from './RichSpans.svelte';
	import RichText from './RichText.svelte';
	import UserBadges from './UserBadges.svelte';
	import ViewableAvatar from './ViewableAvatar.svelte';
	import { mediaViewer } from './viewer.svelte.ts';

	const uid = $props.id();
	/** What of the card describes the name: all of it but the name and the handle. */
	const detailsId = `${uid}-details`;

	const shown = $derived(hoverPreview.shown?.kind === 'profile' ? hoverPreview.shown : undefined);
	const known = $derived(shown?.known);
	const profile = $derived(known?.value);
	const pending = $derived(!!known?.pending);
	/** Who it is: as the profile says, else as the post does. */
	const user = $derived(profile?.user ?? shown?.person);
	/** Whether more than the handle is known (a mention tells no more). */
	const named = $derived(!!profile || (!!user && isNamed(user)));

	/** The banner that failed to load, if any: the plain band stands in. */
	let failedBanner = $state<string>();
</script>

{#snippet counted(value: number, label: string, href: string | undefined)}
	<span>
		{#if href}
			<a
				{href}
				target="_blank"
				rel="noopener noreferrer"
				aria-label="{formatCount(value)} {label}"
				class="rounded-sm text-foreground type-figure hover:underline"
			>
				{formatCount(value)}
			</a>
		{:else}
			<span class="text-foreground type-figure">{formatCount(value)}</span>
		{/if}
		{label}
	</span>
{/snippet}

{#if shown && user}
	<HoverPreviewCard describedBy={detailsId} class="w-80 overflow-hidden">
		<div class="aspect-3/1 bg-muted">
			{#if profile?.banner && profile.banner !== failedBanner}
				{const banner = $derived(profile.banner)}
				<button
					type="button"
					aria-label="View {user.name}'s banner"
					class="block size-full cursor-zoom-in"
					onclick={() =>
						mediaViewer.show([{ type: 'image', url: banner, alt: `${user.name}'s banner` }])
					}
				>
					<!-- Decorative: the button is named. -->
					<img
						src={banner}
						alt=""
						decoding="async"
						referrerpolicy="no-referrer"
						draggable="false"
						class="size-full object-cover"
						onerror={() => (failedBanner = banner)}
					/>
				</button>
			{/if}
		</div>
		<div class="flex flex-col gap-2 px-4 pb-4">
			<div>
				<!-- Over the banner's lower edge, set off from it by the card's own colour. -->
				<div class="relative -mt-7 mb-1.5 flex size-14 rounded-full ring-4 ring-popover">
					{#if pending && !user.avatar}
						<Skeleton class="size-full animate-none rounded-full" />
					{:else}
						<ViewableAvatar name={user.name} src={user.avatar} hue={user.hue} size={56} />
					{/if}
				</div>
				{#if named}
					<ProfileLink href={user.url} class="flex w-fit max-w-full items-center gap-1.5">
						<span class="min-w-8 truncate font-semibold hover:underline">
							<EmojiText text={user.name} />
						</span>
						{#if user.badges}
							<UserBadges badges={user.badges} class="-ml-0.5" />
						{/if}
					</ProfileLink>
				{:else if pending}
					<span class="flex h-5 items-center"><Skeleton class="h-3 w-32 animate-none" /></span>
				{/if}
				{#if user.handle}
					<ProfileLink
						href={user.url}
						class="block w-fit max-w-full truncate text-xs text-muted-foreground hover:underline"
					>
						@{user.handle}
					</ProfileLink>
				{/if}
			</div>
			<div id={detailsId} class="flex flex-col gap-2 text-muted-foreground">
				{#if pending}
					<div aria-hidden="true">
						<span class="flex h-5 items-center">
							<Skeleton class="h-2.5 w-full animate-none" />
						</span>
						<span class="flex h-5 items-center">
							<Skeleton class="h-2.5 w-3/5 animate-none" />
						</span>
					</div>
					<span class="flex h-4 items-center" aria-hidden="true">
						<Skeleton class="h-2.5 w-44 animate-none" />
					</span>
					<span class="flex h-4 items-center" aria-hidden="true">
						<Skeleton class="h-2.5 w-36 animate-none" />
					</span>
				{:else if profile}
					{#if profile.bio.length > 0}
						<RichText
							blocks={profile.bio}
							class="line-clamp-6 text-sm break-words text-popover-foreground"
						/>
					{/if}
					{#if profile.location || profile.joinedAt}
						<div class="flex flex-wrap items-center gap-x-3 gap-y-1 text-xs">
							{#if profile.location}
								<span class="flex min-w-0 items-center gap-1">
									<MapPin class="size-3 shrink-0" aria-hidden="true" />
									<span class="truncate"><RichSpans spans={profile.location} /></span>
								</span>
							{/if}
							{#if profile.joinedAt}
								<span class="flex items-center gap-1 type-figure">
									<CalendarDays class="size-3 shrink-0" aria-hidden="true" />
									Joined {formatMonth(profile.joinedAt)}
								</span>
							{/if}
						</div>
					{/if}
					{#if profile.following !== undefined || profile.followers !== undefined}
						<div class="flex flex-wrap gap-x-3 text-xs">
							{#if profile.following !== undefined}
								{@render counted(profile.following, 'Following', profile.followingUrl)}
							{/if}
							{#if profile.followers !== undefined}
								{@render counted(
									profile.followers,
									profile.followers === 1 ? 'Follower' : 'Followers',
									profile.followersUrl
								)}
							{/if}
						</div>
					{/if}
				{:else if known?.trouble}
					<p class="type-report">
						{troubleLine(known.trouble, {
							unavailable: 'Profile unavailable.',
							failed: 'The profile could not be loaded.'
						})}
					</p>
				{/if}
			</div>
		</div>
	</HoverPreviewCard>
{/if}
