// Takes out of a picture what is not the picture: place, time, camera, author. The picture itself is not touched, so it loses nothing.
const text = (b, at, n) => String.fromCharCode(...b.subarray(at, at + n));
const join = l => { const o = new Uint8Array(l.reduce((a, x) => a + x.length, 0)); let at = 0; for (const x of l) { o.set(x, at); at += x.length; } return o; };
const u32 = (b, at) => (b[at] << 24 | b[at + 1] << 16 | b[at + 2] << 8 | b[at + 3]) >>> 0;
/** Which way up it is stands beside the place, and has to stay */
const turn = b => { for (let at = 2; at + 4 < b.length && b[at] === 0xff && b[at + 1] !== 0xda;) { const n = b[at + 2] << 8 | b[at + 3]; if (b[at + 1] === 0xe1 && text(b, at + 4, 4) === "Exif") { const t = at + 10, le = b[t] === 0x49, r16 = i => le ? b[i] | b[i + 1] << 8 : b[i] << 8 | b[i + 1], r32 = i => le ? (b[i] | b[i + 1] << 8 | b[i + 2] << 16 | b[i + 3] << 24) >>> 0 : u32(b, i); const d = t + r32(t + 4), many = r16(d); for (let k = 0; k < many && d + 2 + 12 * k + 12 <= b.length; k++) if (r16(d + 2 + 12 * k) === 0x0112) return r16(d + 2 + 12 * k + 8); } at += 2 + n; } return 1; };
/** Where the picture that starts at `at` ends: behind its mark D9. Zeros and D0 to D7 after FF belong to it, other marks bring a length. */
const end = (b, at) => { for (let i = at + 2 + (b[at + 2] << 8 | b[at + 3]); (i = b.indexOf(0xff, i)) >= 0 && i + 1 < b.length;) { const m = b[i + 1]; if (m === 0xd9) return i + 2; if (m === 0xff) i++; else if (m === 0 || m >= 0xd0 && m <= 0xd7) i += 2; else i += 2 + (b[i + 2] << 8 | b[i + 3]); } return -1; };
const jpeg = b => {
  const o = [b.subarray(0, 2)], way = turn(b);
  if (way > 1 && way < 9) o.push(new Uint8Array([0xff, 0xe1, 0, 34, 0x45, 0x78, 0x69, 0x66, 0, 0, 0x4d, 0x4d, 0, 42, 0, 0, 0, 8, 0, 1, 1, 0x12, 0, 3, 0, 0, 0, 1, 0, way, 0, 0, 0, 0, 0, 0]));
  let at = 2;
  while (at + 4 <= b.length) {
    if (b[at] !== 0xff) return null;
    const m = b[at + 1];
    // The picture itself, up to its end. Phones put a second picture or a film behind it, with a place of their own
    if (m === 0xda) { const e = end(b, at); if (e < 0) return null; o.push(b.subarray(at, e)); return join(o); }
    const n = b[at + 2] << 8 | b[at + 3], e = at + 2 + n;
    if (n < 2 || e > b.length) return null;
    // APP1 Exif and XMP, APP13 of Photoshop, comments. Colours (APP2 ICC, APP14) stay.
    const c = m >= 0xe0 && m <= 0xef;
    if (!(m === 0xfe || c && !(m === 0xe0 || m === 0xee || m === 0xe2 && text(b, at + 4, 11) === "ICC_PROFILE"))) o.push(b.subarray(at, e));
    at = e;
  }
  return null;
};
const png = b => { const o = [b.subarray(0, 8)]; for (let at = 8; at + 12 <= b.length;) { const n = u32(b, at), t = text(b, at + 4, 4), e = at + 12 + n; if (e > b.length) return null; if (!["eXIf", "tEXt", "iTXt", "zTXt", "tIME"].includes(t)) o.push(b.subarray(at, e)); at = e; if (t === "IEND") return join(o); } return null; };
const webp = b => { const o = [], le = i => (b[i] | b[i + 1] << 8 | b[i + 2] << 16 | b[i + 3] << 24) >>> 0; for (let at = 12; at + 8 <= b.length;) { const t = text(b, at, 4), n = le(at + 4), e = Math.min(at + 8 + n + (n & 1), b.length); if (t !== "EXIF" && t !== "XMP ") { const c = b.slice(at, e); if (t === "VP8X") c[8] &= ~0x0c; o.push(c); } at = e; } const all = join(o), h = b.slice(0, 12), n = all.length + 4; h[4] = n; h[5] = n >> 8; h[6] = n >> 16; h[7] = n >> 24; return join([h, all]); };
export const Photos = {
  bytes(b) { if (b[0] === 0xff && b[1] === 0xd8) return jpeg(b); if (text(b, 1, 3) === "PNG") return png(b); if (text(b, 0, 4) === "RIFF" && text(b, 8, 4) === "WEBP") return webp(b); return null; },
  /** The same file without it, or the file itself if there was nothing or it is no picture we know */
  async clean(f, W) {
    if (!/^image\/(jpeg|png|webp)$/.test(f.type) || f.size > 80 << 20) return f;
    const b = new Uint8Array(Cu.cloneInto(await f.arrayBuffer(), globalThis)), n = this.bytes(b);
    return n && n.length !== b.length ? new W.File([Cu.cloneInto(n, W)], f.name, { type: f.type, lastModified: 0 }) : f;
  },
};
