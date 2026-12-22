import Sparkles from '@lucide/svelte/icons/sparkles';

import { defineSource } from '../types';

// A list source: the List widget renders its items, so it needs no item renderer.
export default defineSource({ id: 'demo_list', icon: Sparkles });
