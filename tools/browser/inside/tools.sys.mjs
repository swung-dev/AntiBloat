// The list behind the button "Tools", the entries in the right-click menus, and the keys.
import { get, set } from "resource://bloat/store.sys.mjs";
import { Guard } from "resource://bloat/guard.sys.mjs";
import { Spaces } from "resource://bloat/spaces.sys.mjs";
import { Vpn } from "resource://bloat/vpn.sys.mjs";
import { Tabs } from "resource://bloat/tabs.sys.mjs";
import { Say } from "resource://bloat/say.sys.mjs";
import { sure } from "resource://bloat/ask.sys.mjs";
import { siteOf } from "resource://bloat/net.sys.mjs";
import { wrong } from "resource://bloat/problems.sys.mjs";
const lazy = {};
ChromeUtils.defineESModuleGetters(lazy, { Acts: "resource://bloat/acts.sys.mjs", Forget: "resource://bloat/forget.sys.mjs", Windows: "resource://bloat/windows.sys.mjs", Mail: "resource://bloat/mail.sys.mjs", Hyper: "resource://bloat/hyper.sys.mjs", Find: "resource://bloat/commands.sys.mjs", Focus: "resource://bloat/focus.sys.mjs", Grab: "resource://bloat/grab.sys.mjs", Shots: "resource://bloat/shots.sys.mjs", Notes: "resource://bloat/remind.sys.mjs", Dates: "resource://bloat/remind.sys.mjs", Watched: "resource://bloat/remind.sys.mjs", Undo: "resource://bloat/undo.sys.mjs", Texts: "resource://bloat/texts.sys.mjs", Rules: "resource://bloat/rules.sys.mjs", Peek: "resource://bloat/peek.sys.mjs", QRCodeGenerator: "moz-src:///browser/components/qrcode/QRCodeGenerator.sys.mjs" });
export const page = n => "chrome://bloat/content/" + n;
const here = w => siteOf(w.gBrowser.currentURI.spec);
const own = (w, n) => lazy.Windows.own(w, page(n)), ask = (w, n, d) => w.gBrowser.selectedBrowser.browsingContext.currentWindowGlobal.getActor("HyperPage").sendQuery(n, d);
const done = (w, path, words = "") => Say.now(w, words || PathUtils.filename(path), () => { const f = Cc["@mozilla.org/file/local;1"].createInstance(Ci.nsIFile); f.initWithPath(path); f.reveal(); }, "Show it");
const web = w => /^https?:$/.test(w.gBrowser.currentURI.scheme + ":");
/** `on`: shows a state. `site`: only where a site is open. */
export const TOOLS = [
  { id: "find", name: "Find everything", key: "Ctrl + Alt + F", about: "Tabs, bookmarks, what you read and tools. Or say in plain words what to do", run: w => lazy.Find.open(w) },
  { id: "settings", name: "Settings", key: " ", run: w => lazy.Windows.own(w, page("settings.html")) },
  { group: "This page" },
  { id: "airlock", name: "Airlock", about: "Cuts this tab off from the internet, the page keeps working. A call that runs goes on", site: true, on: w => w.gBrowser.selectedTab.hasAttribute("bloat-airlock"), run: w => { const on = Guard.shut(w.gBrowser.selectedTab); Say.now(w, on ? "This tab has no internet any more" : "This tab may reach the internet again"); } },
  { id: "receipt", name: "Privacy receipt", about: "Whom this page has contacted and what it tried", site: true, run: w => lazy.Windows.own(w, page("receipt.html#") + w.gBrowser.selectedBrowser.browserId) },
  { id: "burn", name: "Burn this site", about: "Erases everything about it here", site: true, run: async w => { const s = here(w); if (!await sure(w.document, `Erase everything about ${s}?`, "You are signed out there, and what you typed and read there goes as well. Bookmarks, passwords and notes stay.", "Erase")) return; const ok = await lazy.Acts.burn(s); Say.now(w, ok ? `Nothing of ${s} is left but your bookmarks, passwords and notes` : `Not everything of ${s} could be erased`); } },
  { id: "keep", name: "Keep this site", about: "It is not forgotten when you leave it, and you stay signed in", site: true, on: w => lazy.Forget.kept(here(w)), run: w => { const s = here(w), on = !lazy.Forget.kept(s); lazy.Forget.keep(s, on); Say.now(w, on ? `${s} is kept` : `${s} is forgotten when you leave it, if that is switched on`); } },
  { id: "mail", name: "Email address for this site", about: "One of its own, so you see who passes it on", site: true, run: w => lazy.Mail.write(w) },
  { id: "rules", name: "My page, my rules", about: "Larger, darker, without this or that, own styles and scripts", site: true, run: w => own(w, "rules.html#" + encodeURIComponent(here(w))) },
  { id: "tricks", name: "Trick spotter", about: "Marks what is meant to hurry you or to sell you more", site: true, run: async w => { const l = await ask(w, "tricks"); Say.now(w, l.length ? `${l.length} found and marked. ${[...new Set(l.map(x => x.why))].slice(0, 3).join(". ")}.` : "None of the usual tricks on this page"); } },
  { id: "note", name: "Note on this page", about: "Only you see it. It is there when you come back", site: true, run: w => Tools.note(w) },
  { id: "watch", name: "Watch this page", about: "Tells you when its words change", site: true, run: async w => { const b = w.gBrowser.selectedBrowser, x = lazy.Watched.add(b.currentURI.spec, b.contentTitle, "", await ask(w, "grab", "words")); Say.now(w, x ? "You hear of it when this page changes" : "This page is watched already", () => own(w, "kept.html#watched"), "All of them"); } },
  { id: "trial", name: "Remind me before a trial ends", about: "Reads how long it is free, and reminds you a day before", site: true, run: async w => { const n = await ask(w, "grab", "trial") ?? 7, s = here(w), at = Date.now() + Math.max(1, n - 1) * 864e5; lazy.Dates.add(at, `The free time at ${s} ends tomorrow. Cancel it if you don't want to pay`, w.gBrowser.currentURI.spec); Say.now(w, `Reminds you on ${new Date(at).toLocaleDateString()}, a day before ${n} days are over`, () => own(w, "kept.html#dates"), "Change"); } },
  { id: "second", name: "Second account", about: "The same page with other sign-ins", site: true, run: w => { Say.now(w, `This is the Space '${Tabs.second(w)}'. Sign in with the other account here`); } },
  { id: "peekhelp", name: "Site not working?", about: "What to try, and other browsers of this PC", site: true, run: w => own(w, "help.html#" + w.gBrowser.selectedBrowser.browserId) },
  { group: "Save this page" },
  { id: "shot", name: "Safe screenshot", about: "The whole page, with addresses and numbers covered", site: true, run: async w => { const r = await lazy.Shots.take(w); done(w, r.path, r.many ? `Saved and copied, ${r.many} places covered` : "Saved and copied"); } },
  { id: "g-pdf", name: "As PDF", site: true, run: async w => done(w, await lazy.Grab.pdf(w)) },
  { id: "g-text", name: "As text (Markdown)", site: true, run: async w => done(w, await lazy.Grab.text(w)) },
  { id: "g-book", name: "As a book (EPUB)", site: true, run: async w => done(w, await lazy.Grab.book(w)) },
  { id: "g-tables", name: "Its tables (Excel)", site: true, run: async w => { const p = await lazy.Grab.tables(w); p ? done(w, p) : Say.now(w, "There is no table on this page"); } },
  { id: "qr", name: "Send to phone", about: "A code for the camera of your phone", site: true, run: w => Tools.qr(w) },
  { group: "Tabs" },
  { id: "tidy", name: "Tidy up", about: "The same page once, one group for each site", run: w => { const r = Tabs.tidy(w); Say.now(w, `${r.gone} closed, ${r.groups} groups`, r.gone ? () => { for (let i = 0; i < r.gone; i++) lazy.Undo.last(w); } : null, "Undo"); } },
  { id: "split", name: "Split view", about: "Two to four tabs beside each other. Choose them with Ctrl first", run: w => { const n = Tabs.split(w); Say.now(w, n ? `${n} beside each other. The same again ends it` : "One at a time again"); } },
  { id: "undo", name: "Undo everything", key: "Ctrl + Alt + Z", about: "Closed tabs and windows, deleted bookmarks", run: w => own(w, "kept.html#undo") },
  { id: "texts", name: "Typed text", about: "What you typed and lost", run: w => own(w, "kept.html#texts") },
  { id: "media", name: "Sound and videos", about: "Everything that plays, with volume and speed", run: w => own(w, "kept.html#media") },
  { id: "slow", name: "What's slowing me down?", run: w => own(w, "slow.html") },
  { group: "Privacy" },
  { id: "streamer", name: "Streamer mode", about: "Hides private things while others see your screen", on: () => get("privacy.streamer"), run: w => { set("privacy.streamer", !get("privacy.streamer")); Say.now(w, get("privacy.streamer") ? "Private things are hidden" : "Everything is shown again"); } },
  { id: "vpn", name: "VPN lock", about: "Pages load nothing while no VPN is on", on: () => get("privacy.vpn"), run: w => { set("privacy.vpn", !get("privacy.vpn")); Say.now(w, !get("privacy.vpn") ? "Pages may go out without a VPN" : Vpn.up() ? `Locked to the VPN (${Vpn.name})` : "No VPN is on, so pages have no internet now"); } },
  { id: "hyper", name: "Hyper Private", about: "A window that keeps nothing, can't be seen in screenshots and locks itself", run: () => lazy.Hyper.open() },
  { id: "lab", name: "Fingerprint Lab", about: "What this site can read about your PC", site: true, run: w => lazy.Windows.own(w, page("lab.html#") + w.gBrowser.selectedBrowser.browserId) },
  { id: "passwords", name: "Password health", about: "Weak, used twice or known from leaks", run: w => lazy.Windows.own(w, page("passwords.html")) },
  { id: "glass", name: "Glass box", about: "Every connection the browser itself makes", run: w => lazy.Windows.own(w, page("glass.html")) },
  { id: "spaces", name: "Spaces", about: "Sign-ins of their own for work, private and more", run: w => lazy.Windows.own(w, page("settings.html#spaces")) },
  { id: "letters", name: "Take my data back", about: "Writes requests to companies for you", run: w => lazy.Windows.own(w, page("letters.html")) },
  { id: "anew", name: "New identity", about: "Signs you out everywhere and starts clean", run: async w => { if (await sure(w.document, "Start with a clean browser?", "All tabs are closed, and every sign-in, cookie and visit is forgotten, with what you typed and read. Bookmarks, passwords, notes and watched pages stay.", "Start clean")) await lazy.Acts.anew(); } },
  { id: "panic", name: "Panic key", key: "Ctrl + Alt + H", about: "Hides everything at once, press it again to come back", run: () => lazy.Acts.panic() },
  { group: "Comfort" },
  { id: "focus", name: "Focus, 25 minutes", about: "Closes the sites you chose for a while", on: () => lazy.Focus.on(), run: w => { if (lazy.Focus.on()) { lazy.Focus.stop(); Say.now(w, "Everything is open again"); } else { lazy.Focus.start(25); Say.now(w, "Focus for 25 minutes", () => own(w, "settings.html#focus"), "Choose sites"); } } },
  { id: "night", name: "Night comfort", about: "Warmer and darker pages in the evening", on: () => get("night.on"), run: w => { set("night.on", !get("night.on")); Say.now(w, get("night.on") ? `On from ${get("night.from")} to ${get("night.to")}` : "Off"); } },
  { id: "simple", name: "Simple mode", about: "Larger, and only what everybody needs", on: () => get("simple"), run: () => set("simple", !get("simple")) },
  { id: "old", name: "Old computer mode", about: "Fewer processes, little movement, tabs rest early", on: () => get("old"), run: w => { set("old", !get("old")); Say.now(w, "It works completely after the next start"); } },
  { id: "pdf", name: "PDF desk", about: "Fill in, sign, comment, split and put together", run: w => Tools.pdf(w) },
  { id: "keys", name: "Keyboard shortcuts", about: "Change every one of them", run: w => w.switchToTabHavingURI("about:keyboard", true) },
];
const H = "http://www.w3.org/1999/xhtml";
export const Tools = {
  /** Other parts add theirs here before the first window is dressed */
  list: TOOLS,
  async run(w, id) { const t = this.list.find(t => t.id === id); if (!t || t.site && !web(w)) return; try { return await t.run(w); } catch (e) { wrong("tool " + id, e); Say.now(w, "That did not work on this page"); } },
  /** The small sheet below the button */
  sheet(w, near, ...inside) {
    const D = w.document;
    let p = D.getElementById("bloat-panel");
    if (!p) { p = D.createXULElement("panel"); p.id = "bloat-panel"; p.setAttribute("type", "arrow"); D.getElementById("mainPopupSet").append(p); }
    p.replaceChildren(...inside);
    p.openPopup(near ?? D.getElementById("bloat-tools"), "bottomright topright");
    return p;
  },
  open(w, near) {
    const D = w.document, box = D.createElementNS(H, "div"), site = web(w);
    box.className = "b-list";
    for (const t of this.list) {
      if (t.group) { const h = D.createElementNS(H, "h3"); h.textContent = t.group; box.append(h); continue; }
      if (t.site && !site) continue;
      const b = D.createElementNS(H, "button"), n = D.createElementNS(H, "span"), on = !!t.on?.(w);
      n.textContent = t.name;
      b.append(n);
      if (t.key || on) { const k = D.createElementNS(H, "kbd"); k.textContent = on ? "On" : t.key; b.append(k); }
      if (t.about) b.title = t.about;
      if (t.on) b.setAttribute("aria-pressed", on);
      b.toggleAttribute("on", on);
      b.toggleAttribute("wide", !!t.key);
      b.addEventListener("click", () => { D.getElementById("bloat-panel").hidePopup(); this.run(w, t.id); });
      box.append(b);
    }
    for (const h of box.querySelectorAll("h3")) if (!h.nextSibling || h.nextSibling.localName === "h3") h.remove();
    this.sheet(w, near, box);
  },
  note(w) {
    const D = w.document, b = w.gBrowser.selectedBrowser, u = b.currentURI.spec, t = D.createElementNS(H, "textarea"), box = D.createElementNS(H, "div"), h = D.createElementNS(H, "h3");
    box.className = "b-list b-note"; h.textContent = "Your note on this page"; t.value = lazy.Notes.of(u); t.placeholder = "Kept by itself";
    t.addEventListener("input", () => { lazy.Notes.set(u, b.contentTitle, t.value); this.mark(w); });
    box.append(h, t);
    this.sheet(w, null, box).addEventListener("popupshown", () => t.focus(), { once: true });
  },
  async qr(w) { const D = w.document, i = D.createElementNS(H, "img"), box = D.createElementNS(H, "div"), h = D.createElementNS(H, "h3"); i.src = await lazy.QRCodeGenerator.generateQRCode(w.gBrowser.currentURI.spec); i.alt = "QR code of this page"; h.textContent = "Point the camera of your phone at it"; box.className = "b-list b-qr"; box.append(h, i); this.sheet(w, null, box); },
  pdf(w) { const f = Cc["@mozilla.org/filepicker;1"].createInstance(Ci.nsIFilePicker); f.init(w.browsingContext, "Choose a PDF", Ci.nsIFilePicker.modeOpen); f.appendFilter("PDF", "*.pdf"); f.open(r => { if (r === Ci.nsIFilePicker.returnOK) w.gBrowser.selectedTab = w.gBrowser.addTrustedTab(f.fileURL.spec); }); },
  /** A dot at the button when there is a note on this page */
  mark(w) { const b = w.document.getElementById("bloat-tools"); if (b) { const n = web(w) && !!lazy.Notes.of(w.gBrowser.currentURI.spec); b.toggleAttribute("note", n); b.setAttribute("tooltiptext", n ? "There is a note on this page" : "Privacy, tools and settings of hBrowser"); } },
  dress(w) {
    const D = w.document;
    // Hyper has the key for the whole PC. This is for those who run the browser alone.
    const KEYS = { KeyH: () => lazy.Acts.panic(), KeyF: () => lazy.Find.open(w), KeyZ: async () => { const x = await lazy.Undo.last(w); Say.now(w, x ? `Brought back: ${x.title}` : "There is nothing to undo"); } };
    w.addEventListener("keydown", e => { if (e.isTrusted && e.ctrlKey && e.altKey && !e.shiftKey && Object.hasOwn(KEYS, e.code) && !e.getModifierState("AltGraph")) { e.preventDefault(); e.stopImmediatePropagation(); KEYS[e.code](); } }, true);
    w.gBrowser.addProgressListener({ QueryInterface: ChromeUtils.generateQI(["nsIWebProgressListener", "nsISupportsWeakReference"]), onLocationChange: () => this.mark(w) });
    const streamer = () => { const on = get("privacy.streamer"); D.documentElement.toggleAttribute("bloat-streamer", on); for (const t of w.gBrowser.tabs) for (const c of t.linkedBrowser?.browsingContext?.getAllBrowsingContextsInSubtree?.() ?? []) try { c.currentWindowGlobal.getActor("HyperPage").sendAsyncMessage("streamer", on); } catch {} };
    const o = { observe: () => streamer() };
    Services.prefs.addObserver("bloat.privacy.streamer", o);
    w.addEventListener("unload", () => Services.prefs.removeObserver("bloat.privacy.streamer", o), { once: true });
    if (get("privacy.streamer")) streamer();
    // Somebody shares the screen: hide without being asked, and show again afterwards
    w.gBrowser.tabContainer.addEventListener("TabAttrModified", e => { if (!get("privacy.streamer.auto") || !e.detail.changed.includes("sharing")) return; const shares = [...w.gBrowser.tabs].some(t => t.getAttribute("sharing") === "screen"); if (shares && !get("privacy.streamer")) { this.auto = true; set("privacy.streamer", true); } else if (!shares && this.auto) { this.auto = false; set("privacy.streamer", false); } });
    const links = D.getElementById("contentAreaContextMenu"), item = (id, label, run, seen) => { const i = D.createXULElement("menuitem"); i.id = id; i.setAttribute("label", label); i.addEventListener("command", () => run(w.gContextMenu)); links.append(i); links.addEventListener("popupshowing", e => { if (e.target === links) i.hidden = !seen(w.gContextMenu); }); };
    item("bloat-c-hyper", "Open Link in Hyper Private", m => lazy.Hyper.open(m.linkURL), m => m?.onLink && /^https?:/.test(m.linkURL ?? ""));
    const field = m => m?.onTextInput || m?.isContentEditable || m?.isDesignMode;
    item("bloat-c-peek", "Peek at This Link", m => lazy.Peek.open(w, m.linkURL), m => get("peek") && m?.onLink && /^https?:/.test(m.linkURL ?? ""));
    item("bloat-c-hide", "Hide This for Good", async m => { const s = here(w), sel = await ask(w, "pick", m.targetIdentifier); if (!sel) return; lazy.Rules.change(s, r => { if (!r.hide.includes(sel)) r.hide.push(sel); }); Say.now(w, "It stays hidden on this site", () => lazy.Rules.change(s, r => { r.hide = r.hide.filter(x => x !== sel); }), "Undo"); }, m => web(w) && !m?.onLink && !field(m) && !m?.isContentSelected);
    item("bloat-c-text", "Bring Back What I Typed", async m => { const l = lazy.Texts.of(here(w)); await ask(w, "put", { id: m.targetIdentifier, text: l[0].text }); if (l.length > 1) Say.now(w, `${l.length - 1} more from this site`, () => own(w, "kept.html#texts"), "Show them"); }, m => field(m) && web(w) && lazy.Texts.of(here(w)).length > 0);
    item("bloat-c-mail", "Email address for this site", () => lazy.Mail.write(w), m => m?.onTextInput && web(w));
    item("bloat-c-burn", "Burn this site", () => this.run(w, "burn"), m => !m?.onLink && !m?.onImage && !m?.onTextInput && !m?.isContentSelected && web(w));
    const tabs = D.getElementById("tabContextMenu"), a = D.createXULElement("menuitem");
    a.id = "bloat-t-airlock";
    a.addEventListener("command", () => Guard.shut(w.TabContextMenu.contextTab));
    tabs.append(a);
    tabs.addEventListener("popupshowing", e => { if (e.target === tabs) a.setAttribute("label", w.TabContextMenu.contextTab?.hasAttribute("bloat-airlock") ? "Let this tab reach the internet" : "Cut this tab off from the internet"); });
  },
  auto: false,
  Spaces,
};
