# Overlord — Logo system

**Status:** the mark and the wordmark are *decided* by the maker, 2026-12-14: "let's use Round
4 treatment C for the mark and Round 4 Orbitron 500 for the wordmark". Read here as drawing C
of round 4 (two rings), in the finish already decided (gold metal, amber light). The built
files are signed off the same day: "Built logos are approved". Not yet applied to the app.

## The mark: two rings

![The mark at 256 px](png/mark-256.png)

A scope with a graticule: a ring in four arcs, a thin second arc outside it on the left, a
fine range ring inside, a crosshair of needles through the gaps, a beam of light sweeping to
two o'clock, and a point at the centre. It is the largest drawing on his reference.

- **What it says.** The vantage: something that looks, steadily, from a fixed point. The beam
  is the tool looking, and it is the light: live. It is a radar's sweep laid over a crosshair,
  the two directions he asked for.
- **One drawing.** The same file at 16 px and at 512 px; nothing is taken out for small sizes.
  The needles, the inner ring and the outer arc are each under half a pixel wide in a browser
  tab, so there they are a trace and the ring, the beam and the point carry the mark.

On a 32-unit square, centred at 16, 16. Angles are clock positions.

| Part | Drawing | Colour |
|---|---|---|
| Face | disc, radius 15.5 | black |
| Needles | four, at 12, 3, 6 and 9 o'clock: 0.75 wide from the centre to radius 12.5, then tapering to 0.15 at radius 15.6 | gold metal |
| Inner ring | radius 5.6, stroke 0.6, at 80% | gold metal |
| Ring | radius 10.2, stroke 1.6, in four arcs; a gap of 13° at each needle | gold metal |
| Outer arc | radius 13.1, stroke 0.75, on the left only: the two arcs between 6 and 12 o'clock, with the same gaps | gold metal |
| Beam | the sector from 12 o'clock to two o'clock (62°), radius 13, so it passes over the ring and 2 past it. Opacity falls away from the leading edge (95% to nothing) and toward the centre (to a quarter) | amber |
| Leading edge | a line of 0.75 from the centre to radius 13, at two o'clock (28° above the horizontal) | amber |
| Point | a dot, radius 1.35 | amber |

The beam is two plain gradients, one across it and one from the centre out (as a mask). There
is no blur: his reference's glow is left out, because it does not survive a favicon, one
colour or a light page.

### Colour

| Part | Colour |
|---|---|
| Metal | the gold gradient (as in `mark.svg`), laid once across the whole drawing, top left to bottom right |
| Light | signal amber `#FFB000` |
| Face | `#000000`, on every background |

**The face is always black:** it is a screen. On the black wall it disappears; on a light page
the mark is a dark instrument. So one file serves dark and light, and the amber only ever sits
on black (11.46:1).

## The wordmark

`OVERLORD` in **Orbitron**, weight 500, capitals, tracked 0.26 em.

- **Licence:** SIL Open Font License 1.1 (checked on the npm package
  `@fontsource-variable/orbitron` 5.3.1).
- **It is outlines.** `wordmark.svg` and the lockups hold the letters as paths, so the app
  loads no font for it and Orbitron is used nowhere else: not for titles, labels or text.
  Those stay Inter and JetBrains Mono (`../../style-guide.md`, "Typography").
- It takes `currentColor` (near-white on dark, near-black on light) and is never set in the
  metal or the light.

## Files

| Variant | When | File |
|---|---|---|
| Mark | Wherever space is square or small: sidebar, avatars | `mark.svg` |
| Mark, flat gold | Where a gradient cannot be used | `mark-flat.svg` |
| Mark, one colour | Where there are no tints (`currentColor`); the face is open and the beam is solid | `mark-mono.svg` |
| Horizontal lockup | Default wherever the name is wanted: README, expanded sidebar | `lockup-horizontal.svg`, `-light` (dark wordmark), `-mono` |
| Stacked lockup | A square space large enough for the name | `lockup-stacked.svg`, `-light` |
| Wordmark | Beside something that already shows the mark; the phone's header | `wordmark.svg` |
| Favicon | The browser tab | `favicon.svg`, `png/favicon-{16,32,48}.png` |
| App icon | Notifications, home screen, anything the system masks | `app-icon.svg`, `png/app-icon-{180,192,512}.png` |

There is no monogram: the mark is the O.

**Horizontal lockup.** On the mark's 32 units: the mark, 10 of space, a hairline (0.5, the
wordmark's colour at 35%, from 5 to 27), 10 of space, then the wordmark at a capital height of
8.5, centred on the mark. The hairline is his reference's.

**Stacked lockup.** The mark at twice the size, 10 of space, the wordmark at a capital height
of 9, centred. No hairline.

**Favicon.** The same drawing, cropped to the outer arc's reach (radius 13.75) on a face of
that size. The needles' tips fall outside the crop, where they would be invisible anyway, and
the rings are a sixth larger in the tab.

**App icon.** The same drawing at twelve times its size on a black square, no rounding
(systems round it themselves). The mark sits inside the centre 80%, a maskable icon's safe
zone.

## Sizes and space

- **Minimum size, mark:** 16 px.
- **Minimum size, lockups:** 24 px high. Below that the wordmark's capitals are under 6 px.
- **Clear space:** a quarter of the mark's width on every side. Around a lockup, the
  wordmark's capital height.
- Print is not in scope: no CMYK or Pantone values, no size in millimetres.

## Misuse

1. It does not turn. No rotating beam, no pulse, no loading animation made of it: the chrome
   is still (`../../style-guide.md`, "Motion and sound").
2. One drawing. Nothing is removed for small sizes or added for large ones.
3. The face stays black, on every background.
4. The light is the beam, its edge and the point, and nothing else. The metal is never amber.
5. No glow, blur or shadow.
6. Nothing in the centre but the point: no target ring or bracket added.
7. Do not mirror or rotate it.
8. Do not put it inside a post, or on a picture or video.
9. The wordmark is Orbitron 500 in capitals at this tracking, and only the word `OVERLORD`.
   Orbitron sets nothing else.
10. No tagline, no noun locked up with it, and nothing of the Call of Duty character or the
    franchise's insignia beside it.

## Where it lives

| Place | Variant | Notes |
|---|---|---|
| Browser tab | `favicon.svg` | Its main home. Replaces the placeholder `web/static/favicon.svg` (three tiles, a blue the palette does not have). Not yet replaced. |
| Sidebar header | `mark.svg`, 24 px; expanded, `lockup-horizontal.svg` at 24 px | The header already shows `/favicon.svg` at 24 px with "Overlord" in Inter semibold; the lockup replaces both. |
| Desktop notification | `png/app-icon-192.png` as the `icon` when the author has no avatar picture | Today the icon is the author's avatar, and nothing without one. |
| Home screen | `png/app-icon-180.png` (`apple-touch-icon`), 192 and 512 for a manifest | No manifest exists today. |
| README | `lockup-horizontal.svg`, with `lockup-horizontal-light.svg` for GitHub's light theme (`<picture>`) | 40 px high. |
| Phone header | `wordmark.svg` | |

## Not verified

- **Where the maker's reference came from** was not checked.
- **Likeness to existing marks.** A scope with a crosshair is a common pictogram. No search
  for similar logos was made.
- **Real tabs.** Checked in rendered mock-ups at 16 px and in a ten-times enlargement of those
  16 pixels, not on the second monitor.
- **The mask.** The beam's fade toward the centre is an SVG mask. Browsers draw it; a tool
  that does not would show the beam at full strength at the centre, which still reads.
- **People.** Nobody was shown the mark and asked what it is.
