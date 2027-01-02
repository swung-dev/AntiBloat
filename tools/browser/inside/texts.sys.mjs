// Never lose text: what was typed into larger fields is kept for two weeks, on this PC and locked. Not passwords, not cards, not private windows.
import { Keep } from "resource://bloat/keep.sys.mjs";
import { siteOf } from "resource://bloat/net.sys.mjs";
const DAYS = 14, MOST = 300;
export const Texts = {
  list: () => Keep.of("texts", []),
  /** `where`: the field on the page, so that one field has one text */
  hear(url, where, text) {
    const l = this.list(), s = siteOf(url), at = l.findIndex(t => t.site === s && t.where === where && Date.now() - t.at < 6 * 3600_000);
    const old = at >= 0 ? l.splice(at, 1)[0] : null;
    // Somebody empties the field: the longer one is the one worth keeping
    if (old && text.length < old.text.length / 3) { l.unshift(old); if (text.length < 20) return Keep.save("texts"); }
    if (text.trim().length >= 12) l.unshift({ site: s, where, url: url.slice(0, 400), at: Date.now(), text: text.slice(0, 40_000) });
    const old14 = Date.now() - DAYS * 864e5;
    l.splice(0, l.length, ...l.filter(t => t.at > old14).slice(0, MOST));
    Keep.save("texts");
  },
  of(s) { return this.list().filter(t => t.site === s); },
  drop(t) { const l = this.list(), n = l.indexOf(t); if (n >= 0) l.splice(n, 1); Keep.save("texts"); },
  /** Milliseconds, 0 for all */
  since(at) { const l = this.list(); l.splice(0, l.length, ...l.filter(t => t.at < at)); Keep.save("texts"); },
  forget(s) { const l = this.list(); l.splice(0, l.length, ...l.filter(t => s && t.site !== s)); Keep.save("texts"); },
};
