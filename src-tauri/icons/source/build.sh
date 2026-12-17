#!/usr/bin/env bash
# Rebuilds every icon in src-tauri/icons from generate.js.
#
# Needs: node, rsvg-convert (librsvg), ImageMagick (convert) and the Tauri CLI
# (cargo tauri). On macOS: brew install librsvg imagemagick
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
icons="$(dirname "$here")"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

# 1. Artwork (the SVGs are committed so they can be reused elsewhere).
node "$here/generate.js" "$here/svg"
svg="$here/svg"

render() { rsvg-convert -w "$2" -h "$2" "$svg/$1.svg" -o "$3"; }

render app 1024 "$tmp/app.png"
render app-macos 1024 "$tmp/app-macos.png"

# 2. Windows and Linux PNGs, the Windows Store logos and icon.png, from the
#    near full-bleed artwork.
cargo tauri icon "$tmp/app.png" -o "$tmp/std" >/dev/null 2>&1
cp "$tmp/std"/{128x128.png,128x128@2x.png,icon.png,StoreLogo.png} "$icons/"
cp "$tmp/std"/Square*Logo.png "$icons/"

# 3. macOS .icns from the artwork on Apple's icon grid (transparent margin
#    and drop shadow, like other Dock icons).
cargo tauri icon "$tmp/app-macos.png" -o "$tmp/mac" >/dev/null 2>&1
cp "$tmp/mac/icon.icns" "$icons/"

# 4. Windows .ico: 16 to 32 px use the heavier small-size artwork, which a
#    plain downscale would blur. 48 px and up use the standard artwork.
for s in 16 20 24 32; do render app-small "$s" "$tmp/ico-$s.png"; done
for s in 40 48 64 256; do render app "$s" "$tmp/ico-$s.png"; done
convert "$tmp"/ico-{16,20,24,32,40,48,64,256}.png "$icons/icon.ico"

# Linux uses 32x32.png for small launcher and menu entries.
render app-small 32 "$icons/32x32.png"

# 5. Tray icons.
mkdir -p "$icons/tray"
# macOS menu bar: a template image (black + alpha) that macOS tints for light,
# dark and selected states. It is drawn 18 pt tall, so 36 px covers Retina.
rsvg-convert -h 36 "$svg/tray-template.svg" -o "$icons/tray/macos-template.png"
# Windows notification area: full colour, 32 px (16 px at 100%, 32 px at 200%).
render app-small 32 "$icons/tray/windows.png"
# Linux: full colour, since panels can be light or dark and AppIndicator has no
# template mode. 64 px stays sharp on HiDPI panels.
render app-small 64 "$icons/tray/linux.png"

# 6. The icon shown in the About and update windows.
cp "$svg/app.svg" "$(dirname "$(dirname "$icons")")/ui/icon.svg"

echo "icons written to $icons"
