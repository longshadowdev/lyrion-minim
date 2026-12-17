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


const LINE = 6;
function glyph4(c) {
  const sr = stemRight(30, 78, 14, 10), ax = sr + 11;
  return `<g transform="translate(1 0)">${minim({ cx: 30, cy: 78, rx: 14, ry: 10, top: 12, w: 6.2 })}
    <g fill="none" stroke="${c}" stroke-width="${LINE}" stroke-linecap="round">
      <path d="M ${f2(ax)} 32 A 16 16 0 0 1 ${f2(ax)} 56"/>
      <path d="M ${f2(ax + 10)} 22 A 28 28 0 0 1 ${f2(ax + 10)} 66"/>
    </g></g>`;
}
const concept = { id: "4", glyph: glyph4 };

const LIME = "#d4fca9";
const palettes = [
  { id: "lime-charcoal", name: "Lime on charcoal", hex: "#d4fca9 on #2e332c → #161a15", bg1: "#2e332c", bg2: "#161a15", fg: LIME, rim: "#ffffff" },
  { id: "lime-forest", name: "Lime on forest", hex: "#d4fca9 on #2f5a2a → #173416", bg1: "#2f5a2a", bg2: "#173416", fg: LIME, rim: "#ffffff" },
  { id: "lime-ink", name: "Lime on ink blue", hex: "#d4fca9 on #2b3a4a → #141c26", bg1: "#2b3a4a", bg2: "#141c26", fg: LIME, rim: "#ffffff" },
  { id: "forest-lime", name: "Forest on lime", hex: "#1d3a1a on #e2fdc4 → #b5e97e", bg1: "#e2fdc4", bg2: "#b5e97e", fg: "#1d3a1a", rim: "#000000" },
  { id: "charcoal-lime", name: "Charcoal on lime", hex: "#1c1f1b on #d4fca9 → #a6dc6c", bg1: "#d4fca9", bg2: "#a6dc6c", fg: "#1c1f1b", rim: "#000000" },
  { id: "tonal", name: "Tonal lime", hex: "#3f7a26 on #e6fecb → #c4f293", bg1: "#e6fecb", bg2: "#c4f293", fg: "#3f7a26", rim: "#000000" },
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

fs.mkdirSync(out, { recursive: true });
const inner = (svg) => svg.replace(/^<svg[^>]*>/, "").replace(/<\/svg>\s*$/, "");
const icon = (p, uid) => appIcon(concept, p, uid);
const W = 1240, cardW = 586, cardH = 330;
let body = "";
palettes.forEach((p, i) => {
  fs.writeFileSync(`${out}/app-4-${p.id}.svg`, icon(p, ""));
  const x = 24 + (i % 2) * (cardW + 20), y = 96 + Math.floor(i / 2) * (cardH + 20);
  body += `<rect x="${x}" y="${y}" width="${cardW}" height="${cardH}" rx="14" fill="#fff"/>
    <text x="${x + 20}" y="${y + 32}" font-size="17" font-weight="bold" fill="#1d1d1f">${p.name}</text>
    <text x="${x + 20}" y="${y + 54}" font-size="12" fill="#6e6e73">${p.hex}</text>
    <svg x="${x + 6}" y="${y + 66}" width="250" height="250" viewBox="0 0 1024 1024">${inner(icon(p, `b${i}`))}</svg>`;
  // Light and dark desktop strips with Dock-size (64) and Finder-size (32, 16) icons.
  [["#f2f2f4", "Light"], ["#2a2a2c", "Dark"]].forEach(([bg, label], j) => {
    const sx = x + 270, sy = y + 76 + j * 120, tc = j ? "#bbbbbf" : "#6e6e73";
    body += `<rect x="${sx}" y="${sy}" width="296" height="108" rx="10" fill="${bg}"/>
      <svg x="${sx + 14}" y="${sy + 14}" width="80" height="80" viewBox="0 0 1024 1024">${inner(icon(p, `d${i}${j}`))}</svg>
      <svg x="${sx + 110}" y="${sy + 22}" width="64" height="64" viewBox="0 0 1024 1024">${inner(icon(p, `e${i}${j}`))}</svg>
      <svg x="${sx + 190}" y="${sy + 38}" width="32" height="32" viewBox="0 0 1024 1024">${inner(icon(p, `f${i}${j}`))}</svg>
      <svg x="${sx + 240}" y="${sy + 46}" width="16" height="16" viewBox="0 0 1024 1024">${inner(icon(p, `g${i}${j}`))}</svg>
      <text x="${sx + 284}" y="${sy + 98}" font-size="11" fill="${tc}" text-anchor="end">${label} desktop · 80/64/32/16</text>`;
  });
});
const H = 96 + Math.ceil(palettes.length / 2) * (cardH + 20) + 70;
const trayY = H - 60;
body += `<text x="34" y="${trayY}" font-size="13" fill="#515154">The menu bar icon stays monochrome (a macOS template image) whatever the app icon colour:</text>
  <rect x="34" y="${trayY + 12}" width="250" height="26" rx="6" fill="#e8e8ea"/>
  <svg x="210" y="${trayY + 16}" width="18" height="18" viewBox="0 0 100 100"><g fill="#000">${glyph4("#000")}</g></svg>
  <text x="46" y="${trayY + 30}" font-size="13" fill="#000">Finder   File</text>
  <rect x="300" y="${trayY + 12}" width="250" height="26" rx="6" fill="#2b2b2d"/>
  <svg x="476" y="${trayY + 16}" width="18" height="18" viewBox="0 0 100 100"><g fill="#fff">${glyph4("#fff")}</g></svg>
  <text x="312" y="${trayY + 30}" font-size="13" fill="#fff">Finder   File</text>`;
fs.writeFileSync(`${out}/sheet.svg`, `<svg xmlns="http://www.w3.org/2000/svg" width="${W}" height="${H}" font-family="DejaVu Sans, sans-serif">
  <rect width="100%" height="100%" fill="#ececee"/>
  <text x="34" y="46" font-size="24" font-weight="bold" fill="#1d1d1f">Lyrion Minim: concept 4 in Lyrion colours</text>
  <text x="34" y="72" font-size="14" fill="#6e6e73">Built around Lyrion green #d4fca9.</text>
  ${body}</svg>`);
console.log("wrote", out);
