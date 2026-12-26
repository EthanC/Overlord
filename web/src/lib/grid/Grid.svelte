<!--
	Desktop dashboard grid backed by gridstack. Svelte renders the items;
	gridstack owns their positions while dragging/resizing and reports final
	positions through `onlayout`. Positions that change in `widgets` otherwise
	(saved in another tab) move the items.

	The grid has `GRID_ROWS` rows and fills its parent's height exactly: row height
	follows the available height, so widgets never extend below the viewport. It
	shows as many columns as the screen has room for (`screenColumns`: 12 for each
	default widget that fits), stretched to fill the screen's width, not the window's
	(less `inset`, the width of the collapsed sidebar): a narrower window, or an
	expanded sidebar, scrolls horizontally instead of squeezing widgets, but only as
	far as the rightmost widget reaches. Empty columns beyond it are clipped, so they
	never make the page scroll. Widgets placed on a wider screen reach past this
	screen's columns: the grid then has columns up to the rightmost of them, and
	scrolls there.
-->
<script lang="ts">
	import { GridStack, type GridStackNode } from 'gridstack';
	import { untrack, type Snippet } from 'svelte';

	import type { GridLayout, LayoutItem, Widget } from '#lib/api/types.ts';
	import { widgetMinSize } from '#lib/widgets/registry.ts';
	import AddCellButton from './AddCellButton.svelte';
	import GridGuides from './GridGuides.svelte';
	import {
		type AddRequest,
		cellUnderPointer,
		isOccupied,
		overlaps,
		reachableColumns,
		spanning,
		type Cell
	} from './layout';
	import { REVEAL_DISTANCE, revealAmount } from './reveal';
	import { DEFAULT_SCREEN_COLUMNS, GRID_ROWS, currentScreenColumns } from './screen';

	interface Props {
		widgets: Widget[];
		onlayout: (items: LayoutItem[]) => void;
		item: Snippet<[Widget]>;
		/** Gap around each widget in pixels. */
		margin?: number;
		/** Locks the layout: no dragging, resizing, cell guides or "+" buttons. */
		locked?: boolean;
		/**
		 * The menu that adds a widget at the cells picked for it (an empty cell whose "+" was
		 * clicked, or a rectangle dragged out from one), opened beside them. Absent, no cells
		 * can be picked.
		 */
		addMenu?: Snippet<[AddRequest]>;
		/**
		 * Pixels of the screen's width always taken by other UI beside the grid, such as the
		 * collapsed sidebar. Pass a constant: a change resizes every widget.
		 */
		inset?: number;
	}

	let { widgets, onlayout, item, addMenu, margin = 0, locked = false, inset = 0 }: Props = $props();

	const rows = GRID_ROWS;

	/**
	 * Slack for window chrome (borders, scrollbars): a maximised window is slightly
	 * narrower than the screen, and must still fit without scrolling.
	 */
	const SCREEN_FIT_TOLERANCE = 32;
	/** How far, in pixels, a resize handle may reach beyond its widget's box. */
	const HANDLE_REACH = 8;

	/**
	 * The screen's and the window's widths; 0 until mounted. The server knows neither: the
	 * layout's CSS reads the screen's width and the columns it shows from `--screen-width` and
	 * `--screen-columns`, which `app.html` sets before the page is drawn (and this keeps
	 * current, as the window moves to another screen).
	 */
	let screenWidth = $state(0);
	let windowWidth = $state(0);
	/**
	 * Columns the screen shows, which fill `layoutWidth`: those of the screen's width, or of
	 * the window's if that is wider (as `app.html` counts them). 0 until measured.
	 */
	let shownColumns = $state(0);
	function measure() {
		screenWidth = screen.availWidth;
		windowWidth = window.innerWidth;
		const style = document.documentElement.style;
		style.setProperty('--screen-width', `${screenWidth}px`);
		shownColumns = currentScreenColumns();
		style.setProperty('--screen-columns', String(shownColumns));
	}
	$effect(measure);

	/**
	 * Width the grid is laid out for: the screen's less `inset`, or the window's if that is
	 * wider. It depends on neither the window's width below that nor on what else (such as
	 * an expanded sidebar) takes room beside the grid, so neither resizes widgets. 0 until
	 * measured.
	 */
	const layoutWidth = $derived(
		screenWidth === 0
			? 0
			: Math.max(screenWidth - SCREEN_FIT_TOLERANCE, windowWidth) - inset - 2 * margin
	);
	/**
	 * `layoutWidth` as CSS, the same on the server and in the browser, so the first paint is
	 * laid out as the page will be. Without `--screen-width`, the window's width stands in
	 * for the screen's: the same for a maximised window.
	 */
	const layoutWidthCss = $derived(
		`calc(max(var(--screen-width, 100vw) - ${SCREEN_FIT_TOLERANCE}px, 100vw) - ${inset + 2 * margin}px)`
	);
	/** Width of one column, as CSS: the same on the server and in the browser. */
	const columnWidthCss = $derived(
		`calc(${layoutWidthCss} / var(--screen-columns, ${DEFAULT_SCREEN_COLUMNS}))`
	);
	/** Columns from the left edge to the right edge of the rightmost widget. */
	const usedColumns = $derived(Math.max(0, ...widgets.map((w) => w.layout.x + w.layout.w)));
	/**
	 * Columns the grid is to have, which a widget can be moved within: those the screen
	 * shows, or up to the rightmost widget if that is further (one placed on a wider screen).
	 * So no move or resize widens the dashboard. 0 until measured.
	 */
	const wantedColumns = $derived(shownColumns === 0 ? 0 : Math.max(shownColumns, usedColumns));
	/**
	 * Columns of the grid as gridstack lays it out: `wantedColumns` as it last took them
	 * (`setColumns`). 0 until it runs.
	 */
	let columns = $state(0);
	/**
	 * `columns` as CSS (`--grid-columns`, which everything laid out in cells reads). Before
	 * gridstack runs, what it will take: the same on the server and in the browser while
	 * hydrating.
	 */
	const columnsCss = $derived(
		columns === 0
			? `max(var(--screen-columns, ${DEFAULT_SCREEN_COLUMNS}), ${usedColumns})`
			: String(columns)
	);

	/** The element that sets the scrollable extent; its parent is the visible area. */
	let extent = $state<HTMLElement>();

	/** Cells picked for a new widget, outlined while the add menu is open beside them. */
	let adding = $state.raw<{ area: GridLayout; columns: number } | null>(null);
	/** The outline around `adding`, which the menu opens beside. */
	let addingAnchor = $state<HTMLElement | null>(null);

	function addArea(area: GridLayout) {
		const viewportWidth = extent?.parentElement?.clientWidth ?? Infinity;
		adding = {
			area,
			columns: reachableColumns(viewportWidth, layoutWidth, margin, usedColumns, shownColumns)
		};
	}

	/** Ends the request `request`, unless another one replaced it meanwhile. */
	function closeAdding(request: typeof adding) {
		if (adding === request) adding = null;
	}

	/** Places an element over the cells of `area`, within the grid. */
	function cellsStyle({ x, y, w, h }: GridLayout): string {
		return (
			`left: calc(${x} * 100% / var(--grid-columns)); top: calc(${y} * 100% / var(--grid-rows)); ` +
			`width: calc(${w} * 100% / var(--grid-columns)); height: calc(${h} * 100% / var(--grid-rows));`
		);
	}

	/** A drag from an empty cell (`anchor`) to the cell under the pointer (`end`). */
	let selection = $state.raw<{ anchor: Cell; end: Cell } | null>(null);
	const selectedArea = $derived(selection && spanning(selection.anchor, selection.end));
	/** Whether the dragged area is clear of widgets, so releasing adds one there. */
	const selectionFree = $derived(
		selectedArea !== null && !widgets.some((w) => overlaps(w.layout, selectedArea))
	);

	/** The empty cell under the mouse, which shows the "+" button. */
	let hoverCell = $state.raw<Cell | null>(null);
	/** Where the "+" was last shown, so it fades out there. */
	let lastCell = $state.raw<Cell>({ x: 0, y: 0 });

	function setHoverCell(cell: Cell | null) {
		if (cell?.x === hoverCell?.x && cell?.y === hoverCell?.y) return;
		hoverCell = cell;
		if (cell) lastCell = cell;
	}

	/** Finds the empty cell under a hovering mouse; none over widgets or while dragging. */
	function trackCell(area: HTMLElement, event: PointerEvent) {
		const target = event.target as Element;
		if (
			event.pointerType === 'touch' ||
			event.buttons !== 0 ||
			target.closest('.grid-stack-item')
		) {
			setHoverCell(null);
			return;
		}
		const rect = area.getBoundingClientRect();
		const cell = cellUnderPointer(
			((event.clientX - rect.left) / rect.width) * columns,
			((event.clientY - rect.top) / rect.height) * rows,
			hoverCell
		);
		const inside = cell.x >= 0 && cell.y >= 0 && cell.x < columns && cell.y < rows;
		const free =
			inside &&
			!isOccupied(
				widgets.map((w) => w.layout),
				cell
			);
		setHoverCell(free ? cell : null);
	}

	function clearHoverCell() {
		setHoverCell(null);
	}

	/** The index of the cell at `fraction` (0..1) of a span of `count` cells, clamped. */
	function cellIndex(fraction: number, count: number): number {
		return Math.min(count - 1, Math.max(0, Math.floor(fraction * count)));
	}

	/** The grid cell under the pointer, clamped to the grid. */
	function cellAt(area: HTMLElement, event: PointerEvent): Cell {
		const rect = area.getBoundingClientRect();
		return {
			x: cellIndex((event.clientX - rect.left) / rect.width, columns),
			y: cellIndex((event.clientY - rect.top) / rect.height, rows)
		};
	}

	function cancelSelection() {
		selection = null;
	}

	/**
	 * Hover shows the "+" on empty cells; pressing on one and dragging picks a rectangle
	 * of cells for a new widget, added on release (a click picks just that cell).
	 */
	function trackCells(area: HTMLElement) {
		function move(event: PointerEvent) {
			if (!selection) {
				trackCell(area, event);
				return;
			}
			const end = cellAt(area, event);
			if (end.x !== selection.end.x || end.y !== selection.end.y) {
				selection = { ...selection, end };
			}
		}

		function down(event: PointerEvent) {
			if (event.button !== 0 || event.pointerType === 'touch' || !hoverCell) return;
			// No text selection or focus change while dragging.
			event.preventDefault();
			area.setPointerCapture(event.pointerId);
			selection = { anchor: hoverCell, end: hoverCell };
			setHoverCell(null);
		}

		function up(event: PointerEvent) {
			if (!selection) return;
			const picked = selectionFree ? selectedArea : null;
			selection = null;
			if (picked) addArea(picked);
			trackCell(area, event);
		}

		function key(event: KeyboardEvent) {
			if (event.key === 'Escape' && selection) {
				event.preventDefault();
				cancelSelection();
			}
		}

		area.addEventListener('pointermove', move);
		area.addEventListener('pointerleave', clearHoverCell);
		area.addEventListener('pointerdown', down);
		area.addEventListener('pointerup', up);
		area.addEventListener('pointercancel', cancelSelection);
		area.addEventListener('lostpointercapture', cancelSelection);
		window.addEventListener('keydown', key);
		return () => {
			area.removeEventListener('pointermove', move);
			area.removeEventListener('pointerleave', clearHoverCell);
			area.removeEventListener('pointerdown', down);
			area.removeEventListener('pointerup', up);
			area.removeEventListener('pointercancel', cancelSelection);
			area.removeEventListener('lostpointercapture', cancelSelection);
			window.removeEventListener('keydown', key);
			clearHoverCell();
			cancelSelection();
			// Locked (or no menu any more): drop the pending widget too.
			adding = null;
		};
	}

	let grid: GridStack | undefined;
	/** Items attached before the grid itself was initialised. */
	const pending = new Set<HTMLElement>();
	/** A widget is being dragged or resized: gridstack owns the positions meanwhile. */
	let moving = $state(false);

	// Positions changed outside the grid (another tab saved them) move the items. Those the
	// grid reported itself already match, so this does nothing for them. The grid's columns
	// follow: more of them before the items move, so one placed beyond them has room, and
	// fewer only after, once every item is within them.
	$effect(() => {
		const count = wantedColumns;
		const layouts = widgets.map((w) => ({ id: w.id, ...w.layout }));
		if (moving || count === 0) return;
		untrack(() => {
			setColumns(count);
			place(layouts);
			setColumns(count);
		});
	});

	/**
	 * Gives gridstack `count` columns, once that differs from its own: the window moved to a
	 * screen that shows more or fewer, or the rightmost widget beyond the screen's columns
	 * moved. Never fewer than its items reach: gridstack would move those beyond them inside,
	 * over their neighbours, and report that as the layout. Every item keeps its position
	 * (`none`). The grid's width follows (`--grid-columns`), so the columns stay as wide as
	 * they were; it is written here as well, so gridstack never lays its new columns out in
	 * the old width.
	 */
	function setColumns(count: number) {
		if (!grid) return;
		const reach = Math.max(0, ...grid.engine.nodes.map((n) => (n.x ?? 0) + (n.w ?? 1)));
		const next = Math.max(count, reach);
		const before = grid.getColumn();
		if (next === before) return;
		extent?.style.setProperty('--grid-columns', String(next));
		grid.column(next, 'none');
		// For fewer columns gridstack keeps the layout it had, to bring it back when the
		// columns return. The positions here are the dashboard's own: drop it.
		if (next < before) grid.engine.cacheLayout([], next, true);
		columns = next;
	}

	/** Moves the grid's items to `layouts`, all at once so they do not push each other aside. */
	function place(layouts: (GridLayout & { id: string })[]) {
		if (!grid) return;
		const nodes = new Map(grid.engine.nodes.map((n) => [String(n.id), n]));
		const known = layouts.filter((l) => nodes.has(l.id));
		const moved = known.some((l) => {
			const n = nodes.get(l.id);
			return n?.x !== l.x || n.y !== l.y || n.w !== l.w || n.h !== l.h;
		});
		// `load` with `false` only moves existing items; it re-places them in order, so a
		// consistent layout lands as given.
		if (moved) grid.load(known, false);
	}

	function report(nodes: GridStackNode[] | undefined) {
		const items: LayoutItem[] = [];
		for (const node of nodes ?? []) {
			if (node.id === undefined) continue;
			items.push({
				id: String(node.id),
				layout: { x: node.x ?? 0, y: node.y ?? 0, w: node.w ?? 1, h: node.h ?? 1 }
			});
		}
		if (items.length > 0) onlayout(items);
	}

	/** Row height that makes `rows` rows fill `height` pixels. */
	function rowHeight(height: number): number {
		return Math.max(1, height / rows);
	}

	function container(element: HTMLElement) {
		// gridstack sets the grid's own height, so size rows from the wrapper.
		const viewport = element.parentElement ?? element;
		// Measured here too: this may run before the effect that measures. Untracked, as
		// below: `setColumns` applies changes.
		const count = untrack(() => {
			measure();
			return wantedColumns;
		});
		const instance = GridStack.init(
			{
				column: count,
				row: rows,
				cellHeight: rowHeight(viewport.clientHeight),
				// Untracked like `staticGrid`: the effect below applies changes.
				margin: untrack(() => margin),
				// No gravity: widgets stay where they are dropped (only pushed aside on collision).
				mode: 'float',
				// Off until the first layout is on screen (see below).
				animate: false,
				handle: '.widget-drag-handle',
				resizable: { handles: 'n,ne,e,se,s,sw,w,nw' },
				// Handles stay in the DOM; `revealHandles` fades them in by pointer distance.
				alwaysShowResizeHandle: true,
				// Untracked: a lock change must not rebuild the grid (see the effect below).
				staticGrid: untrack(() => locked)
			},
			element
		);
		if (!instance) return;
		grid = instance;
		columns = count;
		for (const el of pending) instance.makeWidget(el);
		pending.clear();
		// Animate moves only from the frame after the items were first drawn in place. Turned
		// on now, every item would slide in from the left edge: reading the viewport's height
		// above styled them before gridstack positioned them, so placing them is a change of
		// `left`, which animates (and lays the page out every frame while the feeds load).
		let frame = requestAnimationFrame(() => {
			frame = requestAnimationFrame(() => instance.setAnimation(true));
		});
		instance.on('dragstart resizestart', () => (moving = true));
		instance.on('dragstop resizestop', () => (moving = false));
		instance.on('change', (_event, nodes) => report(nodes));
		instance.on('added', (_event, nodes) => report(nodes));
		const resize = new ResizeObserver(([entry]) => {
			if (entry) instance.cellHeight(rowHeight(entry.contentRect.height));
		});
		resize.observe(viewport);
		return () => {
			cancelAnimationFrame(frame);
			resize.disconnect();
			instance.offAll();
			instance.destroy(false);
			grid = undefined;
		};
	}

	/**
	 * Fades each resize handle in as a mouse or pen approaches it, through the
	 * `--resize-reveal` property (0..1) that `app.css` maps to opacity.
	 */
	function revealHandles(element: HTMLElement) {
		let frame = 0;
		let pointer: { x: number; y: number } | null = null;
		/** The value last written to each handle, so unchanged ones are not restyled. */
		const written = new WeakMap<HTMLElement, string>();

		function update() {
			frame = 0;
			// Every read happens before any write, so the frame lays out at most once. Only
			// widgets the pointer is near have their handles measured; handles reach at most a
			// few pixels beyond their widget, which `HANDLE_REACH` covers.
			const values: [HTMLElement, string][] = [];
			for (const widget of grid?.el.children ?? []) {
				const near =
					pointer !== null &&
					revealAmount(
						widget.getBoundingClientRect(),
						pointer.x,
						pointer.y,
						REVEAL_DISTANCE + HANDLE_REACH
					) > 0;
				for (const handle of widget.children) {
					if (!(handle instanceof HTMLElement)) continue;
					if (!handle.classList.contains('ui-resizable-handle')) continue;
					const reveal =
						near && pointer
							? revealAmount(handle.getBoundingClientRect(), pointer.x, pointer.y)
							: 0;
					values.push([handle, reveal.toFixed(2)]);
				}
			}
			for (const [handle, value] of values) {
				if (written.get(handle) === value) continue;
				written.set(handle, value);
				handle.style.setProperty('--resize-reveal', value);
			}
		}

		function schedule(next: typeof pointer) {
			pointer = next;
			frame ||= requestAnimationFrame(update);
		}

		function move(event: PointerEvent) {
			if (event.pointerType !== 'touch') schedule({ x: event.clientX, y: event.clientY });
		}

		function leave() {
			schedule(null);
		}

		element.addEventListener('pointermove', move);
		element.addEventListener('pointerleave', leave);
		return () => {
			element.removeEventListener('pointermove', move);
			element.removeEventListener('pointerleave', leave);
			cancelAnimationFrame(frame);
		};
	}

	$effect(() => {
		if (grid && grid.getMargin() !== margin) grid.margin(margin);
	});

	// A static grid offers no drag and resize; `app.css` hides its resize handles.
	$effect(() => {
		grid?.setStatic(locked);
	});

	function gridItem(element: HTMLElement) {
		if (grid) {
			// A widget added beyond the grid's columns (in another tab) needs them first, or
			// gridstack would move it inside.
			untrack(() => setColumns(wantedColumns));
			grid.makeWidget(element);
		} else pending.add(element);
		return () => {
			pending.delete(element);
			grid?.removeWidget(element, false, false);
		};
	}
</script>

<svelte:window onresize={measure} />

<!--
	Scrollable extent: the window, or up to the rightmost widget if that is further.
	Padded by the widget margin, so a widget is as far from the grid's edge as from
	its neighbours (each of which adds its own margin to the gap between them).
-->
<div
	bind:this={extent}
	class="h-full overflow-hidden"
	style:padding="{margin}px"
	style:--grid-columns={columnsCss}
	style:--grid-rows={rows}
	style:--grid-column-width={columnWidthCss}
	style:width="max(100%, calc(var(--grid-column-width) * {usedColumns} + {2 * margin}px))"
>
	<!--
		The grid itself: its columns, each as wide as those that fill the screen (or the
		window, if wider) less `inset`. What it holds is laid out in its cells, from
		`--grid-columns` and `--grid-rows`.
	-->
	<div
		class={['relative h-full', selection && 'cursor-crosshair select-none']}
		style:width="calc(var(--grid-column-width) * var(--grid-columns))"
		{@attach !locked && revealHandles}
		{@attach addMenu && !locked && trackCells}
	>
		{#if !locked}
			<GridGuides />
		{/if}
		<!--
			gridstack's custom properties lay the items out before it runs (on the server, too:
			see `app.css`); it sets the same ones (the column width as a share of its own
			columns, the rest in pixels) once it does.
		-->
		<div
			class="grid-stack h-full"
			style:--gs-column-width="calc(100% / var(--grid-columns))"
			style:--gs-cell-height="calc(100% / {rows})"
			style:--gs-item-margin-top="{margin}px"
			style:--gs-item-margin-right="{margin}px"
			style:--gs-item-margin-bottom="{margin}px"
			style:--gs-item-margin-left="{margin}px"
			{@attach container}
		>
			{#each widgets as widget (widget.id)}
				{const minSize = $derived(widgetMinSize(widget.kind))}
				<div
					class="grid-stack-item"
					gs-id={widget.id}
					gs-x={widget.layout.x}
					gs-y={widget.layout.y}
					gs-w={widget.layout.w}
					gs-h={widget.layout.h}
					gs-min-w={minSize.w}
					gs-min-h={minSize.h}
					gs-max-h={rows}
					style:--gs-x={widget.layout.x}
					style:--gs-y={widget.layout.y}
					style:--gs-w={widget.layout.w}
					style:--gs-h={widget.layout.h}
					{@attach gridItem}
				>
					<div class="grid-stack-item-content">
						{@render item(widget)}
					</div>
				</div>
			{/each}
		</div>
		<!-- After the grid, which would otherwise take its clicks; it only ever covers an empty cell. -->
		{#if addMenu && !locked}
			<AddCellButton
				cell={lastCell}
				visible={hoverCell !== null}
				onadd={(cell) => addArea({ ...cell, w: 1, h: 1 })}
			/>
		{/if}
		{#if adding && addMenu && !locked}
			{const request = $derived(adding)}
			<!-- The cells the add menu is open for. -->
			<div
				bind:this={addingAnchor}
				class="pointer-events-none absolute rounded-(--widget-radius) border-2 border-dashed border-primary/60 bg-primary/10"
				style={cellsStyle(request.area)}
				aria-hidden="true"
			></div>
			{#if addingAnchor}
				{#key request}
					{@render addMenu({
						...request,
						anchor: addingAnchor,
						close: () => closeAdding(request)
					})}
				{/key}
			{/if}
		{/if}
		{#if selectedArea}
			<!-- The cells being dragged out; red where they would cover a widget. -->
			<div
				class={[
					'pointer-events-none absolute flex items-center justify-center rounded-(--widget-radius) border-2 border-dashed text-xs font-medium tabular-nums',
					selectionFree
						? 'border-primary/60 bg-primary/10 text-foreground'
						: 'border-destructive/60 bg-destructive/10 text-destructive'
				]}
				style={cellsStyle(selectedArea)}
				aria-hidden="true"
			>
				{selectedArea.w} × {selectedArea.h}
			</div>
		{/if}
	</div>
</div>
