// The colours of AntiBloat, written by it into `look.json` beside the profile. Followed while the browser runs.
import { setInterval } from "resource://gre/modules/Timer.sys.mjs";
import { get, home } from "resource://bloat/store.sys.mjs";
const S = Cc["@mozilla.org/content/style-sheet-service;1"].getService(Ci.nsIStyleSheetService);
const USUAL = { dark: true, back: "#0e0e0e", card: "#161616", raised: "#2a2a2a", line: "#2b2b2b", ink: "#ececec", quiet: "#9a9a9a", accent: "#ececec", on: "#0e0e0e", corner: 10 };
export const Look = {
  now: USUAL, sheet: null, time: 0, /** Hear everything that stands in the file */ ears: new Set(),
  async begin() {
    S.loadAndRegisterSheet(Services.io.newURI("chrome://bloat/content/look.css"), S.AUTHOR_SHEET);
    this.wear();
    await this.follow();
    setInterval(() => this.follow().catch(() => {}), 4000);
  },
  async follow() {
    const f = PathUtils.join(home(), "look.json");
    const m = await IOUtils.stat(f).catch(() => null);
    if (!m || m.lastModified === this.time) return;
    this.time = m.lastModified;
    const l = await IOUtils.readJSON(f).catch(() => null);
    const good = { ...USUAL };
    // Goes into a style sheet, so only what a colour looks like
    for (const k of Object.keys(USUAL)) if (typeof l?.[k] === typeof USUAL[k] && (typeof l[k] !== "string" || /^#[0-9a-f]{6}$/i.test(l[k]))) good[k] = l[k];
    this.now = good;
    this.wear();
    for (const f of this.ears) f(l ?? {});
  },
  css() { const l = get("look.follow") ? this.now : USUAL; return `:root{--b-back:${l.back};--b-card:${l.card};--b-raised:${l.raised};--b-line:${l.line};--b-ink:${l.ink};--b-quiet:${l.quiet};--b-accent:${l.accent};--b-on:${l.on};--b-round:${l.corner}px;--b-scheme:${l.dark ? "dark" : "light"}}`; },
  wear() {
    const l = get("look.follow") ? this.now : USUAL;
    const u = Services.io.newURI("data:text/css," + encodeURIComponent(this.css()));
    S.loadAndRegisterSheet(u, S.AUTHOR_SHEET);
    if (this.sheet && !this.sheet.equals(u) && S.sheetRegistered(this.sheet, S.AUTHOR_SHEET)) S.unregisterSheet(this.sheet, S.AUTHOR_SHEET);
    this.sheet = u;
    // Pages are told whether it is dark, and so is the browser itself
    const n = l.dark ? 0 : 1;
    for (const p of ["browser.theme.toolbar-theme", "browser.theme.content-theme"]) if (Services.prefs.getIntPref(p, 2) !== n) Services.prefs.setIntPref(p, n);
    if (Services.prefs.getIntPref("ui.systemUsesDarkTheme", -1) !== 1 - n) Services.prefs.setIntPref("ui.systemUsesDarkTheme", 1 - n);
  },
};
