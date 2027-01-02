// Draws the icons of Hyper-Suite: things with light and depth, in black, white and what lies between, without a tile
// behind them. Light comes from the top left. Small sizes are drawn with their edges on whole pixels.
//
//   node scripts/icons.mjs                 writes every icon to its place
//   node scripts/icons.mjs <picture.png>   only an overview on dark and light ground, small sizes also eight times larger
//
// Needs Chrome or Edge, which draws the SVG without a window and with an empty profile of its own.
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import zlib from "node:zlib";

const SIZES = [16, 20, 24, 32, 40, 48, 64, 128, 256];
const ROOT = path.resolve(import.meta.dirname, "..");

// ---- Drawing

/** What the things are made of, from the light side to the dark one */
const WHITE = [["#ffffff", 0], ["#ededf1", .45], ["#b4b4be", 1]], STEEL = [["#a9a9b3", 0], ["#77777f", 1]];
const GRAPHITE = [["#83838d", 0], ["#5a5a63", .5], ["#3d3d44", 1]], INK = [["#45454d", 0], ["#29292e", .5], ["#141416", 1]];

let pictures = 0;
/** One picture on a field of 256 x 256, whatever size comes out of it */
class Art {
  constructor(n) { Object.assign(this, { n, small: n <= 24, id: "i" + pictures++, defs: "", names: 0 }); }
  name() { return this.id + "_" + this.names++; }
  /** So many pixels of the finished picture */
  px(count) { return count * 256 / this.n; }
  /** Up to 48 pixels an edge lies between two pixels, never within one */
  at(v) { return this.n <= 48 ? Math.round(v * this.n / 256) * 256 / this.n : v; }
  box(x, y, w, h, r) { const [l, t, e, b] = [x, y, x + w, y + h].map(v => this.at(v)); return `<rect x="${l}" y="${t}" width="${e - l}" height="${b - t}" rx="${r}"/>`; }
  fill(made, [x1, y1, x2, y2] = [.3, 0, .6, 1]) { const i = this.name(); this.defs += `<linearGradient id="${i}" x1="${x1}" y1="${y1}" x2="${x2}" y2="${y2}">${made.map(([c, o, a = 1]) => `<stop offset="${o}" stop-color="${c}" stop-opacity="${a}"/>`).join("")}</linearGradient>`; return `url(#${i})`; }
  glow(made) { const i = this.name(); this.defs += `<radialGradient id="${i}" cx=".35" cy=".2" r=".95">${made.map(([c, o]) => `<stop offset="${o}" stop-color="${c}"/>`).join("")}</radialGradient>`; return `url(#${i})`; }
  /** Only where the mask is white */
  through(mask, what) { const i = this.name(); this.defs += `<mask id="${i}" maskUnits="userSpaceOnUse" x="0" y="0" width="256" height="256">${mask}</mask>`; return `<g mask="url(#${i})">${what}</g>`; }
  within(shape, what) { const i = this.name(); this.defs += `<clipPath id="${i}">${shape}</clipPath>`; return `<g clip-path="url(#${i})">${what}</g>`; }
  /** The shadow of one thing on another. Nothing throws one on the ground, because there is none. */
  shade(front, back, { blur = 7, dx = 0, dy = 4, dark = .5 } = {}) { const i = this.name(); this.defs += `<filter id="${i}" x="-30%" y="-30%" width="160%" height="160%"><feGaussianBlur stdDeviation="${blur}"/></filter>`; return this.within(back, `<g filter="url(#${i})" opacity="${dark}" transform="translate(${dx} ${dy})" fill="#000">${front}</g>`); }
  /** A thin dark edge below everything keeps white things visible on white ground. One pixel in every size: Chrome only widens by whole ones. */
  done(body, edge = true) {
    const i = this.name(), soft = this.n >= 64 ? `<feGaussianBlur stdDeviation="${this.px(.25)}"/>` : "";
    if (edge) this.defs += `<filter id="${i}" x="-10%" y="-10%" width="120%" height="120%" color-interpolation-filters="sRGB"><feMorphology in="SourceAlpha" operator="dilate" radius="${this.px(1)}"/>${soft}<feComponentTransfer><feFuncA type="linear" slope="${this.n < 64 ? .46 : .6}"/></feComponentTransfer><feComposite in="SourceGraphic" operator="over" result="all"/><feFlood flood-color="#17171a"/><feComposite in2="all" operator="in"/><feMerge><feMergeNode/><feMergeNode in="SourceGraphic"/></feMerge></filter>`;
    return `<svg xmlns="http://www.w3.org/2000/svg" width="${this.n}" height="${this.n}" viewBox="0 0 256 256"><defs>${this.defs}</defs><g${edge ? ` filter="url(#${i})"` : ""}>${body}</g></svg>`;
  }
}
const paint = (shape, fill) => `<g fill="${fill}">${shape}</g>`;
/** A shape with round corners: the line around it has the same colour */
const round = (d, fill, width) => `<path d="${d}" fill="${fill}" stroke="${fill}" stroke-width="${width}" stroke-linejoin="round"/>`;
const line = (d, color, width) => `<path d="${d}" fill="none" stroke="${color}" stroke-width="${width}" stroke-linecap="round" stroke-linejoin="round"/>`;
/** A point on a circle, 0 degrees on the right, then down */
const on = (r, angle, x = 128, y = 128) => [x + r * Math.cos(angle * Math.PI / 180), y + r * Math.sin(angle * Math.PI / 180)].map(v => +v.toFixed(2)).join(" ");

/** Hyper: an H of solid metal that leans forward */
function hyper(n) {
  const a = new Art(n), deep = a.small ? a.px(1) : 17, lean = ([x, y]) => `${(x + (238 - y) * .2).toFixed(1)} ${y}`, w = 50, r = 10;
  const front = "M" + [[12, 224], [12, 28], [12 + w, 28], [12 + w, 99], [126, 99], [126, 28], [126 + w, 28], [126 + w, 224], [126, 224], [126, 153], [12 + w, 153], [12 + w, 224]].map(lean).join("L") + "Z";
  const metal = a.fill([["#7d7d87", 0], ["#3a3a42", 1]], [0, 0, 0, 1]);
  let side = ""; for (let d = deep; d > 0; d -= a.px(.25)) side += `<g transform="translate(${d} ${d * .5})">${round(front, metal, 2 * r)}</g>`;
  return a.done(`<g transform="translate(-2 -2)">${side}${round(front, a.fill(WHITE), 2 * r)}</g>`);
}

/** Files: a folder with papers. Every folder in it looks like the same one without. */
function files(n, papers = true) {
  const a = new Art(n), top = papers ? 108 : 92, front = a.box(14, top, 228, 224 - top, 26);
  const back = a.small ? a.box(20, 34, 104, 100, 20) + a.box(20, 58, 216, 140, 20) : `<path d="M46 34H97C104 34 110 37 115 42L129 56H210A26 26 0 0 1 236 82V196A26 26 0 0 1 210 222H46A26 26 0 0 1 20 196V60A26 26 0 0 1 46 34Z"/>`;
  const far = a.box(52, 50, 152, 120, 14), near = a.box(40, a.small ? 80 : 68, 176, 120, 14);
  const sheets = papers ? (a.small ? "" : a.shade(far, back, { blur: 5, dy: 3 }) + paint(far, a.fill([["#cdcdd4", 0], ["#a5a5af", 1]]))) + a.shade(near, back + far, { blur: 5, dy: 2, dark: .45 }) + paint(near, "#fff") : "";
  return a.done(`${paint(back, a.fill([["#8f8f99", 0], ["#55555e", 1]]))}${sheets}${a.shade(front, back + (papers ? near : ""), { blur: 8, dy: -3, dark: .55 })}${paint(front, a.fill([["#ffffff", 0], ["#f1f1f4", .4], ["#bdbdc6", 1]]))}`);
}
const folder = n => files(n, false);

/** A card with a white edge, and what is on it */
function card(a, [x, y, w, h, r], edge, ground, what) {
  const m = a.px(Math.max(1, Math.round(edge * a.n / 256))), outer = a.box(x, y, w, h, r), [l, t] = [a.at(x) + m, a.at(y) + m];
  const inner = `<rect x="${l}" y="${t}" width="${a.at(x + w) - m - l}" height="${a.at(y + h) - m - t}" rx="${Math.max(4, r - m)}"/>`;
  return paint(outer, a.fill([["#ffffff", 0], ["#f1f1f4", .4], ["#bdbdc6", 1]])) + paint(inner, ground) + a.within(inner, what);
}

/** hView: a photo in front of another one */
function view(n) {
  const a = new Art(n), back = `<rect x="34" y="30" width="192" height="156" rx="26"/>`;
  const land = `<circle cx="${a.small ? 180 : 184}" cy="${a.small ? 118 : 112}" r="${a.small ? 24 : 18}" fill="#fff"/><path d="M100 240L156 160Q168 145 181 159L256 238V250H90Z" fill="${a.fill(STEEL)}"/><path d="M-6 250V206L72 126Q84 114 96 127L204 250Z" fill="${a.fill([["#fff", 0], ["#d2d2d9", 1]])}"/>`;
  return a.done(`<g transform="rotate(-7 128 110)" fill="${a.fill(GRAPHITE)}">${back}</g>${card(a, [12, 62, 232, 170, 32], 15, a.fill([["#2b2b31", 0], ["#5d5d67", 1]]), land)}`);
}

/** hTerm: a screen that waits for a command */
function term(n) {
  const a = new Art(n), prompt = a.small ? line("M64 92L104 128L64 164", "#fff", 30) + line("M136 166H182", "#a5a5af", 26) : line("M62 92L102 128L62 164", "#fff", 22) + line("M122 166H178", "#a5a5af", 20);
  return a.done(card(a, [10, 32, 236, 192, 38], 12, a.fill(INK), prompt));
}

/** The Task Manager: how the PC is doing */
function tasks(n) {
  const a = new Art(n), beat = a.small ? "M0 150H64L102 82L146 190L170 142H256" : "M0 154H62L80 132L107 74L146 190L170 128H256";
  const grid = n < 48 ? "" : [82, 128, 174].map(y => `<path d="M0 ${y}H256" stroke="#fff" stroke-width="3" opacity=".1"/>`).join("") + `<path d="${beat}V256H0Z" fill="${a.fill([["#fff", 0, .36], ["#fff", 1, 0]], [0, 0, 0, 1])}"/>`;
  return a.done(card(a, [20, 20, 216, 216, 54], 13, a.fill(INK), grid + line(beat, "#fff", a.small ? 26 : 17)));
}

/** hBrowser: a compass */
function web(n) {
  const a = new Art(n), r = a.small ? 118 - a.px(Math.max(1.7, n * .1)) : 97, face = `<circle cx="128" cy="128" r="${r}"/>`, [long, wide] = a.small ? [84, 32] : [79, 25];
  const ticks = n < 40 ? "" : [...Array(24).keys()].map(i => { const big = i % 6 === 0; return `<path d="M${on(r - 7, i * 15)}L${on(r - (big ? 22 : 15), i * 15)}" stroke="#fff" stroke-width="${big ? 5 : 3}" stroke-linecap="round" opacity="${big ? .8 : .34}"/>`; }).join("");
  const side = (tip, across, fill) => `<path d="M${on(long, tip)}L${on(wide, across)}L128 128Z" fill="${fill}"/>`, needle = `<path d="M${on(long, -45)}L${on(wide, 45)}L${on(long, 135)}L${on(wide, 225)}Z"/>`;
  return a.done(`<circle cx="128" cy="128" r="118" fill="${a.fill(WHITE, [.2, .05, .75, 1])}"/>${a.small ? "" : `<circle cx="128" cy="128" r="${r + 3}" fill="#8b8b95"/>`}${paint(face, a.glow(INK))}${ticks}${a.shade(needle, face, { blur: 6, dy: 7, dark: .6 })}
    ${side(-45, 225, "#fff")}${side(-45, 45, a.small ? "#fff" : "#cfcfd6")}${side(135, 225, "#8f8f99")}${side(135, 45, a.small ? "#8f8f99" : "#6a6a74")}${n < 40 ? "" : `<circle cx="128" cy="128" r="7" fill="#2a2a2f"/>`}`);
}

/** hMusic */
function music(n) {
  const a = new Art(n), head = (x, y) => `<ellipse cx="${x}" cy="${y}" rx="41" ry="32" transform="rotate(-22 ${x} ${y})"/>`, w = a.small ? 28 : 23;
  const notes = `${head(65, 203)}${head(185, 175)}<path d="M${104 - w} 198V62H104V198ZM${224 - w} 170V34H224V170Z"/>`, beam = `<path d="M${104 - w} 62Q${104 - w} 47 ${118 - w} 43L208 16Q224 12 224 28V78L${104 - w} 108Z"/>`;
  return a.done(`${paint(notes, a.fill([["#fff", 0], ["#e2e2e7", .5], ["#9c9ca6", 1]], [.35, 0, .5, 1]))}${a.shade(beam, notes, { blur: 6, dy: 8, dark: .45 })}${paint(beam, a.fill([["#fff", 0], ["#c1c1ca", 1]], [0, .2, 1, .8]))}`);
}

/** hClip: the moment that was just there, once more */
function clip(n) {
  const a = new Art(n), [x, y, r, w] = [128, 142, a.small ? 88 : 90, a.small ? 36 : 30], [from, to, parts] = [-84, 180, 66], far = [90, 90, 100];
  // Around a circle a colour only changes in pieces. Each one reaches to the end and the next one covers it, so no seam is left.
  const pieces = [...Array(parts).keys()].map(i => { const t = (i / (parts - 1)) ** 1.25, p = from + (to - from) * i / parts; return `<path d="M${x} ${y}L${on(180, p, x, y)}A180 180 0 ${to + 20 - p > 180 ? 1 : 0} 1 ${on(180, to + 20, x, y)}Z" fill="rgb(${far.map(c => Math.round(255 * (1 - t) + c * t))})"/>`; }).join("");
  const ring = `<path d="M${on(r, from, x, y)}A${r} ${r} 0 1 1 ${on(r, to, x, y)}" fill="none" stroke="#fff" stroke-width="${w}" stroke-linecap="round"/>`;
  return a.done(`${a.through(ring, pieces)}${round(`M${x - 52} ${y - r}L${x + 6} ${y - r - 38}V${y - r + 38}Z`, "#fff", 14)}${round(`M${x - 20} ${y - 33}L${x + 37} ${y}L${x - 20} ${y + 33}Z`, a.fill(WHITE), 18)}`);
}

/** The Notepad */
function notepad(n) {
  const a = new Art(n), back = a.box(48, 42, 176, 204, 28), page = a.box(28, 30, 180, 208, 28), leads = a.small ? [[104, 120], [156, 120]] : [[100, 124], [134, 124], [168, 74]];
  const text = leads.map(([y, w]) => a.small ? `<rect x="${a.at(60)}" y="${a.at(y)}" width="${a.at(w)}" height="${a.px(1)}"/>` : a.box(56, y, w, 13, 6.5)).join("");
  const rings = (a.small ? [64, 112, 160] : [56, 87, 118, 149, 180]).map(x => a.small ? `<rect x="${a.at(x)}" y="${a.at(16)}" width="${a.px(1)}" height="${a.px(3)}"/>` : `<rect x="${x - 6}" y="14" width="12" height="46" rx="6"/>`).join("");
  const tilt = 'transform="translate(224 92) rotate(40)"', body = "M-17 0A10 10 0 0 1 -7 -10H7A10 10 0 0 1 17 0V112L0 146L-17 112Z";
  const pen = n < 32 ? "" : a.shade(`<path ${tilt} d="${body}"/>`, page + back, { blur: 6, dx: -3, dy: 6, dark: .55 }) + `<g ${tilt}><path d="${body}" fill="#efeff2"/><path d="M-17 8H0V112H-17Z" fill="#5d5d66"/><path d="M0 8H17V112H0Z" fill="#38383f"/><path d="M-17 0A10 10 0 0 1 -7 -10H7A10 10 0 0 1 17 0V8H-17Z" fill="#a5a5af"/><path d="M-6 134L0 146L6 134Q0 130 -6 134Z" fill="#1d1d20"/></g>`;
  return a.done(`${paint(back, a.fill(GRAPHITE))}${a.shade(page, back, { blur: 7, dy: 3 })}${paint(page, a.fill([["#ffffff", 0], ["#f1f1f4", .4], ["#bdbdc6", 1]]))}${paint(text, "#85858f")}${paint(rings, a.fill([["#85858f", 0], ["#3f3f46", 1]]))}${pen}`);
}

/** hBoard: a key that plays a sound */
function board(n) {
  const a = new Art(n), body = a.box(16, 18, 224, 222, 52), top = a.box(a.small ? 32 : 36, 16, a.small ? 192 : 184, 180, 44), ink = "#26262b";
  const waves = a.small ? line("M166 80Q182 106 166 132", ink, 20) : line("M157 86Q169 106 157 126", ink, 12) + line("M178 70Q200 106 178 142", "#6a6a74", 12);
  return a.done(`${paint(body, a.fill([["#b0b0ba", 0], ["#5f5f69", .8], ["#46464e", 1]], [.5, 0, .5, 1]))}${a.shade(top, body, { blur: 6, dy: 7, dark: .45 })}${paint(top, a.fill([["#ffffff", 0], ["#f1f1f4", .4], ["#c6c6ce", 1]]))}${round("M84 90H104L134 64V148L104 122H84Q78 122 78 116V96Q78 90 84 90Z", ink, a.small ? 12 : 8)}${waves}`);
}

// The mark of Discord, a trademark of Discord Inc., as Discord draws it (path from simple-icons, CC0)
const MARK = "M20.317 4.3698a19.7913 19.7913 0 00-4.8851-1.5152.0741.0741 0 00-.0785.0371c-.211.3753-.4447.8648-.6083 1.2495-1.8447-.2762-3.68-.2762-5.4868 0-.1636-.3933-.4058-.8742-.6177-1.2495a.077.077 0 00-.0785-.037 19.7363 19.7363 0 00-4.8852 1.515.0699.0699 0 00-.0321.0277C.5334 9.0458-.319 13.5799.0992 18.0578a.0824.0824 0 00.0312.0561c2.0528 1.5076 4.0413 2.4228 5.9929 3.0294a.0777.0777 0 00.0842-.0276c.4616-.6304.8731-1.2952 1.226-1.9942a.076.076 0 00-.0416-.1057c-.6528-.2476-1.2743-.5495-1.8722-.8923a.077.077 0 01-.0076-.1277c.1258-.0943.2517-.1923.3718-.2914a.0743.0743 0 01.0776-.0105c3.9278 1.7933 8.18 1.7933 12.0614 0a.0739.0739 0 01.0785.0095c.1202.099.246.1981.3728.2924a.077.077 0 01-.0066.1276 12.2986 12.2986 0 01-1.873.8914.0766.0766 0 00-.0407.1067c.3604.698.7719 1.3628 1.225 1.9932a.076.076 0 00.0842.0286c1.961-.6067 3.9495-1.5219 6.0023-3.0294a.077.077 0 00.0313-.0552c.5004-5.177-.8382-9.6739-3.5485-13.6604a.061.061 0 00-.0312-.0286zM8.02 15.3312c-1.1825 0-2.1569-1.0857-2.1569-2.419 0-1.3332.9555-2.4189 2.157-2.4189 1.2108 0 2.1757 1.0952 2.1568 2.419 0 1.3332-.9555 2.4189-2.1569 2.4189zm7.9748 0c-1.1825 0-2.1569-1.0857-2.1569-2.419 0-1.3332.9554-2.4189 2.1569-2.4189 1.2108 0 2.1757 1.0952 2.1568 2.419 0 1.3332-.946 2.4189-2.1568 2.4189Z";
/** hCord: Discord's round logo, black in place of blue. A breath of light on the edge, or it would be gone on black. */
function cord(n) {
  const a = new Art(n), size = (n >= 32 ? 160 : 176) / 24, rim = Math.max(2.2, a.px(.7));
  return a.done(`<circle cx="128" cy="128" r="127.5" fill="#000"/><circle cx="128" cy="128" r="${127.5 - rim / 2}" fill="none" stroke="#fff" stroke-opacity=".2" stroke-width="${rim}"/><path transform="translate(128 127) scale(${size}) translate(-12 -12.08)" d="${MARK}" fill="#fff"/>`, false);
}

const ALL = { hyper, web, files, folder, view, music, clip, term, notepad, tasks, board, cord };

// ---- From SVG to pixels

function shoot(html, w, h, clear) {
  const chrome = ["Google/Chrome/Application/chrome.exe", "Microsoft/Edge/Application/msedge.exe"].flatMap(f => [process.env.ProgramFiles, process.env["ProgramFiles(x86)"], process.env.LOCALAPPDATA].map(d => path.join(d ?? "", f))).find(f => fs.existsSync(f));
  if (!chrome) throw Error("Chrome or Edge is needed to draw the icons");
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "hyper-icons-")), page = path.join(dir, "page.html"), out = path.join(dir, "out.png");
  fs.writeFileSync(page, `<!doctype html><body style="margin:0">${html}</body>`);
  execFileSync(chrome, ["--headless=new", "--disable-gpu", "--hide-scrollbars", "--force-device-scale-factor=1", "--force-color-profile=srgb", "--no-first-run", "--disable-extensions", "--disable-background-networking", ...(clear ? ["--default-background-color=00000000"] : []), `--user-data-dir=${path.join(dir, "profile")}`, `--window-size=${w},${h}`, `--screenshot=${out}`, "file:///" + page.replaceAll("\\", "/")], { stdio: "ignore", timeout: 120_000 });
  const png = fs.readFileSync(out);
  try { fs.rmSync(dir, { recursive: true, force: true, maxRetries: 8, retryDelay: 100 }); } catch { /* Chrome may still hold it, and it is only a temporary folder */ }
  return png;
}

/** The pixels of a PNG as Chrome writes it: 8 bits, with or without alpha */
function pixels(png) {
  const w = png.readUInt32BE(16), h = png.readUInt32BE(20), deep = { 2: 3, 6: 4 }[png[25]], parts = [];
  if (png[24] !== 8 || !deep || png[28]) throw Error("another kind of PNG than expected");
  for (let at = 8; at < png.length; at += png.readUInt32BE(at) + 12) if (png.toString("latin1", at + 4, at + 8) === "IDAT") parts.push(png.subarray(at + 8, at + 8 + png.readUInt32BE(at)));
  const raw = zlib.inflateSync(Buffer.concat(parts)), row = w * deep, all = Buffer.alloc(row * h);
  for (let y = 0; y < h; y++) for (let x = 0, kind = raw[y * (row + 1)]; x < row; x++) {
    const left = x < deep ? 0 : all[y * row + x - deep], up = y ? all[(y - 1) * row + x] : 0, both = y && x >= deep ? all[(y - 1) * row + x - deep] : 0, near = left + up - both;
    const paeth = () => { const [l, u, b] = [left, up, both].map(v => Math.abs(near - v)); return l <= u && l <= b ? left : u <= b ? up : both; };
    all[y * row + x] = raw[y * (row + 1) + 1 + x] + [0, left, up, left + up >> 1, kind === 4 ? paeth() : 0][kind];
  }
  const four = Buffer.alloc(w * h * 4, 255);
  for (let i = 0; i < w * h; i++) all.copy(four, i * 4, i * deep, i * deep + deep);
  return { w, h, data: four };
}
function png(w, h, data) {
  const crc = b => { let c = ~0; for (const x of b) { c ^= x; for (let i = 0; i < 8; i++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1; } return ~c >>> 0; };
  const part = (name, b) => { const body = Buffer.concat([Buffer.from(name), b]), long = Buffer.alloc(4), sum = Buffer.alloc(4); long.writeUInt32BE(b.length); sum.writeUInt32BE(crc(body)); return Buffer.concat([long, body, sum]); };
  const head = Buffer.alloc(13); head.writeUInt32BE(w, 0); head.writeUInt32BE(h, 4); head[8] = 8; head[9] = 6;
  const rows = Buffer.alloc((w * 4 + 1) * h);
  // Each row minus the one above it: gradients get small that way
  for (let y = 0; y < h; y++) { rows[y * (w * 4 + 1)] = y ? 2 : 0; for (let x = 0; x < w * 4; x++) rows[y * (w * 4 + 1) + 1 + x] = data[y * w * 4 + x] - (y ? data[(y - 1) * w * 4 + x] : 0); }
  return Buffer.concat([Buffer.from("89504e470d0a1a0a", "hex"), part("IHDR", head), part("IDAT", zlib.deflateSync(rows, { level: 9 })), part("IEND", Buffer.alloc(0))]);
}
/** Every icon in every size, drawn in one go */
function draw(wanted) {
  const places = []; let x = 0, y = 0, tall = 0, wide = 0;
  for (const [name, n] of wanted) { if (x + n > 1600) { x = 0; y += tall + 4; tall = 0; } places.push({ name, n, x, y }); x += n + 4; tall = Math.max(tall, n); wide = Math.max(wide, x); }
  const all = pixels(shoot(places.map(p => `<div style="position:absolute;left:${p.x}px;top:${p.y}px">${ALL[p.name](p.n)}</div>`).join(""), wide, y + tall, true));
  return new Map(places.map(p => { const cut = Buffer.alloc(p.n * p.n * 4); for (let r = 0; r < p.n; r++) all.data.copy(cut, r * p.n * 4, ((p.y + r) * all.w + p.x) * 4, ((p.y + r) * all.w + p.x + p.n) * 4); return [p.name + p.n, png(p.n, p.n, cut)]; }));
}
function ico(all) {
  const head = Buffer.alloc(6 + 16 * all.length); head.writeUInt16LE(1, 2); head.writeUInt16LE(all.length, 4); let at = head.length;
  all.forEach(([n, b], i) => { const e = 6 + 16 * i; head[e] = head[e + 1] = n % 256; head.writeUInt16LE(1, e + 4); head.writeUInt16LE(32, e + 6); head.writeUInt32LE(b.length, e + 8); head.writeUInt32LE(at, e + 12); at += b.length; });
  return Buffer.concat([head, ...all.map(([, b]) => b)]);
}

if (process.argv[2]) {
  const names = Object.keys(ALL), cell = 372, rows = Math.ceil(names.length / 4), tall = 308;
  const half = ground => `<div style="position:relative;background:${ground};width:${cell * 4 + 20}px;height:${rows * tall + 16}px">${names.map((name, i) => { const x = 20 + i % 4 * cell, y = 16 + Math.floor(i / 4) * tall, put = (l, t, what) => `<div style="position:absolute;left:${x + l}px;top:${y + t}px">${what}</div>`; return put(0, 0, ALL[name](150)) + [48, 32, 24, 20, 16].reduce(([s, k], n) => [s + put(k, 0, ALL[name](n)), k + n + 8], ["", 166])[0] + [32, 24, 16].reduce(([s, k], n) => [s + put(k, 164, `<canvas data-of="${name}${n}" width="${n}" height="${n}" style="width:${n * 4}px;height:${n * 4}px;image-rendering:pixelated"></canvas>`), k + n * 4 + 10], ["", 0])[0]; }).join("")}</div>`;
  const small = draw(names.flatMap(name => [32, 24, 16].map(n => [name, n]))), data = JSON.stringify(Object.fromEntries([...small].map(([k, b]) => [k, "data:image/png;base64," + b.toString("base64")])));
  const html = half("#151515") + half("#f3f3f5") + `<script>const d=${data};for(const c of document.querySelectorAll("canvas")){const i=new Image;i.onload=()=>c.getContext("2d").drawImage(i,0,0);i.src=d[c.dataset.of]}</script>`;
  fs.writeFileSync(process.argv[2], shoot(html, cell * 4 + 20, (rows * tall + 16) * 2, false));
} else {
  const all = draw([...Object.keys(ALL).flatMap(name => SIZES.map(n => [name, n]))]), put = (file, b) => { fs.writeFileSync(path.join(ROOT, file), b); console.log(`${file} ${(b.length / 1024).toFixed(0)} KB`); };
  const icons = Object.fromEntries(Object.keys(ALL).map(name => [name, ico(SIZES.map(n => [n, all.get(name + n)]))]));
  for (const [name, b] of Object.entries(icons)) put(`assets/${name}.ico`, b);
  put("assets/hyper.png", all.get("hyper256"));
  put("tools/browser/inside/web.ico", icons.web); put("tools/browser/inside/icon.png", all.get("web128")); put("tools/discord/inside/cord.ico", icons.cord);
}
