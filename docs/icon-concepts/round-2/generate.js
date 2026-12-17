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
function notehead(cx, cy, rx = 13, ry = 9.3) {
  return `<g transform="rotate(-24 ${cx} ${cy})"><path fill-rule="evenodd" transform="rotate(-14 ${cx} ${cy})"
    d="${ell(cx, cy, rx, ry)} ${ell(cx, cy, rx * 0.64, ry * 0.46)}"/></g>`;
}
// Stem-up minim: notehead left of the stem. Returns markup and the stem's x range.
function minim({ cx, cy, rx = 13, ry = 9.3, top = 14, w = 5.6, mirror = false }) {
  const stemR = cx + rx * 0.86, stemL = stemR - w;
  const g = `${notehead(cx, cy, rx, ry)}<rect x="${f2(stemL)}" y="${top}" width="${w}" height="${f2(cy - top - 2)}" rx="2"/>`;
  return mirror ? `<g transform="translate(${2 * (stemR - w / 2)} 0) scale(-1 1)">${g}</g>` : g;
}
const tri = (pts, sw = 6, fill) =>
  `<path d="M${pts.map((p) => p.join(" ")).join(" L")} Z" stroke="${fill}" stroke-width="${sw}" stroke-linejoin="round"/>`;

const concepts = [
  {
    id: "A", name: "Upright minim + play (round 1 pick)",
    note: "For comparison. Stem stands in for the bar of a play glyph.",
    glyph: (c) => `<g transform="translate(5 -1)">${minim({ cx: 27, cy: 78 })}${tri([[54, 17], [54, 75], [86, 46]], 6, c)}</g>`,
  },
  {
    id: "1", name: "Minim pause",
    note: "Two minims as the bars of a pause symbol, noteheads turned outward. Pairs with A to show play state.",
    glyph: () => {
      const l = minim({ cx: 30, cy: 77, rx: 12.5, ry: 9 });   // stem right edge ≈ 40.75
      return `<g transform="translate(0.5 -1)">${l}<g transform="translate(99 0) scale(-1 1)">${minim({ cx: 30, cy: 77, rx: 12.5, ry: 9 })}</g></g>`;
    },
  },
  {
    id: "2", name: "Play-flag minim",
    note: "One shape: the play triangle is the note's flag, flying from the top of the stem.",
    glyph: (c) => `<g transform="translate(7 0)">${minim({ cx: 33, cy: 79, rx: 14, ry: 10, top: 12, w: 6.2 })}
      ${tri([[48, 15], [48, 57], [80, 36]], 5, c)}</g>`,
  },
  {
    id: "4", name: "Minim with sound",
    note: "A single clean minim with two sound-wave arcs, so it reads as audio rather than sheet music.",
    glyph: (c) => `<g transform="translate(2 0)">${minim({ cx: 30, cy: 78, rx: 14, ry: 10, top: 12, w: 6.2 })}
      <g fill="none" stroke="${c}" stroke-width="6" stroke-linecap="round">
        <path d="M 58 32 A 16 16 0 0 1 58 56"/>
        <path d="M 68 22 A 28 28 0 0 1 68 66"/>
      </g></g>`,
  },
  {
    id: "5", name: "Single stroke",
    note: "Stem and notehead drawn as one continuous line. Nods to 'minimal'; stroke kept heavy for 16px.",
    glyph: (c) => {
      const cx = 40, cy = 74, rx = 18, ry = 12.5, rot = -24;
      const start = ellPt(cx, cy, rx, ry, rot, -8);          // where the stem meets the loop
      const opp = ellPt(cx, cy, rx, ry, rot, 172);
      const end = ellPt(cx, cy, rx, ry, rot, -30);           // overshoot slightly past the join
      const d = `M ${f2(start[0] + 3)} 12 C ${f2(start[0] + 1)} 40, ${f2(start[0])} 55, ${f2(start[0])} ${f2(start[1])}
        A ${rx} ${ry} ${rot} 0 1 ${f2(opp[0])} ${f2(opp[1])}
        A ${rx} ${ry} ${rot} 0 1 ${f2(end[0])} ${f2(end[1])}`;
      return `<path d="${d}" fill="none" stroke="${c}" stroke-width="6.5" stroke-linecap="round" stroke-linejoin="round" transform="translate(2 0)"/>`;
    },
  },
  {
    id: "7", name: "Popover (app icon) + A (menu bar)",
    note: "App icon shows what the app is: a player hanging from the menu bar. Menu bar keeps the simple A glyph.",
    glyph: (c) => `<g transform="translate(5 -1)">${minim({ cx: 27, cy: 78 })}${tri([[54, 17], [54, 75], [86, 46]], 6, c)}</g>`,
    app: (p, uid, g) => `
      <rect x="100" y="100" width="824" height="824" rx="185" fill="url(#bg${uid})"/>
      <rect x="262" y="318" width="500" height="480" rx="64" fill="#000" opacity="0.28" transform="translate(0 14)"/>
      <path d="M 512 250 L 566 320 L 458 320 Z" fill="${p.panel}" stroke="${p.panel}" stroke-width="16" stroke-linejoin="round"/>
      <rect x="262" y="318" width="500" height="480" rx="64" fill="${p.panel}"/>
      <g transform="translate(362 408) scale(3)">${g(p.fg)}</g>`,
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
  <text x="34" y="46" font-size="24" font-weight="bold" fill="#1d1d1f">Lyrion Minim: icon concepts, round 2</text>
  <text x="34" y="72" font-size="14" fill="#6e6e73">Full-colour app icon in three palettes; monochrome menu bar glyph on light and dark menu bars.</text>
  ${body}</svg>`);
console.log("wrote", out);
