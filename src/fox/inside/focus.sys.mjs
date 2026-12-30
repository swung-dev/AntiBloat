// Focus: some sites are closed for a while, or for the rest of the day after so many minutes
import { get } from "resource://bloat/store.sys.mjs";
import { Keep } from "resource://bloat/keep.sys.mjs";
import { Net, site } from "resource://bloat/net.sys.mjs";
import { System } from "resource://bloat/system.sys.mjs";
import { setInterval, setTimeout } from "resource://gre/modules/Timer.sys.mjs";
const STEP = 15, today = () => new Date().toLocaleDateString("sv"), PAGE = "chrome://bloat/content/closed.html";
export const Focus = {
  /** { until, sites: [..], limits: { site: minutes }, day, used: { site: seconds } } */
  now: () => Keep.of("focus", { until: 0, sites: ["youtube.com", "reddit.com", "x.com", "instagram.com", "tiktok.com", "twitch.tv"], limits: {}, day: today(), used: {} }),
  begin() { Net.rules.push(Object.assign(r => r.page && this.closed(r.site) ? (setTimeout(() => this.show(r.browser, r.uri.spec), 0), { stop: "Focus" }) : null, { always: true })); setInterval(() => this.count(), STEP * 1000); },
  start(minutes) { this.now().until = Date.now() + minutes * 60_000; Keep.save("focus"); this.sweep(); },
  stop() { this.now().until = 0; Keep.save("focus"); },
  on: () => Focus.now().until > Date.now(),
  /** Why a site is closed: "focus", "limit", or null */
  closed(s) { const f = this.now(); if (this.on() && f.sites.includes(s)) return "focus"; return f.limits[s] > 0 && f.day === today() && (f.used[s] ?? 0) >= f.limits[s] * 60 ? "limit" : null; },
  change(f) { f(this.now()); Keep.save("focus"); this.sweep(); },
  count() {
    const f = this.now(), w = Services.focus.activeWindow;
    if (f.day !== today()) { f.day = today(); f.used = {}; }
    if (!Object.keys(f.limits).length || !w?.gBrowser || System.idle() > 60_000) return;
    const s = site(w.gBrowser.currentURI);
    if (!f.limits[s]) return;
    f.used[s] = (f.used[s] ?? 0) + STEP;
    Keep.save("focus");
    if (this.closed(s)) this.sweep();
  },
  /** Tabs that are open already */
  sweep() { for (const w of Services.wm.getEnumerator("navigator:browser")) for (const b of w.gBrowser.browsers) if (/^https?$/.test(b.currentURI.scheme) && this.closed(site(b.currentURI))) this.show(b, b.currentURI.spec); },
  show(b, url) { b?.fixupAndLoadURIString?.(`${PAGE}#${encodeURIComponent(url)}`, { triggeringPrincipal: Services.scriptSecurityManager.getSystemPrincipal() }); },
};
/** Comfort for the eyes: warmer and darker pages between two times that were typed in */
export const Night = {
  begin() { this.wear(); setInterval(() => this.wear(), 60_000); },
  now(d = new Date()) { if (!get("night.on")) return false; const m = s => { const x = /^(\d{1,2}):(\d{2})$/.exec(s); return x ? +x[1] * 60 + +x[2] : 0; }, a = m(get("night.from")), b = m(get("night.to")), n = d.getHours() * 60 + d.getMinutes(); return a === b || (a < b ? n >= a && n < b : n >= a || n < b); },
  wear() { const on = this.now(), s = get("night.strength"); for (const w of Services.wm.getEnumerator("navigator:browser")) { const p = w.document.getElementById("tabbrowser-tabpanels"); if (p) p.style.filter = on ? `sepia(${s / 130}) brightness(${1 - s / 400})` : ""; } },
};
/** For an old computer: fewer processes, little movement, tabs go early. What was set before comes back. */
export const Old = {
  MIX: [["bloat.limits.memory", 700], ["bloat.limits.tabs", 4], ["bloat.limits.idle", 5], ["dom.ipc.processCount", 1], ["ui.prefersReducedMotion", 1], ["media.av1.enabled", false], ["layout.frame_rate", 60], ["browser.sessionhistory.max_total_viewers", 0], ["browser.tabs.hoverPreview.enabled", false], ["image.mem.surfacecache.max_size_kb", 65536]],
  set(on) {
    const P = Services.prefs, put = (n, v) => typeof v === "boolean" ? P.setBoolPref(n, v) : P.setIntPref(n, v), read = n => P.prefHasUserValue(n) ? P.getPrefType(n) === P.PREF_BOOL ? P.getBoolPref(n) : P.getIntPref(n) : null;
    if (on) { if (!P.prefHasUserValue("bloat.old.was")) P.setStringPref("bloat.old.was", JSON.stringify(this.MIX.map(([n]) => [n, read(n)]))); for (const [n, v] of this.MIX) put(n, v); }
    else { for (const [n, v] of JSON.parse(P.getStringPref("bloat.old.was", "[]"))) if (this.MIX.some(m => m[0] === n)) v === null ? P.clearUserPref(n) : put(n, v); P.clearUserPref("bloat.old.was"); }
  },
};
export const Simple = { wear() { for (const w of Services.wm.getEnumerator("navigator:browser")) w.document.documentElement.toggleAttribute("bloat-simple", get("simple")); Services.prefs.setIntPref("browser.uidensity", get("simple") ? 2 : 1); } };
