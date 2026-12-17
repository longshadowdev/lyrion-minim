# Icon concepts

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
