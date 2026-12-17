# Icon concepts

![Icon concepts](sheet.png)

A minim (half note) stands in for the bar of a play glyph, with the play triangle beside it.

- `app-<concept>-<palette>.svg`: app icons (1024×1024, macOS-style rounded square)
- `tray-<concept>.svg`: monochrome menu bar glyphs (become template icons on macOS)
- `generate.js`: regenerates everything. Run `node generate.js <out-dir>`, then render the
  sheet with `rsvg-convert -z 2 <out-dir>/sheet.svg -o sheet.png`.
  Each concept is a few parameters (`lean`, `triRot`, `triScale`, `gap`, `head`).
