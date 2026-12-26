<!-- The card that previews a person's profile while their name in a post is rested on: a shadcn
     HoverCard beside the name. When it opens and closes is `profilePreview`'s to say
     (`profile-preview.svelte.ts`); what it shows is a `FeedProfile`, asked of the server as it
     opens (`profiles.svelte.ts`): the banner, avatar, name, badges, handle, bio, location, the
     month the account was made, and how many it follows and is followed by.

     What the post says of the person shows at once, and still skeletons hold the rest. A lookup
     that fails leaves that much, with one line saying why. The banner's place is always held at
     3:1, a plain band for an account without one. The pointer may go into the card and use its
     links; none of the card is needed, since the name's own link leads to all of it, so for the
     keyboard and screen readers it describes the name and takes no focus. -->
<script lang="ts">
	import CalendarDays from '@lucide/svelte/icons/calendar-days';
	import MapPin from '@lucide/svelte/icons/map-pin';

	import * as HoverCard from '#lib/components/ui/hover-card/index.ts';
	import { Skeleton } from '#lib/components/ui/skeleton/index.ts';
	import EmojiText from '#lib/emoji/EmojiText.svelte';
	import { formatCount, formatMonth, formatZonedTime } from '#lib/time.svelte.ts';
	import Avatar from './Avatar.svelte';
	import { isNamed } from './profile';
	import { profilePreview } from './profile-preview.svelte.ts';
	import type { ProfileTrouble } from './profiles.svelte.ts';
	import ProfileLink from './ProfileLink.svelte';
	import RichText from './RichText.svelte';
	import UserBadges from './UserBadges.svelte';

	const uid = $props.id();
	/** What of the card describes the name: all of it but the name and the handle. */
	const detailsId = `${uid}-details`;

	const shown = $derived(profilePreview.shown);
	const known = $derived(shown?.known);
	const profile = $derived(known?.profile);
	const pending = $derived(!!known?.pending);
	/** Who it is: as the profile says, else as the post does. */
	const user = $derived(profile?.user ?? shown?.person);
	/** Whether more than the handle is known (a mention tells no more). */
	const named = $derived(!!profile || (!!user && isNamed(user)));

	/** The banner that failed to load, if any: the plain band stands in. */
	let failedBanner = $state<string>();

	function said(trouble: ProfileTrouble): string {
		if (trouble.kind === 'unavailable') return 'Profile unavailable.';
		if (trouble.kind === 'failed') return 'The profile could not be loaded.';
		return `Encountered a rate-limit. Expected to reset at ${formatZonedTime(trouble.until)}.`;
	}

	// While the card is open: it describes the name, and closes once the name is out of sight
	// (scrolled out of its widget, which clips it).
	$effect(() => {
		if (!shown || !profilePreview.open) return;
		const { anchor } = shown;
		anchor.setAttribute('aria-describedby', detailsId);
		const sight = new IntersectionObserver((entries) => {
			if (!entries.at(-1)?.isIntersecting) profilePreview.close();
		});
		sight.observe(anchor);
		return () => {
			anchor.removeAttribute('aria-describedby');
			sight.disconnect();
		};
	});
</script>

{#snippet counted(value: number, label: string)}
	<span>
		<span class="text-foreground type-figure">{formatCount(value)}</span>
		{label}
	</span>
{/snippet}

{#if shown && user}
	{#key shown}
		<!-- The delays are `profilePreview`'s, and so are the pointer's comings and goings: Bits'
		     own trigger would open the card for a name that slides in under a still pointer, and
		     call a link to a profile a button. -->
		<HoverCard.Root
			bind:open={
				() => profilePreview.open,
				(open) => {
					if (!open) profilePreview.close();
				}
			}
			onOpenChangeComplete={(open) => {
				if (!open) profilePreview.closed();
			}}
			closeDelay={0}
		>
			<HoverCard.Content
				role="tooltip"
				customAnchor={shown.anchor}
				align="start"
				collisionPadding={8}
				class="@container w-80 max-w-[calc(100vw-1rem)] overflow-hidden p-0"
				onpointerenter={() => profilePreview.hold()}
				onpointerleave={() => profilePreview.release()}
				onEscapeKeydown={() => profilePreview.dismiss()}
			>
				<div class="aspect-3/1 bg-muted">
					{#if profile?.banner && profile.banner !== failedBanner}
						{@const banner = profile.banner}
						<!-- Decorative: it says nothing the card does not. -->
						<img
							src={banner}
							alt=""
							decoding="async"
							referrerpolicy="no-referrer"
							draggable="false"
							class="size-full object-cover"
							onerror={() => (failedBanner = banner)}
						/>
					{/if}
				</div>
				<div class="flex flex-col gap-2 px-4 pb-4">
					<div>
						<!-- Over the banner's lower edge, set off from it by the card's own colour. -->
						<div class="relative -mt-7 mb-1.5 flex size-14 rounded-full ring-4 ring-popover">
							{#if pending && !user.avatar}
								<Skeleton class="size-full animate-none rounded-full" />
							{:else}
								<Avatar name={user.name} src={user.avatar} hue={user.hue} size={56} />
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
											<span class="truncate"><EmojiText text={profile.location} /></span>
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
										{@render counted(profile.following, 'Following')}
									{/if}
									{#if profile.followers !== undefined}
										{@render counted(
											profile.followers,
											profile.followers === 1 ? 'Follower' : 'Followers'
										)}
									{/if}
								</div>
							{/if}
						{:else if known?.trouble}
							<p class="type-report">{said(known.trouble)}</p>
						{/if}
					</div>
				</div>
			</HoverCard.Content>
		</HoverCard.Root>
	{/key}
{/if}
