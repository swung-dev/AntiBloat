// BloatCord and BloatGram: the own page of Discord or Telegram in a window of its own, with a profile of its own. Not another client: they see their page in a browser, and nothing here reads or keeps a sign-in.
import { setInterval, clearInterval, setTimeout, clearTimeout } from "resource://gre/modules/Timer.sys.mjs";
import { Look } from "resource://bloat/look.sys.mjs";
import { Net } from "resource://bloat/net.sys.mjs";
import { System } from "resource://bloat/system.sys.mjs";
import { Limits } from "resource://bloat/limits.sys.mjs";
import { wrong } from "resource://bloat/problems.sys.mjs";
/** Reports of the page about its use */
const REPORTS = /^\/api\/(v\d+\/)?(science|metrics|track|typing-metrics)(\/|$)|^\/error-reporting-proxy\//;
const discord = h => /(^|\.)(discord\.com|discordapp\.com|discord\.gg)$/.test(h);
/** `id` is the folder of the profile, the entry in `look.json` and the name of the file for AntiBloat */
const PAGES = {
  cord: { id: "cord", name: "BloatCord", mark: "AntiBloat.Cord", icon: "cord.ico", css: "discord.css", more: ["stereo.js", "stereo"], mine: discord, reports: r => discord(r.host) && REPORTS.test(r.uri.filePath) || /(^|\.)sentry\.io$/.test(r.host),
    places: { stable: "https://discord.com/app", ptb: "https://ptb.discord.com/app", canary: "https://canary.discord.com/app" } },
  gram: { id: "gram", name: "BloatGram", mark: "AntiBloat.Gram", icon: "gram.ico", css: "telegram.css", more: ["gram.js", "ghost", "kept", "ads", "copy"], mine: h => h === "web.telegram.org", reports: () => false,
    places: { stable: "https://web.telegram.org/k/" } },
};
const PAGE = PAGES[Services.dirsvc.get("ProfD", Ci.nsIFile).leafName];
export const Cord = {
  is: () => !!PAGE,
  page: PAGE,
  /** What AntiBloat wants: { place, design, stay, unseen, reports }. Comes with the colours in `look.json`. */
  wish: { place: "stable", design: true, stay: true, unseen: false, reports: true },
  win: null, state: "", hidden: false, seen: new Set(),
  /** Before the engine reads its settings */
  early() {
    const D = Services.prefs.getDefaultBranch("");
    for (const [n, v] of Object.entries({ "dom.ipc.processCount": 1, "dom.ipc.processCount.webIsolated": 1, "browser.startup.page": 1, "browser.sessionstore.resume_from_crash": false, "media.autoplay.default": 0, "browser.tabs.unloadOnLowMemory": false, "browser.link.open_newwindow": 3, "browser.link.open_newwindow.restriction": 0, "alerts.useSystemBackend": false, "full-screen-api.warning.timeout": 1200, "browser.toolbars.bookmarks.visibility": "never", "browser.tabs.inTitlebar": 1, "browser.translations.enable": false, "privacy.userContext.enabled": false, "taskbar.grouping.useprofile": true, "permissions.default.desktop-notification": 0 }))
      typeof v === "string" ? D.setStringPref(n, v) : typeof v === "number" ? D.setIntPref(n, v) : D.setBoolPref(n, v);
    D.setStringPref("browser.startup.homepage", PAGE.places.stable);
  },
  begin() {
    try { this.wish = { ...this.wish, ...JSON.parse(System.readHome("look.json"))[PAGE.id] }; } catch {}
    Services.prefs.getDefaultBranch("").setStringPref("browser.startup.homepage", this.home());
    Look.ears.add(l => this.take(l[PAGE.id] ?? {}));
    const mine = Services.scriptSecurityManager;
    for (const u of Object.values(PAGE.places)) for (const p of ["microphone", "desktop-notification", "persistent-storage"]) { const o = mine.createContentPrincipal(Services.io.newURI(u), {}); if (Services.perms.testExactPermissionFromPrincipal(o, p) === Services.perms.UNKNOWN_ACTION) Services.perms.addFromPrincipal(o, p, Services.perms.ALLOW_ACTION); }
    Net.rules.push(r => this.request(r));
    Net.begin();
    this.more();
  },
  home() { return PAGE.places[this.wish.place] ?? PAGE.places.stable; },
  request(r) {
    if (r.page) {
      if (PAGE.mine(r.host) && r.browser === this.browser()) return null;
      // Everything else belongs into the browser of the user
      const u = r.uri.spec, b = r.browser;
      if (b) setTimeout(() => { const t = this.win?.gBrowser.getTabForBrowser(b); if (t && b !== this.browser()) this.win.gBrowser.removeTab(t, { animate: false, skipPermitUnload: true }); }, 0);
      this.outside(u);
      return { stop: "Opened in the browser" };
    }
    return this.wish.reports && PAGE.reports(r) ? { stop: "Reports" } : null;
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
    D.documentElement.style.setProperty("--bloat-name", JSON.stringify(PAGE.name));
    System.mark(w, PAGE.mark);
    w.gBrowser.getWindowTitleForBrowser = () => PAGE.name;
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
  take(o) { const was = this.wish; this.wish = { ...this.wish, ...o }; if (this.win && was.place !== this.wish.place) this.browser().fixupAndLoadURIString(this.home(), { triggeringPrincipal: Services.scriptSecurityManager.getSystemPrincipal() }); this.wear(); this.more(); },
  /** What the app can do beyond its page, for the page that comes next: a file of ours, and which of its parts are on */
  more() {
    const [file, ...parts] = PAGE.more, on = Object.fromEntries(parts.map(p => [p, !!this.wish[p]])), is = JSON.stringify(on), new_ = this.extra !== undefined && this.extra !== is;
    this.extra = is;
    Services.ppmm.sharedData.set("bloat-more", { on, code: Cu.readUTF8URI(Services.io.newURI("chrome://bloat/content/" + file)) });
    Services.ppmm.sharedData.flush();
    // It belongs into the page from its first moment on. A call is not cut off for that.
    if (new_) this.late = true;
    this.renew();
  },
  renew() { if (this.late && !this.calls && this.win) { this.late = false; this.browser().reload(); } },
  /** Discord has loaded */
  here() { this.wear(); clearTimeout(this.soon); this.soon = setTimeout(() => this.tidy(), 25_000); },
  /** The page is new, or something was changed */
  wear() { if (!this.win) return; System.unseen(this.win, this.wish.unseen); (this.wish.design ? this.design() : Promise.resolve("")).then(css => this.actor()?.sendAsyncMessage("cord-design", css)).catch(e => wrong("cord design", e)); },
  /** Our design, with the colours of AntiBloat in front */
  async design() {
    this.plan ??= await (await fetch("chrome://bloat/content/" + PAGE.css)).text();
    const l = Look.now, dark = l.dark, mix = (a, b, p) => { const n = s => [1, 3, 5].map(i => parseInt(s.slice(i, i + 2), 16)), [x, y] = [n(a), n(b)]; return "#" + x.map((v, i) => Math.round(v * p + y[i] * (1 - p)).toString(16).padStart(2, "0")).join(""); };
    // An accent without colour cannot mark a link or a mention
    const n = [1, 3, 5].map(i => parseInt(l.accent.slice(i, i + 2), 16)), grey = Math.max(...n) - Math.min(...n) < 24;
    const v = { back: l.back, card: l.card, raised: l.raised, line: l.line, ink: l.ink, quiet: l.quiet, accent: l.accent, on: l.on, round: Math.max(6, l.corner) + "px", "card-round": Math.max(8, l.corner + 4) + "px", soft: mix(l.ink, l.quiet, .55), "accent-soft": mix(l.accent, l.back, .86), link: grey ? l.ink : l.accent, mark: grey ? (dark ? "#e8a33d" : "#b26a00") : l.accent, bad: dark ? "#f0685e" : "#c8362c", good: dark ? "#6fcf97" : "#1f8a4c" };
    return `:root { ${Object.entries(v).map(([k, x]) => `--b-${k}: ${x};` + (x[0] === "#" ? ` --b-${k}-rgb: ${[1, 3, 5].map(i => parseInt(x.slice(i, i + 2), 16))};` : "")).join(" ")} }\n` + this.plan;
  },
  actor() { try { return this.browser()?.browsingContext.currentWindowGlobal?.getActor(PAGE.name); } catch { return null; } },
  /** Unread messages stand in the title of the page, the rest is asked from its buttons */
  async look() {
    const b = this.browser();
    if (!b) return;
    const t = b.contentTitle ?? "", many = /^\((\d+)\)/.exec(t), dot = /^[•\u2022]/.test(t);
    let s = {};
    try { s = await this.actor()?.sendQuery("cord-state") ?? {}; } catch {}
    this.calls = !!s.call;
    this.renew();
    this.tell(JSON.stringify({ unread: Math.min(s.unread ?? (many ? +many[1] : 0), 999), dot, call: !!s.call, mute: !!s.mute, deaf: !!s.deaf, shares: this.win?.gBrowser.tabs[0]?.getAttribute("sharing") === "screen", hidden: this.hidden }));
  },
  /** `cord.txt` or `gram.txt` beside the profile: AntiBloat looks at it when it hears the message */
  tell(s) { if (s === this.state) return; this.state = s; try { System.writeHome(PAGE.id + ".txt", s); System.call(PAGE.mark, 0x8000 + 171); } catch (e) { wrong("cord", e); } },
  hide() { if (this.hidden || !this.win) return; this.hidden = true; System.show(this.win, 0); this.browser().docShellIsActive = false; this.look(); setTimeout(() => this.tidy(), 60_000); },
  show() { if (!this.win) return; if (this.hidden) { this.hidden = false; System.show(this.win, 5); this.browser().docShellIsActive = true; this.look(); } if (this.win.windowState === this.win.STATE_MINIMIZED) this.win.restore(); this.win.focus(); },
  /** Discord takes 1 GB while it starts and needs two thirds of it afterwards. Out of sight nearly all of it goes back, but not in a call. */
  async tidy() {
    Limits.tidy();
    if (!this.hidden) return;
    // Tidying itself touches everything once more
    await new Promise(r => setTimeout(r, 12_000));
    await Limits.measure();
    if (this.hidden && !this.calls) System.letGo(Limits.parts.map(p => p.pid));
    clearTimeout(this.again);
    this.again = setTimeout(() => this.hidden && this.tidy(), 600_000);
  },
  press(what) { this.actor()?.sendAsyncMessage("cord-press", what); setTimeout(() => this.look(), 250); },
  /** Signed out here, and nothing of it is left on this PC */
  async forget() { await new Promise(d => Services.clearData.deleteData(Ci.nsIClearDataService.CLEAR_ALL & ~Ci.nsIClearDataService.CLEAR_PERMISSIONS, { onDataDeleted: d })); this.browser()?.fixupAndLoadURIString(this.home(), { triggeringPrincipal: Services.scriptSecurityManager.getSystemPrincipal() }); },
  quit() { this.ends = true; Services.startup.quit(Services.startup.eForceQuit); },
  WORDS: { look: () => Look.follow(), show: () => Cord.show(), toggle: () => Cord.hidden ? Cord.show() : Cord.hide(), mute: () => Cord.press("mute"), deafen: () => Cord.press("deaf"), forget: () => Cord.forget(), reload: () => Cord.browser()?.reload(), quit: () => Cord.quit() },
};
