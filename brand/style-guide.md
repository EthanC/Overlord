# Overlord — Style guide

**Version:** 0.34 (draft) · **Date:** 2026-12-28 · **Owner:** ethanc, the maker
**Inputs used:** `AGENTS.md`, and the app as it is on `main`.
**Status:** a draft for the maker's review. It becomes 1.0 at sign-off. It adds no rule of
look or wording of its own: the three places where it had
to pick are listed under [Decisions needed](#decisions-needed).

**Format.** This file is the reference. [`style-guide/index.html`](style-guide/index.html),
rendered as [`style-guide/style-guide.png`](style-guide/style-guide.png), is a view of it: the
values as swatches and specimens, and the dos and don'ts drawn.

## Using this guide

It holds the rules and the values, so that work on Overlord's look or words needs no other
document open.

Three marks are used throughout:

- **Decided:** the maker's choice, on the date given. Text in quotation marks is the maker's.
- *Proposed:* drafted from those choices and not confirmed.
- **In the app:** whether the app does it today. The identity's six steps are applied to the app (2026-12-14): colours, type, corner ticks and
  live light, chime, tally, marks. The README follows (2026-12-21). The table below says what is left: a manifest
  and the copy pass.

**Quick links:** [Logo files](#files) · [Colour values](#3-colour) · [Type scale](#scale) ·
[The three checks](#the-three-checks) · [Dos and don'ts](#9-dos-and-donts)

## What is true today

| Element | Status | In the app today |
|---|---|---|
| Mark, wordmark, lockups | **Decided**, and the built files signed off (2026-12-14): "Built logos are approved". | Yes (2026-12-14): the favicon, the sidebar's mark and lockup, the phone header's wordmark, the app icons. Not the README. |
| Amber `#FFB000`; gold for the metal; red for a failing feed; `warning` out of the chrome | **Decided** | In part (2026-12-14). `app.css` has `--signal`, `--tick` and `--dim-foreground`, and `warning` is out of the chrome: the bell is `bell-minus`. Gold draws the corner ticks, amber the tally and a stalled feed's light (2026-12-15). |
| Neutral scale, roles, the light theme | Values accepted with the plan for applying them (2026-12-14) | Yes (2026-12-14). `app.css` holds the scale and the roles of the three themes. |
| JetBrains Mono; mono for a post's timestamp and counts | **Decided** | Yes (2026-12-14). Timestamps, counts, a poll's figures, player times and error and empty lines are JetBrains Mono. |
| Type scale, tracked capitals | Accepted with the plan for applying it (2026-12-14) | Yes (2026-12-14). Widget titles, the dashboard's name and section headings are 11 px capitals, set by `text-transform`; a rename shows the title as typed. |
| Corner ticks, live light (steady) | **Decided** in kind; drawing *proposed*. The light's three colours and tooltip: **decided**, 2026-12-15 | Yes (2026-12-14), as proposed: every frame has the four ticks, and a widget with a feed has the light after its title. Green, amber and red since 2026-12-15. |
| The tally | **Decided:** to be built | Yes (2026-12-14): a widget whose bell is on lights for 4 s when a post arrives. |
| The chime (1200 Hz, twice) | **Decided** | Yes (2026-12-14): `notifications/sound.ts`. |
| Motion tokens | *Proposed* | In part: the arrival slide and its easing exist, `--motion-slow` times the live light, and `--motion-instant` and `--motion-tally` the tally. |
| Existing motion | **Decided:** kept as it is | Yes. It is the app as it stands. |
| Voice | **Decided** by interview | No. The copy is conversational; the rate-limit line is the maker's since 2026-12-15. |
| The noun, "observation deck" | **Decided** | Yes (2026-12-21): the README's opening line. |
| Core belief, positioning statement, trueline | **Decided:** confirmed as written (2026-12-14) | Not applicable: none is published. |
| Explicit media, blurred until clicked | **Decided** in kind (2026-12-22); drawing *proposed* | Yes (2026-12-22): galleries and the media viewer, and a dashboard setting that turns it off. |
| A post's translation, in place of its text | **Decided** (2026-12-22): the source's translations, a dashboard switch, a button on the post, the language in its tooltip. The button's icon and place *proposed* | Yes (2026-12-22): posts and quoted posts from X and the demo, a dashboard setting that turns it off, and a button on each such post. |
| A stock card on a post that names a traded asset | **Decided** in kind (2026-12-22): the source's card, drawn with shadcn components, its price asked when it shows. Drawing *proposed* | Yes (2026-12-22): posts from X and the demo, and a widget setting that turns it off. |
| A person's profile, previewed at their name in a post | **Decided** in kind (2026-12-25): with the banner, and no switch. Drawing *proposed* | Yes (2026-12-25): names and `@mentions` in posts from X and the demo. Since 2026-12-26, people in GitHub's activity. |
| A repository card in GitHub's activity | **Decided** (2026-12-26): GitHub's own colour for a language's dot. The rest of the drawing *proposed* | Yes (2026-12-26): what a followed person starred, created or forked. |

---

## 1. Story

### What Overlord is

> Overlord is an observation deck: live, read-only feeds on a grid, for a second screen.

**Decided** (the noun, 2026-12-14). "Observation deck" is a metaphor and the interface has
none, so it is used in one place: this line, at the head of the README. Inside the app the fixed
vocabulary stands ([Vocabulary](#vocabulary)).

Overlord is one person's tool: "a purpose-built passion project for myself". It has no company
and no team, "and it will never have" one. This guide exists to give that tool one look and one
manner of speaking. It is not a plan to win anybody.

### Core belief

> You understand a community by being part of it, on and off the clock. Overlord keeps the fan
> in the room while the developer gets on with the work.

**Decided:** drafted from the interviews, confirmed as written on 2026-12-14.

### Origin

TweetDeck was "a solid experience that met my needs". It was renamed and paywalled, and its
place in the maker's routine was taken by an unmaintained browser extension. One morning the
extension loaded forever: it depended on its maintainer's personal website, which was down. The
maker spent the day checking X by hand and "felt blind". A first attempt at a replacement,
designed as a service for many users, had been dropped. The second was built "for me first and
foremost", and "rebuilt the experience that I desired from the ground-up with more than I had
originally."

**Decided: no story is told.** The app and the README state facts in the product's voice. The
story above is on file for whoever asks, and appears nowhere else.

### Mission and vision

None is written, and none is to be invented. The nearest things, in the maker's words:

- **The test of failure:** "If someone who isn't equipped with such a tool manages to see a
  post before me, on multiple occasions [...] Overlord has failed."
- **The picture of success:** "it's still a part of my daily routine, operating smoothly in
  the background as it intends to, keeping me informed without the need for regular
  interaction."

### Position

**First to know** (**decided**). Whoever runs Overlord sees the post before anyone who does
not. The claim is relative, "before anyone without such a tool", and is never a latency
figure. It rejects completeness, archives, analysis and engagement.

**Positioning statement** (**decided:** confirmed as written, 2026-12-14):

> For a developer who is a fan of the game they work on (today, one person) who needs to know
> what the community is saying as it happens, without spending working attention on it,
> Overlord is the always-on second-screen feed of community activity that shows filtered posts
> the moment they arrive, so a glance, or a change at the edge of vision, is enough. Unlike X
> Pro, the TweetDeck extension, the official clients, listening suites and Discord webhooks, it
> only observes, expects most of what it shows to go unread, and belongs to the person running
> it.

It was drafted before the position was chosen and describes how Overlord is used: the ambient
tier, where most of what is shown goes unread. Speed is in it as "the moment they arrive".

**Trueline** (**decided:** confirmed as written, 2026-12-14):

> Overlord is the only live view of a game's community built by the fan who has to watch it.

The core belief, the positioning statement and the trueline brief work on Overlord. None is
published: there is no story, tagline or pitch in the app or the README.

### Values, as behaviour

| Value | What it means in the product |
|---|---|
| Real time before everything | Posts appear as they arrive. Without that, Overlord is "no longer more valuable to me than the official client experience". |
| Filter, then show | "It's all about the Filters." The whole is "far too vast for any single person to digest"; the work is cutting it into streams. |
| Two kinds of attention | A feed is watched in passing or "treated as critical". Only the second may interrupt, and only because it was told to. |
| Present as it is | "Overlord never analyizes or interprets, it presents as-is and leaves everything else to the observer." |
| Set and forget | "A single click every morning to open in a tab on the second monitor - that's it." Feeds and filters are touched "a few times per year". |
| Owned by its user | Built by the maker, to the maker's taste, the maker's to repair and extend. |

Three rules follow, and every later section applies them:

1. **Deliver, don't comment.**
2. **Do one job and step aside.**
3. **Always moving, never demanding.**

### Associations

What the look and the words should leave behind: first to know; always on, never still;
observation only; built by the person who uses it; says nothing.

The feeling the look is built for is **the vantage**: standing above the field with the whole
picture in view. It is height and view. It is not command, targeting or force.

### Audience

- **Primary:** the maker. A developer who was a fan of the game before the job and stayed one:
  "I was and always will be a fan of our game before I am a developer".
- **Secondary:** Shaun, the one other person named: "a less technical version of myself with
  similar goals and intentions", with no interest in how any of it works. For anyone but the
  maker Overlord is "a nice-to-have": "a feed that stays broken until my return is acceptable".
- **Not for:** anyone whose use differs from the maker's ("too many feature requests, niche bug
  reports, or use-cases that I simply don't have a desire to support"), anyone who needs
  convincing, anyone who needs it reliable in the maker's absence.

### What Overlord is not

- **A place to engage.** "It is for observation only." Read-only is a principle, not a gap.
- **A pundit.** No analysis, interpretation, score, sentiment or ranking of its own.
- **A product.** Nobody is persuaded: "I am not going to try and convince them otherwise."
- **A tool for everyone.** "Overlord is built for me first."
- **A military tool.** "It's not a military tool by any means." Hints in the look; never in
  the words.
- **A hero.** The person watching is Overlord; the tool is where they stand. The credit stays
  with the person.

### The name

Overlord: the one who oversees, and a nod to a character in the Call of Duty franchise.
Nothing of that character or of the franchise's insignia is ever drawn, quoted or placed beside
the name. In text it is "Overlord": not "OVERLORD" (capitals belong to the wordmark), not "the
Overlord" (*proposed*).

---

## 2. Logo system

**Decided** 2026-12-14: "let's use Round 4 treatment C for
the mark and Round 4 Orbitron 500 for the wordmark". The built files are signed off: "Built logos are approved".

![The horizontal lockup](identity/logo/png/lockup-horizontal-800.png)

### The mark

![The mark at 256 px](identity/logo/png/mark-256.png)

A scope with a graticule: a ring in four arcs, a thin second arc outside it on the left, a fine
range ring inside, a crosshair of needles through the gaps, a beam of light sweeping to two
o'clock, and a point at the centre. The beam is the tool looking, and it is the light: live.

**One drawing at every size.** The same file serves 16 px and 512 px. Nothing is removed for
small sizes or added for large ones. In a browser tab the fine parts are a trace, and the ring,
the beam and the point carry it.

### Construction

On a 32-unit square, centred at 16, 16. Angles are clock positions.

| Part | Drawing | Colour |
|---|---|---|
| Face | disc, radius 15.5 | black, always |
| Needles | four, at 12, 3, 6 and 9 o'clock: 0.75 wide to radius 12.5, tapering to 0.15 at radius 15.6 | gold metal |
| Inner ring | radius 5.6, stroke 0.6, at 80% | gold metal |
| Ring | radius 10.2, stroke 1.6, four arcs, a gap of 13° at each needle | gold metal |
| Outer arc | radius 13.1, stroke 0.75, left side only (6 to 12 o'clock), same gaps | gold metal |
| Beam | the sector from 12 to two o'clock (62°), radius 13, fading from its leading edge and toward the centre | amber `#FFB000` |
| Leading edge | a line of 0.75 from the centre to radius 13, at two o'clock | amber |
| Point | a dot, radius 1.35 | amber |

The metal is one gradient laid across the whole drawing, top left to bottom right
([Gold](#gold-the-metal)). There is no glow, blur or shadow.

### The wordmark

`OVERLORD` in Orbitron, weight 500, capitals, tracked 0.26 em. It exists only as outlines
(`wordmark.svg` and the lockups), so the app loads no font for it. It takes `currentColor`:
near-white on dark, near-black on light. Orbitron sets this one word and nothing else.

### Variants

| Variant | Use | Build |
|---|---|---|
| Mark | Wherever space is square or small | As above |
| Horizontal lockup | The default wherever the name is wanted | Mark, 10 units of space, a hairline (0.5 wide, the wordmark's colour at 35%), 10 of space, the wordmark at a capital height of 8.5, centred on the mark |
| Stacked lockup | A square space large enough for the name | Mark at twice the size, 10 of space, the wordmark at a capital height of 9, centred. No hairline |
| Wordmark | Beside something that already shows the mark | |
| Favicon | The browser tab | The same drawing, cropped to the outer arc's reach (radius 13.75) |
| App icon | Anything the system masks | The same drawing on a black square, inside the centre 80%, no rounding |

There is no monogram: the mark is the O. There is no tagline.

### Sizes and space

| | Rule |
|---|---|
| Minimum size, mark | 16 px |
| Minimum size, lockups | 24 px high |
| Clear space, mark | A quarter of the mark's width on every side |
| Clear space, lockup | The wordmark's capital height on every side |
| Print | Not in scope: no size in millimetres, no CMYK, no Pantone |

### Colour treatments

| Treatment | File | Where |
|---|---|---|
| Full: gold metal and amber on the black face | `mark.svg`, `lockup-*.svg` | Everywhere it can be. One file serves dark and light pages: the face is a screen and stays black. |
| Flat gold | `mark-flat.svg` | Where a gradient cannot be used. `gold-400` in place of the metal. |
| One colour | `mark-mono.svg`, `lockup-horizontal-mono.svg` | Where there are no tints. `currentColor`; the face is open and the beam is solid. |
| Wordmark on dark / on light | `lockup-*.svg` / `lockup-*-light.svg` | The wordmark is near-white or near-black. It is never gold or amber. |

### Forbidden

1. It does not turn. No rotating beam, pulse or loading animation made of it.
2. Nothing is removed for small sizes or added for large ones.
3. The face is never any colour but black.
4. The light is the beam, its edge and the point. The metal is never amber; the light is
   never gold.
5. No glow, blur or shadow.
6. Nothing in the centre but the point: no target ring, no bracket.
7. No mirroring, rotating or stretching.
8. Not inside a post, and not on a picture or a video.
9. The wordmark is not reset in another face, weight or tracking, and Orbitron sets no other
   word.
10. No tagline or noun locked up with it, and nothing of the Call of Duty character or the
    franchise's insignia beside it.
11. No radar, sweep, scope, beam or reticle is drawn anywhere else in Overlord. The subject is
    the mark's alone.

### Files

All in `brand/identity/logo/`.

| File | Use |
|---|---|
| `mark.svg` | Sidebar (24 px), avatars, any square space |
| `mark-flat.svg` | No gradients available |
| `mark-mono.svg` | One colour |
| `lockup-horizontal.svg`, `-light.svg`, `-mono.svg` | README (40 px high), expanded sidebar (24 px high) |
| `lockup-stacked.svg`, `-light.svg` | Square spaces |
| `wordmark.svg` | The phone's header |
| `favicon.svg`, `png/favicon-{16,32,48}.png` | Browser tab |
| `app-icon.svg`, `png/app-icon-{180,192,512}.png` | Notifications, home screen |
| `png/mark-256.png`, `png/lockup-horizontal-800.png`, `png/lockup-horizontal-light-800.png` | Where an SVG cannot be used |

---

## 3. Colour

The amber, gold, the red failing state and `warning` leaving the
chrome are **decided**; the neutral values and roles were accepted with the plan for applying
them (2026-12-14) and are in the app. Contrast figures are WCAG 2.1 ratios, computed.

The system is black, one scale of cool greys, one metal and one light.

**Hierarchy.** Black is most of every screen. Greys carry everything that is read. Gold is a
few lines on each frame. Green is one dot on each working feed. Amber is now and then one frame,
and the dot of a feed held up. Red is there only while something is broken. Every other colour
on the wall belongs to a post.

### Amber: the light

| Token | Hex | RGB | HSL | OKLCH | On black | On white |
|---|---|---|---|---|---|---|
| `signal` | `#FFB000` | 255 176 0 | 41 100% 50% | 0.812 0.170 76 | 11.46 | 1.83 |
| `signal-on-light` | `#9B6500` | 155 101 0 | 39 100% 30% | 0.552 0.118 73 | 4.26 | 4.94 |
| `signal-foreground` | `#000000` | | | | | 11.46 on `signal` |

Amber appears in three places and nowhere else:

1. **The mark's beam.**
2. **The live light:** a 6 px dot in a widget's header, amber while its feed is stalled: held up,
   not broken (a rate-limit, a lost connection).
3. **The tally:** the frame of a feed marked critical, lit when a post arrives, then fading.

On the wall a lit frame means this just arrived, and an amber dot that the feed is held up. Until
2026-12-15 the dot meant live; the maker's decision that day: "Green: Active/working", "Amber:
Stalled/warning, for example when ratelimited", "Red: Error", each with a tooltip. It is never a
link, a selection, a button, an icon, a badge of Overlord's own, a source's colour or text. A
fourth use is a decision ([Maintenance](#maintenance)), not a pull request.

### Gold: the metal

Gold is what the instrument is made of. It means nothing and never changes. Two uses: the
mark's linework, and the corner ticks of every frame. It is never text, an icon, a hairline, a
button or anything in a post.

| Token | Hex | OKLCH | On black | On white |
|---|---|---|---|---|
| `gold-50` | `#FDF6D8` | 0.97 0.040 96 | 19.35 | 1.09 |
| `gold-100` | `#F7E8AF` | 0.93 0.075 95 | 17.12 | 1.23 |
| `gold-200` | `#F1D67B` | 0.88 0.115 93 | 14.64 | 1.43 |
| `gold-300` | `#E7BF4A` | 0.82 0.140 90 | 11.95 | 1.76 |
| `gold-400` | `#D6AB32` | 0.76 0.140 88 | 9.73 | 2.16 |
| `gold-500` | `#B58B22` | 0.66 0.125 85 | 6.68 | 3.14 |
| `gold-600` | `#906B17` | 0.55 0.105 82 | 4.30 | 4.88 |
| `gold-700` | `#6B4C0E` | 0.44 0.085 79 | 2.67 | 7.88 |
| `gold-800` | `#47310B` | 0.33 0.060 77 | 1.71 | 12.27 |
| `gold-900` | `#251804` | 0.22 0.040 75 | 1.21 | 17.34 |

```css
--gold-polished: linear-gradient(135deg, #6B4C0E 0%, #D6AB32 16%, #F7E8AF 32%, #E7BF4A 44%,
	#906B17 60%, #D6AB32 78%, #F1D67B 91%, #B58B22 100%);
```

| Where | Gold |
|---|---|
| The mark's linework | `gold-polished`, one gradient across the whole drawing |
| The mark where a gradient cannot be used | Flat `gold-400` |
| Corner ticks (`--tick`) | Flat `gold-400`; `gold-500` on light surfaces |

Only `gold-400` and `gold-500` are used flat. The other steps are the gradient's stops.

Gold and amber are 12° of hue apart and nearly the same brightness (1.18:1), so nothing
depends on telling them apart. Gold is always a line on a frame. Amber is always a dot, a beam
or a lit frame.

### Neutrals

Cool greys: hue 255, chroma at most 0.015.

| Token | Hex | RGB | HSL | OKLCH | On black | On white |
|---|---|---|---|---|---|---|
| `n-0` | `#000000` | 0 0 0 | 0 0% 0% | 0 0 0 | 1.00 | 21.00 |
| `n-50` | `#090A0C` | 9 10 12 | 220 14% 4% | 0.145 0.005 264 | 1.06 | 19.80 |
| `n-100` | `#121416` | 18 20 22 | 210 10% 8% | 0.190 0.005 248 | 1.14 | 18.46 |
| `n-200` | `#1C1E22` | 28 30 34 | 220 10% 12% | 0.235 0.008 264 | 1.26 | 16.69 |
| `n-300` | `#282C30` | 40 44 48 | 210 9% 17% | 0.291 0.009 248 | 1.49 | 14.06 |
| `n-400` | `#3C4046` | 60 64 70 | 216 8% 25% | 0.370 0.012 258 | 2.01 | 10.43 |
| `n-500` | `#585E66` | 88 94 102 | 214 7% 37% | 0.479 0.015 256 | 3.21 | 6.55 |
| `n-600` | `#6E747C` | 110 116 124 | 214 6% 46% | 0.557 0.014 256 | 4.45 | 4.72 |
| `n-700` | `#878D94` | 135 141 148 | 212 6% 55% | 0.641 0.013 252 | 6.27 | 3.35 |
| `n-800` | `#A0A5AC` | 160 165 172 | 215 7% 65% | 0.720 0.012 257 | 8.47 | 2.48 |
| `n-900` | `#DBDEE2` | 219 222 226 | 214 11% 87% | 0.899 0.006 255 | 15.56 | 1.35 |
| `n-950` | `#EEF0F3` | 238 240 243 | 216 17% 94% | 0.954 0.005 258 | 18.39 | 1.14 |
| `n-1000` | `#FFFFFF` | 255 255 255 | 0 0% 100% | 1 0 0 | 21.00 | 1.00 |

On black: `n-600` and up pass AA for text, `n-500` and up pass for graphics and control
boundaries, and everything below `n-500` is a surface or a divider that carries no information
alone.

### Roles (Obsidian, the home theme)

The names are the shadcn variables already in `app.css`: applying this changes values, not
components.

| Variable | Value | Use | On black |
|---|---|---|---|
| `--background`, `--card`, `--sidebar` | `n-0` | The wall, widgets, sidebar | |
| `--popover` | `n-100` | Menus, dialogs: a step above | |
| `--foreground` | `n-950` | Post text, names, titles | 18.39 |
| `--muted-foreground` | `n-800` | Handles, descriptions, icons at rest | 8.47 |
| `--dim-foreground` *(new)* | `n-700` | What the machine reports at rest: timestamps, counts, a report's label | 6.27 |
| `--muted`, `--secondary` | `n-200` | Fills: inline code, bars, skeletons | |
| `--accent` | `n-300` | Hover | |
| `--border` | `n-300` | Hairlines: frames, dividers | 1.49 |
| `--tick` *(new)* | `gold-400` | Corner ticks | 9.73 |
| `--input` | `n-600` | Control boundaries. Never a fill | 4.45 |
| `--ring` | `n-600` | Focus ring | 4.45 |
| `--primary` / `-foreground` | `n-900` / `n-100` | The one filled button | 13.6 between them |
| `--sidebar-primary` | `n-900` | Replaces shadcn's default blue. The palette has no blue | |
| `--signal` / `-foreground` *(new)* | `#FFB000` / `#000000` | The three uses of amber | 11.46 |

`--input` was `n-500` in this guide's first draft: 3.21 on the wall, and 2.82 on a menu
(`n-100`), where the icon picker's search box and the date picker are. `n-600` passes on both
(4.45, 3.91).

### Semantic colours

shadcn's, unchanged. They are not brand colours.

| Token (dark) | Hex | On black | Where it may appear |
|---|---|---|---|
| `destructive` | `#FF6467` | 7.27 | A failing feed: its light, and the label and outline of the error it states. Destructive actions and a form field the server refuses. The border of a [deleted post](#deleted-posts) (**decided**, 2026-12-28). |
| `warning` | `#FE9A00` | 9.84 | Inside posts only: a note's tone, a badge's tone. |
| `success` | `#00C950`; light `#16A34A` | 9.47 | A working feed's live light (**decided**, 2026-12-15). Otherwise inside posts only. |
| `info` | `#51A2FF`; light `#155DFC` | 7.96 | Inside posts and list rows only: a note's tone, a badge's tone, a link in the text or in a list row's description (**decided**, 2026-12-25), the fill under what a search found. |

- **A failing feed is red** (**decided**). The light turns `destructive`, and so do the label
  and outline of the error. The frame does not: a lit frame means an arrival.
- **`warning` is out of the chrome** (**decided**). It is the same colour as `signal` to any
  eye (1.17:1), so a stalled feed's light is `signal`: the chrome has one amber. The one bell that used it is told by shape instead: Lucide's `bell-minus` in
  `muted-foreground` (in the app since 2026-12-14).

### Themes

| Theme | Rule |
|---|---|
| Obsidian | Home. The roles above. Screenshots and every judgement of the look are made here. |
| System, dark | The same roles one step up: the wall `n-50`, widgets and sidebar `n-100`, menus `n-200`. |
| System, light | *Proposed:* working and neutral. Text `n-100`, secondary `n-500`, hairlines `n-900`, ticks `gold-500`, the wall `#F9FAFB`, amber `signal-on-light`. The same three uses. The vantage is a property of the dark wall; the light theme does not attempt it. |

A theme's values are chosen and checked one by one. Dark values are not inverted to make light
ones.

### Pairings

| Pairing | Ratio | Verdict |
|---|---|---|
| `foreground` on `n-0` / on `n-100` | 18.39 / 16.17 | Body text. AAA. |
| `muted-foreground` on `n-0` / on `n-100` | 8.47 / 7.45 | Secondary text. AAA. |
| `dim-foreground` on `n-0` / on `n-100` | 6.27 / 5.51 | Small mono figures. AA. |
| `signal` on `n-0` / on `n-100` | 11.46 / 10.08 | Graphics. |
| `n-0` on `signal` | 11.46 | Text on amber, if it ever came to that. |
| `signal-on-light` on white / on `#F9FAFB` | 4.94 / 4.72 | Light theme. AA. |
| `n-600` on `n-0` | 4.45 | **Graphics only.** Not text under 18 px. |
| `n-300` on `n-0` | 1.49 | **Hairlines only.** Never the only sign of anything. |
| `signal` on white | 1.83 | **Forbidden.** Use `signal-on-light`. |
| `signal` beside `warning` | 1.17 | **Forbidden** in the chrome: indistinguishable. |
| `success` on `n-0` / on `n-100` | 9.47 / 8.33 | Graphics: the live light. |
| `success` (light) on white / on `#F9FAFB` | 3.30 / 3.15 | **Graphics only.** |
| `signal` beside `success` | 1.21 | Allowed only with a second sign: see below. |
| `signal` beside `destructive` | 1.58 | Allowed only with a second sign: see below. |
| `signal` beside `gold-400` | 1.18 | Allowed only where form differs: a dot against a line. |

### Colour vision

No state is told by hue alone. Under simulated protanopia, deuteranopia and tritanopia, amber
stays bright on black (10.12 to 12.32), does not stay apart from red (1.47 to 1.83), and is
one colour with gold. Green and amber are one colour under protanopia (1.02), and green and red
under deuteranopia (1.05).

| State | Colour | The second sign |
|---|---|---|
| Live | Green dot | A disc, and nothing stated in the widget |
| Stalled | Amber dot | What holds the feed up and when it ends, stated in words (a lost connection: in the tooltip only) |
| Idle, starting | Grey | A ring |
| Failing | Red dot | The error stated in words, under a label that says `ERROR` |
| Arrival on a critical feed | Amber frame | The whole frame lit, a heavier top edge, the newest post moved in |

### Rules

1. Green means working. Amber means held up, or (a whole frame) just arrived; three uses. Red
   means failed, about to destroy something, or (a post's border) deleted at its source.
2. No colour per source, per widget or per dashboard.
3. The chrome is grey. Colour inside a widget's body belongs to the posts.
4. No new colour without a new token, and no new token without a decision. The one exception is
   GitHub's colour for a language, a dot beside its name ([Repository cards](#repository-cards)).
5. No blue, and no second accent.

---

## 4. Typography

JetBrains Mono and mono inside posts are **decided**; the
scale is *proposed*.

### Families

| Role | Family | Weights | Licence | In the app |
|---|---|---|---|---|
| Reading | Inter (variable) | 400, 500, 600 | SIL OFL 1.1 | Yes (`@fontsource-variable/inter`) |
| Machine | JetBrains Mono (variable) | 400, 500 | SIL OFL 1.1 | Yes (`@fontsource-variable/jetbrains-mono`) |
| The wordmark | Orbitron | 500 | SIL OFL 1.1 | Never loaded: outlines in `logo/*.svg` |

All three are open, so no alternative is needed for a context where a licence would not reach.
The interface has no display face and no third family.

### Who speaks in which face

| Face | Speaker | Sets |
|---|---|---|
| Inter | People, and what the user set | Post text, names, handles, quoted posts, link previews, list rows, forms, menus, settings |
| JetBrains Mono | The machine | Timestamps, counts (metrics, votes, "N new", a budget's count), error and empty lines, durations, code. A post's own timestamp and counts included |
| Inter in tracked capitals | The frame | A widget's title, the dashboard's name, a settings section's heading |
| Orbitron | Nobody | The wordmark |

The test: if Overlord measured or generated it, it is mono.

### Scale

Seven steps. There is no hero, heading hierarchy or marketing page, so there are no display
sizes. The base is 14 px.

| Token | Face | Size / line | Weight | Case, tracking | Colour | Use |
|---|---|---|---|---|---|---|
| `text-body` | Inter | 14 / 20 | 400 | | `foreground` | Post text, list titles, form values |
| `text-name` | Inter | 14 / 20 | 600 | | `foreground` | Author names, a quoted article's title |
| `text-meta` | Inter | 12 / 16 | 400 | | `muted-foreground` | Handles in tight rows, descriptions, help text |
| `text-title` | Inter | 11 / 16 | 600 | capitals, +0.12 em | `foreground` | Widget titles, dashboard name, section headings |
| `text-report` | JetBrains Mono | 12 / 18 | 400 | | `foreground` | Error and empty lines |
| `text-figure` | JetBrains Mono | 11 / 16 | 400 | tabular | `dim-foreground` | Timestamps, counts |
| `text-label` | JetBrains Mono | 10 / 12 | 500 | capitals, +0.04 em | `dim-foreground`; `destructive` on an error | The label over an error or empty line ("ERROR · 2:02:31 PM EST": the time in the reader's locale, 12 or 24 hours, with its time zone) |

In the app the four styles that fix face, size, case and tracking together are classes named
`type-title`, `type-report`, `type-figure` and `type-label`: a class named `text-title` would be
read as a colour and dropped (`design-system.md`, "Type"). The token names above stand.

### Rules

1. **One face per speaker.** No Inter for a figure the machine counted. No mono for anything a
   person wrote, a post's own code blocks excepted.
2. **Capitals are a look, not a word.** `text-transform` sets them. The text stays as typed and
   as stored, so a rename, a screen reader and a copy all get the real title.
3. **Tracked capitals only at 10 and 11 px.** Never a sentence, never post text, never a
   button's label.
4. **Figures are tabular** wherever they change in place (`font-variant-numeric:
   tabular-nums`). Inter needs it said.
5. **Ligatures off in mono** (`font-variant-ligatures: none`): `->` joined into one glyph
   rewrites an error line.
6. **Weights 400, 500, 600.** Nothing lighter, nothing bolder.
7. **Nothing under 10 px.** Reading text never under 14 px.
8. **Emoji are Twemoji in posts** and never appear in Overlord's own text.

### Fallbacks

```css
--font-sans: 'Inter Variable', system-ui, 'Segoe UI', Roboto, 'Helvetica Neue', sans-serif;
--font-mono: 'JetBrains Mono Variable', ui-monospace, 'Cascadia Mono', 'SF Mono', Menlo,
	Consolas, monospace;
```

Timestamps and counts are in the first paint, so JetBrains Mono's Latin subset is preloaded
beside Inter's (`TEXT_FONT` in `hooks.server.ts`).

### Forbidden

- Orbitron anywhere but the wordmark.
- A third family, a display face, a condensed or stencil face.
- Faked bold or italic; weights under 400 or over 600.
- Capitals typed into the text, or a title reworded to sound military.
- Mono for post text. Inter for timestamps or counts.

---

## 5. Imagery, devices and icons

### Imagery

Overlord owns no pictures. What a brand usually does with photography and illustration, this
one does with the frame around other people's pictures.

| | Policy |
|---|---|
| Photography, illustration, mascot | None |
| Stock, AI-generated imagery | Banned |
| Empty and error states | A mono line that states the fact. No picture, no icon |
| Backgrounds | Black. No texture, gradient or picture behind the grid |
| Posts | Shown as they are: no tint, filter, duotone or frame of Overlord's. One exception: [explicit media](#explicit-media). A post in another language shows its source's [translation](#translations), one that names a traded asset its source's [stock card](#stock-cards), one its source labels its [disclosures](#disclosures), and one with people tagged in its media [their names](#tagged-people). Resting on a person's name previews [their profile](#profile-previews), over the post and not in it |

### Explicit media

The one filter Overlord puts on a post's media, and the one label of its own it puts inside a post.
**Decided,** 2026-12-22: "When a media item, whether it be an image or video, is marked
explicit, its initial display state in the frontend is blurred with an "EXPLICIT" text over it
- the user must click the media to remove the blur and overlaid text." And 2026-12-27: "after a
media thumbnail marked as explicit is clicked to be revealed, add a small button to the
thumbnail which upon being clicked sets that thumbnail back to hidden/blurred/unrevealed".

| | Rule |
|---|---|
| What is blurred | A picture or a video its source marked explicit, and nothing else: each item of a gallery by its own mark. Overlord judges no picture itself |
| Where | In a post's gallery and in the media viewer, its thumbnails included |
| Until | One click on it, or Enter or Space. Then it is shown as it is, like any other, where it was clicked: the same post in another widget stays blurred. Nothing is kept: the page loaded again blurs it again |
| Hiding it again | A small button on the revealed thumbnail (**decided**, 2026-12-27) blurs it again, and does nothing else. Media nobody had to reveal has none, and the media viewer has none |
| That button *(proposed)* | At the thumbnail's top right, there as long as the media shows: lucide's `eye-off`, 12 px on a 20 px square of the fill the tile's other badges have. No colour. Its tooltip says "Hide image" or "Hide video" |
| The switch | "Blur Explicit Media", a dashboard setting, on at first. Off, nothing is blurred and nothing is labelled |
| The blur *(proposed)* | A blur of 8% of the shorter side of the box the media shows in: enough that no shape reads at any size. No tint, no darkening, no colour of Overlord's |
| The label *(proposed)* | The word "Explicit", once, centred: `label` (10 px mono capitals) on the fill the tile's other badges have. No icon, no colour, no second line |
| Motion | None. The blur is there, then it is not |

It is not a warning of Overlord's and takes no semantic colour: the source said what the
media is, and Overlord says so in one word.

### Translations

A post written in another language shows in English where its source has a translation
of it. Overlord puts no label on it: a button on the post switches it, and the button's
tooltip says what it was translated from. **Decided**, 2026-12-22, in the maker's words:

- "sourcing the translation from X itself rather than a third party", and "Show any
  translations that are available to us, but do not make extra translation requests". The
  second half was reversed on 2026-12-25: asked whether to request from X the translations it
  did not send, for previews alone or for feeds as well, the maker chose "Ask X, feeds too".
- "Make translations a dashboard-level toggle, default to on/enabled."
- "Add a button to posts to toggle between translation and original, do not show this button
  on non-translated/translatable posts."
- "Make copy post text copy whatever is being displayed at the time of click, the translation
  or the original."
- "Let's move the "translated from" text to the tooltip on the translate toggle button".

| | Rule |
|---|---|
| What is translated | A post's text and a quoted post's, where the source sent a translation with the post or makes one when asked; a [parent post preview](#parent-post-previews)'s text likewise. Overlord translates nothing itself, and asks nobody but the source, by the post's id |
| What is not | Names, handles, polls, link previews, articles, notes: the source sends none. A post without a translation shows as written, with no sign that one is missing |
| What shows | The translation, in the text's place and in its type: it stands for what a person wrote, so it is Inter, `body`, `foreground`. No tint, no rule, no line under it |
| The switch | "Translate Posts", a dashboard setting, on at first. Off, every post shows as written, with no button, and no translation is asked for (**decided**, 2026-12-25: "If translate posts is off, just hide the button") |
| The button | On a post that came with a translation, of its own text or of a quoted post's, and on no other: one button for the post, which switches its text and its quoted posts' together. It shows only while the dashboard's switch is on. Where it was switched, the post stays so until the page is loaded again or the dashboard's switch is turned off |
| Its drawing *(proposed)* | A ghost icon button at the end of the post's author line, the size of a quoted post's "open" button, its icon (lucide's `languages`) in `muted-foreground`, the same whichever text shows. No colour, no fill, no badge |
| Its tooltip | While the translation shows: "Translated from Japanese · Show original" (the language's English name; "Translated from Japanese and German" where a post's texts were in several; "Translated" alone when the source names none). While the text as written shows: "Show translation". The translator is not named. *Proposed:* the wording after the maker's "translated from" |
| Copying | "Copy post text" copies the text that shows. Notifications give the text as written |
| Motion | None. One text is there, then the other |

The original is never lost: it stays in the post, one press away.

### Disclosures

A post its source labels, such as X's "Made with AI", shows the label. **Decided** in kind,
2026-12-25, in the maker's words: "Add support for displaying content disclaimers within the
feed widget, when provided by the data source."

| | Rule |
|---|---|
| What shows | What the source states about the post, in the source's words: "Made with AI", "Paid partnership". Overlord judges no post itself, and says nothing of one without a label |
| Where | Below the text and the gallery it is about; a quoted post's inside its card |
| Its drawing *(proposed)* | One line in `meta`, `muted-foreground`, each label after a 12 px icon of its kind (lucide's `sparkles`, `handshake`, else `info`). No box, no fill, no semantic colour: it is a statement, not a warning |
| Motion | None |

### Edited posts

A post that was edited has a pencil. **Decided** in kind, 2026-12-25, in the maker's words: "Add
a pencil icon, with similar placement and look to the icons used for replies, to posts in a feed
widget from the X data source which have been edited."

| | Rule |
|---|---|
| Where | At the end of the post's author line, under the icon of its "Replying to" line where it has one, and before the [translate button](#translations) |
| Its drawing | The reply icon's: a ghost icon button, lucide's `pencil` in `muted-foreground`. No colour, no fill, no word beside it |
| What it does | Opens the post's edit history at its source, as the reply's icon opens the parent post. Its tooltip: "Edited", and nothing of the link (the maker, the same day: "Remove the " - Open edit history" from the tooltip text, but keep the link") |
| Motion | None |

### Deleted posts

A post deleted at its source stays in the feed and says so. **Decided** in kind, 2026-12-28, in
the maker's words: "when a post is deleted but still present in the feed, add a left-side red
border as well as a small trashcan icon on the author line (same kind of icons we use for
reposts, for ex)."

| | Rule |
|---|---|
| The border | At the left of the post, its whole height, in `destructive`. 2 px *(proposed)*. The post's content does not move for it |
| The icon | At the end of the author line, before the pencil of an [edited post](#edited-posts): lucide's `trash-2` in `muted-foreground`, the size of a "Reposted by" line's icon. It is the second sign beside the colour. Its tooltip *(proposed)*: "Deleted" |
| The post | As it was when it was last read: nothing is dimmed, struck through or hidden |
| Motion | None |

### Tagged people

A post whose author tagged people in its media names them. **Decided** in kind, 2026-12-25, in
the maker's words: "Add support for users tagged in media within the feed widget."

| | Rule |
|---|---|
| What shows | The name of everyone tagged, once each, linked to their profile. No picture of them, and no word before the names |
| Where | Right below the gallery they are tagged in, above the post's [disclosures](#disclosures); a quoted post's inside its card |
| Its drawing *(proposed)* | One line in `meta`, `muted-foreground`, after a 12 px icon (lucide's `user-round`, `users-round` for several), the names a comma apart. A name underlines when pointed at. No box, no fill |
| Motion | None |

### Hashflags

A hashtag that X gives a small picture while a campaign runs shows it. **Decided** in kind,
2026-12-26, in the maker's words: "Add support for X hashflags (aka hashtag emoji) within post
bodies", "Confirmed, no toggle", "Hashflag should only appear while the campaign is active",
"Support in bios, articles, and trend lists".

| | Rule |
|---|---|
| What shows | The source's own picture, in its own colours, right after the hashtag. Overlord picks none |
| Where | In a post's text and translation, a quoted or parent post, a profile's bio, an article, and a list row's title and description |
| When | While the campaign runs, in a post read earlier too |
| Its drawing *(proposed)* | As large as an emoji (1.2em) and set like one, inside the hashtag's link and never on another line than its end. No tooltip, box or fill. After a list row's title it stays when the title is cut short |
| Motion | None. The animation X gives some campaigns' likes is under [Like animations](#like-animations) |

### Stock cards

A post that names a traded asset by its cashtag shows the asset as its source's own client
does: a card with its name, what it trades at and a chart of its day. **Decided**,
2026-12-22, in the maker's words:

- "On the official X frontend client, posts with a $STOCK mention will sometimes display a
  graph/chart of the stock price. Can we surface this information in Overlord".
- "If we implement this, use shadcn components".
- Asked whether the price and the chart may cost one request a ticker: "Approved". Asked
  whether every post with a recognised cashtag shows its first ticker, behind a widget's
  "Show stock cards" switch that is on at first: "Yes". Asked whether the build may write
  the chart's rule: "You can add it".
- "In the feed widget, make the icons for stock tickers clickable to open them in the media
  viewer" (2026-12-27).

| | Rule |
|---|---|
| What shows | The first asset a post's text names, where its source knows one by that cashtag: its logo, its name and its ticker, what it trades at, the change over the day and a chart of the day's prices. Every figure is the source's. Overlord computes none, scores nothing and draws no chart of its own ([Composition](#composition)) |
| What does not | The source's background picture and its button to a broker: neither is the post |
| Its logo | A click on it opens it in the media viewer (**decided**, 2026-12-27), as one on a repository card's picture does. The pointer says so (`zoom-in`). A click anywhere else on the card opens the asset's page |
| The switch | "Show stock cards", a widget's setting, on at first. Off, the widget shows none and asks for no price |
| Its drawing *(proposed)* | A card like a link preview's: a hairline box, the name in `body`, the ticker in `meta`. The price and the change are figures, measured and not written: `figure`, the price `foreground`, the change `muted-foreground`, always with its sign |
| The chart *(proposed)* | One line, 1.5 px, over a fill of its colour at 12%, 36 px high, from the day's low to its high. No axis, grid, label or tooltip: the figures say what it shows. Its colour is a post's own, as a note's and a badge's are: `success` for a day up, `destructive` for a day down, `muted-foreground` for a flat one. The change's text takes no colour: `success` on the light theme is 3.30, enough for a graphic and not for text, and the sign says which way |
| Loading *(proposed)* | Still blocks of `muted` hold the figures' and the chart's places until the price comes, so the post keeps its height. They do not pulse |
| Motion | None. The chart is not there, then it is |

### Repository cards

A feed of GitHub's activity shows a repository someone starred, created or forked as a card,
as GitHub's own page does. **Decided**, 2026-12-26: the feed itself ("Implement a new data
source for feed widgets: GitHub Activity"), and the one colour in it, in the maker's words:
"Accepted, use GitHub's color". On the build: "Allowing clicking the inner repository owner
avatar to open it in the viewer, as you can for the event user". "Change the users to show as
Display Name @username, as we do for X". "Don't make the outer container a link since we can't
link to the event itself, only the inner container should be a link (to the repository, user,
etc., as it already is)". "Move the action text, e.g. "Starred a repository" to where the post
body of an X post would be". "For the forked repository event, move the resulting fork repo to the
inner card, and use X's replying to element/design to link to the original repo". "For the Opened
an issue events, the User/Repository #NUMBER line should be above the issue title", "same for the
other events in that column". "Make the #NUMBER link to the issue/PR/etc. as well". "For the events in the activity column
(forked, starred, etc.) let's try the darker text color for the "Starred a repository" etc text
prefixed with an icon representing the action". "Do the same for "Opened an issue", "Opened a pull
request", etc. in the other feed".

| | Rule |
|---|---|
| Its picture | A click on the owner's picture opens it in the media viewer (**decided**, 2026-12-26), as one on the person's does. The pointer says so (`zoom-in`). A click anywhere else on the card opens the repository |
| What shows | The owner's picture, the repository's name with its owner's, its description, the language it is written in and its stars. All of it is GitHub's |
| The language's dot | In the colour GitHub gives the language: the one colour in the app that is no token. Always beside the language's name, so it tells nothing alone. A hairline round it keeps one the colour of the surface apart from it *(proposed)* |
| Its drawing *(proposed)* | A card like a stock card's: a hairline box, the name in `body`, the description under it in `muted-foreground`, at most two lines, the language in `meta`, the stars as a post's counts are. The owner's picture is round for a person and square for an organization, as on GitHub |
| Its links | The row is no link, and its age is none: GitHub has no page for the event (**decided**, 2026-12-26). The person, the card, and an issue's title, number and repository are |
| Its people | The display name, then `@username`, as on a post from X (**decided**, 2026-12-26). Someone who has set no name is `@username` alone *(proposed)* |
| The row around it *(proposed)* | A post's: the avatar, then the name, handle and age on one line. An issue, a pull request or a release has no card but its title, in the weight of a card's |
| The repository of an issue, a pull request or a release | Its name, and the number, in `meta` over the title. The number links where the title does (**decided**, 2026-12-27) |
| What was done | "Starred a repository", in `body`, where a post has its text (**decided**, 2026-12-26). It is `muted-foreground`, after an icon for what was done (**decided**, 2026-12-27: "We'll keep them"). The icons are GitHub's own as near as Lucide has them, 14 px and in the text's colour, never in GitHub's green, red or purple: a star, a folder with a plus, a fork, a tag for a release, a dotted or checked circle for an issue, and the three of a pull request (open, closed, merged) |
| A fork | Its card is the fork. The original is named in a line over the row, "Forked from engines/loom", drawn as a "Replying to" line is, and linked (**decided**, 2026-12-26). The line's icon is GitHub's own for a fork, and it is left out when the original is gone *(proposed)* |
| Its menu | A right click copies the link and nothing else, and the entry names what the link is to: "Copy repository link", or profile, issue, pull request or release (**decided**, 2026-12-27: "We don't need a copy post text, and copy post link is confusing as we're copying the repository link not a post"). *Proposed:* the wording |
| Several stars *(proposed)* | One person's stars next to each other share the header of the newest, "Starred 2 repositories". The cards stand 8 px apart, with no rule between them |
| A follow | The person or organization followed, in the same card: the picture, the name and `@username`, what they say of themselves, their repositories and a person's followers. "Followed a user", after a person with a plus. One person's follows next to each other share a header, "Followed 3 users", organizations apart, as on GitHub. The maker asked for follows (2026-12-28); their drawing is *proposed* |
| Motion | None of its own. Its stars roll as a post's counts do |

### Profile previews

Resting the pointer on a person's name in a post opens a small card with their profile.
**Decided** in kind, 2026-12-25, in the maker's words:

- "Add a profile preview upon hovering user @mentions and user names in posts within a feed
  widget."
- On the plan for it: "Include banner", and "No switch".
- On the build: "Make the avatar and banner images here clickable to open them in the media
  viewer." Then: "make the numbers on the Followers and Following counts link to their
  respective pages".
- "When hovering a verified user's associated organization from the X data source within a feed
  widget, display a profile preview of the organization's account."

| | Rule |
|---|---|
| Which names | An `@mention` in a post's text, the author's name and handle, the one named in "Replying to" and "Reposted by", and the people tagged in media; the same in a quoted post. Not an avatar, which opens the picture, nor a badge, which has its tooltip. An organization's badge beside a member's name previews the organization (**decided**, 2026-12-25), and has no tooltip, since the card names it *(proposed)*; it links to the organization's account (**decided**, 2026-12-26). Not in a list widget |
| What shows | The banner, the avatar, the name with its badges, the handle, the bio, the location, the month the account was made, and how many it follows and is followed by. All of it is the source's |
| Its pictures | A click on the banner or the avatar opens it in the media viewer (**decided**, 2026-12-25), and the card closes. The pointer says so (`zoom-in`), as over a post's avatar, and nothing else does |
| Its counts | The number of each opens the source's own page of those accounts (**decided**, 2026-12-25). It keeps its colour and underlines only while pointed at, as the name does *(proposed)* |
| The switch | None |
| When it opens *(proposed)* | After half a second on the name, and only once the pointer has moved there: a post that slides in under a still pointer opens nothing. The keyboard's focus opens it too. It closes when the pointer leaves both the name and the card, on Escape, and when the name scrolls out of its widget. A name stays a link: a click opens the profile itself, and so does a tap, since a touch screen has no card |
| Its drawing *(proposed)* | A `popover`, 320 px wide, over the post and outside it. The banner across the top at its own 3:1, uncropped but for an odd one; the avatar over its lower edge, set off by a ring of the card's own colour. The name in `body` semibold, the handle and the location in `meta`, the bio in `body`, at most six lines. What is measured is a `figure`: the month and the two counts, the counts `foreground` |
| Without a banner *(proposed)* | A plain band of `muted` in its place, so the card keeps its shape |
| Loading *(proposed)* | What the post says of the person shows at once. Still blocks of `muted` hold the rest; they do not pulse |
| Failing *(proposed)* | What the post says stays, over one mono line: "Profile unavailable.", "The profile could not be loaded.", "Encountered a rate-limit. Expected to reset at 6:24:32 PM CST." |
| Motion | The `popover`'s own ([Existing motion](#existing-motion)) |

### Parent post previews

Resting the pointer on the "Replying to" line above a post opens a card with the post it
replies to. **Decided** in kind, 2026-12-25, in the maker's words:

- "Add a hover card, similar to the profile one, which shows the parent post when hovering the
  'Replying to ...' text above posts within the feed widget. This card should show the post
  body, media, and user display name, username, and avatar. Leave out extras such as
  engagements."
- On the plan for it: "Name should still open the profile preview", and "Show age, badges, and
  polls".
- On the build: "The hover target needs to apply at the whole part that gets highlighted, not
  just the text."

| | Rule |
|---|---|
| Where | The whole "Replying to" line, all that lights under the pointer, but for the name in it, which has its [profile preview](#profile-previews). Not a "Reposted by" line: the post under it is the one reposted |
| What shows | The author's avatar, name with its badges and handle, the post's age, its text, its media and its poll's results. A text in another language shows as in a feed, with the [translate button](#translations) at the end of the author's line (**decided**, 2026-12-25: "The parent post should be translated when applicable, with the same rules as other posts"; what was switched lasts as long as the card). No counts, quoted post, link preview or stock card |
| The switch | None |
| When it opens | As a profile preview does. One card of either kind shows at a time. The keyboard's way is the line's "Open parent post" button. A click on the line, or on the card, opens the post itself |
| Its pictures | A click on the avatar opens it in the media viewer, as in a profile preview (**decided**, 2026-12-25: "Do the same for the profile picture in the 'Replying to ...' popout"), and the card closes |
| Its drawing *(proposed)* | A `popover`, 384 px wide, beside the line and level with its start; above it where there is no room below, and scrolling inside itself when the post is taller than the room. The author's line as a profile preview's, the text in `body` cut as a quoted post's is, the media and the poll as they are in a post |
| Loading *(proposed)* | Whom the line names shows at once. Still blocks of `muted` hold the rest; they do not pulse |
| Failing *(proposed)* | The author stays, over one mono line: "Post unavailable.", "The post could not be loaded.", or the rate limit's. A post with none of what the card shows: "No text, media or poll." |
| Motion | The `popover`'s own ([Existing motion](#existing-motion)) |

### The frame devices

Every widget wears all of them, the same way: "a widget that styles itself differently breaks
the view."

| Device | Where | Drawing | Colour |
|---|---|---|---|
| Hairline | Every frame | 1 px | `border` (`n-300`) |
| Corner tick | The four corners of every frame | The frame's own corner, 10 px along each side, 1 px, following the dashboard's corner radius | `tick` (`gold-400`); `signal` while the tally is lit |
| Title | Header, left | `text-title` | `foreground` |
| Live light | Header, after the title | A 6 px disc; idle or starting, a 6 px ring of 1 px. **Steady: it does not pulse.** Its tooltip says why and counts down to the next refresh, the limit's end or the next attempt | Live `success`; stalled `signal`; failing `destructive`; the ring `n-600` |
| Cell guides | Behind the widgets | The grid's dotted lines, as they are | `border` |
| The tally | The frame of a feed with notifications on | [Motion](#the-tally) | `signal` |

The devices on the frame are drawn square (mitred joins, butt ends, whole pixels), unlike
Lucide's round strokes, so they read as part of the frame and not as controls. Each is a border,
a background or a pseudo-element; none is an image file.

**A failing feed.** The live light turns red, and the widget states the error at the top of its
body in mono, under a label (`ERROR` and the time) and inside an outline that are red too. The
posts it holds stay below. The frame does not turn red.

**A stalled feed** (2026-12-15). The live light turns amber, and the widget states what holds the
feed up and when that is expected to end at the top of its body: one plain mono line, with no
label and no outline, since nothing failed.

**Struck by the maker:** the mono status line at the foot of each widget, and cell coordinates.
"Probably not worth keeping overall."

**Where the devices stop:**

- **At the frame.** Nothing enters a post, a quoted post, a gallery, the media viewer or a link
  preview.
- **At the wall.** Menus, dialogs, settings panels and toasts are shadcn's, in the palette and
  the type, without ticks.
- **On the phone** (*proposed*). The widget keeps its frame, ticks, title, live light and
  tally. Nothing else of the vantage is attempted there.

**Never added:** scanlines, a sweep, a reticle, a serial-number plate, a "classified" bar,
rulers along the wall's edges, camouflage, stencil type, olive drab, callsigns, rank insignia,
green-on-black terminal costume.

### Icons

| | |
|---|---|
| **Set** | [Lucide](https://lucide.dev) (ISC), as `@lucide/svelte/icons/<name>`, each by its own path |
| **Style** | Outline only. Stroke 2 on a 24 grid, round caps and joins |
| **Sizes** | 16 px in headers, menus and the sidebar; 14 px beside a figure |
| **Colour** | `currentColor`: `muted-foreground` at rest, `foreground` on hover or when active |

- **No icon is ever amber or gold.** A feed's notification mode shows in the bell's shape
  (`bell-off`, `volume-2`, `bell-ring`).
- An icon labels a control or a source. It is not decoration, and none stands alone in an empty
  state.
- A button that is only an icon has an accessible name and a tooltip.
- Nothing is drawn to fill a gap in the set. If Lucide has no icon for a thing, the thing gets
  a word.
- **A widget's icon is the user's**: any listed icon or an emoji. The identity does not
  restrict it.
- Icons inside posts (badges, metrics) follow the kit, in the post's own colours.
- **Not in the set:** an eye, skull, crosshair, target, wings, star or shield as an emblem,
  chevron stack, or anything that reads as rank.

### Screenshots

The only picture of Overlord is Overlord.

- The Obsidian theme, a whole window at 1920 x 1080 or 2560 x 1440, the sidebar collapsed.
- A full wall: six widgets or more, every cell in use.
- Demo sources only. No real account's posts, names or avatars in a published picture.
- At most one tally lit.
- As captured: no device frame, drop shadow, tilt, gradient backdrop, annotation or zoomed
  inset. Crop only along widget edges.
- No caption beyond what it is: "The dashboard, Obsidian theme."

---

## 6. Motion and sound

The steady live light, the tally, the chime and existing motion
being kept are **decided**; the tokens are *proposed*.

**The ground moves; the seat does not.** Posts and rows move whenever something arrives: that
movement is the product. Frames, titles, the sidebar and the mark never move at rest. They
change when the user acts on them, or when a critical feed fires. Nothing is added that would
move without one of those two causes.

**Existing motion is kept** (**decided**, 2026-12-14: "All existing motion should be kept").
Everything that moves in the app today stays as it is, in kind, length and curve: the arrival
slide, the list's reorder, the poll's bars, the media viewer, the grid's handles and guides,
the forms, and shadcn's primitives, whose menus, popover, select, tooltip and dialog open with
a fade, a zoom and a short slide, and whose sheet slides in from its edge, easing in and out.
[Existing motion](#existing-motion) lists it. The tokens and rules below are for motion added from now on:
the live light, the tally, and what comes after them. They are not applied backwards.

| Token | Value | Use |
|---|---|---|
| `motion-instant` | 80 ms | Answers to the pointer |
| `motion-fast` | 150 ms | New chrome answering the user: a panel swap, a control appearing |
| `motion-base` | 300 ms | An arrival. The dashboard's `arrival_ms` replaces it |
| `motion-slow` | 500 ms | A value settling: the live light changing state |
| `motion-tally` | 4000 ms | The tally, start to finish |

| Easing | Curve | Use |
|---|---|---|
| `ease-out` | `cubic-bezier(0.33, 1, 0.68, 1)` | Everything that travels |
| `linear` | | Everything that only fades |

Nothing added eases in, overshoots, springs or bounces. Nothing blinks. There is no logo
animation, splash, page transition or celebration, with one stated exception, which is not
Overlord's own drawing: a source's [like animation](#like-animations). The `ease-out` token is not Tailwind's
`ease-out` class, which is another curve; the six places that use the class keep it.

### Existing motion

What moves today, and stays (from a search of `web/src` at `73d209d`):

| What | Where | Motion |
|---|---|---|
| A post arriving | `feed/FeedWidget` | The list slides down by one transform while the row fades in, over the dashboard's `arrival_ms`, `cubicOut`. The first page's rows cascade in, 60 ms apart |
| A list reordering | `list/ListWidget` | Rows slide to their new places over `arrival_ms`, `cubicOut` |
| A poll's bars | `kit/PollResults` | Fill by `clip-path` in 500 ms, Tailwind's `ease-out` |
| The media viewer | `kit/MediaViewer`, `ViewerVideo`, `ZoomableImage` | Zooming eases over 200 ms; its controls fade out while a video plays, and its panel, by the same fade, while the mouse is off the item |
| Inline players | `kit/GalleryVideo`, `VolumeMenu` | A play button and the time fading in over 120 ms, the volume flyout over 150 ms, a play button answering the pointer. A picture answers it with the cursor alone |
| Quoted posts | `kit/QuotedPost` | A colour change on hover |
| The grid | `app.css`, `grid/Grid`, `GridGuides`, `AddCellButton` | Resize handles fade in over 80 ms, linear. The guides fade over 200 ms and their bright spot follows the pointer. The "+" glides between cells in 120 to 150 ms. gridstack slides widgets aside while one is dragged or resized |
| The phone's deck | `grid/MobileDeck` | Pages snap as they are swiped; the page marks change with a transition |
| Forms | `components/ConfigForm`, `ConfigBudget`, `TermsInput`, `ChoiceCards` | A section's chevron turns, a budget's bar grows, chips slide into place and follow the pointer while dragged, a card's picture changes colour |
| The speed slider | `sidebar/DashboardSettings` | Its readout shakes on each step, harder the faster the speed |
| shadcn's overlays | `components/ui/` | The table below |
| shadcn's other primitives | `components/ui/` (19 of the 25 carry a transition or an animation) | The sidebar's width opens and closes over 200 ms, linear. A button moves 1 px when pressed. Controls change colour on hover and focus. The spinner turns. Toasts come and go |

shadcn's overlays, as they ship:

| Overlay | Motion | Length |
|---|---|---|
| Menus and their submenus (`dropdown-menu`, `context-menu`), `popover`, `hover-card` (a [profile preview](#profile-previews), since 0.18; a [parent post's](#parent-post-previews), since 0.19), `select` | A fade, a zoom from 95% and an 8 px slide from the side it opens on; the reverse fade and zoom on closing | 100 ms |
| `tooltip` | The same | The animation's default |
| `dialog` (the media viewer) | A fade and a zoom from 95%; its backdrop fades | 100 ms |
| `sheet` (the phone's sidebar) | A 40 px slide from its edge with a fade, `ease-in-out`; its backdrop fades | 200 ms; the backdrop 100 ms |

- **Kept means as it is:** the same kind of motion, length and curve. A change to any of it is
  the maker's decision, like a change to a token.
- **The tokens are not applied backwards.** An existing 100 or 200 ms is not rounded to
  `motion-fast`, and an existing curve is not swapped for the one above.
- **shadcn's motion is shadcn's.** An update of shadcn-svelte brings whatever motion it ships.
- **Reduced motion** cuts all of it, as now: one rule in `app.css` for every animation and
  transition.

### Rolling counts

A count in a post's metrics row (likes, reposts, views) rolls when it is updated, while the
dashboard's "Animate New Items" is on (**decided** in kind, 2026-12-25; drawing *proposed*).
So does a poll's vote count, each option's and the total (**decided**, 2026-12-27: "the vote
count should roll if the animation setting is enabled for the dashboard, as post engagements
do"). A poll's percentages change at once, and its bars ease as they did.

| Part | Rule |
|---|---|
| What moves | The characters that changed, and nothing else. The icon and the rest of the row stay |
| Direction | Up when the count grew, down when it fell |
| Length, curve | The dashboard's `arrival_ms`, `ease-out`. No fade: the figures pass at full strength, clipped to their line |
| Colour | None. A rise and a fall look alike but for the direction |
| Reduced motion | The new count is there at once |

### Like animations

Some campaigns on X replace the animation of a like on the posts that name them. Such a post
plays it on its likes. **Decided** in kind, 2026-12-26, in the maker's words: "Add these to
posts from X in the feed widget", played "when the post first appears", "whenever its like count
changes" and "when the likes metric is hovered". It is the one exception to "no celebration"
and to the rules on curves above: the animation is the source's, shown as it is, like the media
of a post. Overlord draws none of its own (the demo's stands in for a source's).

| Part | Rule |
|---|---|
| What plays | The source's own animation, in its own colours, once, over the heart in the metrics row |
| When | The first time the post's likes are in view in a widget, and when the count changes while they are: both while the dashboard's "Animate New Items" is on. When the mouse comes to the count: always. Never by touch, and never once the campaign is over |
| Its drawing *(proposed)* | At the size its source draws it: 224.5% of the icon, centred on it, under the count. It takes no room, and nothing around it moves |
| Its end *(proposed)* | It fades into the grey heart in `motion-fast`, linear. Nobody liked anything, so no colour stays |
| Beside the rolling count | Both at once. The count rolls as it always does |
| How many | Eight at once at most *(proposed)*. A trigger while it plays does not start it over |
| Reduced motion | None. The heart stays as it is |

### The tally

When a post arrives in a feed whose bell is set to "Sound only" or "Desktop notification", that
widget's frame turns amber for about four seconds and fades back. Nothing else: no badge, no
count, nothing to dismiss. "Tally" is a working name for these documents and never appears in
the interface.

| Phase | Length | What shows |
|---|---|---|
| On | 80 ms, linear | The frame, the ticks and a 2 px top edge turn `signal`; the header takes a faint amber wash from the top (9%, to nothing by its foot) |
| Hold | 1200 ms | Steady |
| Decay | 2720 ms, linear | Back to grey |

- It fires with the chime, once per feed per batch of arrivals.
- An arrival while it is lit starts the hold again. It never stacks or flashes.
- It is one overlay whose `opacity` animates: no layout, nothing left running when it ends.
- It is not a state to clear. It fades whether or not anyone saw it.
- A tab returning from the background lights nothing.
- It is for a feed that fires a few times a day. A wall lit all day has too many critical
  feeds.

### Reduced motion

Posts appear in place, rows change place without sliding, the live light switches without a
fade. **The tally still shows,** as a state: lit at once, held for the whole 4 s, off at once.

### Sound

One sound: the chime, heard only when a post arrives in a feed marked critical.

| | Value |
|---|---|
| Tones | 1200 Hz, twice |
| Spacing | 120 ms |
| Attack / decay | 4 ms / 80 ms each |
| Whole length | About 200 ms |
| Peak gain | 0.18 |
| Wave | Sine |

Reference: `identity/sound/chime-proposed.wav`. It sounds as the tally lights, once per batch
however many feeds fired. A failing feed, a rate-limit and a reconnect are silent. No action of
the user's makes a sound. There is no melody and no family of sounds.

### Shaders

Named by the maker as a carrier of the feeling; nothing built. The conditions are fixed: no
cost while the wall is idle, nothing per frame beyond transforms and opacity, never behind text
at lower contrast, never in a post, still under reduced motion. *Proposed:* the tally is built
in CSS first; a shader is tried only for the tally's light spilling into the gaps, and only if
the CSS tally looks flat on the second monitor.

---

## 7. Voice and tone

**Decided** by interview, 2026-12-14. The README is
written the same way.

> Overlord is a machine reporting, not a person talking. It states what happened, to what, and
> when that is expected to change, in the fewest exact words, and then it stops. Nobody appears
> in its sentences: no "I", no "we", no "you". It does not soften, reassure, apologise,
> instruct or persuade, and it calls things by their real names even when the reader will have
> to look them up. If a line "sounds like it's coming from a human", it is wrong.

### The three checks

Every line of copy passes all three before it ships.

1. **Would a person say it this way in conversation?** Then rewrite it. Cut "was", "about" and
   every other softener.
2. **Is anyone in the sentence?** Remove "I", "we", "you" and "your".
3. **Is it exact, and does it stop?** The real name of the thing, the cause as it is, the
   expected change if known. Then nothing: no advice, apology, reassurance or selling.

### Attributes

| Overlord is | Overlord is not |
|---|---|
| Exact | Approximate: "about", "some", "a while" |
| Impersonal | Friendly, or addressed to anyone |
| Complete, then silent | Chatty, or clipped into telegraphese |
| Plain technical | Military or radio: "Feed online", "Standing by" |
| Reporting | Advising, apologising, reassuring, selling |

On the usual axes, 1 to 5: formal to casual, 2; serious to playful, 1; distant to warm, 1;
conventional to irreverent, 2; minimal to expressive, 1.

### Tone by context

The voice does not change. What a line holds does. Lines marked *the maker's* are verbatim;
*illustrations* follow the rules and were not shown to the maker.

| Context | What the line holds | Example |
|---|---|---|
| Label, help text | A noun phrase or a plain statement | *Illustration:* "Refresh interval." |
| Empty state | A fact and a full stop. No promise that something will arrive | *The maker's:* "No posts available." |
| Error, limit | The event, its source, the expected change. The cause, never the cure | *The maker's:* "Encountered a rate-limit from X, expected to reset in 10 minutes." "The X account cookies defined in configuration have expired." |
| Notification | The post's own author and text, and nothing of Overlord's (*proposed*; not sampled) | |
| Documentation, README | The same voice: impersonal, declarative. No story, tagline or pitch | *Illustrations:* "Requires Docker." "Replaces TweetDeck. Read-only. Built for one user." |
| Onboarding, marketing, support, legal | None exists | |

**Failures speak to whoever can fix them.** An error names cookies and configuration exactly,
and a reader who cannot fix it is expected to look the terms up and escalate. Ordinary use must
still explain itself without the machinery.

### Vocabulary

Four nouns, kept apart. The three quoted definitions are the maker's; "dashboard" is the app's
own word.

| Word | Meaning |
|---|---|
| **Dashboard** | The grid and everything on it |
| **Column** | "A space within the dashboard grid" |
| **Widget** | "Any type of component that can be added to the dashboard" |
| **Feed** | "A specific type of widget that populates each entry within as they arrive" |

| Use | Avoid |
|---|---|
| The real name of the thing: "cookies", "configuration", "rate-limit" | A friendlier substitute: "sign-in details", "settings file", "a short pause" |
| "Encountered", "expected to", "available", "expired" | "was", "lifts", "about", "yet", "just", "simply", "oops", "sorry", "please" |
| "Observation deck", in the one line that says what Overlord is | "Observation deck" anywhere in the interface |
| "Never still", in a brief | "Talkative"; an unqualified "Sage" |
| "Overlord" | "We", "I", "you", "your"; "the app" speaking of itself |

Never in the interface: "tally" (a working name), any military or radio phrasing, any name of a
source that is not built (Reddit, GitHub, Discord and LinkedIn are planned; only X exists).

### Style

Read off the maker's three lines, except where marked.

- A statement ends with a full stop. No exclamation marks.
- A sentence may open on a participle, with no subject: "Encountered a rate-limit from X".
- No contractions (*proposed*: a contraction is how a person speaks).
- No emoji in Overlord's own text.
- "Rate-limit", hyphenated, as the maker writes it (*proposed*: the app writes "rate limit").
- Figures as numerals, with the unit: "10 minutes". "Expected" carries an estimate; "about"
  does not appear.

Not yet sampled, and so not ruled on: the case of labels (the app mixes "Dashboard Settings"
with "Copy post link"), tooltips, button labels, the form of timestamps.

### Examples

The second and third are live in the app today, each beside the maker's own line for the same
case; the first was until 2026-12-15.

| Off-voice | On-voice | What changed |
|---|---|---|
| "X's rate limit was reached; it lifts in about 10 minutes." | *The maker's:* "Encountered a rate-limit from X, expected to reset in 10 minutes." | "was", "lifts", "about": "it sounds like it's coming from a human" |
| "No items yet." (`FeedWidget.svelte`) | *The maker's:* "No posts available." | "Yet" promises an arrival |
| "X rejected the session in X_COOKIES. Replace the cookies and restart Overlord" | *The maker's:* "The X account cookies defined in configuration have expired." | The cause, not the cure |
| "X Home doesn't provide a list. Open the settings to choose a source that does." (`ListWidget.svelte`) | *Illustration:* "X Home provides no list." | A contraction and an instruction |
| *Illustration:* "You're all caught up!" | *The maker's:* "No posts available." | A person addressed; an exclamation |
| *Illustration:* "Feed online. Standing by." | Nothing. A live feed shows its light | Military phrasing; a line with no fact |

---

## 8. Applications

Overlord has few surfaces, and all of them are listed.

| Surface | What good looks like | In the app |
|---|---|---|
| The wall (desktop, Obsidian) | One field: every widget in the same frame. Gold ticks, a capitals title, a steady light. Green on the lights, amber on at most one tally. Nothing else coloured but the posts | Yes |
| Sidebar | Collapsed: `mark.svg` at 24 px. Expanded: `lockup-horizontal.svg` at 24 px high, in place of the favicon and the name in Inter | Yes |
| Browser tab | `favicon.svg`. The mark's main home. One file on dark and light tab strips | Yes |
| Phone | One widget a screen, in its frame. `wordmark.svg` in the header | Yes. The wordmark is at the header's end, 14 px high, and the dashboard's name stays where it was: the sheet draws the wordmark in its place |
| Light theme | Working and neutral. Darker amber, darker tick | Yes |
| Desktop notification | Title "Dashboard · Widget", the post's author and text. `png/app-icon-192.png` as the icon when the author has no avatar picture | Yes |
| Home screen | `png/app-icon-180.png` as the `apple-touch-icon`; 192 and 512 for a manifest | In part: the `apple-touch-icon`. There is no manifest |
| README | `lockup-horizontal.svg` at 40 px high, with `-light.svg` for GitHub's light theme (`<picture>`). Then the line that says what Overlord is. Then facts | Yes (2026-12-21) |
| A published picture | [Screenshots](#screenshots) | None published |

**None exists, and none is planned:** email, social accounts and posts, print, packaging,
signage, slides, merchandise, a website, an About page. If one is ever needed, it is a decision
for the maker, not an application of this guide. Until then the only rule is the fallback: the
horizontal lockup on black at its clear space, and the one line that says what Overlord is.

**Order of applying to the app,** each on its own: the colour
variables and the red failing state; the mono and the capitals; the corner ticks and the live
light; the chime; the tally; the favicon and the sidebar mark. The copy pass
([Voice](#7-voice-and-tone)) is separate and has not been asked for.
[`design-system.md`](design-system.md) maps each step to tokens, components and files.

---

## 9. Dos and don'ts

Drawn in [`style-guide/style-guide.png`](style-guide/style-guide.png), in the same order.

### Logo

| Do | Don't |
|---|---|
| Use the one drawing at every size, from 16 px | Simplify it for small sizes or add to it for large ones |
| Keep the face black on every background | Recolour the face, or drop it to "fit" a light page |
| Keep gold on the linework and amber on the beam, its edge and the point | Make the metal amber, the light gold, or either any other colour |
| Leave a quarter of the mark's width clear on every side | Crowd it, or lock a tagline or a noun to it |
| Use `mark-mono.svg` where there are no tints | Flatten the full mark with a filter |
| Keep it still | Turn the beam, pulse it, or use it as a spinner |
| Set the wordmark from its outlines | Retype it in Orbitron, Inter or anything else |
| Place it on black, white or a flat surface | Place it in a post, or on a picture or a video |
| | Add a glow, a blur or a shadow. Mirror, rotate or stretch it |

### Colour

| Do | Don't |
|---|---|
| Green for a working feed's light | Green anywhere else in the chrome |
| Amber for a stalled feed's light, the tally and the mark's beam | Amber for a button, link, icon, badge, selection, focus ring or text |
| Gold for corner ticks and the mark's linework | Gold for text, icons, hairlines or buttons |
| Red for a failing feed's light and its stated error | A red frame. A lit frame means an arrival |
| Grey for all of the chrome | A colour per source, per widget or per dashboard |
| `signal-on-light` on light surfaces | `#FFB000` on white (1.83:1) |
| A second sign beside every colour that carries state | A state told by hue alone |
| Leave posts their own colours | Tint, filter or frame a post's media (but for the blur over [explicit media](#explicit-media)) |
| | Blue, a second accent, or `warning` in the chrome |

### Type

| Do | Don't |
|---|---|
| Inter for what people wrote | Mono for post text |
| JetBrains Mono for what the machine reports | Inter for a timestamp or a count |
| Capitals by `text-transform`, at 10 and 11 px | Capitals typed into the text; a tracked-capitals sentence or button |
| Tabular figures where a figure changes in place | A count that moves its neighbours as it ticks |
| Ligatures off in mono | `->` or `>=` joined in an error line |
| Weights 400, 500 and 600 | Orbitron in the interface; a third family; anything under 10 px |

### Composition

| Do | Don't |
|---|---|
| Give every widget the same frame, at the same weight | Let one widget style itself differently |
| Fill the wall | Keep empty space for elegance, or stage emptiness in a screenshot |
| Stop every device at the frame | Put ticks, rules or labels inside a post (but for the word over [explicit media](#explicit-media), a source's [disclosures](#disclosures) and the names of [tagged people](#tagged-people)) |
| State an empty or failing state in one mono line | Use an illustration, an icon or a mascot there |
| Keep the shell: grid, widgets, sidebar | Restructure it to make room for the identity |
| Show a failing feed's error above the posts it holds | Hide the posts, or turn the frame red |
| | Scanlines, a sweep, a reticle, coordinates, a status line, anything that reads as rank |
| | Scores, sentiment or charts of Overlord's own (a [stock card](#stock-cards)'s chart is its source's) |

### Motion and sound

| Do | Don't |
|---|---|
| Move the posts | Move the chrome at rest |
| Light one frame when a critical feed fires, then let it fade | Blink, pulse, stack or flash |
| Play a source's [like animation](#like-animations) on its own post, once | A celebration of Overlord's own |
| `ease-out` for travel, `linear` for fades | Ease in, overshoot, spring or bounce |
| Leave what moves in the app today as it moves | Retime, recurve or remove existing motion to match the tokens |
| Use the tokens for motion that is added | Add chrome that zooms, or slides in from an edge |
| Show the tally as a state under reduced motion | Run any motion or shader under reduced motion |
| One chime, from a critical feed's arrival only | A sound for a failure, a limit, a reconnect or a click; a melody |
| | Anything that costs frames while the wall is idle; backdrop blur on what a feed row shows at rest |

### Voice

Section 7 says which lines are the maker's, which are live in the app and which are
illustrations.

| Do | Don't |
|---|---|
| "Encountered a rate-limit from X, expected to reset in 10 minutes." | "X's rate limit was reached; it lifts in about 10 minutes." |
| "No posts available." | "No items yet." "You're all caught up!" |
| "The X account cookies defined in configuration have expired." | "Your session has expired. Please sign in again." |
| State the cause | Give the cure, apologise or reassure |
| Use the real name of the thing | Swap in a friendlier word |
| Leave people out of the sentence | "I", "we", "you", "your" |
| Stop when the fact is stated | Add a tip, a greeting, an exclamation mark or an emoji |
| Keep mood in the look | Set a mood in words: "Feed online", "Standing by" |
| State facts in the README | Tell the story, or write a tagline or a pitch |

---

## Decisions needed

Where this guide had to pick, or could not.

- [x] **Sign-off on the built logo files** (`identity/logo/`): "Built logos are approved", 2026-12-14.
- [ ] **"Rate-limit" or "rate limit".** This guide takes the maker's spelling.
- [ ] **No contractions.** Inferred from "sounds like it's coming from a human"; never asked.
- [ ] **"Overlord" in text:** never "OVERLORD", never "the Overlord". Inferred.
- [x] **The three formulations** (core belief, positioning statement, trueline): confirmed as
      written, 2026-12-14: "Approved all". Now in section 1.
- [ ] **Copy not sampled:** notification text, tooltips, button labels, the case of labels,
      the form of timestamps.
- [x] **Neutral values and roles, the light theme's values, `bell-minus`:** accepted with the
      plan for applying them ("Start the plan", 2026-12-14), and applied. Obsidian's `--input`
      went from `n-500` to `n-600` in that plan.
- [x] **The type scale:** accepted with the same plan, and applied (2026-12-14).
- [ ] **The details still *proposed*** in sections 5 and 6: the phone, motion tokens, no family
      of sounds, the shader.
- [ ] **The name outside the studio**: decide now, or when it comes up.
- [ ] **How explicit media is drawn.** The maker asked for a blur and the word "EXPLICIT"
      (2026-12-22) and gave neither a strength nor a look. In the app: a blur of 8% of the
      shorter side, and the word as a `label` on the fill of a tile's badges. The button that
      hides it again (2026-12-27) was asked for as "a small button": its icon, its corner and
      its showing all along, not only under the pointer, are the build's. All of it is the
      maker's to confirm or change.
- [ ] **The translate button's drawing.** The maker asked for the button, its tooltip and the
      dashboard's switch (2026-12-22). The build chose the rest: lucide's `languages` as a
      ghost icon button at the end of the author line, looking the same whichever text shows;
      one button a post, switching its quoted posts with it; the button kept on translated
      posts while the dashboard's switch is off; the tooltip's "· Show original". On a touch
      screen no tooltip shows, so nothing there names the language. English only, since that
      is what X sends. All of it is the maker's to confirm or change.
- [ ] **How a stock card is drawn.** The maker asked for X's chart of a stock's price in
      Overlord, with shadcn components (2026-12-22). The build chose the rest: a card after a
      link preview's, the figures' roles, the chart's line, fill and height, its three
      colours and the change left uncoloured, placeholders that do not pulse, and leaving out
      X's background picture and its broker button. All of it is the maker's to confirm or
      change.
- [ ] **How GitHub's activity is drawn.** The maker asked for the feed and accepted GitHub's
      colours (2026-12-26). The build chose the rest: a card after a stock card's, the hairline
      round the dot, square pictures for organizations, a title without a card for issues, pull
      requests and releases, and a day as the most time between stars that share a header. All of it is the maker's to confirm or change.
- [ ] **How a profile preview is drawn.** The maker asked for the preview, on names and
      `@mentions`, with the banner and without a switch (2026-12-25). The build chose the
      rest: the half second before it opens, the card's width and order, the avatar over the
      banner's edge, the plain band without one, the counts as figures, placeholders that do
      not pulse, and the three lines for a lookup that fails. All of it is the maker's to
      confirm or change.
- [ ] **How a parent post preview is drawn.** The maker asked for the card, what it shows and
      what opens it (2026-12-25). The build chose the rest: its width, its place beside the
      line, when it opens above it, the scrolling, and the words for a post that cannot be
      shown or has nothing to show. All of it is the maker's to confirm or change.
- [ ] **How a like animation is drawn.** The maker asked for the animation and named what
      plays it (2026-12-26), and accepted with the plan that a post "appears" once a widget,
      that "Animate New Items" governs all but the hover, and that it ends in the grey heart.
      The size, the 150 ms fade and the eight at once are the build's, to confirm or change.

## Not verified

- Nothing in this guide has been seen on the second monitor, at a working distance, for a
  working day. Every judgement of the look was made on a rendered mock-up.
- The costume test (one widget in this direction beside one in mood D, Bare instrument) has
  not been run. If it fails, sections 4 and 5 change.
- Colour-vision results are simulated.
- No search was made for marks that look like this one, and where the maker's reference came
  from was not checked.
- Nobody but the maker has been shown the mark, the noun or the capitals. Shaun was not asked.
- Nothing is built, so nothing is profiled.

## Maintenance

*Proposed.* One owner, the maker, and no council. The guide is true only while it matches the app and the
maker's decisions, so it changes when either does.

| Change | Example | How |
|---|---|---|
| Clarification | A typo, an added example, wording that changes no rule | A commit. Patch version. |
| Extension | A new widget type's frame, a new source's icon, a case an existing rule already covers | Written as *proposed*; becomes a rule when the maker confirms. Minor version. |
| Change | A token's value, a fourth use of amber, a new device, a rule of wording | The maker's decision, recorded in the maker's words with the date, here. Minor version. |
| Shift | The mark, the name, the voice, the position | A new round of the brand work, not an edit. Major version. |

Review it on these events, not on a calendar:

- **Each step of applying the identity to the app.** Update [What is true
  today](#what-is-true-today). Where the build differs from the guide, one of them is wrong:
  fix the app, or record the change.
- **The costume test,** whichever way it goes.
- **A source beyond X.** Check the icons, "no colour per source", and every line that says X.
- **The day Overlord is shown outside the studio.** The name, the noun and the screenshots
  rule.

A rule the app does not follow three months after it could have is struck or marked *proposed*
again. This guide does not keep rules that are only wished for.

## Version history

| Version | Date | Changes |
|---|---|---|
| 0.1 | 2026-12-14 | First draft, from the brandbook, the ideation, the brief and identity 0.5. Not signed off. The built logo files were signed off the same day, and the core belief, positioning statement and trueline confirmed as written. Decided the same day: all existing motion is kept. |
| 0.2 | 2026-12-14 | The colours are applied to the app (`design-system.md`, step 1). Obsidian's `--input` is `n-600`, not `n-500` (2.82 on a menu). The neutral values, the three themes' roles and `bell-minus` were accepted with the plan for applying them. |
| 0.3 | 2026-12-14 | The type is applied (step 2): JetBrains Mono, the seven styles, capitals on the frame. No value changed. |
| 0.4 | 2026-12-14 | The corner ticks and the live light are applied (step 3), as drawn here. No value changed. |
| 0.5 | 2026-12-14 | The chime is applied (step 4). No value changed. |
| 0.7 | 2026-12-14 | The marks are applied (step 6). No value changed. On the phone the wordmark joins the dashboard's name instead of replacing it. |
| 0.6 | 2026-12-14 | The tally is applied (step 5). No value changed. An arrival while it fades brings it back on from the brightness it has, at the rate it comes on, so it never dips. |
| 0.8 | 2026-12-15 | The live light has three colours (**decided**): green while the feed works, amber while it is stalled, red while it fails, each with a tooltip that counts down to what is due. `success` enters the chrome for it; amber no longer means live. A rate-limit is a stall, not an error, in the maker's words. |
| 0.9 | 2026-12-22 | Explicit media is blurred under the word "Explicit" until it is clicked (**decided**): the one exception to "no filter on a post's media" and "no label inside a post". A reveal is of one widget: "If two columns have the same post/media, revealing in one should not reveal in the other". The blur's strength and the label's look are *proposed*. |
| 0.10 | 2026-12-22 | A post in another language shows its source's translation in place of its text (**decided**: "Show any translations that are available to us, but do not make extra translation requests"), while the dashboard's "Translate Posts" is on. A post that came with one has a button that switches it between the two, whose tooltip says what it was translated from; no label goes inside the post. The button's drawing is *proposed*. |
| 0.11 | 2026-12-22 | A picture in a post no longer dims under the pointer. A gallery's tile (and a poll's picture) faded to 90% on hover: a tint on a post's media, which "shown as they are" rules out, and one that had the browser redraw the picture differently while it faded. The zoom cursor and the focus ring are what is left. The X sources show every picture at its original size. |
| 0.12 | 2026-12-22 | A post that names a traded asset shows its source's stock card (**decided** in kind: "Can we surface this information in Overlord", "use shadcn components"): the asset, what it trades at and a chart of its day, behind a widget's "Show stock cards". The chart is the source's, not Overlord's own, and its line is the one place the card takes a colour. The drawing is *proposed*. |
| 0.13 | 2026-12-25 | The time over an error, and the one a rate limit resets at, are in the reader's locale (12 or 24 hours) with the time zone (**decided**), in place of a fixed 24-hour clock. |
| 0.14 | 2026-12-25 | A post shows what its source discloses about it, such as "Made with AI" (**decided** in kind), in one quiet line below its text and gallery. The label is the source's, not Overlord's. The drawing is *proposed*. |
| 0.15 | 2026-12-25 | A post names the people tagged in its media (**decided** in kind), in one quiet line right below its gallery, each linked to their profile. The drawing is *proposed*. |
| 0.16 | 2026-12-25 | A link in a post's text or a list row's description is told by colour instead of an underline (**decided**: "Instead of underlining links within posts within the feed widget, let's instead color them", then "Update list widget as well"). The hue, `info`, and the underline while pointed at are *proposed*. |
| 0.17 | 2026-12-25 | A count in a post's metrics row rolls when it is updated, while the dashboard's "Animate New Items" is on (**decided** in kind: "animate these numbers whenever they update"). The roll's drawing is *proposed*. |
| 0.18 | 2026-12-25 | Resting on a person's name or an `@mention` in a post previews their profile in a card (**decided** in kind: "Add a profile preview upon hovering user @mentions and user names in posts within a feed widget", "Include banner", "No switch"). It is a `popover` over the post, so no device and no label goes inside one. The drawing is *proposed*. |
| 0.19 | 2026-12-25 | Resting on the "Replying to" line above a post previews the post it replies to in a card (**decided** in kind: the maker's words are under "Parent post previews"). It is a `popover` like the profile's, by the same rules. The drawing is *proposed*. |
| 0.20 | 2026-12-25 | A post from X that was edited has a pencil at the end of its author line, drawn as the icon of a "Replying to" line is (**decided**: the maker's words are under "Edited posts"). It opens the post's edit history, and its tooltip says "Edited". |
| 0.21 | 2026-12-25 | A parent post preview shows translations as a feed does, with the translate button (**decided**), and a translation X did not send with a post is asked of X (**decided**: "Ask X, feeds too", which reverses 0.10's "do not make extra translation requests"). With "Translate Posts" off there is no button and nothing is asked (**decided**). |
| 0.22 | 2026-12-25 | The banner and the avatar in a profile preview, and the avatar in a parent post preview, open in the media viewer (**decided**: the maker's words are under each). |
| 0.23 | 2026-12-25 | The numbers of a profile preview's Following and Followers link to those pages (**decided**: the maker's words are under "Profile previews"). |
| 0.24 | 2026-12-25 | Resting on an organization's badge beside a member's name previews the organization's profile (**decided**: the maker's words are under "Profile previews"). |
| 0.25 | 2026-12-26 | An organization's badge links to the organization's account, beside the author's own link rather than in it (**decided**). |
| 0.26 | 2026-12-26 | A hashtag shows the picture X gives it while its campaign runs (**decided** in kind: the maker's words are under "Hashflags"). The drawing is *proposed*. |
| 0.27 | 2026-12-26 | A post from X that names a campaign with a like animation plays it on its likes (**decided** in kind: the maker's words are under "Like animations"): the one exception to "no celebration". Hashflags said X's animations are left out. The drawing is *proposed*. |
| 0.28 | 2026-12-26 | A feed of GitHub's activity shows repositories as cards, each language with a dot in GitHub's own colour (**decided**: "Accepted, use GitHub's color"), the one colour that is no token. The owner's picture opens in the media viewer, people show as display name and `@username`, what was done stands where a post has its text, a fork names its original in a line like "Replying to", and the row is no link (all **decided**). The rest of the drawing is *proposed*. |
| 0.29 | 2026-12-27 | The logo of a stock card opens in the media viewer (**decided**: the maker's words are under "Stock cards"). |
| 0.30 | 2026-12-27 | Explicit media that was revealed has a small button on its thumbnail that blurs it again (**decided**: the maker's words are under "Explicit media"). The button's drawing is *proposed*. |
| 0.31 | 2026-12-27 | The context menu of GitHub's activity copies the link alone, named for what it is to (**decided**: the maker's words are under "Repository cards"). The wording is *proposed*. |
| 0.32 | 2026-12-27 | A poll's vote counts, each option's and the total, roll when they are updated, as the counts in a post's metrics row do (**decided**: the maker's words are under "Rolling counts"). |
| 0.33 | 2026-12-28 | A post from X that was deleted has a red border at its left and a trash can on its author line (**decided** in kind: the maker's words are under "Deleted posts"), one more use of `destructive`. The border's width and the tooltip are *proposed*. |
| 0.34 | 2026-12-28 | GitHub's activity shows whom the followed people follow, as a card like a repository's. The drawing is *proposed*. |

**Sign-off:** none yet.
