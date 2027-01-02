// Forgets a site once its last tab is closed: cookies, storage and cache. Sites somebody signs in to are kept by themselves, others by hand. Passwords, bookmarks and history are not touched.
import { setTimeout } from "resource://gre/modules/Timer.sys.mjs";
import { get, set } from "resource://bloat/store.sys.mjs";
import { Net, siteOf } from "resource://bloat/net.sys.mjs";
import { wrong } from "resource://bloat/problems.sys.mjs";
const lazy = {};
ChromeUtils.defineESModuleGetters(lazy, { SessionStore: "resource:///modules/sessionstore/SessionStore.sys.mjs", Texts: "resource://bloat/texts.sys.mjs", Read: "resource://bloat/read.sys.mjs" });
const C = Ci.nsIClearDataService, WAIT = 60_000;
/** What goes. Sign-ins of the engine itself, history, passwords and what the user allowed stay. */
const WHAT = C.CLEAR_COOKIES | C.CLEAR_DOM_STORAGES | C.CLEAR_ALL_CACHES | C.CLEAR_EME;
const windows = () => [...Services.wm.getEnumerator("navigator:browser")].filter(w => !w.closed);
const addresses = t => { const a = [t.linkedBrowser?.currentURI?.spec ?? ""]; try { a.push(...JSON.parse(lazy.SessionStore.getTabState(t)).entries.slice(-1).map(e => e.url)); } catch {} return a; };
export const Forget = {
  /** Visited since the start, and since when nobody has it open */
  seen: new Map(), gone: 0,
  begin() {
    // Private windows leave nothing behind, so not even their names are written down
    Net.rules.push(r => { if (r.page && !r.hidden) this.visit(r); return null; });
    // What was open when the browser closed the last time is not open any more
    let old = [];
    try { old = JSON.parse(Services.prefs.getStringPref("bloat.privacy.left", "[]")); } catch {}
    for (const s of old) this.seen.set(s, 0);
    setTimeout(() => this.look(), WAIT);
    // Somebody clears what was visited, here or in the engine's own settings: typed text and words that were read are traces as well. `from`: only what came since then
    const gone = f => (s, t, from) => { try { f(from); } catch (e) { wrong("forget", e); } };
    Services.obs.addObserver(gone(from => { const at = from ? +from / 1000 : 0; lazy.Texts.since(at); lazy.Read.since(at); }), "browser:purge-session-history");
    Services.obs.addObserver(gone(s => { lazy.Texts.forget(s); lazy.Read.forget(s); }), "browser:purge-session-history-for-domain");
  },
  dress(w) { for (const e of ["TabClose", "TabAttrModified"]) w.gBrowser.tabContainer.addEventListener(e, () => this.soon()); w.addEventListener("unload", () => this.soon(), { once: true }); },
  visit(r) {
    if (/^https?$/.test(r.uri.scheme) && r.site) { this.seen.set(r.site, 0); this.save(); }
    // "Sign in with ..." carries the address it goes back to
    const back = /[?&](?:redirect_uri|redirect_url|return_to|continue)=([^&#]+)/i.exec(r.uri.spec)?.[1];
    if (back && /oauth|authorize|signin|sign-in|login/i.test(r.uri.pathQueryRef)) try { this.keep(siteOf(decodeURIComponent(back))); } catch {}
  },
  save() { if (!get("privacy.forget")) Services.prefs.clearUserPref("bloat.privacy.left"); else Services.prefs.setStringPref("bloat.privacy.left", JSON.stringify([...this.seen.keys()].slice(-400))); },
  list() { try { return JSON.parse(get("privacy.kept")); } catch { return []; } },
  kept(s) { return this.list().includes(s); },
  /** `on` false: it may go again */
  keep(s, on = true) { const l = this.list().filter(x => x !== s); if (!s || !/^[a-z0-9.-]+$/i.test(s)) return; set("privacy.kept", JSON.stringify(on ? [...l, s].slice(-2000) : l)); },
  soon() { if (this.waits || !get("privacy.forget")) return; this.waits = true; setTimeout(() => { this.waits = false; this.look().catch(e => wrong("forget", e)); }, WAIT / 6); },
  open() { return new Set(windows().flatMap(w => [...w.gBrowser.tabs]).flatMap(addresses).map(a => { try { return siteOf(a); } catch { return ""; } })); },
  async signed() { const l = await Services.logins.getAllLogins().catch?.(() => []) ?? []; return new Set((l ?? []).map(x => { try { return siteOf(x.origin); } catch { return ""; } })); },
  async look(now = Date.now(), wait = WAIT) {
    if (!get("privacy.forget")) { this.seen.clear(); this.save(); return []; }
    const open = this.open(), signed = await this.signed(), away = [];
    for (const [s, since] of this.seen) {
      if (open.has(s)) { if (since) this.seen.set(s, 0); continue; }
      if (signed.has(s) || this.kept(s)) { this.seen.delete(s); continue; }
      if (!since) this.seen.set(s, now);
      if (now - (since || now) >= wait) away.push(s);
    }
    for (const s of away) { await this.clean(s); this.seen.delete(s); this.gone++; }
    this.save();
    if ([...this.seen.values()].some(Boolean)) this.soon();
    return away;
  },
  clean: s => new Promise(done => Services.clearData.deleteDataFromSite(s, {}, true, WHAT, { onDataDeleted: n => done(n === 0) })),
};
/** One choice instead of a dozen: what each level sets. Ours without a dot in front of the name of the engine. */
const LEVELS = [
  ["bloat.privacy.forget", false, true, true], ["bloat.privacy.embeds", false, true, true], ["bloat.id.level", 1, 1, 2],
  ["browser.cache.disk.enable", true, false, false], ["beacon.enabled", true, false, false], ["network.trr.mode", 2, 3, 3], ["network.http.referer.XOriginPolicy", 0, 0, 1],
  ["webgl.disabled", false, false, true], ["media.peerconnection.enabled", true, true, false], ["javascript.options.ion", true, true, false], ["javascript.options.baselinejit", true, true, false], ["javascript.options.wasm", true, true, false],
];
export const level = n => {
  for (const [p, ...v] of LEVELS) {
    // Whoever looks names up as Windows does it has a reason, such as a VPN with its own
    if (p === "network.trr.mode" && Services.prefs.getIntPref(p, 0) === 5) continue;
    if (typeof v[n] === "number") Services.prefs.setIntPref(p, v[n]); else Services.prefs.setBoolPref(p, v[n]);
  }
  set("privacy.level", n);
};
