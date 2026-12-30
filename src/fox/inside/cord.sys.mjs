// BloatCord: Discord's own page in a window of its own, with a profile of its own. Not another client: Discord sees its page in a browser, and nothing here reads or keeps a sign-in.
import { setInterval, clearInterval, setTimeout } from "resource://gre/modules/Timer.sys.mjs";
import { Look } from "resource://bloat/look.sys.mjs";
import { Net } from "resource://bloat/net.sys.mjs";
import { System } from "resource://bloat/system.sys.mjs";
import { Limits } from "resource://bloat/limits.sys.mjs";
import { wrong } from "resource://bloat/problems.sys.mjs";
const PLACES = { stable: "https://discord.com/app", ptb: "https://ptb.discord.com/app", canary: "https://canary.discord.com/app" };
/** Reports of the page about its use */
const REPORTS = /^\/api\/(v\d+\/)?(science|metrics|track|typing-metrics)(\/|$)|^\/error-reporting-proxy\//;
const discord = h => /(^|\.)(discord\.com|discordapp\.com|discord\.gg)$/.test(h);
export const Cord = {
  is: () => Services.dirsvc.get("ProfD", Ci.nsIFile).leafName === "cord",
  /** What AntiBloat wants: { place, colors, stay, unseen, reports }. Comes with the colours in `look.json`. */
  wish: { place: "stable", colors: false, stay: true, unseen: false, reports: true },
  win: null, state: "", hidden: false, seen: new Set(),
  /** Before the engine reads its settings */
  early() {
    const D = Services.prefs.getDefaultBranch("");
    for (const [n, v] of Object.entries({ "dom.ipc.processCount": 1, "dom.ipc.processCount.webIsolated": 1, "browser.startup.page": 1, "browser.sessionstore.resume_from_crash": false, "media.autoplay.default": 0, "browser.tabs.unloadOnLowMemory": false, "browser.link.open_newwindow": 3, "browser.link.open_newwindow.restriction": 0, "alerts.useSystemBackend": false, "full-screen-api.warning.timeout": 1200, "browser.toolbars.bookmarks.visibility": "never", "browser.tabs.inTitlebar": 1, "browser.translations.enable": false, "privacy.userContext.enabled": false, "taskbar.grouping.useprofile": true, "permissions.default.desktop-notification": 0 }))
      typeof v === "string" ? D.setStringPref(n, v) : typeof v === "number" ? D.setIntPref(n, v) : D.setBoolPref(n, v);
    D.setStringPref("browser.startup.homepage", PLACES.stable);
  },
  begin() {
    try { this.wish = { ...this.wish, ...JSON.parse(System.readHome("look.json")).cord }; } catch {}
    Services.prefs.getDefaultBranch("").setStringPref("browser.startup.homepage", this.home());
    Look.ears.add(l => this.take(l.cord ?? {}));
    const mine = Services.scriptSecurityManager;
    for (const u of Object.values(PLACES)) for (const p of ["microphone", "desktop-notification", "persistent-storage"]) { const o = mine.createContentPrincipal(Services.io.newURI(u), {}); if (Services.perms.testExactPermissionFromPrincipal(o, p) === Services.perms.UNKNOWN_ACTION) Services.perms.addFromPrincipal(o, p, Services.perms.ALLOW_ACTION); }
    Net.rules.push(r => this.request(r));
    Net.begin();
  },
  home() { return PLACES[this.wish.place] ?? PLACES.stable; },
  request(r) {
    if (r.page) {
      if (discord(r.host) && r.browser === this.browser()) return null;
      // Everything else belongs into the browser of the user
      const u = r.uri.spec, b = r.browser;
      if (b) setTimeout(() => { const t = this.win?.gBrowser.getTabForBrowser(b); if (t && b !== this.browser()) this.win.gBrowser.removeTab(t, { animate: false, skipPermitUnload: true }); }, 0);
      this.outside(u);
      return { stop: "Opened in the browser" };
    }
    return this.wish.reports && (discord(r.host) && REPORTS.test(r.uri.filePath) || /(^|\.)sentry\.io$/.test(r.host)) ? { stop: "Reports" } : null;
  },
  browser() { return this.win?.gBrowser.tabs[0]?.linkedBrowser ?? null; },
  last: ["", 0],
  /** Only addresses of the web, and one press opens one page */
  outside(u) { if (!/^https?:\/\//i.test(u) || this.last[0] === u && Date.now() - this.last[1] < 1500) return; this.last = [u, Date.now()]; if (!System.outside(u)) wrong("link", "Windows did not open it"); },
  dress(w) {
    if (this.win) { w.close(); return; }
    this.win = w;
    const D = w.document;
    D.documentElement.setAttribute("bloat-cord", "");
    System.mark(w, "AntiBloat.Cord");
    w.gBrowser.getWindowTitleForBrowser = () => "BloatCord";
    w.gBrowser.updateTitlebar();
    // Closed means out of sight. Discord goes on, and AntiBloat keeps the icon.
    w.addEventListener("close", e => { if (this.wish.stay && !this.ends) { e.preventDefault(); e.stopImmediatePropagation(); this.hide(); } }, true);
    const usual = w.BrowserCommands.tryToCloseWindow;
    w.BrowserCommands.tryToCloseWindow = e => { if (this.wish.stay && !this.ends) this.hide(); else usual.call(w.BrowserCommands, e); };
    w.addEventListener("unload", () => { this.win = null; this.tell("gone"); }, { once: true });
    w.gBrowser.tabContainer.addEventListener("TabAttrModified", e => { if (e.detail.changed.includes("label") || e.detail.changed.includes("sharing")) this.look(); });
    this.wear();
    const t = setInterval(() => this.look(), 1500);
    w.addEventListener("unload", () => clearInterval(t), { once: true });
  },
  /** AntiBloat has changed what it wants */
  take(o) { const was = this.wish; this.wish = { ...this.wish, ...o }; if (this.win && was.place !== this.wish.place) this.browser().fixupAndLoadURIString(this.home(), { triggeringPrincipal: Services.scriptSecurityManager.getSystemPrincipal() }); this.wear(); },
  /** The page is new, or something was changed */
  wear() { if (!this.win) return; System.unseen(this.win, this.wish.unseen); this.actor()?.sendAsyncMessage("cord-colors", this.wish.colors ? this.colors() : ""); },
  /** Discord's own names for its colours. When it changes them it simply looks like itself again. */
  colors() {
    const l = Look.now, o = {};
    for (const [c, names] of Object.entries({ back: "background-base-lowest background-base-lower chat-background chat-background-default channel-background-default app-frame-background background-gradient-lowest", card: "background-base-low background-surface-high background-secondary-alt input-background-default modal-background", raised: "background-surface-higher modal-footer-background", line: "background-surface-highest app-frame-border border-subtle border-muted input-border-default", ink: "text-default text-strong interactive-text-active interactive-text-hover input-text-default", quiet: "text-muted text-subtle channel-icon icon-muted" })) for (const n of names.split(" ")) o[n] = l[c];
    return `:root, .theme-dark, .theme-darker, .theme-midnight, .theme-light { ${Object.entries(o).map(([n, v]) => `--${n}: ${v} !important;`).join(" ")} }`;
  },
  actor() { try { return this.browser()?.browsingContext.currentWindowGlobal?.getActor("BloatCord"); } catch { return null; } },
  /** Unread messages stand in the title of the page, the rest is asked from its buttons */
  async look() {
    const b = this.browser();
    if (!b) return;
    const t = b.contentTitle ?? "", many = /^\((\d+)\)/.exec(t), dot = /^[•\u2022]/.test(t);
    let s = {};
    try { s = await this.actor()?.sendQuery("cord-state") ?? {}; } catch {}
    this.tell(JSON.stringify({ unread: many ? Math.min(+many[1], 999) : 0, dot, call: !!s.call, mute: !!s.mute, deaf: !!s.deaf, shares: this.win?.gBrowser.tabs[0]?.getAttribute("sharing") === "screen", hidden: this.hidden }));
  },
  /** `cord.txt` beside the profile: AntiBloat looks at it when it hears the message */
  tell(s) { if (s === this.state) return; this.state = s; try { System.writeHome("cord.txt", s); System.call("AntiBloat.Cord", 0x8000 + 171); } catch (e) { wrong("cord", e); } },
  hide() { if (this.hidden || !this.win) return; this.hidden = true; System.show(this.win, 0); this.browser().docShellIsActive = false; this.look(); this.rest = setTimeout(() => this.tidy(), 120_000); },
  show() { if (!this.win) return; if (this.hidden) { this.hidden = false; System.show(this.win, 5); this.browser().docShellIsActive = true; this.look(); } if (this.win.windowState === this.win.STATE_MINIMIZED) this.win.restore(); this.win.focus(); },
  tidy() { if (this.hidden) { Limits.tidy(); setTimeout(() => this.tidy(), 900_000); } },
  press(what) { this.actor()?.sendAsyncMessage("cord-press", what); setTimeout(() => this.look(), 250); },
  /** Signed out here, and nothing of it is left on this PC */
  async forget() { await new Promise(d => Services.clearData.deleteData(Ci.nsIClearDataService.CLEAR_ALL & ~Ci.nsIClearDataService.CLEAR_PERMISSIONS, { onDataDeleted: d })); this.browser()?.fixupAndLoadURIString(this.home(), { triggeringPrincipal: Services.scriptSecurityManager.getSystemPrincipal() }); },
  quit() { this.ends = true; Services.startup.quit(Services.startup.eForceQuit); },
  WORDS: { look: () => Look.follow(), show: () => Cord.show(), toggle: () => Cord.hidden ? Cord.show() : Cord.hide(), mute: () => Cord.press("mute"), deafen: () => Cord.press("deaf"), forget: () => Cord.forget(), reload: () => Cord.browser()?.reload(), quit: () => Cord.quit() },
};
