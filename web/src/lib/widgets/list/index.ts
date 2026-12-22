import List from '@lucide/svelte/icons/list';

import { defineWidget } from '../types';
import { DEFAULT_SETTINGS, type ListSettings } from './list';
import ListSettingsEditor from './ListSettings.svelte';
import ListWidget from './ListWidget.svelte';

export default defineWidget<ListSettings>({
	kind: 'list',
	name: 'List',
	description: 'A list a data source keeps up to date, such as trends.',
	icon: List,
	// One slot wide (`CELLS_PER_SLOT`), half the window high.
	defaultSize: { w: 12, h: 12 },
	// Half a slot, about 240 px, as the feed's: lists at their narrowest fill every screen
	// too. A row's actions go below its text there.
	minSize: { w: 6, h: 4 },
	usesFeed: true,
	// List sources (`SourceMeta.output` is `list`): the demo's trends, for now.
	sourceOutput: 'list',
	defaultSource: 'demo_list',
	defaultSettings: DEFAULT_SETTINGS,
	component: ListWidget,
	settingsComponent: ListSettingsEditor
});
