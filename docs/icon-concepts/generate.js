// Icon concepts for Lyrion Minim: a minim (half note) stands in for the bar
// of a "|>" play glyph. Writes individual SVGs and a self-contained sheet.svg.
const fs = require("fs");
const out = process.argv[2];

const rad = (d) => (d * Math.PI) / 180;
// Rotate point p about c by deg (SVG convention: positive = clockwise).
const rot = ([x, y], [cx, cy], deg) => {
  const a = rad(deg), dx = x - cx, dy = y - cy;
  return [cx + dx * Math.cos(a) - dy * Math.sin(a), cy + dx * Math.sin(a) + dy * Math.cos(a)];
};
const f2 = (v) => v.toFixed(2);
const poly = (ps) => "M" + ps.map((p) => p.map(f2).join(" ")).join(" L") + " Z";

// The mark in a 100x100 box.
//   lean     minim tilt (deg, + = leaning forward/right)
//   triRot   triangle tilt about its centroid (+ = clockwise)
//   gap      clearance between stem and triangle
function glyph({ lean = 0, triRot = 0, triScale = 1, gap = 7, head = 1, fill = "#000" }) {
  const hx = 30, hy = 78, rx = 13.5 * head, ry = 9.6 * head;
  const stemW = 5.6, stemTop = 14;
  const stemR = hx + rx * 0.86;      // stem's right edge meets the notehead's right side
  const stemL = stemR - stemW;
  const pivot = [stemR - stemW / 2, hy];
  const stem = [[stemL, stemTop], [stemR, stemTop], [stemR, hy - 2], [stemL, hy - 2]]
    .map((p) => rot(p, pivot, lean));
  const headC = rot([hx, hy], pivot, lean);

  // Triangle: build, rotate, then slide right until its back corners clear
  // the (possibly leaning) stem by `gap` (+3 for the rounded-corner stroke).
  const h = 58 * triScale, w = 34 * triScale, cy = 46;
  let tri = [[0, cy - h / 2], [0, cy + h / 2], [w, cy]].map((p) => rot(p, [w / 3, cy], triRot));
  const [top, bot] = [stem[1], stem[2]];
  const stemEdgeX = (y) => bot[0] + ((y - bot[1]) * (top[0] - bot[0])) / (top[1] - bot[1]);
  const shift = Math.max(...tri.slice(0, 2).map(([x, y]) => stemEdgeX(y) + gap + 3 - x));
  tri = tri.map(([x, y]) => [x + shift, y]);

  // Centre by bounding box.
  const pts = [
    ...stem,
    ...tri.flatMap(([x, y]) => [[x + 3, y + 3], [x - 3, y - 3]]),
    [headC[0] - rx - 1, headC[1]], [headC[0] + rx, headC[1]],
    [headC[0], headC[1] + ry + 1], [headC[0], headC[1] - ry],
  ];
  const xs = pts.map((p) => p[0]), ys = pts.map((p) => p[1]);
  const dx = 50 - (Math.min(...xs) + Math.max(...xs)) / 2;
  const dy = 50 - (Math.min(...ys) + Math.max(...ys)) / 2;

  const ell = (a, b) => `M ${hx - a} ${hy} a ${a} ${b} 0 1 0 ${2 * a} 0 a ${a} ${b} 0 1 0 ${-2 * a} 0 Z`;
  return `<g transform="translate(${f2(dx)} ${f2(dy)})" fill="${fill}">
    <g transform="rotate(${lean} ${f2(pivot[0])} ${f2(pivot[1])})">
      <path fill-rule="evenodd" transform="rotate(-24 ${hx} ${hy})" d="${ell(rx, ry)} ${ell(rx * 0.64, ry * 0.46)}"/>
    </g>
    <path d="${poly(stem)}" stroke="${fill}" stroke-width="0.8" stroke-linejoin="round"/>
    <path d="${poly(tri)}" stroke="${fill}" stroke-width="6" stroke-linejoin="round"/>
  </g>`;
}

// macOS-style app icon (rounded square, gradient, soft offset shadow).
function appIcon(g, { bg1, bg2, fg, rim }, uid) {
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024">
  <defs><linearGradient id="bg${uid}" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="${bg1}"/><stop offset="1" stop-color="${bg2}"/>
  </linearGradient></defs>
  <rect x="100" y="100" width="824" height="824" rx="185" fill="url(#bg${uid})"/>
  <rect x="100.5" y="100.5" width="823" height="823" rx="185" fill="none" stroke="${rim}" stroke-opacity="0.3"/>
  <g transform="translate(212 226) scale(6)" opacity="0.25">${g("#000")}</g>
  <g transform="translate(212 212) scale(6)">${g(fg)}</g>
</svg>`;
}

const concepts = [
  { id: "A", name: "Upright (reference)", note: "Straight minim, standard triangle.", opts: {} },
  { id: "B", name: "Lean, triangle parallel",
    note: "Minim leans 10° forward and the triangle tilts with it, keeping its back edge parallel to the stem.",
    opts: { lean: 10, triRot: 10 } },
  { id: "C", name: "Lean, triangle compensates",
    note: "Minim leans 10° forward; the triangle tips back 6° so the pair balances (your 'off-angle' idea).",
    opts: { lean: 10, triRot: -6 } },
  { id: "D", name: "Lean, compact",
    note: "Like C with a bigger notehead and triangle and a tighter gap, to hold up at 16px.",
    opts: { lean: 8, triRot: -5, triScale: 1.12, gap: 4.5, head: 1.12 } },
];
const palettes = [
  { id: "gold", name: "Gold on charcoal", bg1: "#3a3a3c", bg2: "#1c1c1e", fg: "#e3c56f", rim: "#ffffff" },
  { id: "dark", name: "Charcoal on gold", bg1: "#f0d77f", bg2: "#c9a43f", fg: "#1f1f21", rim: "#000000" },
  { id: "teal", name: "White on teal", bg1: "#2f8f9d", bg2: "#1b5e6b", fg: "#ffffff", rim: "#ffffff" },
];

fs.mkdirSync(out, { recursive: true });
const inner = (svg) => svg.replace(/^<svg[^>]*>/, "").replace(/<\/svg>\s*$/, "");
const esc = (s) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;");
const W = 1240, rowH = 300;
let y = 96, body = "";

concepts.forEach((c, ci) => {
  const g = (fill) => glyph({ ...c.opts, fill });
  palettes.forEach((p) => fs.writeFileSync(`${out}/app-${c.id}-${p.id}.svg`, appIcon(g, p, "")));
  fs.writeFileSync(`${out}/tray-${c.id}.svg`, `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100">${g("#000")}</svg>`);

  body += `<rect x="24" y="${y}" width="${W - 48}" height="${rowH - 18}" rx="14" fill="#fff"/>
    <rect x="44" y="${y + 16}" width="26" height="22" rx="5" fill="#1d1d1f"/>
    <text x="57" y="${y + 32}" font-size="15" font-weight="bold" fill="#fff" text-anchor="middle">${c.id}</text>
    <text x="80" y="${y + 33}" font-size="17" font-weight="bold" fill="#1d1d1f">${esc(c.name)}</text>
    <text x="44" y="${y + 58}" font-size="13" fill="#515154">${esc(c.note)}</text>`;
  palettes.forEach((p, pi) => {
    const x = 34 + pi * 205;
    body += `<svg x="${x}" y="${y + 66}" width="200" height="200" viewBox="0 0 1024 1024">${inner(appIcon(g, p, `${ci}${pi}`))}</svg>
      <text x="${x + 100}" y="${y + 268}" font-size="12" fill="#6e6e73" text-anchor="middle">${p.name}</text>`;
  });
  const mx = 680;
  [["#e8e8ea", "#000"], ["#2b2b2d", "#fff"]].forEach(([bg, fg], i) => {
    const my = y + 84 + i * 40;
    body += `<rect x="${mx}" y="${my}" width="300" height="26" rx="6" fill="${bg}"/>
      <text x="${mx + 12}" y="${my + 18}" font-size="13" fill="${fg}">Finder   File   Edit</text>
      <svg x="${mx + 196}" y="${my + 4}" width="18" height="18" viewBox="0 0 100 100">${g(fg)}</svg>
      <text x="${mx + 226}" y="${my + 18}" font-size="13" fill="${fg}">Thu 9:41</text>`;
  });
  [16, 32, 64].forEach((s, i) => {
    const sx = mx + [0, 30, 76][i];
    body += `<svg x="${sx}" y="${y + 236 - s}" width="${s}" height="${s}" viewBox="0 0 1024 1024">${inner(appIcon(g, palettes[0], `${ci}s${i}`))}</svg>`;
  });
  body += `<text x="${mx}" y="${y + 258}" font-size="12" fill="#6e6e73">Menu bar (actual size); app icon 16/32/64px</text>
    <rect x="1000" y="${y + 84}" width="196" height="180" rx="10" fill="#f5f5f7"/>
    <svg x="1028" y="${y + 92}" width="140" height="140" viewBox="0 0 100 100">${g("#000")}</svg>
    <text x="1098" y="${y + 255}" font-size="12" fill="#6e6e73" text-anchor="middle">Menu bar glyph, enlarged</text>`;
  y += rowH;
});

fs.writeFileSync(`${out}/sheet.svg`, `<svg xmlns="http://www.w3.org/2000/svg" width="${W}" height="${y + 10}" font-family="DejaVu Sans, sans-serif">
  <rect width="100%" height="100%" fill="#ececee"/>
  <text x="34" y="46" font-size="24" font-weight="bold" fill="#1d1d1f">Lyrion Minim: icon concepts</text>
  <text x="34" y="72" font-size="14" fill="#6e6e73">A minim (half note) stands in for the bar of a play glyph, with the play triangle beside it.</text>
  ${body}</svg>`);
console.log("wrote", out);
