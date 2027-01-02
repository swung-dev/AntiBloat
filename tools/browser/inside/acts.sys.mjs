// What somebody does with a press: burn a site, begin anew, hide everything.
import { get, windowOf } from "resource://bloat/store.sys.mjs";
import { site, siteOf } from "resource://bloat/net.sys.mjs";
const lazy = {};
ChromeUtils.defineESModuleGetters(lazy, { PlacesUtils: "resource://gre/modules/PlacesUtils.sys.mjs", ctypes: "resource://gre/modules/ctypes.sys.mjs", Forget: "resource://bloat/forget.sys.mjs", Watched: "resource://bloat/remind.sys.mjs", System: "resource://bloat/system.sys.mjs" });
const C = Ci.nsIClearDataService;
const cleared = f => new Promise(done => f({ onDataDeleted: n => done(n === 0) }));
const windows = () => [...Services.wm.getEnumerator("navigator:browser")].filter(w => !w.closed);
export const Acts = {
  /** Closes the tabs of a site and takes away everything it kept and everything that was noted about it, in every Space. Passwords, bookmarks, notes and rules belong to the user and stay. */
  async burn(s) {
    if (!s) return false;
    for (const w of windows()) for (const t of [...w.gBrowser.tabs]) if (siteOf(t.linkedBrowser.currentURI.spec) === s) { if (w.gBrowser.tabs.length === 1) w.gBrowser.addTrustedTab("about:blank"); w.gBrowser.removeTab(t, { animate: false, skipPermitUnload: true, closeWindowWithLastTab: false }); }
    const ok = await cleared(d => Services.clearData.deleteDataFromSite(s, {}, true, C.CLEAR_ALL & ~C.CLEAR_AUTH_TOKENS & ~C.CLEAR_HISTORY, d));
    await lazy.PlacesUtils.history.removeByFilter({ host: s }); await lazy.PlacesUtils.history.removeByFilter({ host: "." + s });
    // Closed tabs of the engine, and typed text and words that were read, see `Forget.begin`
    Services.obs.notifyObservers(null, "browser:purge-session-history-for-domain", s);
    for (const x of [...lazy.Watched.all()]) if (siteOf(x.url) === s) lazy.Watched.drop(x);
    lazy.Forget.keep(s, false); lazy.Forget.seen.delete(s); lazy.Forget.save();
    return ok;
  },
  /** Every sign-in, cookie and trace goes, and one empty window is left. Bookmarks, passwords, notes and settings stay. */
  async anew() {
    const l = windows(), w = l.find(x => !x.document.documentElement.hasAttribute("privatebrowsingmode")) ?? l[0];
    for (const o of l) if (o !== w) o.close();
    w.gBrowser.selectedTab = w.gBrowser.addTrustedTab(w.BROWSER_NEW_TAB_URL);
    for (const t of [...w.gBrowser.tabs]) if (!t.selected) w.gBrowser.removeTab(t, { animate: false, skipPermitUnload: true });
    const ok = await cleared(d => Services.clearData.deleteData(C.CLEAR_ALL & ~C.CLEAR_HISTORY & ~C.CLEAR_PERMISSIONS & ~C.CLEAR_CONTENT_PREFERENCES, d));
    await lazy.PlacesUtils.history.clear();
    Services.obs.notifyObservers(null, "browser:purge-session-history");
    for (const s of lazy.Forget.list()) lazy.Forget.keep(s, false);
    lazy.Forget.seen.clear(); lazy.Forget.save();
    Services.obs.notifyObservers(null, "net:clear-active-logins");
    return ok;
  },
  /** Permissions nobody has used for 30 days go. A visit of the site counts as use. */
  async expire(now = Date.now()) {
    if (!get("privacy.expire")) return 0;
    const old = now - 30 * 864e5, kinds = new Set(["camera", "microphone", "screen", "desktop-notification", "geo", "xr", "persistent-storage", "midi-sysex", "popup", "install", "shortcuts", "clipboard-read"]);
    let gone = 0;
    for (const p of Services.perms.all) {
      if (!kinds.has(p.type) || p.capability !== Services.perms.ALLOW_ACTION || p.expireType !== Services.perms.EXPIRE_NEVER || p.modificationTime > old || !/^https?$/.test(p.principal.scheme)) continue;
      const db = await lazy.PlacesUtils.promiseDBConnection();
      const r = await db.executeCached("SELECT MAX(last_visit_date) FROM moz_places WHERE rev_host = :h", { h: lazy.PlacesUtils.getReversedHost({ host: p.principal.host }) });
      if ((r[0]?.getResultByIndex(0) ?? 0) / 1000 > old) continue;
      Services.perms.removePermission(p);
      gone++;
    }
    return gone;
  },
  hidden: null,
  /** Somebody opens the browser again while it hides */
  async back() { if (this.hidden) await this.panic(); return !this.hidden; },
  /** Silent and out of sight at once. Back only with the key again, and with the sign-in of Windows if that is wanted. */
  async panic() {
    const c = lazy.ctypes, u = c.open("user32.dll"), show = u.declare("ShowWindow", c.winapi_abi, c.bool, c.voidptr_t, c.int);
    try {
      if (!this.hidden) {
        this.hidden = windows().map(w => ({ w, h: lazy.System.handle(w), quiet: [...w.gBrowser.tabs].filter(t => t.soundPlaying && !t.muted) }));
        for (const x of this.hidden) { for (const t of x.quiet) t.toggleMuteAudio(); show(c.voidptr_t(c.UInt64(x.h)), 0); }
        return true;
      }
      if (get("panic.lock") && !await this.asks("Show hBrowser again")) return true;
      const l = this.hidden;
      this.hidden = null;
      for (const x of l) if (!x.w.closed) { show(c.voidptr_t(c.UInt64(x.h)), 5); for (const t of x.quiet) if (t.isConnected && t.muted) t.toggleMuteAudio(); x.w.focus(); }
      return false;
    } finally { u.close(); }
  },
  /** The engine's own question about what to clear, for the page Privacy of Hyper */
  async clear() {
    if (this.hidden && !await this.back()) return;
    const w = Services.wm.getMostRecentWindow("navigator:browser");
    const win = w?.gBrowserInit.delayedStartupFinished ? w : await new Promise(done => { const on = x => { Services.obs.removeObserver(on, "browser-delayed-startup-finished"); done(x); }; Services.obs.addObserver(on, "browser-delayed-startup-finished"); });
    win.focus();
    ChromeUtils.importESModule("resource:///modules/Sanitizer.sys.mjs").Sanitizer.showUI(win);
  },
  /** Windows asks who is there. An account without a password has nothing to ask for. */
  async asks(why, win = null) {
    try { const r = await Cc["@mozilla.org/security/osreauthenticator;1"].getService(Ci.nsIOSReauthenticator).asyncReauthenticateUser(why, "hBrowser", win); return !!r[0]; } catch { return false; }
  },
  of: win => site(win.gBrowser.currentURI),
  windowOf,
};
