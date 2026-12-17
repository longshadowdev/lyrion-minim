// Round 2 icon concepts. Each concept defines a monochrome glyph in a
// 100x100 box (menu bar template icon) and optionally custom app-icon art.
const fs = require("fs");
const out = process.argv[2];
fs.mkdirSync(out, { recursive: true });

const rad = (d) => (d * Math.PI) / 180;
const f2 = (v) => v.toFixed(2);
// Point on an ellipse centred at (cx,cy), radii rx/ry, rotated by rotDeg, at parameter t (deg).
const ellPt = (cx, cy, rx, ry, rotDeg, t) => {
  const a = rad(rotDeg), x = rx * Math.cos(rad(t)), y = ry * Math.sin(rad(t));
  return [cx + x * Math.cos(a) - y * Math.sin(a), cy + x * Math.sin(a) + y * Math.cos(a)];
};
const ell = (cx, cy, a, b) =>
  `M ${cx - a} ${cy} a ${a} ${b} 0 1 0 ${2 * a} 0 a ${a} ${b} 0 1 0 ${-2 * a} 0 Z`;

// Hollow minim notehead centred at (cx, cy).
const HEAD_TILT = -24, HOLE_TILT = -38;
function notehead(cx, cy, rx = 13, ry = 9.3) {
  const outer = ellPath(cx, cy, rx, ry, HEAD_TILT);
  const hole = ellPath(cx, cy, rx * 0.62, ry * 0.46, HOLE_TILT);
  return `<path fill-rule="evenodd" d="${outer} ${hole}"/>`;
}
// A rotated ellipse as a path (two arcs), so the hole and outline can differ in tilt.
function ellPath(cx, cy, rx, ry, rot) {
  const a = ellPt(cx, cy, rx, ry, rot, 0), b = ellPt(cx, cy, rx, ry, rot, 180);
  return `M ${f2(a[0])} ${f2(a[1])} A ${rx} ${ry} ${rot} 1 0 ${f2(b[0])} ${f2(b[1])} A ${rx} ${ry} ${rot} 1 0 ${f2(a[0])} ${f2(a[1])} Z`;
}
// Right-most point of the tilted notehead: where its edge is vertical.
function headRight(cx, cy, rx, ry) {
  const a = rad(HEAD_TILT);
  const t = Math.atan2(-ry * Math.sin(a), rx * Math.cos(a));
  return [cx + rx * Math.cos(t) * Math.cos(a) - ry * Math.sin(t) * Math.sin(a),
          cy + rx * Math.cos(t) * Math.sin(a) + ry * Math.sin(t) * Math.cos(a)];
}
// Stem-up minim: notehead left of the stem. Returns markup and the stem's x range.
function minim({ cx, cy, rx = 13, ry = 9.3, top = 14, w = 5.6 }) {
  const [stemR, joinY] = headRight(cx, cy, rx, ry);
  const stemL = stemR - w;
  // Square-bottomed stem ending at the tangent point; rounded top only.
  const stem = `<path d="M ${f2(stemL)} ${f2(joinY)} L ${f2(stemL)} ${top + 2} Q ${f2(stemL)} ${top} ${f2(stemL + 2)} ${top}
    L ${f2(stemR - 2)} ${top} Q ${f2(stemR)} ${top} ${f2(stemR)} ${top + 2} L ${f2(stemR)} ${f2(joinY)} Z"/>`;
  return `${notehead(cx, cy, rx, ry)}${stem}`;
}
const stemRight = (cx, cy, rx = 13, ry = 9.3) => headRight(cx, cy, rx, ry)[0];
const tri = (pts, sw = 6, fill) =>
  `<path d="M${pts.map((p) => p.join(" ")).join(" L")} Z" stroke="${fill}" stroke-width="${sw}" stroke-linejoin="round"/>`;

// Concept 2's minim, shared by all the flag variants.
const M2 = { cx: 33, cy: 79, rx: 14, ry: 10, top: 12, w: 6.2 };
const sr2 = () => stemRight(M2.cx, M2.cy, M2.rx, M2.ry);
const LINE = 6;   // matches concept 4's arcs
const outline = (d, c) => `<path d="${d}" fill="none" stroke="${c}" stroke-width="${LINE}" stroke-linecap="round" stroke-linejoin="round"/>`;

const concepts = [
  {
    id: "4", name: "Minim with sound (current favourite)",
    note: "For comparison: consistent line weight throughout.",
    glyph: (c) => {
      const sr = stemRight(30, 78, 14, 10), ax = sr + 11;
      return `<g transform="translate(1 0)">${minim({ cx: 30, cy: 78, rx: 14, ry: 10, top: 12, w: 6.2 })}
        <g fill="none" stroke="${c}" stroke-width="${LINE}" stroke-linecap="round">
          <path d="M ${f2(ax)} 32 A 16 16 0 0 1 ${f2(ax)} 56"/>
          <path d="M ${f2(ax + 10)} 22 A 28 28 0 0 1 ${f2(ax + 10)} 66"/>
        </g></g>`;
    },
  },
  {
    id: "2", name: "Play-flag minim (round 3)",
    note: "For comparison: solid triangle flag.",
    glyph: (c) => {
      const bx = sr2() + 6.5;
      return `<g transform="translate(5 0)">${minim(M2)}${tri([[bx, 15], [bx, 57], [bx + 32, 36]], 5, c)}</g>`;
    },
  },
  {
    id: "2a", name: "Outline flag",
    note: "Same triangle, drawn as an outline at the line weight of concept 4.",
    glyph: (c) => {
      const bx = sr2() + 9.5;
      return `<g transform="translate(4 0)">${minim(M2)}${outline(`M ${f2(bx)} 17 L ${f2(bx)} 55 L ${f2(bx + 28)} 36 Z`, c)}</g>`;
    },
  },
  {
    id: "2b", name: "Smaller, rounder flag",
    note: "Still solid, but about half the area with softer corners, so it reads as an accent.",
    glyph: (c) => {
      const bx = sr2() + 7;
      return `<g transform="translate(6 0)">${minim(M2)}${tri([[bx, 17], [bx, 47], [bx + 22, 32]], 8, c)}</g>`;
    },
  },
  {
    id: "2c", name: "Open flag",
    note: "Two strokes from the stem; the stem itself is the flag's back edge. Most like a line drawing.",
    glyph: (c) => {
      const x = sr2() - LINE / 2;
      return `<g transform="translate(4 0)">${minim(M2)}${outline(`M ${f2(x)} 15 L ${f2(x + 32)} 34 L ${f2(x)} 53`, c)}</g>`;
    },
  },
  {
    id: "2d", name: "Waving pennant",
    note: "Outline flag with gently curved sides, as if it's flying.",
    glyph: (c) => {
      const bx = sr2() + 9.5;
      return `<g transform="translate(3 0)">${minim(M2)}${outline(
        `M ${f2(bx)} 17 Q ${f2(bx + 12)} 20 ${f2(bx + 30)} 34 Q ${f2(bx + 14)} 42 ${f2(bx)} 55 Z`, c)}</g>`;
    },
  },
];

const palettes = [
  { id: "gold", name: "Gold on charcoal", bg1: "#3a3a3c", bg2: "#1c1c1e", fg: "#e3c56f", rim: "#ffffff", panel: "#2c2c2e" },
  { id: "dark", name: "Charcoal on gold", bg1: "#f0d77f", bg2: "#c9a43f", fg: "#1f1f21", rim: "#000000", panel: "#f7e7ad" },
  { id: "teal", name: "White on teal", bg1: "#2f8f9d", bg2: "#1b5e6b", fg: "#ffffff", rim: "#ffffff", panel: "#22717e" },
];

function appIcon(c, p, uid) {
  const g = (fill) => `<g fill="${fill}">${c.glyph(fill)}</g>`;
  const art = c.app ? c.app(p, uid, g) : `
    <rect x="100" y="100" width="824" height="824" rx="185" fill="url(#bg${uid})"/>
    <g transform="translate(212 226) scale(6)" opacity="0.25">${g("#000")}</g>
    <g transform="translate(212 212) scale(6)">${g(p.fg)}</g>`;
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024">
  <defs><linearGradient id="bg${uid}" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="${p.bg1}"/><stop offset="1" stop-color="${p.bg2}"/></linearGradient></defs>
  ${art}
  <rect x="100.5" y="100.5" width="823" height="823" rx="185" fill="none" stroke="${p.rim}" stroke-opacity="0.3"/>
</svg>`;
}
const tray = (c, fill) => `<g fill="${fill}">${c.glyph(fill)}</g>`;

const inner = (svg) => svg.replace(/^<svg[^>]*>/, "").replace(/<\/svg>\s*$/, "");
const esc = (s) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;");
const W = 1240, rowH = 300;
let y = 96, body = "";
concepts.forEach((c, ci) => {
  palettes.forEach((p) => fs.writeFileSync(`${out}/app-${c.id}-${p.id}.svg`, appIcon(c, p, "")));
  fs.writeFileSync(`${out}/tray-${c.id}.svg`, `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100">${tray(c, "#000")}</svg>`);
  body += `<rect x="24" y="${y}" width="${W - 48}" height="${rowH - 18}" rx="14" fill="#fff"/>
    <rect x="44" y="${y + 16}" width="26" height="22" rx="5" fill="#1d1d1f"/>
    <text x="57" y="${y + 32}" font-size="15" font-weight="bold" fill="#fff" text-anchor="middle">${c.id}</text>
    <text x="80" y="${y + 33}" font-size="17" font-weight="bold" fill="#1d1d1f">${esc(c.name)}</text>
    <text x="44" y="${y + 58}" font-size="13" fill="#515154">${esc(c.note)}</text>`;
  palettes.forEach((p, pi) => {
    const x = 34 + pi * 205;
    body += `<svg x="${x}" y="${y + 66}" width="200" height="200" viewBox="0 0 1024 1024">${inner(appIcon(c, p, `${ci}${pi}`))}</svg>
      <text x="${x + 100}" y="${y + 268}" font-size="12" fill="#6e6e73" text-anchor="middle">${p.name}</text>`;
  });
  const mx = 680;
  [["#e8e8ea", "#000"], ["#2b2b2d", "#fff"]].forEach(([bg, fg], i) => {
    const my = y + 84 + i * 40;
    body += `<rect x="${mx}" y="${my}" width="300" height="26" rx="6" fill="${bg}"/>
      <text x="${mx + 12}" y="${my + 18}" font-size="13" fill="${fg}">Finder   File   Edit</text>
      <svg x="${mx + 196}" y="${my + 4}" width="18" height="18" viewBox="0 0 100 100">${tray(c, fg)}</svg>
      <text x="${mx + 226}" y="${my + 18}" font-size="13" fill="${fg}">Thu 9:41</text>`;
  });
  [16, 32, 64].forEach((s, i) => {
    const sx = mx + [0, 30, 76][i];
    body += `<svg x="${sx}" y="${y + 236 - s}" width="${s}" height="${s}" viewBox="0 0 1024 1024">${inner(appIcon(c, palettes[0], `${ci}s${i}`))}</svg>`;
  });
  body += `<text x="${mx}" y="${y + 258}" font-size="12" fill="#6e6e73">Menu bar (actual size); app icon 16/32/64px</text>
    <rect x="1000" y="${y + 84}" width="196" height="180" rx="10" fill="#f5f5f7"/>
    <svg x="1028" y="${y + 92}" width="140" height="140" viewBox="0 0 100 100">${tray(c, "#000")}</svg>
    <text x="1098" y="${y + 255}" font-size="12" fill="#6e6e73" text-anchor="middle">Menu bar glyph, enlarged</text>`;
  y += rowH;
});
fs.writeFileSync(`${out}/sheet.svg`, `<svg xmlns="http://www.w3.org/2000/svg" width="${W}" height="${y + 10}" font-family="DejaVu Sans, sans-serif">
  <rect width="100%" height="100%" fill="#ececee"/>
  <text x="34" y="46" font-size="24" font-weight="bold" fill="#1d1d1f">Lyrion Minim: icon concepts, round 4: softening the flag</text>
  <text x="34" y="72" font-size="14" fill="#6e6e73">Full-colour app icon in three palettes; monochrome menu bar glyph on light and dark menu bars.</text>
  ${body}</svg>`);
console.log("wrote", out);
