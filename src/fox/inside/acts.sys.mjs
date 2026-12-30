// What somebody does with a press: burn a site, begin anew, hide everything.
import { get, windowOf } from "resource://bloat/store.sys.mjs";
import { site, siteOf } from "resource://bloat/net.sys.mjs";
const lazy = {};
ChromeUtils.defineESModuleGetters(lazy, { PlacesUtils: "resource://gre/modules/PlacesUtils.sys.mjs", ctypes: "resource://gre/modules/ctypes.sys.mjs", System: "resource://bloat/system.sys.mjs" });
const C = Ci.nsIClearDataService;
const cleared = f => new Promise(done => f({ onDataDeleted: n => done(n === 0) }));
const windows = () => [...Services.wm.getEnumerator("navigator:browser")].filter(w => !w.closed);
export const Acts = {
  /** Closes the tabs of a site and takes away everything it kept, in every Space. Passwords and bookmarks belong to the user and stay. */
  async burn(s) {
    if (!s) return false;
    for (const w of windows()) for (const t of [...w.gBrowser.tabs]) if (siteOf(t.linkedBrowser.currentURI.spec) === s) { if (w.gBrowser.tabs.length === 1) w.gBrowser.addTrustedTab("about:blank"); w.gBrowser.removeTab(t, { animate: false, skipPermitUnload: true, closeWindowWithLastTab: false }); }
    const ok = await cleared(d => Services.clearData.deleteDataFromSite(s, {}, true, C.CLEAR_ALL & ~C.CLEAR_AUTH_TOKENS & ~C.CLEAR_HISTORY, d));
    await lazy.PlacesUtils.history.removeByFilter({ host: s }); await lazy.PlacesUtils.history.removeByFilter({ host: "." + s });
    return ok;
  },
  /** Every sign-in, cookie and trace goes, and one empty window is left. Bookmarks, passwords and settings stay. */
  async anew() {
    const l = windows(), w = l[0];
    for (const o of l.slice(1)) o.close();
    w.gBrowser.selectedTab = w.gBrowser.addTrustedTab(w.BROWSER_NEW_TAB_URL);
    for (const t of [...w.gBrowser.tabs]) if (!t.selected) w.gBrowser.removeTab(t, { animate: false, skipPermitUnload: true });
    const ok = await cleared(d => Services.clearData.deleteData(C.CLEAR_ALL & ~C.CLEAR_HISTORY & ~C.CLEAR_PERMISSIONS & ~C.CLEAR_CONTENT_PREFERENCES, d));
    await lazy.PlacesUtils.history.clear();
    const { SessionStore } = ChromeUtils.importESModule("resource:///modules/sessionstore/SessionStore.sys.mjs");
    while (SessionStore.getClosedTabCountForWindow(w)) SessionStore.forgetClosedTab(w, 0);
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
      if (get("panic.lock") && !await this.asks("Show BloatBrowser again")) return true;
      const l = this.hidden;
      this.hidden = null;
      for (const x of l) if (!x.w.closed) { show(c.voidptr_t(c.UInt64(x.h)), 5); for (const t of x.quiet) if (t.isConnected && t.muted) t.toggleMuteAudio(); x.w.focus(); }
      return false;
    } finally { u.close(); }
  },
  /** Windows asks who is there. An account without a password has nothing to ask for. */
  async asks(why, win = null) {
    try { const r = await Cc["@mozilla.org/security/osreauthenticator;1"].getService(Ci.nsIOSReauthenticator).asyncReauthenticateUser(why, "BloatBrowser", win); return !!r[0]; } catch { return false; }
  },
  of: win => site(win.gBrowser.currentURI),
  windowOf,
};
