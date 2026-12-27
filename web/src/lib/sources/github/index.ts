import FolderGit2 from '@lucide/svelte/icons/folder-git-2';

import type { GitHubActivity } from '#lib/api/bindings/GitHubActivity.ts';
import { defineSource } from '../types';
import { linkTo, starsTogether } from './activity';
import ActivityItem from './ActivityItem.svelte';

export default defineSource<GitHubActivity>({
	id: 'github_activity',
	icon: FolderGit2,
	item: ActivityItem,
	rowHeight: 101,
	groups: starsTogether,
	profiles: 'github',
	linkTo
});
