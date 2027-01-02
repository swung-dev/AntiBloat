// What sites learn about this PC. Four levels: as it is, blended in with others, the most the engine can do, or an identity of the user's choice.
import { get, watch } from "resource://bloat/store.sys.mjs";
const P = Services.prefs, V = Services.appinfo.version.split(".")[0];
/** Chrome had number 143 on 2 December 2025 and has got a new one every four weeks at least, so this is never one that does not exist yet */
const C = 143 + Math.max(0, Math.floor((Date.now() - Date.UTC(2025, 11, 2)) / (28 * 864e5)));
/** Asked here, where no page has a say */
export const realZone = () => new Intl.DateTimeFormat().resolvedOptions().timeZone;
export const LEVELS = ["Real", "Blend in", "Maximum", "Custom"];
/** Looks like. Sites compare more than the name, so the closest to the truth is the least noticeable. */
export const AS = {
  firefox: ["Firefox on Windows", `Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:${V}.0) Gecko/20100101 Firefox/${V}.0`],
  chrome: ["Chrome on Windows", `Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/${C}.0.0.0 Safari/537.36`],
  edge: ["Edge on Windows", `Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/${C}.0.0.0 Safari/537.36 Edg/${C}.0.0.0`],
  safari: ["Safari on a Mac", "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.5 Safari/605.1.15"],
  android: ["Android phone", `Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/${C}.0.0.0 Mobile Safari/537.36`],
  iphone: ["iPhone", "Mozilla/5.0 (iPhone; CPU iPhone OS 18_5 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.5 Mobile/15E148 Safari/604.1"],
  ipad: ["iPad", "Mozilla/5.0 (iPad; CPU OS 18_5 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.5 Mobile/15E148 Safari/604.1"],
};
export const goodZone = z => { try { return !z || !!new Intl.DateTimeFormat("en", { timeZone: z }); } catch { return false; } };
export const goodLanguage = l => { try { return !l || Intl.getCanonicalLocales(l).length === 1; } catch { return false; } };
export const Identity = {
  begin() { this.level(); watch(n => { if (n === "id.level") this.level(); if (n.startsWith("id.")) this.all(); }); },
  level() {
    const l = get("id.level");
    P.setBoolPref("privacy.resistFingerprinting", l === 2);
    P.setBoolPref("privacy.resistFingerprinting.letterboxing", l === 2);
    P.setBoolPref("privacy.fingerprintingProtection", l === 1 || l === 3);
    P.setBoolPref("privacy.fingerprintingProtection.pbmode", l !== 0);
  },
  wear(c) {
    if (!c || c.isDiscarded || c.parent) return;
    const own = get("id.level") === 3, ua = own ? AS[get("id.as")]?.[1] ?? "" : "", zone = own && goodZone(get("id.zone")) ? get("id.zone") : "", lang = own && goodLanguage(get("id.language")) ? get("id.language") : "";
    if (c.customUserAgent !== ua) c.customUserAgent = ua;
    if (c.timezoneOverride !== zone) c.timezoneOverride = zone;
    if (c.languageOverride !== lang) c.languageOverride = lang;
  },
  all() { for (const w of Services.wm.getEnumerator("navigator:browser")) for (const b of w.gBrowser.browsers) this.wear(b.browsingContext); },
  /** Before a page is asked for, so that the first request already carries it */
  dress(w) {
    const T = w.gBrowser.tabContainer, on = e => this.wear(e.target.linkedBrowser?.browsingContext);
    for (const n of ["TabOpen", "TabBrowserInserted", "TabRemotenessChange"]) T.addEventListener(n, on);
    for (const b of w.gBrowser.browsers) this.wear(b.browsingContext);
  },
};
Services.obs.addObserver(c => { try { Identity.wear(c); } catch {} }, "browsing-context-attached");
