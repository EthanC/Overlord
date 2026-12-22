import TrendingUp from '@lucide/svelte/icons/trending-up';

import { defineSource } from '../types';

// A list source: the List widget renders its items, so it needs no item renderer.
export default defineSource({ id: 'x_trends', icon: TrendingUp });
