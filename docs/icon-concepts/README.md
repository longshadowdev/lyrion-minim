# Icon concepts

## Round 5: concept 4 in Lyrion colours

![Round 5](round-5/sheet.png)

Six palettes built around Lyrion green `#d4fca9`. Lime on a dark background: charcoal, forest and ink blue. A dark glyph on a lime background: forest and charcoal. And a tonal, all-green version. The menu bar icon stays a monochrome template whatever the app icon colour. Full-size SVGs are in `round-5/`.

## Round 4: softening the flag

![Round 4](round-4/sheet.png)

Concept 4 (current favourite) and round 3's concept 2 for comparison, then four softer flags for concept 2:
**2a** outline, **2b** smaller and rounder, **2c** open flag (the stem is its back edge), **2d** waving pennant.

Files: [`round-4/`](round-4/)

## Round 3

![Round 3](round-3/sheet.png)

Shortlist: **A** (upright minim + play), **2** (play-flag minim, with a slightly wider gap), **4** (minim with sound).
The notehead/stem joint is fixed in all three. The notehead is tilted 24° (only its hollow is steeper),
and the stem's right edge sits exactly on the notehead's right-most point:

![Joint close-up](round-3/junction-closeup.png)

Files: [`round-3/`](round-3/)

## Round 2

![Round 2](round-2/sheet.png)

- **A**: upright minim + play (round 1 pick, for comparison)
- **1**: minim pause (pairs with A to show play state)
- **2**: play-flag minim (the triangle is the note's flag)
- **4**: minim with sound waves
- **5**: single continuous stroke
- **7**: popover app icon, with A in the menu bar

Files: [`round-2/`](round-2/) (`app-<concept>-<palette>.svg`, `tray-<concept>.svg`, `generate.js`)

## Round 1

![Round 1](sheet.png)

A minim (half note) stands in for the bar of a play glyph. Concepts A to D vary the lean.
A was preferred.

## Regenerating

`node generate.js <out-dir>` (or `round-2/generate.js`), then
`rsvg-convert -z 2 <out-dir>/sheet.svg -o sheet.png`.
