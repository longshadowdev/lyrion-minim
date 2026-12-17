// Generates the Lyrion Minim icon artwork as SVG. Run `./build.sh` to turn it
// into the platform icon files in src-tauri/icons.
//
// The mark is a minim (half note) with two sound waves, lime (#d4fca9, the
// Lyrion green) on charcoal. All shapes live in a 100x100 glyph box.
//
// Outputs (in the directory given as the first argument):
//   app-macos.svg      1024 canvas, 824 plate on Apple's macOS icon grid, with shadow
//   app.svg            1024 canvas, near full-bleed plate for Windows and Linux
//   app-small.svg      heavier strokes and a bigger glyph, for 16 to 32 px
//   tray-template.svg  black glyph on transparent, padded to menu bar size (macOS template)
const fs = require("fs");
const path = require("path");

const out = process.argv[2] || path.join(__dirname, "build");
fs.mkdirSync(out, { recursive: true });

const LIME = "#d4fca9";
const BG_TOP = "#2e332c";
const BG_BOTTOM = "#161a15";

const rad = (d) => (d * Math.PI) / 180;
const f2 = (v) => +v.toFixed(2);

// The notehead outline and its hole are tilted by different amounts, as in
// engraved music.
const HEAD_TILT = -24;
const HOLE_TILT = -38;

// Point on an ellipse centred at (cx, cy) with radii rx/ry rotated by rot degrees.
function ellPt(cx, cy, rx, ry, rot, t) {
  const a = rad(rot), x = rx * Math.cos(rad(t)), y = ry * Math.sin(rad(t));
  return [cx + x * Math.cos(a) - y * Math.sin(a), cy + x * Math.sin(a) + y * Math.cos(a)];
}

function ellPath(cx, cy, rx, ry, rot) {
  const a = ellPt(cx, cy, rx, ry, rot, 0), b = ellPt(cx, cy, rx, ry, rot, 180);
  return `M ${f2(a[0])} ${f2(a[1])} A ${rx} ${ry} ${rot} 1 0 ${f2(b[0])} ${f2(b[1])} ` +
    `A ${rx} ${ry} ${rot} 1 0 ${f2(a[0])} ${f2(a[1])} Z`;
}

// Right-most point of the tilted notehead, where its edge is vertical. The stem's
// right edge sits exactly here so the stem and head join cleanly.
function headRight(cx, cy, rx, ry) {
  const a = rad(HEAD_TILT);
  const t = Math.atan2(-ry * Math.sin(a), rx * Math.cos(a));
  return [
    cx + rx * Math.cos(t) * Math.cos(a) - ry * Math.sin(t) * Math.sin(a),
    cy + rx * Math.cos(t) * Math.sin(a) + ry * Math.sin(t) * Math.cos(a),
  ];
}

// The glyph in its 100x100 box. `weight` thickens the strokes and opens the
// notehead hole for small sizes.
function glyph(color, { weight = 1 } = {}) {
  const cx = 30, cy = 78, rx = 14, ry = 10, top = 12;
  const stemW = 6.2 * weight;
  const line = 6 * weight;
  const holeScale = weight > 1 ? 0.92 : 1;
  const [stemR, joinY] = headRight(cx, cy, rx, ry);
  const stemL = stemR - stemW;
  const outer = ellPath(cx, cy, rx, ry, HEAD_TILT);
  const hole = ellPath(cx, cy, rx * 0.62 * holeScale, ry * 0.46 * holeScale, HOLE_TILT);
  const r = Math.min(2, stemW / 3);
  const stem = `M ${f2(stemL)} ${f2(joinY)} L ${f2(stemL)} ${top + r} Q ${f2(stemL)} ${top} ${f2(stemL + r)} ${top} ` +
    `L ${f2(stemR - r)} ${top} Q ${f2(stemR)} ${top} ${f2(stemR)} ${top + r} L ${f2(stemR)} ${f2(joinY)} Z`;
  // Small sizes push the waves apart a little so they stay separate.
  const ax = stemR + 11 + (weight - 1) * 4;
  const gap = 10 + (weight - 1) * 6;
  return `<g transform="translate(1 0)" fill="${color}">
    <path fill-rule="evenodd" d="${outer} ${hole}"/>
    <path d="${stem}"/>
    <g fill="none" stroke="${color}" stroke-width="${f2(line)}" stroke-linecap="round">
      <path d="M ${f2(ax)} 32 A 16 16 0 0 1 ${f2(ax)} 56"/>
      <path d="M ${f2(ax + gap)} 22 A 28 28 0 0 1 ${f2(ax + gap)} 66"/>
    </g>
  </g>`;
}

// Bounds of the glyph in its 100x100 box, including stroke caps.
function glyphBox(weight = 1) {
  const cx = 30, cy = 78, rx = 14, ry = 10, a = rad(HEAD_TILT);
  const [stemR] = headRight(cx, cy, rx, ry);
  const line = 6 * weight;
  const ax = stemR + 11 + (weight - 1) * 4, gap = 10 + (weight - 1) * 6;
  const sagitta = 28 - Math.sqrt(28 * 28 - 22 * 22);
  const left = cx - Math.sqrt((rx * Math.cos(a)) ** 2 + (ry * Math.sin(a)) ** 2);
  const bottom = cy + Math.sqrt((rx * Math.sin(a)) ** 2 + (ry * Math.cos(a)) ** 2);
  const right = ax + gap + sagitta + line / 2;
  const top = Math.min(12, 22 - line / 2);
  return { x: left + 1, y: top, w: right - left, h: bottom - top };
}

const svg = (w, h, body, defs = "") =>
  `<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}" viewBox="0 0 ${w} ${h}">
<defs>${defs}</defs>
${body}
</svg>
`;

const gradient = `<linearGradient id="bg" x1="0" y1="0" x2="0" y2="1">
  <stop offset="0" stop-color="${BG_TOP}"/><stop offset="1" stop-color="${BG_BOTTOM}"/>
</linearGradient>`;

// A plate of `size` at (`x`, `x`) with the glyph centred, scaled to `fill` of the plate.
function plateIcon({ x, size, fill, weight = 1, shadow = true, rim = true, plateShadow = false }) {
  const r = size * 0.2245; // Apple's corner radius ratio (185.4 / 824)
  // Scale so the glyph's height is `fill` of the plate, then centre its box.
  const box = glyphBox(weight);
  const s = (size * fill) / box.h;
  const gx = x + size / 2 - (box.x + box.w / 2) * s;
  const gy = x + size / 2 - (box.y + box.h / 2) * s;
  const defs = gradient + (plateShadow
    ? `<filter id="ps" x="-10%" y="-10%" width="120%" height="130%">
  <feGaussianBlur stdDeviation="${f2(size * 0.0125)}"/></filter>`
    : "");
  let body = "";
  if (plateShadow) {
    body += `<rect x="${x}" y="${f2(x + size * 0.012)}" width="${size}" height="${size}" rx="${f2(r)}" fill="#000" opacity="0.35" filter="url(#ps)"/>\n`;
  }
  body += `<rect x="${x}" y="${x}" width="${size}" height="${size}" rx="${f2(r)}" fill="url(#bg)"/>\n`;
  if (shadow) {
    body += `<g transform="translate(${f2(gx)} ${f2(gy + s * 2.3)}) scale(${f2(s)})" opacity="0.25">${glyph("#000", { weight })}</g>\n`;
  }
  body += `<g transform="translate(${f2(gx)} ${f2(gy)}) scale(${f2(s)})">${glyph(LIME, { weight })}</g>\n`;
  if (rim) {
    const h = size / 1024;
    body += `<rect x="${f2(x + h)}" y="${f2(x + h)}" width="${f2(size - 2 * h)}" height="${f2(size - 2 * h)}" rx="${f2(r)}" fill="none" stroke="#fff" stroke-opacity="0.3" stroke-width="${f2(2 * h)}"/>\n`;
  }
  return { defs, body };
}

function write(name, w, h, { defs, body }) {
  fs.writeFileSync(path.join(out, name), svg(w, h, body, defs));
}

// macOS: the plate is 824 on a 1024 canvas (100 px margin), with a soft drop
// shadow, per Apple's icon template.
write("app-macos.svg", 1024, 1024, plateIcon({ x: 100, size: 824, fill: 0.6, plateShadow: true }));

// Windows and Linux: no system mask or margin convention, so the plate fills
// almost the whole canvas and stays legible in taskbars and launchers.
write("app.svg", 1024, 1024, plateIcon({ x: 32, size: 960, fill: 0.6 }));

// 16 to 32 px: plate fills the canvas, glyph larger with heavier strokes, and
// no glyph shadow or rim, which only blur at this size.
write("app-small.svg", 1024, 1024, plateIcon({ x: 0, size: 1024, fill: 0.76, weight: 1.45, shadow: false, rim: false }));

// macOS menu bar template: pure black glyph on transparent. macOS draws it at
// 18 pt tall and tints it for light, dark and highlighted menu bars, so it
// must be single colour with no background.
{
  // macOS scales the image to 18 pt tall, so the canvas carries the padding:
  // the glyph takes 13.5 pt of it, in line with the system's menu bar icons.
  // Slightly heavier strokes keep it crisp at that size.
  const weight = 1.3, box = glyphBox(weight);
  const h = box.h / 0.75, w = Math.max(h, box.w + 4);
  write("tray-template.svg", w, h, {
    defs: "",
    body: `<g transform="translate(${f2((w - box.w) / 2 - box.x)} ${f2((h - box.h) / 2 - box.y)})">${glyph("#000", { weight })}</g>`,
  });
}

console.log(`wrote ${out}`);
