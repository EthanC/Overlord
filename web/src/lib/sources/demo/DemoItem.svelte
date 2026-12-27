<!--
	Renders a `DemoPost` (payload type generated from server/src/sources/demo.rs): a post
	(`kit/Post.svelte`) with its three counts (some posts' likes play an animation), and its stock card unless the widget's
	`stock_cards` option is off. A post of a thread its feed shows as one post is laid out by
	its place in it (`thread`).
-->
<script lang="ts">
	import Heart from '@lucide/svelte/icons/heart';
	import MessageCircle from '@lucide/svelte/icons/message-circle';
	import Repeat2 from '@lucide/svelte/icons/repeat-2';

	import type { DemoPost } from '#lib/api/bindings/DemoPost.ts';
	import { feedAnimation } from '../kit/metric-animation';
	import Post from '../kit/Post.svelte';
	import type { PostMetric } from '../kit/post';
	import type { SourceItemProps } from '../types';

	let { item, payload, options, thread }: SourceItemProps<DemoPost> = $props();

	const metrics = $derived<PostMetric[]>([
		{ icon: MessageCircle, value: payload.metrics.replies, label: 'replies', singular: 'reply' },
		{ icon: Repeat2, value: payload.metrics.reposts, label: 'reposts', singular: 'repost' },
		{
			icon: Heart,
			value: payload.metrics.likes,
			label: 'likes',
			singular: 'like',
			animation: feedAnimation(payload.like_animation)
		}
	]);
</script>

<Post {item} post={payload} {metrics} stocks={options.stock_cards} {thread} />
