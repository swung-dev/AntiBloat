// What BloatBrowser reminds of: notes on pages, dates like the end of a trial, and pages that have changed
import { Keep } from "resource://bloat/keep.sys.mjs";
import { wrong } from "resource://bloat/problems.sys.mjs";
import { setInterval, setTimeout, clearTimeout } from "resource://gre/modules/Timer.sys.mjs";
const lazy = {};
ChromeUtils.defineESModuleGetters(lazy, { Windows: "resource://bloat/windows.sys.mjs" });
const front = () => Services.wm.getMostRecentWindow("navigator:browser");
/** A small message at the edge of the screen. Returns whether it was shown: in a game or a presentation it is not. */
export const alert = (title, text, url = "") => new Promise(done => {
  const a = Cc["@mozilla.org/alert-notification;1"].createInstance(Ci.nsIAlertNotification);
  a.init("bloat-" + title + text, "chrome://bloat/content/icon.png", title, text, true);
  let shown = false;
  try { Cc["@mozilla.org/alerts-service;1"].getService(Ci.nsIAlertsService).showAlert(a, { observe(s, t) { if (t === "alertshow") { shown = true; done(true); } if (t === "alertfinished") done(shown); if (t === "alertclickcallback") { const w = front(); if (w) { w.focus(); if (url) lazy.Windows.own(w, url); } } } }); } catch (e) { wrong("message", e); done(false); }
  setTimeout(() => done(shown), 4000);
});
const plain = u => u.replace(/#.*$/, "").slice(0, 800);
export const Notes = {
  all: () => Keep.of("notes", {}),
  of: u => Notes.all()[plain(u)]?.text ?? "",
  set(u, title, text) { const l = this.all(); if (text.trim()) l[plain(u)] = { text: text.slice(0, 20_000), title: title.slice(0, 200), at: Date.now() }; else if (l[plain(u)]) l[plain(u)] = { text: "", title: "", at: Date.now() }; Keep.save("notes"); },
  list: () => Object.entries(Notes.all()).filter(x => x[1].text).map(([url, n]) => ({ url, ...n })).sort((a, b) => b.at - a.at),
};
export const Dates = {
  all: () => Keep.of("dates", []),
  add(at, text, url = "") { this.all().push({ at, text: text.slice(0, 300), url, id: Services.uuid.generateUUID().toString() }); this.all().sort((a, b) => a.at - b.at); Keep.save("dates"); },
  drop(d) { const l = this.all(), n = l.indexOf(d); if (n >= 0) l.splice(n, 1); Keep.save("dates"); },
};
export const Watched = {
  all: () => Keep.of("watched", []),
  add(url, title, part, words) { if (this.all().some(x => x.url === plain(url) && x.part === part)) return false; this.all().push({ url: plain(url), title: title.slice(0, 200), part, words: words.slice(0, 60_000), at: Date.now(), looked: Date.now(), changed: 0, was: "" }); Keep.save("watched"); return true; },
  drop(x) { const l = this.all(), n = l.indexOf(x); if (n >= 0) l.splice(n, 1); Keep.save("watched"); },
  /** Loads the page without showing it. Scripts do not run, so what a page only builds with them cannot be watched. */
  async look(x) {
    const stop = new AbortController(), t = setTimeout(() => stop.abort(), 20_000), r = await fetch(x.url, { credentials: "omit", cache: "no-store", signal: stop.signal });
    if (!r.ok || !/html/.test(r.headers.get("content-type") ?? "")) return null;
    const { DOMParser } = front() ?? {}, D = new DOMParser().parseFromString((await r.text()).slice(0, 4 << 20), "text/html"), { words } = ChromeUtils.importESModule("resource://bloat/grabbing.sys.mjs");
    clearTimeout(t);
    for (const e of D.querySelectorAll("script, style, noscript, template")) e.remove();
    return words(D, x.part);
  },
  async round() {
    for (const x of this.all()) {
      if (Date.now() - x.looked < 30 * 60_000) continue;
      try {
        const t = await this.look(x);
        x.looked = Date.now();
        if (t === null) continue;
        // The first look of this kind is what later ones are compared with
        if (x.seen === undefined) { x.seen = t; continue; }
        if (t && t !== x.seen) { x.was = x.seen; x.seen = t; x.changed = Date.now(); x.said = false; }
      } catch (e) { x.looked = Date.now(); if (!/NetworkError|Abort/.test(e)) wrong("watched page", e); }
    }
    for (const x of this.all()) if (x.changed && x.said === false && await alert("A page has changed", x.title || x.url, x.url)) x.said = true;
    if (this.all().length) Keep.save("watched");
  },
};
/** The words that are only in the newer one */
export const fresh = (a, b) => { const s = new Set(a.split(/(?<=[.!?])\s+|\n/)); return b.split(/(?<=[.!?])\s+|\n/).filter(l => l.trim() && !s.has(l)).join(" … ").slice(0, 400); };
export const Remind = {
  begin() { const go = () => this.round().catch(e => wrong("remind", e)); setTimeout(go, 20_000); setInterval(go, 60_000); },
  async round() {
    for (const d of [...Dates.all()]) if (d.at <= Date.now() && await alert("BloatBrowser reminds you", d.text, d.url)) Dates.drop(d);
    if (++this.n % 5 === 0) await Watched.round();
  },
  n: 0,
};
