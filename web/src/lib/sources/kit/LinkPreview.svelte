<!-- A preview of a page an item links to (a `FeedLinkPreview`, read with `feedLinkPreview` in
     `link-preview.ts`): a shadcn Item that is a link to the page (new tab), with the page's
     picture in its header and the site, the title and the description in its content. The
     picture's box takes its size from the payload, not the loaded picture, so rows keep their
     height. An animated picture plays only if the dashboard autoplays animations (never under
     reduced motion). -->
<script lang="ts">
	import ImageOff from '@lucide/svelte/icons/image-off';
	import { prefersReducedMotion } from 'svelte/motion';

	import * as Item from '#lib/components/ui/item/index.ts';
	import { getDashboard, hasDashboard } from '#lib/dashboard/store.svelte.ts';
	import EmojiText from '#lib/emoji/EmojiText.svelte';
	import { cn } from '#lib/utils.ts';
	import AnimatedImage from './AnimatedImage.svelte';
	import type { ShownLinkPreview } from './link-preview';

	interface Props {
		preview: ShownLinkPreview;
		class?: string;
	}

	let { preview, class: className }: Props = $props();

	/** The dashboard the preview is on, if any: it decides whether an animation plays. */
	const dashboard = hasDashboard() ? getDashboard() : null;
	const playing = $derived(!!dashboard?.autoplayAnimations && !prefersReducedMotion.current);
	/** The picture URL that failed to load, if any. */
	let failedUrl = $state<string>();
	const image = $derived(preview.image);
	const broken = $derived(!!image && failedUrl === image.url);
</script>

<!-- An <a>, so a click on it opens the page rather than the post around it (`postLink` leaves
     links alone), and the keyboard reaches it. -->
<Item.Root variant="outline" size="sm" class={cn('rounded-lg', className)}>
	{#snippet child({ props })}
		<a {...props} href={preview.url} target="_blank" rel="noopener noreferrer">
			{#if image}
				<Item.Header>
					<div
						class="relative max-h-64 w-full overflow-hidden rounded-sm bg-muted"
						style:aspect-ratio={image.aspect}
					>
						{#if broken}
							<ImageOff
								class="absolute inset-0 m-auto size-5 text-muted-foreground"
								aria-hidden="true"
							/>
						{:else}
							<!-- Decorative: the link is named by the site, the title and the description. -->
							<AnimatedImage
								src={image.url}
								playing={!image.animated || playing}
								stillSide={768}
								alt=""
								loading="lazy"
								decoding="async"
								referrerpolicy="no-referrer"
								draggable="false"
								class="size-full object-cover"
								onerror={() => (failedUrl = image.url)}
							/>
						{/if}
					</div>
				</Item.Header>
			{/if}
			<Item.Content class="min-w-0 gap-0.5">
				<span class="truncate text-xs text-muted-foreground">
					<EmojiText text={preview.site} />
				</span>
				{#if preview.title}
					<!-- `underline-offset-auto`: any lower, the clamp clips the underline of the last line. -->
					<Item.Title
						class="line-clamp-2 w-auto break-words underline-offset-auto group-hover/item:underline"
					>
						<EmojiText text={preview.title} />
					</Item.Title>
				{/if}
				{#if preview.description}
					<Item.Description class="break-words">
						<EmojiText text={preview.description} />
					</Item.Description>
				{/if}
			</Item.Content>
		</a>
	{/snippet}
</Item.Root>
