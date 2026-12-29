# Overlord — Design system

**Version:** 0.37 (draft) · **Date:** 2026-12-28 · **Owner:** ethanc, the maker
**Inputs used:** `brand/style-guide.md` (0.34), `brand/identity/logo/`, `AGENTS.md`, and
`web/src` as it was on `main` at `73d209d`.
**Status:** a draft for the maker's review. The six steps of its [rollout](#6-rollout): colour,
type, the frame, the chime, the tally and the marks, are applied to the app (2026-12-14). It adds no
rule of look or wording: those are the style guide's. Where it had to complete a table the
guide left open, the cell is marked † and listed under [Decisions needed](#decisions-needed).

**Format.** This file is the reference. [`design-system/index.html`](design-system/index.html),
rendered as [`design-system/design-system.png`](design-system/design-system.png), draws the
three themes from the token blocks in [section 1](#1-foundations), so the proposed roles can be
looked at and not only read.

## What this is

Three documents, one job each:

| Document | Answers |
|---|---|
| `brand/style-guide.md` | What Overlord looks and sounds like: the rules and the values |
| `AGENTS.md` | How the app is built and extended |
| This file | How the first becomes the second: which token holds each value, which component carries each device, what exists today, what is missing, and in what order it lands |

The system is not new. The app already has one: shadcn-svelte's primitives on Tailwind's
scales, themed by CSS variables in `web/src/app.css`. The identity changes its values, adds
three roles and four type styles, and adds three things to the widget frame. It replaces no
component and moves nothing in the shell.

The marks are the style guide's: **decided** (the maker's choice), *proposed* (drafted, not
confirmed), **in the app** (true of the code today). † marks a value derived in this file.

## The system on one page

| Layer | What it is here | Today | After the identity |
|---|---|---|---|
| Tokens | CSS variables in `app.css`, exposed to Tailwind by `@theme` | 13 neutrals, set once; 31 roles a theme (3 new: `dim-foreground`, `tick`, `signal`); 11 references; 2 font stacks; 4 type styles (`type-*`); 3 durations, for the new devices; Tailwind's own space, radius, shadow and type scales | The same |
| Elements | `components/ui/`: 27 shadcn-svelte primitives, owned code | In place, 16 local changes (5 of them step 1's: fills moved off `--input`) | The same. They change by token |
| Wrappers | `components/`: 10 Overlord components over the primitives | In place | The same |
| Components | `widgets/` (the frame, `Report` and the two widget types), `sources/kit/` (27 components of a post) | In place. The frame has its ticks, live light (`LiveLight`) and tally; the kit's figures are mono | The same |
| Patterns | The widget and its states, settings in place, confirming in place, forms from a schema, menus, toasts, the media viewer, the phone's deck | In place. Empty and failing states go through `Report` | The same |
| Templates | One page: the dashboard | In place | Unchanged |
| Governance | `AGENTS.md`, Conventions and Definition of done | In place for code | [Section 7](#7-governance) adds the rules for look |

## What the audit found

Counts are by search of `web/src` and are close, not exact (a class list split over lines is
counted once or not at all). Contrast figures are WCAG 2.1 ratios, computed.

1. **The foundation is sound.** Colour goes through roles almost everywhere: seven colour
   literals outside `app.css`, of which four are legitimate (three masks in `GridGuides`, an
   avatar's hue in `kit/Avatar`). Type uses two sizes for 120 of 137 uses. Space is Tailwind's
   scale throughout. No component defines its own palette.
2. **Three things failed, whatever the identity said. Step 1 fixed them** (2026-12-14).
   - Timestamps (`kit/Timestamp`, `muted-foreground` at 70%) were under AA at 12 px in every
     theme: 4.27 on Obsidian, 4.02 on the dark theme, 2.71 on the light one. They are
     `dim-foreground` now: 6.27, 5.51, 4.72.
   - A control's boundary (`--input`) was 1.54, 1.57 and 1.26 against its surface, under the
     3:1 asked of a control. It is 4.45, 3.91 and 3.35 now.
   - The browser's `theme-color` for the system theme (`dashboard/theme.ts`: `#0b0e14`,
     `#f5f6f8`) matched neither background. It is the wall's now: `#090a0c`, `#f9fafb`.
3. **One class name is a trap.** The guide names its type styles `text-title`, `text-figure`
   and so on. As utility classes they would be dropped: `cn('text-title text-foreground')`
   returns `text-foreground` (run in the dev container), because the merger reads an unknown
   `text-*` as a colour. The styles are therefore classes named `type-*`
   ([Type](#type)).
4. **The app's motion differed from the motion rules.** Nine of shadcn's overlays zoom or
   slide as they open (menus, the popover, the select, the tooltip, the dialog, the phone's
   sidebar sheet) and the sheet eases in and out, where the motion rules said the chrome
   "never slides in from an edge and never scales" and that nothing eases in. Timings of 100,
   120 and 200 ms sat beside the tokens, and Tailwind's `ease-out` beside the guide's curve.
   **Decided** (2026-12-14): "All existing motion should be kept". The app stands, and the
   tokens and rules are for motion added from now on (`style-guide.md`, "Existing motion").
5. **Two patterns were written twice.** The failing-feed banner was the same class list in
   `FeedWidget` and `ListWidget`, and each laid out its own empty and error states. Step 2
   made them one component, `Report`.
6. **The identity's distance from the app** is as the style guide's table says: its colours
   type, ticks, live light, chime, tally and marks are applied (steps 1 to 6). [Section 5](#5-drift-and-gaps) lists every place
   by file.

---

## 1. Foundations

### Architecture

Two tiers. There is no third: one app, one maker, and a component that needs a value of its own
writes it inline.

| Tier | Holds | Named | Lives in | Used by |
|---|---|---|---|---|
| Base | Raw values with no meaning: the neutral scale | By value: `--n-300` | `:root`, once | Roles only. Never a component |
| Role | What a value is for | By purpose, shadcn's names: `--border`, `--muted-foreground` | One block a theme | Components, through Tailwind (`border-border`, `text-muted-foreground`) |

- **A theme is a mapping from roles to base values.** Adding a theme is one block of roles
  (`AGENTS.md`, "Themes").
- **Only the neutrals get base variables.** Gold and amber are each used in one role (`--tick`,
  `--signal`), so their values are written there. The gold ramp and `gold-polished` stay in the logo files: the app draws no gradient.
- **Names are shadcn's, hyphenated, lowercase.** A new role follows the same form
  (`--dim-foreground`) and is exposed as `--color-<role>` in `@theme inline`.
- **Not created until something uses them:** `--signal-foreground` (no text is set on amber),
  `--motion-base` (it is `ARRIVAL_MS.default` in `dashboard/arrival.ts`, and each dashboard
  overrides it), `--motion-fast` and a variable for the guide's easing curve (existing motion
  keeps its own values, nothing new travels, and the one new 150 ms, a like animation's fade,
  is timed in script: `FADE_MS` in `kit/MetricAnimation`).

### Colour

**Base.** Thirteen neutrals, from the style guide, as hex (its OKLCH column is rounded).

```css
:root {
	--n-0: #000000;  --n-50: #090a0c;  --n-100: #121416;  --n-200: #1c1e22;  --n-300: #282c30;
	--n-400: #3c4046;  --n-500: #585e66;  --n-600: #6e747c;  --n-700: #878d94;
	--n-800: #a0a5ac;  --n-900: #dbdee2;  --n-950: #eef0f3;  --n-1000: #ffffff;
}
```

**Roles.** In `app.css` since step 1 (2026-12-14). The Obsidian column is the style guide's
(amber, gold and red **decided**). In the other two, the guide gives the surfaces and, for
light, the text, hairline, tick and amber; the rest are derived here (†): dark is Obsidian one
step up, and every text and boundary was moved until it passed on each surface it sits on.
The † values were accepted with the plan for applying them.

| Role | Use | Obsidian | System, dark | System, light |
|---|---|---|---|---|
| `--background` | The wall | `n-0` | `n-50` | `#f9fafb` |
| `--card`, `--sidebar` | Widgets, sidebar | `n-0` | `n-100` | `n-1000` † |
| `--popover` | Menus, dialogs | `n-100` | `n-200` | `n-1000` † |
| `--foreground` | Post text, names, titles | `n-950` | `n-950` | `n-100` |
| `--muted-foreground` | Handles, descriptions, icons at rest | `n-800` | `n-800` | `n-500` |
| `--dim-foreground` *(new)* | Timestamps, counts, a report's label | `n-700` | `n-700` | `n-600` † |
| `--muted`, `--secondary` | Fills: inline code, bars | `n-200` | `n-300` † | `n-950` † |
| `--accent` | Hover | `n-300` | `n-400` † | `n-950` † |
| `--border` | Hairlines | `n-300` | `n-400` † | `n-900` |
| `--input` | Control boundaries. Not a fill | `n-600` | `n-600` † | `n-700` † |
| `--ring` | Focus ring; the idle live light's ring | `n-600` | `n-700` † | `n-600` † |
| `--primary` / `-foreground` | The one filled button | `n-900` / `n-100` | `n-900` / `n-100` | `n-100` / `n-950` † |
| `--tick` *(new)* | Corner ticks | `#d6ab32` (`gold-400`) | `#d6ab32` | `#b58b22` (`gold-500`) |
| `--signal` *(new)* | A stalled feed's live light, the tally | `#ffb000` | `#ffb000` | `#9b6500` |
| `--destructive`, `--success`, `--warning`, `--info`, `--syntax-*` | shadcn's and the code colours | as now | as now | as now |

Declared once, as references, in place of 11 variables a theme:

```css
:root {
	--card-foreground: var(--foreground);
	--popover-foreground: var(--foreground);
	--secondary-foreground: var(--foreground);
	--accent-foreground: var(--foreground);
	--sidebar-foreground: var(--foreground);
	--sidebar-primary: var(--primary);                    /* replaces shadcn's blue */
	--sidebar-primary-foreground: var(--primary-foreground);
	--sidebar-accent: var(--accent);
	--sidebar-accent-foreground: var(--foreground);
	--sidebar-border: var(--border);
	--sidebar-ring: var(--ring);
}
```

In `app.css` since step 1. Before it, in every theme of the table these already equalled the
role they point at, except `--sidebar-accent`, which was `--muted`'s value on Obsidian, and
`--sidebar-primary`, which was shadcn's blue in the two dark themes.

**Contrast, by surface.** Text needs 4.5, a boundary or a graphic 3.

| Pairing | Obsidian (wall / menu) | Dark (wall / widget / menu) | Light (widget / wall) |
|---|---|---|---|
| `foreground` | 18.39 / 16.17 | 17.35 / 16.17 / 14.62 | 18.46 / 17.67 |
| `muted-foreground` | 8.47 / 7.45 | 7.99 / 7.45 / 6.73 | 6.55 / 6.26 |
| `dim-foreground` | 6.27 / 5.51 | 5.91 / 5.51 / 4.98 | 4.72 / **4.51** |
| `input` | 4.45 / 3.91 | 4.20 / 3.91 / 3.54 | 3.35 / 3.21 |
| `ring` | 4.45 / 3.91 | 5.91 / 5.51 / 4.98 | 4.72 / 4.51 |
| `tick` | 9.73 / 8.56 | 9.18 / 8.56 / 7.73 | 3.14 / **3.01** |
| `signal` | 11.46 / 10.08 | 10.81 / 10.08 / 9.11 | 4.94 / 4.72 |
| `success` (the live light) | 9.47 / 8.33 | 8.93 / 8.33 / 7.53 | 3.30 / 3.15 |
| `destructive` | 7.27 / 6.39 | 6.86 / 6.39 / 5.78 | 4.77 / 4.56 |
| `border` | 1.49 / 1.31 | 1.90 / 1.77 / 1.60 | 1.35 / 1.29 |
| `primary` on its foreground | 13.68 | 13.68 | 16.17 |

Figures close to the line or under it:

- **Obsidian's `--input` was `n-500`** in the guide's first draft: 3.21 on the wall, where
  the settings panels are, and 2.82 on `--popover`, where the icon picker's search box and
  the date picker are. It is `n-600`, which passes on both and equals `--ring`.
- **Light's `dim-foreground` is 4.51 on the wall,** and `tick` 3.01. Both pass by a hair.
  Timestamps sit on widgets (4.72), so only the tick is exposed.
- **Highlighted code sits on `--muted`,** whose value changed under the `syntax-*` colours in
  step 1. Two of them fell to the line: the dark theme's `syntax-comment` (4.35 on `n-300`)
  and the light theme's `syntax-number` (4.50 on `n-950`). They are `oklch(0.67 0 0)` (4.70)
  and `oklch(0.53 0.15 50)` (4.89) now. The other eighteen pairs of those two themes are 4.83
  or more, and Obsidian's ten are 5.16 or more.
- **A figure on a wash, in the light theme.** `dim-foreground` is 4.48 on a feed row while it
  is hovered (`accent` at 40% on white), and 4.36 on a poll's row (`muted` at 60%). The first
  is left: it lasts as long as the pointer is there. The second is why a poll's figures take
  `muted-foreground` ([The post kit](#the-post-kit)). On the two dark themes both are 4.56 or
  more.
- **Text on a search's mark.** What an X Search widget marks in a post (`kit/Mark`, a
  `<mark>`: in its text, and in its author's name and handle) sits on `info` at 40%. It was grey at first (`primary` at 20%, 1.5 to 1.65 against
  the widget), which the maker found "not visible enough" and asked to be another colour
  (2026-12-19); blue is the build's choice, being the one hue of the theme that means nothing
  on the frame ([Decisions needed](#decisions-needed)). Marked text is `foreground` wherever
  it stands: 9.98 on a widget at rest, 9.49 on a hovered row and 9.30 on a hovered quoted post
  (light); 7.74, 6.48 and 5.92 (dark); 9.17, 7.73 and 7.02 (Obsidian). `muted-foreground` (a
  block quote's text, a handle) would be 3.58, 3.55 and 4.19 on it. The fill is 1.83, 2.10 and 2.02
  against the widget under it: it is no boundary, and the `<mark>` element says what it is.
- **A link in a post's text or a list row's description** (`kit/RichSpans`, since 0.17) is `info`: 5.26 on
  a widget at rest, 4.99 on a hovered row, 4.83 on a hovered quoted post and 4.60 as inline
  code on `muted` (light); 7.00, 5.79, 5.02 and 5.33 (dark); 7.96, 7.14, 6.47 and 6.33
  (Obsidian). Against the `foreground` text around it, it is 3.51, 2.31 and 2.31, and against
  a block quote's or a list row's `muted-foreground` 1.25 or less, so there hue does most of the work: the
  weight (500) and the underline while pointed at are the second signs. A link a search marked
  is `foreground` on the mark's fill, like any marked text.
- **A stock card's chart** (`kit/StockChart`, since 0.13). The line is a graphic and needs 3.
  `success` (a day up) is 3.30 on a widget at rest and 3.13 on a hovered row (light); 8.31
  and 6.87 (dark); 9.45 and 8.47 (Obsidian). `destructive` (a day down) is 4.76 and 4.52;
  6.38 and 5.28; 7.26 and 6.51. `muted-foreground` (a flat day) is 6.16 or more everywhere.
  On `muted`, the fill an Item that is a link takes when hovered, the light theme's `success`
  would be 2.89, so the card takes no fill of its own. The
  change's text is not `success`: at 3.30 it fails as text on the light theme. It is
  `muted-foreground` (6.55 at rest, 6.21 on a hovered row, light; 7.45 and 6.16, dark; 8.47
  and 7.60, Obsidian) with its sign, so the way the day went is never told by colour alone.
  The fill under the line (the same colour at 12%) is no boundary and carries nothing.
- **A profile preview** (`kit/ProfilePreview`, since 0.19) is text on `popover`: `foreground`
  is 18.46, `muted-foreground` 6.55 and a link's `info` 5.25 (light); 14.62, 6.73 and 6.33
  (dark); 16.17, 7.45 and 7.00 (Obsidian). `dim-foreground` is not used on it: the month an
  account was made is what the card was opened for, not what Overlord reports at rest.
- **A parent post preview** (`kit/PostPreview`, since 0.20) is on `popover` too, with a post's
  own roles: its age and its poll's total are `dim-foreground`, 4.72 there (light), 4.98 (dark)
  and 5.51 (Obsidian). A poll's figures on its rows are 4.90, 4.68 and 5.43 at the least.

**Rules of use** are the style guide's ("Colour", rules 1 to 5). For code they come to this:

- A component names a role, never a base value and never a literal. `text-n-700` does not
  exist: the neutrals are not exposed to Tailwind. The one literal is a language's colour, which
  is GitHub's (`github/RepositoryCard`, since 0.32): an inline `background-color` on a 10 px dot
  in a `border-border` hairline, `aria-hidden`, beside the language's name.
- `signal` has three uses and `tick` one. Neither is a text, icon, border or background
  utility anywhere else. A search for `signal` in `web/src` should find `app.css`, the frame
  and `LiveLight`.
- `warning`, `success` and `info` appear only in what a post shows (`kit/Note`,
  `kit/UserBadges`, `info` as a link in its text or in a list row's
  description, `kit/RichSpans`, and under what a search
  found in it, `kit/Mark`, and `success` as a
  stock card's line on a day up, `kit/StockChart`), but
  for `success` in `LiveLight` (the maker's decision, 2026-12-15).
- Opacity on a text role (`text-muted-foreground/70`) makes a colour nobody checked. Use the
  next role down.
- `--input` draws a boundary and never fills: at 3:1 it is far too bright for one. Where
  shadcn-svelte filled with it in the dark themes (`dark:bg-input/30`, `/50`), the fill is
  `muted` at the same strength, marked `Overlord:`: the outline button (whose dark border
  also stays `--border`, a hairline, as in the light theme), `input`, `textarea`, the
  select's trigger and a radio's dot. A switch's track keeps `input`, being the switch's only
  boundary, and so does the phone deck's page mark, a graphic.

### Type

**Families** (**decided**: JetBrains Mono). In `@theme inline`, since step 2:

```css
--font-sans: 'Inter Variable', system-ui, 'Segoe UI', Roboto, 'Helvetica Neue', sans-serif;
--font-mono: 'JetBrains Mono Variable', ui-monospace, 'Cascadia Mono', 'SF Mono', Menlo,
	Consolas, monospace;
```

`@fontsource-variable/jetbrains-mono` is added beside Inter's package, and its Latin subset is
preloaded with Inter's (`TEXT_FONT` in `hooks.server.ts`).

**The seven styles** (in the app since step 2). Three are Tailwind's utilities as they are;
four are composites, because a style that fixes face, size, case and tracking together must
not be assembled by hand at each use.

| Guide's token | In code | Is |
|---|---|---|
| `text-body` | nothing: `body` sets it | Inter 14 / 20, 400 (`text-sm`) |
| `text-name` | `font-semibold` | Inter 14 / 20, 600 |
| `text-meta` | `text-xs text-muted-foreground` | Inter 12 / 16, 400 |
| `text-title` | `type-title` | Inter 11 / 16, 600, capitals, +0.12 em |
| `text-report` | `type-report` | JetBrains Mono 12 / 18, 400 |
| `text-figure` | `type-figure` | JetBrains Mono 11 / 16, 400, tabular |
| `text-label` | `type-label` | JetBrains Mono 10 / 12, 500, capitals, +0.04 em |

```css
@utility type-title {
	font: 600 0.6875rem / 1rem var(--font-sans);
	letter-spacing: 0.12em;
	text-transform: uppercase;
}
@utility type-report {
	font: 400 0.75rem / 1.125rem var(--font-mono);
	font-variant-ligatures: none;
}
@utility type-figure {
	font: 400 0.6875rem / 1rem var(--font-mono);
	font-variant-ligatures: none;
	font-variant-numeric: tabular-nums;
}
@utility type-label {
	font: 500 0.625rem / 0.75rem var(--font-mono);
	font-variant-ligatures: none;
	letter-spacing: 0.04em;
	text-transform: uppercase;
}

@layer base {
	/* JetBrains Mono joins `->` and `>=`; code is read character by character. */
	code, pre, kbd, samp, .font-mono {
		font-variant-ligatures: none;
	}
}
```

- **Ligatures are turned off inside each mono style,** not by a rule beside them, as this file
  first had it: the `font` shorthand resets every `font-variant-*`, so the base rule lost to
  the style it was written for (seen in the build: `font-variant-ligatures` computed `normal`).
- **A composite goes on an element with no other size or weight class.** Which of `type-title`
  and `text-sm` wins is Tailwind's sorting, not a rule. So `EditableText` puts its `class` on
  the text inside its button, and the "N new" pill's label is a `type-figure` span inside the
  button.
- **A rename shows the title as typed.** `EditableText`'s field is a form value, 14 px Inter;
  the capitals belong to the text at rest.

- **A composite carries no colour.** The colour is a role beside it (`type-figure
  text-dim-foreground`; `type-label text-destructive` on an error), so one style serves both.
- **`type-*`, not `text-*`:** see finding 3. The guide's token names stay as they are in the
  guide; this table is the mapping.
- **`type-figure`'s line is 16 px,** the same as the `text-xs` it replaces in a post's meta
  line, so row heights (`POST_ROW_HEIGHT`) hold.
- **Sizes outside the seven** stay where they are relative to their text (`em` sizes in
  `RichText` headings and inline code) or belong to a primitive (`ui/calendar`,
  `ui/radio-group`). Fixed sizes off the scale in Overlord's own components are listed in
  [section 5](#5-drift-and-gaps).

### Space and size

Tailwind's 4 px scale, as it is. Twelve steps carry nearly every use (0, 0.5, 1, 1.5, 2, 2.5,
3, 3.5, 4, 5, 6, 8); `2` (8 px) is three uses in ten. No spacing token is added.

Fixed measures of the frame and the post, which new work matches and does not restate as
variables:

| Measure | Value | Where |
|---|---|---|
| Widget header | 40 px high, 12 px left, 6 px right | `WidgetFrame` |
| Header button | 28 px square, 16 px icon | `WidgetFrame`, `NotifyButton`, `Sidebar` |
| Post row | 16 px sides, 12 px top and bottom; 36 px avatar; 12 px gutter | `kit/Post` |
| Post in a thread | 6 px towards the thread's next or last post, in place of the 12; the avatar's 36 px left empty beside a post that follows another | `kit/Post` |
| Gap between widgets | 0, 8, 16 or 24 px, the dashboard's | `WIDGET_MARGIN_PX` |
| Corner tick | 10 px a side, 1 px | `.widget-frame` (`app.css`) |
| Live light | 6 px, 8 px after the title | `LiveLight` |

### Radius

One variable, `--radius` (10 px), and Tailwind's five steps computed from it (`sm` 6, `md` 8,
`lg` 10, `xl` 14, `2xl` 18). `--widget-radius` is the dashboard's choice among them and is
read directly (`rounded-(--widget-radius)`). In use: `md` 47 times, `sm` 24, `full` 20. The
identity adds nothing: the ticks follow `--widget-radius`.

### Elevation

Tailwind's shadows, where shadcn's primitives put them (`xs`, `sm`, `md`, `lg`: 27 uses), and
one in `app.css` under a dragged widget. On Obsidian a shadow on black shows nothing, so
height is a surface step and a hairline: a menu is `--popover` on `--background` with a
`--border`. No shadow token is added and none is drawn by Overlord's own components.

### Motion

**Existing motion is kept** (**decided**, 2026-12-14: "All existing motion should be kept").
Nothing that moves in the app today is retimed, recurved or removed, in Overlord's components
or shadcn's. `style-guide.md`, "Existing motion", lists it. The guide's tokens (*proposed*)
are for motion that is added, so only the three the new devices use are declared, each with
the device that uses it (`--motion-slow` since step 3, the other two since step 5):

```css
:root {
	--motion-instant: 80ms;   /* the tally's "on" */
	--motion-slow: 500ms;     /* the live light changing state */
	--motion-tally: 4000ms;   /* the tally, start to finish */
}
```

Used as `duration-(--motion-slow)`, and in the tally's `animation`. Both new devices only fade,
so both are `linear`. The tally's hold, 1200 ms, is not a token: it is `--tally-hold` on the
overlay, and its decay is what is left of `--motion-tally`.

- **Tailwind's `ease-out` is not replaced.** Setting `--ease-out` to the guide's curve would
  change six existing transitions (`AddCellButton`, `GridGuides`, `DashboardSettings`,
  `PollResults`, `ViewerVideo`, `ZoomableImage`). The guide's curve is already in the app as
  Svelte's `cubicOut` (the arrival, the list's reorder). It gets a variable of its own, under
  a name that is not Tailwind's, when something new travels.
- **An arrival's length is not a variable:** it is the dashboard's `arrival_ms`. A rolling
  count (`kit/RollingCount`) takes the same length, and the guide's curve.
- **A like animation has its file's timing** (`kit/MetricAnimation`; the guide's "Like
  animations"). Overlord times its end alone: a linear fade of `motion-fast`.
- **The tokens are not applied backwards.** The table is what exists, not a list of work.

| Today | Count | |
|---|---|---|
| 80 ms linear (resize handles) | 1 | Kept. The same value as `motion-instant` |
| `duration-100`, `duration-200` in shadcn's overlays | 10 | Kept |
| `duration-100`, `duration-200` in `ui/item`, `ui/sidebar` and the media viewer | 7 | Kept |
| `duration-150`, 120 ms (`AddCellButton`, `VolumeMenu`, `GalleryVideo`, `MiniPlayer`) | 5 | Kept. The mini player's controls fade as a video tile's do |
| `duration-500` with Tailwind's `ease-out` (`PollResults`) | 1 | Kept. The same length as `motion-slow` |
| Tailwind's `ease-out` | 6 | Kept |
| `cubicOut`, the arrival and the list's reorder | 2 | Kept. The guide's curve |
| `ease-in-out` (`ui/sheet`) | 1 | Kept |

Reduced motion is already one rule in `app.css` that cuts every animation and transition. The
tally is the exception the guide asks for and is written as a state under that query.

### Layers and breakpoints

| | In use | Rule |
|---|---|---|
| Layers | 0, 1, 2 inside a grid item (handles, content, edge handles); `z-10` and `z-20` inside a component; `z-40` for the mini player, over the page and under every overlay; `z-50` for what floats over the page (shadcn's overlays only) | No other values. Nothing of the frame's sits above `z-10` |
| Width | `md` (768 px): the grid, or the phone's deck. `sm` (640 px): the media viewer's gutters, and shadcn's dialog and sheet | No third breakpoint |
| Container | 8, 14, 16 and 18 rem, on posts, video tiles and list rows | A component adapts to its widget, never to the window: a widget is any width on any screen |

---

## 2. Elements

`components/ui/` holds 27 shadcn-svelte primitives (style `vega`, on Bits UI). They are owned
code, added with `pnpm dlx shadcn-svelte@latest add` and edited in place; a local change is
marked `Overlord:`. Their variants, states and keyboard behaviour are shadcn-svelte's and
Bits UI's, documented there, and are not copied here: a copy would go stale.

"Uses" counts files outside the primitive that import it.

| Primitive | Uses | Local change (`Overlord:`) | What the identity changes |
|---|---|---|---|
| `button` | 27 | `outline`: the dark fills are `muted`, the dark border `border` | Roles only. Variants in use: `default`, `outline`, `secondary`, `ghost`, `destructive` (`link` is not); sizes `xs`, `sm`, `icon-xs`, `icon-sm`, `icon` |
| `spinner` | 7 | | Nothing. Loading stays the spinner |
| `input` | 5 | The dark fill is `muted` | `--input` (its boundary reaches 3:1) |
| `slider` | 5 | The name on the thumbs; classes for range and thumb | Roles only |
| `item` | 5 | | Roles only |
| `separator` | 4 | | `--border` |
| `dropdown-menu` | 3 | | Roles only. Its motion stays |
| `label` | 3 | | Nothing |
| `scroll-area` | 3 | A class for the viewport | Nothing |
| `tooltip` | 3 | | Roles only. Its motion stays |
| `popover` | 2 | | Roles only. Its motion stays |
| `hover-card` | 1 | | Roles only. It opens with the popover's motion. `kit/ProfilePreview` uses its root and content and says itself when it opens: its trigger would open for a name that slides in under a still pointer, and calls a link a button |
| `sidebar` | 2 | No tooltip provider of its own; rail labels at once | `--sidebar-*` as references; the header takes the mark |
| `switch` | 2 | | `--input` (its track, unchecked, reaches 3:1) |
| `alert` | 1 | A `warning` variant | Nothing: it shows a post's note |
| `calendar` | 1 | | Roles only |
| `card` | 1 | | It is the widget frame: [section 3](#the-frame) |
| `collapsible` | 1 | | Nothing |
| `context-menu` | 1 | | Roles only. Its motion stays |
| `dialog` | 1 | | Roles only (it is the media viewer). Its motion stays |
| `radio-group` | 1 | `RadioGroup.Card`; an item's dark fill is `muted` | `--input` (an item's boundary) |
| `select` | 1 | The trigger's dark fills are `muted` | `--input` (the trigger's boundary). Its motion stays |
| `sheet` | 1 | | Roles only. It is the phone's sidebar (`ui/sidebar` is its one user); its slide and easing stay |
| `sonner` | 1 | Follows the system theme | Roles only |
| `textarea` | 1 | The dark fill is `muted` | `--input` |
| `skeleton` | 3 | | Nothing. `kit/StockCard` holds a price's and a chart's places with it, and `kit/ProfilePreview` those of what it awaits, still (`animate-none`: no pulse); `ui/sidebar` imports it in a part the app does not use |
| `chart` | 1 | Names that no longer shadow outer ones (the lint's); a guard the type checker needs; a note that its `.dark` theme pairs never apply here | Roles only: a series' colour is a role (`var(--success)`), which follows the theme by itself. It draws with LayerChart (416 KB of script, 110 KB as sent), so only a component loaded on demand imports it (`kit/StockChart`) |

**Wrappers** (`components/`), Overlord's own, each over one or more primitives. `AGENTS.md`
("Web") says when to use which.

| Wrapper | Over | For |
|---|---|---|
| `SimpleTooltip` | `tooltip` | Every tooltip; mounts on first use |
| `EmojiTooltip` (`emoji/`) | `tooltip` | The name of the emoji pointed at in a text; one for the page |
| `SimpleSelect` | `select` | A value and its options |
| `Field` | `label` | A label, a control, help text |
| `ChoiceCards` | `radio-group` | One of a few values, each with a picture |
| `EditableText` | `button`, `input` | Renaming in place |
| `TermsInput` | `button`, `input` | A list of terms as chips |
| `DatePicker` | `button`, `popover`, `calendar` | A calendar date |
| `ConfigForm` | `input`, `textarea`, `switch`, `slider`, `label`, `collapsible`, and the wrappers above | A source's form, from its schema |
| `ConfigBudget` | | A count, a bar and a code block under a form |
| `AddWidgetMenu` | `dropdown-menu` | The widget types |

**Icons** are Lucide, by path, 16 px in headers, menus and the sidebar, 14 px beside a figure,
in `currentColor`. The style guide's "Icons" is the whole rule.

**Not in the set, and not to be added without a use:** badge, tabs, table, accordion,
checkbox, toast variants, breadcrumb, pagination. Overlord has no screen that needs one.

---

## 3. Components

### The frame

`widgets/WidgetFrame.svelte`, a `Card` with class `widget-frame`. It is the identity's main
carrier: "the frame is the identity". Every widget type renders inside it and none styles it.

| Part | Today | After | Built as |
|---|---|---|---|
| Hairline | 1 px `border-border` | The same, at `n-300` | As now |
| Corner ticks | Built (step 3) | Each corner, 10 px a side, 1 px, `--tick`, following `--widget-radius` (**decided** in kind) | CSS on `.widget-frame`, no element and no image. Not the pseudo-element this file first had: the frame clips what it holds (`Card` is `overflow-hidden`), and a pseudo-element cannot reach its border. The border is transparent, and the hairline and four 10 px squares of `--tick` are background layers under it, clipped by the radius; a layer of `--card` covers them inside the border. At a radius over 10 px a tick is the start of the arc. Under forced colours the frame is a plain bordered box |
| Title | `text-sm font-semibold`, twice (locked and not) | `type-title` | A class on both sites and on `EditableText` |
| Icon | The user's, 16 px, `muted-foreground` | Unchanged | |
| Live light | Built (step 3) | After the title: a 6 px disc in `--success` while the feed is `ok`, in `--signal` while it is stalled (`warning`, or no connection to the server), in `--destructive` while it fails (**decided**, 2026-12-15), a 1 px ring in `--ring` while idle or starting. Steady (**decided**) | `widgets/LiveLight.svelte`: the disc in a 24 px target, `role="img"`, with a tooltip that says why and counts down to what is due (`widgets/light.ts`), named by state ("Live", "Stalled", "Failing", "Starting", "Idle"; "Status unknown", a ring, until the server has said, which is what the server renders). A change fades over `--motion-slow`, linear; the first state shows at once; no fade under reduced motion. Only a widget with a feed has one. The widget's body holds the feed's store, so it tells the frame: `reportFeedStatus(() => store?.status)` (`widgets/status.svelte.ts`, a context `WidgetHost` provides), as `FeedWidget` and `ListWidget` do |
| Header actions | Bell, settings, remove: ghost `icon-sm` buttons, 28 px | Unchanged; the bell loses `text-warning` | |
| Tally | Built (step 5) | The frame, ticks and a 2 px top edge turn `--signal`, and the header takes the wash; on 80 ms, hold 1200 ms, decay 2720 ms (**decided**) | One overlay whose `opacity` animates: `.widget-tally` (`app.css`), an element over the frame and beside it in a wrapper, since the frame clips what it holds and a pseudo-element of it cannot cover its border. Its amber border covers the hairline and the ticks; its background is the wash, which therefore lies over the title, not behind it (9% at the top edge, under 5% at the title). `data-lit` starts two CSS animations, on and (after the hold) off; when both have ended the attribute goes. `widgets/tally.ts` sets it |
| Body | The widget type's component, or its settings | Unchanged | |

Two things the build has to settle, neither a matter of look:

- **The feed's status is known to the body, not the frame.** `FeedWidget` and `ListWidget`
  hold the store; `WidgetHost` renders the frame. The light needs the status passed up or read
  beside.
- **Both pseudo-elements of the frame are free today,** which is what makes the ticks and the
  tally possible without a wrapper element.

### `Report`

One component for what the machine says in a widget's body: an empty state, a failing feed, a
failed load. In the app since step 2; before it these were written out in `FeedWidget` and
again in `ListWidget`.

| | |
|---|---|
| Lives in | `widgets/Report.svelte`. It is the frame's voice, not a post's |
| Shows | A label in `type-label` (`ERROR · 2:02:31 PM EST`; none for an empty state) over one line in `type-report`. No icon, no picture. The time is the feed's status (`updated_at`) for a failing feed, else when the report first showed, in the reader's locale (12 or 24 hours) with its time zone |
| Sits | At the top of the widget's body, 8 px in from the frame, the line a further 12 px; a failing feed's above the posts it holds |
| Tones | `plain`: `foreground` line, no outline. `error`: label and a 1 px outline in `destructive`, line in `foreground` |
| Slots | One action after the line (the existing Retry button) |
| Says | `role="status"`, as the banner does today |
| Replaces | The failing banner, the centred error and empty paragraphs, the load-older error, "doesn't provide a list", "has no data source", an unknown widget type; and, on the page, the empty dashboard (in place of a 40 px icon and a heading) and a dashboard that failed to load, both centred where the grid would be |
| Does not replace | The spinner. A refused form field in `WidgetSettings`, which is a form's own error |

Its lines are the copy pass's to rewrite ([Voice](style-guide.md#7-voice-and-tone)); the
component ships with the lines the app had. Where a state had a line and a second, smaller
one ("No items yet." and "New items appear here as soon as they arrive."), they are one line
now: a report has one.

### The post kit

`sources/kit/`: 38 components that render what a post holds. They are content. The frame's
devices stop at them, and they keep the semantic colours as a post's own.

| Group | Components | What the identity changes |
|---|---|---|
| Text | `RichText`, `RichSpans`, `CodeBlock`, `Mark`, `MarkedText`, `PostText` | Mono becomes JetBrains Mono, ligatures off. Nothing else. (Since 0.9, `Mark` and `MarkedText` mark what a search found, in a post's text and its author's name and handle: a `<mark>` on `info` at 40%, its text `foreground`, no padding, so the text keeps its place.) Since 0.11, `PostText` is a post's text and a quoted post's, and shows the translation its source sent in the text's place, in the text's own type, while the dashboard's "Translate Posts" is on (the guide's "Translations", **decided** 2026-12-22); nothing is set under it. Since 0.17, a link in the text is `text-info` (the guide's "Semantic colours", **decided** in kind 2026-12-25), underlined only while pointed at, in a list row's description too. Since 0.29, a hashtag may have its source's small picture after it (`TextIcon`: `size-[1.2em]`, an emoji's; the guide's "Hashflags", **decided** in kind 2026-12-26, drawing *proposed*), after a list row's title too. A post that came with a translation has `TranslateButton` at the end of its author line: a shadcn `Button` (`variant="ghost"`, `size="icon-xs"`, as a quoted post's "open" button) with lucide's `languages` in `text-muted-foreground`, the same whichever text shows, in a `SimpleTooltip` that reads "Translated from Japanese · Show original" or "Show translation". No new token, no colour, no label, no motion |
| People | `Avatar`, `ViewableAvatar`, `ProfileLink`, `UserBadges`, `PostContext` | Nothing |
| Profile previews | `ProfilePreview` | Since 0.19, resting on a person's name or an `@mention` opens a card with their profile (the guide's "Profile previews", **decided** in kind 2026-12-25; drawing *proposed*): a shadcn `HoverCard` 20 rem wide without padding, `popover` on its own ring and shadow. The banner is `aspect-3/1` on `muted`, the plain band where there is none; the avatar 56 px over its lower edge in a `ring-4 ring-popover`; the name `font-semibold`, the handle and the location `text-xs text-muted-foreground`, the bio `text-sm` at most six lines, the month `type-figure`, the counts `type-figure text-foreground` before their `text-xs` words. Since 0.25, the banner (a `cursor-zoom-in` button) and the avatar (`ViewableAvatar`) open in the media viewer. Since 0.26, each count's number is a link, `hover:underline`. Since 0.28, an organization's badge (`UserBadges`) opens the organization's card in place of its tooltip. A failed lookup is a `type-report` line. No new token, role or type style |
| Parent post previews | `PostPreview` | Since 0.20, resting on the "Replying to" line above a post opens a card with the post replied to (the guide's "Parent post previews", **decided** in kind 2026-12-25; drawing *proposed*): the profile preview's card (`HoverPreviewCard`, shared), 24 rem wide, `px-4 py-3`, as tall as the room at most and scrolling past it. A 36 px avatar beside the name (`font-semibold`), the handle (`text-xs text-muted-foreground`) and the `Timestamp`; then `PostText`, `Gallery` and `PollResults` as in a post, `gap-2` apart. Since 0.24, a post with a translation has `TranslateButton` at the end of the author's line. Since 0.25, the avatar is a `ViewableAvatar`. A failed lookup, or a post with none of those, is a `type-report` line. No new token, role or type style |
| Figures | `Timestamp`, `Metric` | `type-figure text-dim-foreground` (**decided**: mono inside posts). A metric's icon stays `muted-foreground`. Since 0.18, a metric's count (`RollingCount`) rolls when it is updated, while the dashboard animates new items. Since 0.30, the likes of a post may have their source's animation (`MetricAnimation`; the guide's "Like animations", **decided** in kind 2026-12-26; drawing *proposed*): a canvas of 224.5% of the 14 px icon, centred on it and under the count, which hides the icon while it plays and takes no room and no pointer events |
| Media | `Gallery`, `GalleryVideo`, `AnimatedImage`, `MediaViewer`, `ViewerVideo`, `ZoomableImage`, `VideoControls`, `AnimationControls`, `VolumeMenu`, `SpeedMenu`, `LoopButton`, `ExplicitLabel`, `HideButton` | Times and the volume the player shows are figures: `type-figure`, in the colour they had (they sit on a video or a panel). Since 0.10, media its source marked explicit is blurred until clicked (the guide's "Explicit media", **decided** 2026-12-22): `explicit-veil` (`app.css`) is a `filter: blur()` of 8% of the shorter side of the box, `8cqmin` in a tile (`explicit-box`, a size container; the media is scaled 1.4 so the tile clips the blur's soft edge) and a pixel value in the viewer (`veilRadius`), never a `backdrop-filter`; `ExplicitLabel` is the word, `type-label` in `popover-foreground` on `popover` at 85%, a video tile's length badge's pair, so no new colour. Nothing animates. Since 0.34, a tile revealed so has `HideButton` at its top right, which blurs it again (**decided** 2026-12-27; drawing *proposed*): lucide's `eye-off` at `size-3` in a `size-5` square (`size-2.5` in `size-4` on a tile narrower than 5 rem), with the fill, ring and shadow of an animated image's badge, in a `SimpleTooltip` that reads "Hide image" or "Hide video". Since 0.21, an animated image has a video's row of controls in the viewer (`AnimationControls`): the same ghost icon buttons, slider and speed menu, the frame shown of how many ("12 / 40") a `type-figure` in `muted-foreground` where a video's time is, then the format's badge. On a panel narrower than 28 rem the slider takes a line of its own over the rest, and under 18 rem the badge gives way (20 rem since 0.22). Since 0.22, both rows have a loop button before the speed menu (`LoopButton`): a ghost icon button like the rest, `repeat` while the item loops and `repeat-off` while it does not, so its state is told by shape and not by colour; a video's time and slider take a line of their own on a panel narrower than 28 rem, as an animated image's slider does. Since 0.31, a video has two skip buttons after play/pause, ghost icon buttons like the rest (`rewind`, `fast-forward`: `rotate-ccw` is Replay), which move 15 seconds, told by their tooltips; its time and slider take their own line on a panel narrower than 36 rem. Nothing else |
| Embedded | `QuotedPost`, `UnavailableQuote`, `LinkPreview`, `PollResults`, `Note` | A poll's votes, percentages, total and end, and a quoted post's age, are figures. Inside a poll's row they are `muted-foreground`: the row is a fill, where `dim-foreground` is 4.36 on the light theme. A leading option's percentage is `foreground`, not bold: mono has no 600. Since 0.35, a poll's votes and their total roll as a metric's count does (`RollingCount`). The post a quoted post quotes in turn shows inside its card behind a rule at its start, the one a block quote in a post's text has (`border-muted-foreground/40`, 2 px), with a 16 px avatar and three lines of text: no second box, and no new colour (*proposed*, 2026-12-21: the build's choice, after X's own, awaiting the maker) |
| Tagged people | `TaggedPeople` | Since 0.16, the people tagged in a post's media: a line of `text-xs text-muted-foreground` with a 12 px icon, right below the gallery of a post or a quoted post, each name a link (the guide's "Tagged people", **decided** in kind 2026-12-25; drawing *proposed*). No fill and no new colour |
| Disclosures | `Disclosures` | Since 0.15, what a post's source discloses about it ("Made with AI"): a line of `text-xs text-muted-foreground` with 12 px icons, below the text and gallery of a post or a quoted post (the guide's "Disclosures", **decided** in kind 2026-12-25; drawing *proposed*). No fill and no semantic colour |
| Deleted posts | `DeletedMark` | Since 0.36, a post that was deleted at its source has a 2 px `border-destructive` at its start and, at the end of its author line before `EditHistoryLink`, lucide's `trash-2` (12 px, `text-muted-foreground`, in an `icon-xs` button's square, but no button) in a `SimpleTooltip` that reads "Deleted" (the guide's "Deleted posts", **decided** in kind 2026-12-28) |
| Edited posts | `EditHistoryLink` | Since 0.23, a post that was edited has a pencil at the end of its author line, before `TranslateButton` (the guide's "Edited posts", **decided** in kind 2026-12-25): the button that ends a "Replying to" line (`variant="ghost"`, `size="icon-xs"`, `text-muted-foreground`) with lucide's `pencil`, a link to the post's edit history, in a `SimpleTooltip` that reads "Edited" |
| Assets | `StockCard`, `StockChart` | Since 0.13, a post that names a traded asset shows its source's card (the guide's "Stock cards", **decided** in kind 2026-12-22; drawing *proposed*): a shadcn `Item` (`variant="outline"`, `size="sm"`, `rounded-lg`, as a link preview's), with the logo in `Item.Media` (a `cursor-zoom-in` button that opens it in the media viewer, since 0.33; the symbol's first character on `muted` without one), the name as `Item.Title`, a link underlined while the card is hovered, the ticker `text-xs text-muted-foreground`, and in `Item.Actions` the price (`type-figure text-foreground`) over the day's change (`type-figure text-muted-foreground`, signed). `Item.Footer` holds `StockChart`: shadcn's `Chart.Container` around LayerChart's `AreaChart` with every axis, grid, rule, legend, highlight and tooltip off, 36 px high (`h-9`), one 1.5 px line over its colour at 12%, `success`, `destructive` or `muted-foreground` by the day ([Colour](#colour) has the contrast). `aria-hidden`, no pointer events, no motion. `Skeleton`s without their pulse hold the places while the price is asked. No new token, role or type style |
| Repositories, accounts | `github/RepositoryCard`, `github/AccountCard`, `github/ActivityItem` | Since 0.32, a repository in GitHub's activity shows as a card (the guide's "Repository cards", the dot's colour **decided** 2026-12-26; the rest *proposed*): a shadcn `Item` as a stock card's (`variant="outline"`, `size="sm"`, `rounded-lg`, no fill when hovered), the owner's picture in `Item.Media` (`rounded-full` for a person; a `cursor-zoom-in` button that opens it in the media viewer), `owner/name` as `Item.Title`, a link underlined while the card is hovered, the description as `Item.Description`, the language `text-xs text-muted-foreground` after its dot and the stars a `Metric`. The row is a post's: `ViewableAvatar`, the name `font-semibold`, the handle `text-xs text-muted-foreground`, the `Timestamp`, then what was done as a post's text (`text-muted-foreground`, after a `size-3.5` icon); an issue's title is `font-medium`, as a card's. Over a fork, a `PostContext` line names the original (`git-fork`). Since 0.37, an account that was followed has the same card (`github/ActivityCard` is the frame of both), the handle `text-xs text-muted-foreground` after the name, repositories (`book-marked`) and followers (`users`) as `Metric`s. No new token, role or type style |

All of it in the app since step 2. Outside the kit, the same rule reaches `FeedWidget`'s
"N new" pill and `ConfigBudget`'s count.

### The two widget types

`widgets/feed/` and `widgets/list/`. Both render only a body. After the identity they differ
from each other in their rows and in nothing else: same frame, same light, same `Report`.

---

## 4. Patterns

How the parts are put together. Each exists; the table says where the reference is and what
must stay true.

| Pattern | Reference | Holds |
|---|---|---|
| **A widget's states** | `FeedWidget`, `ListWidget` | Loading: the spinner, centred. Empty: a `Report`. Failing: a `Report` at the top, the content it holds below. Stalled: the same, plain. A failed load: a `Report` with Retry. Never a picture, and never a state shown by colour alone |
| **Settings in place** | `WidgetSettings` in the frame; `DashboardSettings` in the sidebar | No dialog. The panel replaces what it configures, takes focus, closes on Escape and gives focus back. Dashboard settings save as they change; a widget's save on Save |
| **Confirming in place** | `WidgetFrame`, Remove | The control turns into the question where it stood. Cancel is under the pointer. Escape and leaving cancel |
| **A form from a schema** | `ConfigForm`, `Field`, `ConfigBudget` | The server's `ConfigField`s draw the form. Groups collapse. A limit shows as a count before it is hit. A source adds no form code |
| **Menus** | `AddWidgetMenu`, `NotifyButton`, `PostMenu`, `IconPicker` | A `DropdownMenu` for actions, a `ContextMenu` for a post, a `Popover` for a picker. One per list, never one per row |
| **Telling the user** | `toasts.ts` (Sonner) | A toast for an action that failed or finished out of sight. A state of a feed is shown in its widget, not in a toast |
| **Looking closer** | `kit/MediaViewer` | The one full-screen layer. Opened by a post's media, closed by Escape |
| **Playing on** | `kit/MiniPlayer` | One small player afloat over the dashboard, under menus, the viewer and toasts: `popover` on a hairline, no shadow and no blur. It holds one item, handed over by the viewer (Pop out) or started by a Space's row, and plays until it is closed, whatever its post does. Dragged anywhere, resized by its corners, by the keyboard too. Its controls are a video tile's, afloat over the picture; sound alone is a bar |
| **Who it is** | `kit/ProfilePreview` | One card for the page, at the name rested on, for as long as the pointer is on either. It repeats nothing the reader needs: the name's own link leads to all of it. So it takes no focus, and describes the name to a screen reader |
| **The phone** | `MobileDeck` | One widget a screen, in its frame. No layout editing |

**Templates.** One: the dashboard (`routes/+page.svelte`), as a grid or a deck. There is no
second screen, and none is planned, so there is no page template to keep.

---

## 5. Drift and gaps

Every place the app differs from the style guide or from its own scales. "Step" is the
[rollout](#6-rollout) step that closes it.

### Colour

Step 1 closed seven rows of this table (2026-12-14): the three theme blocks, the three new
roles, the blue `--sidebar-primary`, the `--input` boundary, `theme-color`, the timestamp and
the bell. An eighth, `sidebar/previews/ThemePreview`, needed nothing: it is drawn in
`currentColor` and holds no theme's values. Two rows are left, neither ruled on. (Thirteen places besides the timestamp set text in
`muted-foreground` at 70%: ten are `text-dim-foreground` and three became a `Report`.)

| Where | Today | Should be | Step |
|---|---|---|---|
| `kit/MediaViewer:420`, `kit/CodeBlock:70` | `text-success` on a copied check mark | Not ruled on: the guide keeps `success` "inside posts only", and these are Overlord's controls | |
| `GenericItem:96`, `kit/QuotedPost:121` and `:125` | `text-foreground/90` on a post's text | Not ruled on: it passes everywhere, and it is an opacity on a text role | |

### Type

Step 2 closed eight rows (2026-12-14): the two stacks; `type-title` on widget titles, the
dashboard's name (sidebar and phone header) and the two section headings; `type-figure` on
timestamps, metrics, a poll's figures, the "N new" pill, player times and a budget's count;
`Report` for the widgets' states; the viewer's 8 px badge at 10 px; a quoted article's title at
14 px.

| Where | Today | Should be | Step |
|---|---|---|---|
| `TermsInput:258`, `kit/Gallery:175`, `kit/UserBadges:107`, `kit/MediaViewer` (a thumbnail's badge) | `text-[0.625rem]`, two with `tracking-wide` | 10 px is allowed; whether these are labels (`type-label`) is not ruled on | |
| `kit/Gallery:159`, `grid/Grid:544`, `kit/SpeedMenu` | Counts and sizes in Inter with `tabular-nums`: the "+N" tile (20 px), the size of an area being picked, a speed in a menu | Not ruled on: figures, but none is at a size the scale has | |
| `FeedWidget`, "You're all caught up." | Inter, 12 px, `dim-foreground`, at a list's end | Overlord's line, so mono by the rule; left for the copy pass, which lists it as off-voice | |

### Motion and sound

Motion: nothing. Existing motion is kept (**decided**), so no place where it differs from the
tokens is drift.

| Where | Today | Should be | Step |
|---|---|---|---|

### Devices and marks

| Where | Today | Should be | Step |
|---|---|---|---|
| `README.md` | As it should be (2026-12-21) | `lockup-horizontal.svg` at 40 px high, with `-light.svg` for GitHub's light theme | Not in the six steps |
| Home screen | An `apple-touch-icon`; no manifest | `png/app-icon-192.png` and `-512.png` in a manifest, if the app is ever to be installed | Not in the six steps |

Step 6 closed the rest (2026-12-14). The marks are components in `web/src/lib/brand/`, drawn
inline from the identity's files, never retyped:

| Component | Draws | Where |
|---|---|---|
| `Mark` | `mark.svg`. Its gradients' ids are the component's own (`$props.id()`), so two on a page do not share one | In `Lockup` |
| `Lockup` | `lockup-horizontal.svg`, as the mark and, in a second piece that meets it, the hairline and the wordmark in `currentColor`: one component for dark and light surfaces. `nameClass` hides the second piece | The sidebar's head, 24 px high; collapsed to the rail, the mark alone |
| `Wordmark` | `wordmark.svg`, in `currentColor` | The phone's header, 14 px high, at its end. The dashboard's name stays: the sheet draws the wordmark in its place, and taking the name out is a change to the shell, which is the maker's to ask for |

`web/static/` holds `favicon.svg` (the identity's, in place of the placeholder),
`apple-touch-icon.png` (`png/app-icon-180.png`) and `app-icon-192.png`, which a desktop
notification shows when the post's author has no picture (`APP_ICON` in
`notifications/summary.ts`). The service worker needed no change: the page gives it the icon.

### Duplication

| What | Where | Becomes |
|---|---|---|
| The failing banner, one class list | `FeedWidget`, `ListWidget` | `Report` (step 2) |
| Empty and error layouts | `FeedWidget`, `ListWidget` | `Report` (step 2). No wrapper was needed: a report is the first thing in the body's column. The centred spinner is still written in each |
| A header's ghost icon button, `size-7 text-muted-foreground` | `WidgetFrame` (3), `NotifyButton`, `Sidebar` | Left. Five uses of two classes on one primitive is not a component |

### Not drift

Checked, and as they should be: weights are 400, 500 and 600 only; every icon is imported
from Lucide by its own path; `backdrop-filter` is only on overlays, the viewer and a hovered
video's play button; figures that change in place carry `tabular-nums` (18 places).

---

## 6. Rollout

Six steps, each on its own, each a commit that leaves the
app whole. The copy pass is separate and has not been asked for. All six are applied
(2026-12-14). The maker said not to wait between the others ("Continue with the rest of the
plan, do not wait for approval").

| Step | Changes | Files | Also closes |
|---|---|---|---|
| **1. Colour** (applied) | The neutral base; the three theme blocks; `dim-foreground`, `tick`, `signal`; the references; fills moved off `--input` | `app.css`, `dashboard/theme.ts`, `kit/Timestamp.svelte`, `feed/NotifyButton.svelte`, `ui/button`, `ui/input`, `ui/textarea`, `ui/select`, `ui/radio-group` | Timestamp contrast, the `--input` boundary, `theme-color`, the blue, `warning` in the chrome |
| **2. Type** (applied) | JetBrains Mono and its preload; the stacks; the four `type-*` styles; `Report` | `package.json`, `app.css`, `hooks.server.ts`, `time.svelte.ts`, `widgets/Report.svelte` (new), `WidgetFrame`, `WidgetHost`, `EditableText`, `Sidebar`, `+page.svelte`, `WidgetSettings`, `FeedWidget`, `ListWidget`, `ConfigBudget`, `kit/Timestamp`, `kit/Metric`, `kit/PollResults`, `kit/GalleryVideo`, `kit/VideoControls`, `kit/VolumeMenu`, `kit/MediaViewer`, `kit/QuotedPost` | The 8 px label, the 15 px title, the duplicated states, three states shown by an icon or a colour |
| **3. Frame** (applied) | Corner ticks; the live light and `--motion-slow` | `app.css`, `widgets/LiveLight.svelte` (new), `widgets/status.svelte.ts` (new), `WidgetFrame`, `WidgetHost`, `FeedWidget`, `ListWidget` | |
| **4. Chime** (applied) | The new tones, as `CHIME` | `notifications/sound.ts` | |
| **5. Tally** (applied) | The overlay, its three phases (`--motion-instant`, `--motion-tally`), its reduced-motion state | `app.css`, `widgets/tally.ts` (new), `widgets/status.svelte.ts`, `WidgetFrame`, `WidgetHost`, `FeedWidget`. Not `notifier`: see below | |
| **6. Marks** (applied) | Favicon, sidebar mark and lockup, the phone's wordmark, app icons | `web/static/`, `lib/brand/` (new: `Mark`, `Lockup`, `Wordmark`), `Sidebar`, `+page.svelte`, `+layout.svelte`, `notifications/summary.ts`. Not `service-worker/` | The placeholder favicon and its blue |

**Who lights the tally.** The widget, not `notifier`: when its feed's store reports an arrival
and its bell is "Sound only" or "Desktop notification", `FeedWidget` lights its own frame and
then reports to `notifier` as before. `notifier` lets one tab of a browser chime or notify
(`claim`), which is right for a sound and wrong for a light: every tab showing the wall lights
the frame, and a tab in the background lights nothing. Two widgets on one feed each go by
their own bell. A bell set to "Desktop notification" without the browser's permission
(`bell-minus`) still lights.

For every step:

- All checks in `AGENTS.md`, "Commands", and its Definition of done.
- Looked at in the three themes, on the grid and in the phone's deck, with reduced motion on
  and off.
- In the same commit: the style guide's "What is true today", this file's "Today" columns and
  [section 5](#5-drift-and-gaps), and `AGENTS.md` where it describes what changed (the theme
  paragraph under "Web", "Themes", "Widget frame", "Notifications").
- A value that had to change in the build changes in the style guide too, or the build is
  wrong.

Step 1 alone changes how every screen looks, and is the step to judge on the second monitor
before the others are built on it.

---

## 7. Governance

One owner, the maker. Work arrives from the maker and from agents working under `AGENTS.md`.
There is no team to coordinate, so this is short: where a thing goes, who may decide it, and
what it must pass.

### Where a new thing goes

| It is | It goes | Condition |
|---|---|---|
| A value | Inline in the component | The default |
| A value | A role in `app.css` | It has a meaning, three or more users, and the maker's decision |
| A control shadcn-svelte has | `components/ui/`, by `shadcn-svelte add` | Something needs it now |
| The same few primitives put together three times | `components/` | Not before the third |
| Something a post holds | `sources/kit/`, with a payload type in `server/src/sources/` | `AGENTS.md`, "Recipe: add a data source" |
| Something the frame shows | `widgets/` | It is on every widget, the same |
| A kind of widget | `widgets/<kind>/` | `AGENTS.md`, "Recipe: add a widget type" |

Nothing is added for later. A token, a variant or a component without a user today is not
written.

### Who decides

| Kind | Examples | How |
|---|---|---|
| A commit | A new use of an existing role or style; a wrapper; a fix that brings code back to this file | No decision needed. It passes the bar below |
| The maker's decision | A token's value; a new role; a new type style; a new device on the frame; a fourth use of amber; a second breakpoint; a new primitive's look; a change to motion the app already has | Recorded in the style guide in the maker's words with the date (its "Maintenance"), then here |
| A new round of brand work | The mark, the palette's idea, the voice | Not an edit to this file |

The style guide's decision record is the log. This file keeps none of its own.

### The bar

In addition to `AGENTS.md`'s Definition of done, a change to anything that is seen passes
these:

- [ ] Colours are roles. No literal, no base value, no opacity on a text role.
- [ ] Type is one of the seven styles. No fixed size outside them; nothing under 10 px.
- [ ] One face per speaker: Inter for what people wrote, mono for what Overlord measured.
- [ ] `signal` and `tick` appear only where the style guide puts them.
- [ ] A new pairing of text and surface has its contrast computed and written down.
- [ ] No state is shown by colour alone.
- [ ] The same in the three themes; still under reduced motion; reachable by keyboard; a
      target of 24 px or more.
- [ ] Motion the app already had is as it was. Motion that is added uses the tokens.
- [ ] Words pass the style guide's three checks.

*Proposed,* and not asked for: two of these can be checked by `pnpm verify` instead of by
eye, with a test that searches `web/src` for colour literals outside `app.css` (four allowed
places) and for fixed text sizes outside the scale.

### Keeping the documents true

- **shadcn's primitives** are updated by adding them again and restoring the sixteen
  `Overlord:` changes ([section 2](#2-elements)). There is no package and so no version of the components.
- **This file's version** follows the style guide's scheme. It reaches 1.0 when the six steps
  are applied and its "Today" columns say so.
- **Removal.** One app uses the system, so nothing is deprecated: a role, style or component
  that is replaced is deleted in the commit that removes its last use.
- **Review** on events, not dates: each rollout step; a source beyond X; a new widget type; an
  update of shadcn-svelte or Tailwind; a theme added.

---

## Decisions needed

The five marked "accepted" were recommended in the plan for applying the system, which the
maker started as written ("Start the plan", 2026-12-14).

- [x] **The dark theme's remaining roles** (†): fills `n-300`, hover and hairlines `n-400`,
      control boundaries `n-600`, focus ring `n-700`. Accepted; applied in step 1.
- [x] **The light theme's remaining roles** (†): widgets, sidebar and menus white; figures
      `n-600`; fills and hover `n-950`; control boundaries `n-700`; focus ring `n-600`; the
      filled button `n-100` on `n-950`. Accepted; applied in step 1.
- [x] **Obsidian's `--input` on menus:** `n-500` is 2.82 there. Raised to `n-600`. Accepted;
      applied in step 1, and changed in the style guide.
- [x] **`--input` is not a fill:** shadcn's dark fills on it moved to `muted` in five
      primitives. Accepted; applied in step 1. The build's own choice within it: a switch's
      track keeps `input`, being its only boundary.
- [ ] **The mark's blue.** The maker asked for a colour other than grey under what a search
      found (2026-12-19) and named none. `info` at 40% is in the app: blue means nothing on
      the frame, where amber, gold, green and red each do, and the guide keeps amber from a
      selection. The hue and its strength are the maker's to confirm or change.
- [ ] **The light wall, `#f9fafb`,** is not on the neutral scale. Kept as a literal here and in
      `app.css`; a fourteenth step would be the alternative.
- [x] **`type-*` as the class names** of the four composite styles (the guide's `text-*` names
      cannot be classes). Accepted; applied in step 2.
- [x] **Two `syntax-*` colours on the new `--muted`:** the dark theme's comment was 4.35 and
      the light theme's number 4.50. Raised to `oklch(0.67 0 0)` (4.70) and
      `oklch(0.53 0.15 50)` (4.89). Not ruled on: applied as recommended, the maker having said
      not to wait ("Continue with the rest of the plan, do not wait for approval",
      2026-12-14). One commit of its own, so it can be undone alone.
- [x] **Thirteen more `text-muted-foreground/70`** ([section 5](#5-drift-and-gaps)): ten moved
      to `dim-foreground` as the timestamp was, in the same commit and on the same words. The
      other three are states that step 2 replaces with a `Report`.
- [x] **All existing motion is kept:** shadcn's overlays, the sheet's slide and easing, every
      timing and curve in the app. "Keep the motion"; "All existing motion should be kept",
      2026-12-14. Recorded in `style-guide.md`. `--ease-out` is not overridden.
- [x] **Sidebar and `-foreground` variables as references** to the roles they equal. Accepted;
      applied in step 1.
- [ ] **The idle light's ring borrows `--ring`** (the guide's `n-600` on Obsidian). A role of
      its own only if the two must ever differ.
- [ ] **`success` on a copied check mark** (the viewer, a code block): Overlord's control, a
      post's colour.
- [ ] **`UnavailableQuote`:** Overlord's words and an icon, inside a post. Left as it is here,
      since the devices stop at the post.
- [ ] **The explicit veil** (0.10): the blur's 8% and the label as a `type-label` on a badge's
      fill are the build's, the maker having named neither; so are the icon, place and size of
      the button that hides media again (0.34). See the style guide's "Decisions needed".
- [ ] **The translate button** (0.11): the `languages` icon, its place at the end of the
      author line, one look for both texts and the tooltip's wording are the build's. See the
      style guide's "Decisions needed".
- [ ] **The stock card** (0.13): the card's layout, the figures' roles, the chart's line, fill,
      height and three colours, the change left uncoloured, the still placeholders and the
      card's missing hover fill are the build's. See the style guide's "Decisions needed".
- [ ] **The repository card** (0.32): its layout, the dot's hairline, the square pictures of
      organizations and the shared header of several stars are the build's. See the style
      guide's "Decisions needed".
- [ ] **The profile preview** (0.19): when it opens and closes, the card's width and order, the
      avatar's ring, the counts as figures and the three lines for a failed lookup are the
      build's. See the style guide's "Decisions needed".
- [ ] **The parent post preview** (0.20): the card's width, its place and side, its scrolling and
      its four lines are the build's. See the style guide's "Decisions needed".
- [ ] **The like animation** (0.30): its size, its fade and how many play at once are the
      build's. See the style guide's "Decisions needed".
- [ ] **The 10 px tags** (`TermsInput`'s joiner, the gallery's badge, a user badge's tag):
      `type-label`, or left.
- [ ] **The check in `pnpm verify`.**

## Not verified

- The six steps are built. All but the chime were looked at in the three themes, on the grid and in the
  phone's deck, in Chromium on a development machine: not on the second monitor, and not in
  Firefox or Safari. A failing feed and an empty list were shown by rewriting what the server
  sent the browser, not by a feed that failed; so were a starting feed's ring and the light's
  fade from live to failing. Forced colours were not looked at. The tally was lit by a demo
  feed's own arrivals, let through one at a time, and its opacity read frame by frame: 1 by
  200 ms, 0.5 at 2640 ms, gone by 4200 ms; relit while fading at 0.51 it rose to 1 in about
  40 ms without dipping; under reduced motion it was 1 until 3800 ms and off by 4150 ms; with
  the document reporting itself hidden it did not light. A relight during the hold is covered
  by a unit test only. The sheet
  (`design-system/index.html`) uses the same variables in plain CSS, without Tailwind.
- The marks were looked at in the sidebar (collapsed and expanded, Obsidian and light) and in
  the phone's header. The favicon was not looked at in a tab strip, the `apple-touch-icon` not
  on a home screen, and no desktop notification was raised to see its icon: the files are
  served, the links are in the page, and the summary's icon is tested.
- The chime was measured, not heard: rendered by the app's code to a buffer, it is two tones
  of 1200 Hz peaking at 0.174, audible for 170 ms, with silence between them; the reference
  file (`identity/sound/chime-proposed.wav`) peaks at 0.173 and is audible for 167 ms.
- The stock card was looked at with the demo's made-up assets, in the three themes, on the grid
  and in the phone's deck, in Chromium on a development machine: loading, a day up, a day
  down, an asset without a price and a rate limit, the last three by rewriting what the
  server sent the browser. Its contrast is computed, not observed. A flat day's grey line was
  not looked at. Forced colours, Firefox and Safari were not looked at.
- The repository card and the rows of GitHub's activity were looked at with a real account's
  feed, in Chromium on a development machine: in the three themes, at a widget's default and
  smallest widths and in the phone's deck, with the profile preview over them. The dot's contrast
  against the surfaces was not computed: it is any colour GitHub picks, and tells nothing alone.
  Forced colours, Firefox and Safari were not looked at.
- The profile preview was looked at with the demo's and X's accounts, in headless Chromium on a
  development machine: in the three themes, loading, whole, without a banner, unavailable and
  rate limited (the last two by rewriting what the server sent the browser), by the keyboard,
  in a 340 px window and by touch. Its contrast is computed, not observed. No screen reader
  was listened to. Forced colours, Firefox and Safari were not looked at.
- The parent post preview was looked at likewise with the demo's posts and X's: in the three
  themes, loading, with a gallery, an explicit picture and a poll, taller than its room,
  unavailable and rate limited (what the server sent rewritten for most), by the keyboard and in a
  390 px window. Its contrast is computed, not observed. No screen reader was listened to. Touch,
  forced colours, Firefox and Safari were not looked at.
- Contrast is computed from the hex values, not observed, and not on the second monitor or an
  OLED panel.
- The sheet is a mock-up: its widget is drawn by hand from the roles, not rendered by the app.
- Counts are from text searches and are approximate.
- Whether `cn` can be configured to accept `text-title` was not looked into; `type-*` avoids
  the question.
- The ticks' drawing (a pseudo-element masked to the corners) works in the sheet, in Chromium.
  It has not been tried in the app, beside gridstack's handles, or in Firefox and Safari.
- Performance of the ticks, the light and the tally: none of them is built, so nothing is
  profiled. Step 1 changes values only.

## Version history

| Version | Date | Changes |
|---|---|---|
| 0.1 | 2026-12-14 | First draft, from style guide 0.1, identity 0.5 and an audit of `web/src` at `73d209d`. Not signed off. Nothing applied. Decided the same day: all existing motion is kept, so `--ease-out` and `--motion-fast` are not declared. |
| 0.2 | 2026-12-14 | Step 1 (colour) applied. Obsidian's `--input` raised to `n-600`. shadcn's dark fills on `--input` moved to `muted` in five primitives. Found while building: two `syntax-*` colours at or under 4.5 on the new `--muted`, thirteen more uses of opacity on a text role, and a `ThemePreview` with no values to redraw. |
| 0.3 | 2026-12-14 | Step 2 (type) applied. Ligatures are turned off inside the mono styles, since the `font` shorthand resets them. A poll's figures are `muted-foreground`, on a fill. Two `syntax-*` colours raised and ten uses of opacity on text moved to `dim-foreground`, without a ruling, on "do not wait for approval". |
| 0.4 | 2026-12-14 | Step 3 (the frame) applied. The ticks are background layers under a transparent border, not a pseudo-element: the frame clips its contents. The body reports its feed's status to the frame through a context. |
| 0.5 | 2026-12-14 | Step 4 (the chime) applied. |
| 0.6 | 2026-12-14 | Step 5 (the tally) applied, as an element beside the frame, lit by the widget and not by `notifier`. |
| 0.7 | 2026-12-14 | Step 6 (the marks) applied, as inline components. The phone's header keeps the dashboard's name beside the wordmark. The README and a manifest are left, outside the six steps. |
| 0.8 | 2026-12-15 | The live light has three colours and a tooltip that counts down to what is due; `--success` is a role of the frame for it. |
| 0.9 | 2026-12-19 | An X Search widget can mark its search's words in its posts (text, names and handles): a blue fill (`info` at 40%; grey at first, which the maker found too faint) under `foreground` text, its contrast computed on the three themes. |
| 0.10 | 2026-12-22 | Media its source marks explicit is blurred under the word "Explicit" until it is clicked, in galleries and the viewer, unless the dashboard's "Blur Explicit Media" is off: `explicit-veil`, `explicit-box` and `ExplicitLabel`. A `filter` on the media, no `backdrop-filter`, no new colour, no motion. |
| 0.11 | 2026-12-22 | A post that comes with a translation shows it in place of its text (`PostText`) while the dashboard's "Translate Posts" is on, and has `TranslateButton`, a ghost icon button at the end of its author line that switches it and whose tooltip says what it was translated from. No new token, and no label inside the post. |
| 0.12 | 2026-12-22 | The mini player (`kit/MiniPlayer`): a video, a broadcast, a Space or an animated image plays on in a small player afloat over the dashboard, handed over by the viewer's Pop out; a Space always plays there. A fourth layer value, `z-40`, between the page and shadcn's overlays. `popover` on a hairline, the video tile's floating controls and their 120 ms fade: no new colour, type style or token. |
| 0.13 | 2026-12-22 | A post that names a traded asset shows a stock card (`kit/StockCard`, `kit/StockChart`): a shadcn `Item` with the asset, its price and change as figures, and the day's chart drawn by shadcn's `Chart`, a 26th primitive, loaded on demand. The line is `success`, `destructive` or `muted-foreground`, its contrast computed on the three themes; the change's text takes no colour. `skeleton` has its first user, without its pulse. No new token, role or type style. |
| 0.14 | 2026-12-22 | A thread (posts one author wrote one after another, each a reply to the last) shows as one post, in the order it is read: the first post as any post, each post after it in the text's column with no avatar, author line, "Replying to" line or rule above it, its age and translation button at the end of its metrics' row, 12 px from the post before it. No new token, role, type style or component. |
| 0.15 | 2026-12-25 | A post shows its source's disclosures, such as "Made with AI" (`kit/Disclosures`): one line in `text-xs text-muted-foreground` below its text and gallery. No new token, role or type style. |
| 0.16 | 2026-12-25 | A post names the people tagged in its media (`kit/TaggedPeople`): one line in `text-xs text-muted-foreground` right below its gallery. No new token, role or type style. |
| 0.17 | 2026-12-25 | A link in a post's text or a list row's description is `info` in place of an underline (`kit/RichSpans`), its contrast computed on the three themes. No new token, role or type style. |
| 0.18 | 2026-12-25 | A count in a post's metrics row rolls when it is updated (`kit/RollingCount`), over the dashboard's `arrival_ms`, while "Animate New Items" is on. No new token, role or type style. |
| 0.19 | 2026-12-25 | Resting on a person's name or an `@mention` in a post previews their profile (`kit/ProfilePreview`): a card with shadcn's `HoverCard`, a 27th primitive, opened by Overlord's own rules, its contrast computed on the three themes. `popover` with the popover's motion. No new token, role or type style. |
| 0.20 | 2026-12-25 | Resting on the "Replying to" line above a post previews the post replied to (`kit/PostPreview`), in the card the profile preview is drawn in (now `kit/HoverPreviewCard`), its contrast computed on the three themes. No new primitive, token, role or type style. |
| 0.21 | 2026-12-25 | An animated image has a video's controls in the media viewer (`kit/AnimationControls`): play/pause or Replay, a frame back and on, a seek slider with a position a frame, the frame shown of how many, the speed menu and the format's badge. The buttons, slider, menu and `type-figure` a video's row has: no new primitive, token, role or type style. |
| 0.22 | 2026-12-25 | The media viewer has a loop button for videos and animated images (`kit/LoopButton`), told by its icon (`repeat`, `repeat-off`). On a narrow panel a video's time and slider stand over its buttons, which had no room for one more. No new primitive, token, role or type style. |
| 0.23 | 2026-12-25 | A post that was edited has a pencil at the end of its author line (`kit/EditHistoryLink`), the button a "Replying to" line ends with. No new primitive, token, role or type style. |
| 0.24 | 2026-12-25 | A parent post preview whose post has a translation shows `TranslateButton`, as a post in a feed does. No new primitive, token, role or type style. |
| 0.25 | 2026-12-25 | The banner and the avatar of a profile preview, and the avatar of a parent post preview, open in the media viewer. No new primitive, token, role or type style. |
| 0.26 | 2026-12-25 | The numbers of a profile preview's two counts are links. No new primitive, token, role or type style. |
| 0.27 | 2026-12-25 | Pointing at an emoji in a text shows its name in a tooltip (`emoji/EmojiTooltip`), drawn as every tooltip is. No new primitive, token, role or type style. |
| 0.28 | 2026-12-25 | An organization's badge opens the organization's profile preview in place of its tooltip. No new primitive, token, role or type style. |
| 0.29 | 2026-12-26 | A hashtag, and a list row's title, may have a small picture after it (`kit/TextIcon`), an emoji's size. No new primitive, token, role or type style. |
| 0.30 | 2026-12-26 | The likes of a post that names a campaign may play their source's animation (`kit/MetricAnimation`), once, over the heart. No new primitive, token, role or type style. |
| 0.31 | 2026-12-26 | A video in the media viewer has buttons that skip back and on 15 seconds (`rewind`, `fast-forward`). With two more buttons in the row, its time and slider stand over them on a panel narrower than 36 rem, no longer 28. No new primitive, token, role or type style. |
| 0.32 | 2026-12-26 | GitHub's activity shows a repository as a card (`github/RepositoryCard`), its language with a dot in GitHub's colour, the one literal colour there is; one person's stars next to each other share a header. No new primitive, token, role or type style. |
| 0.33 | 2026-12-27 | The logo of a stock card opens in the media viewer, so its name is the link in place of the whole card, as on a repository card. No new primitive, token, role or type style. |
| 0.34 | 2026-12-27 | Explicit media that was revealed has a small button on its tile that blurs it again (`kit/HideButton`), drawn as the tile's badges are. No new primitive, token, role or type style. |
| 0.35 | 2026-12-27 | A poll's votes and their total roll when they are updated (`kit/RollingCount` in `kit/PollResults`). No new primitive, token, role or type style. |
| 0.36 | 2026-12-28 | A post that was deleted at its source has a `destructive` border at its start and a trash can on its author line (`kit/DeletedMark`). No new primitive, token, role or type style. |
| 0.37 | 2026-12-28 | GitHub's activity shows an account that was followed as a card (`github/AccountCard`), in the frame of the repository card. No new primitive, token, role or type style. |

**Sign-off:** none yet.
