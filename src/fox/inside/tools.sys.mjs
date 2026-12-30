// The list behind the button "Tools", the entries in the right-click menus, and the keys.
import { get, set } from "resource://bloat/store.sys.mjs";
import { Guard } from "resource://bloat/guard.sys.mjs";
import { Spaces } from "resource://bloat/spaces.sys.mjs";
import { Vpn } from "resource://bloat/vpn.sys.mjs";
import { Say } from "resource://bloat/say.sys.mjs";
import { siteOf } from "resource://bloat/net.sys.mjs";
const lazy = {};
ChromeUtils.defineESModuleGetters(lazy, { Acts: "resource://bloat/acts.sys.mjs", Windows: "resource://bloat/windows.sys.mjs", Mail: "resource://bloat/mail.sys.mjs", Hyper: "resource://bloat/hyper.sys.mjs" });
const page = n => "chrome://bloat/content/" + n;
const here = w => siteOf(w.gBrowser.currentURI.spec);
const web = w => /^https?:$/.test(w.gBrowser.currentURI.scheme + ":");
/** `on`: shows a state. `site`: only where a site is open. */
export const TOOLS = [
  { group: "This page" },
  { id: "airlock", name: "Airlock", about: "Cuts this tab off from the internet, the page keeps working", site: true, on: w => w.gBrowser.selectedTab.hasAttribute("bloat-airlock"), run: w => { const on = Guard.shut(w.gBrowser.selectedTab); Say.now(w, on ? "This tab has no internet any more" : "This tab may reach the internet again"); } },
  { id: "receipt", name: "Privacy receipt", about: "Whom this page has contacted and what it tried", site: true, run: w => lazy.Windows.own(w, page("receipt.html#") + w.gBrowser.selectedBrowser.browserId) },
  { id: "burn", name: "Burn this site", about: "Erases everything about it here", site: true, run: w => { const s = here(w); Say.now(w, `Erase everything ${s} has kept here? You are signed out of it.`, async () => { const ok = await lazy.Acts.burn(s); Say.now(w, ok ? `Nothing of ${s} is left` : `Not everything of ${s} could be erased`); }, "Burn it"); } },
  { id: "mail", name: "Email address for this site", about: "One of its own, so you see who passes it on", site: true, run: w => lazy.Mail.write(w) },
  { group: "Privacy" },
  { id: "streamer", name: "Streamer mode", about: "Hides private things while others see your screen", on: () => get("privacy.streamer"), run: w => { set("privacy.streamer", !get("privacy.streamer")); Say.now(w, get("privacy.streamer") ? "Private things are hidden" : "Everything is shown again"); } },
  { id: "vpn", name: "VPN lock", about: "Pages load nothing while no VPN is on", on: () => get("privacy.vpn"), run: w => { set("privacy.vpn", !get("privacy.vpn")); Say.now(w, !get("privacy.vpn") ? "Pages may go out without a VPN" : Vpn.up() ? `Locked to the VPN (${Vpn.name})` : "No VPN is on, so pages have no internet now"); } },
  { id: "hyper", name: "Hyper Private", about: "A window that keeps nothing, can't be seen in screenshots and locks itself", run: () => lazy.Hyper.open() },
  { id: "lab", name: "Fingerprint Lab", about: "What this site can read about your PC", site: true, run: w => lazy.Windows.own(w, page("lab.html#") + w.gBrowser.selectedBrowser.browserId) },
  { id: "passwords", name: "Password health", about: "Weak, used twice or known from leaks", run: w => lazy.Windows.own(w, page("passwords.html")) },
  { id: "glass", name: "Glass box", about: "Every connection the browser itself makes", run: w => lazy.Windows.own(w, page("glass.html")) },
  { id: "spaces", name: "Spaces", about: "Sign-ins of their own for work, private and more", run: w => lazy.Windows.own(w, page("settings.html#spaces")) },
  { id: "letters", name: "Take my data back", about: "Writes requests to companies for you", run: w => lazy.Windows.own(w, page("letters.html")) },
  { id: "anew", name: "New identity", about: "Signs you out everywhere and starts clean", run: w => Say.now(w, "Close all tabs and forget every sign-in, cookie and visit? Bookmarks and passwords stay.", async () => { await lazy.Acts.anew(); }, "Start clean") },
  { id: "panic", name: "Panic key", key: "Ctrl + Alt + H", about: "Hides everything at once, press it again to come back", run: () => lazy.Acts.panic() },
  { group: "BloatBrowser" },
  { id: "settings", name: "Settings", run: w => lazy.Windows.own(w, page("settings.html")) },
];
const H = "http://www.w3.org/1999/xhtml";
export const Tools = {
  /** Other parts add theirs here before the first window is dressed */
  list: TOOLS,
  run(w, id) { const t = this.list.find(t => t.id === id); if (t && (!t.site || web(w))) return t.run(w); },
  open(w, near) {
    const D = w.document;
    let p = D.getElementById("bloat-panel");
    if (!p) { p = D.createXULElement("panel"); p.id = "bloat-panel"; p.setAttribute("type", "arrow"); p.setAttribute("role", "menu"); D.getElementById("mainPopupSet").append(p); }
    const box = D.createElementNS(H, "div");
    box.className = "b-list";
    for (const t of this.list) {
      if (t.group) { const h = D.createElementNS(H, "h3"); h.textContent = t.group; box.append(h); continue; }
      if (t.site && !web(w)) continue;
      const b = D.createElementNS(H, "button"), n = D.createElementNS(H, "span");
      n.textContent = t.name;
      b.append(n);
      const on = t.on?.(w);
      if (t.on || t.key) { const k = D.createElementNS(H, "kbd"); k.textContent = t.on ? on ? "On" : "Off" : t.key; b.append(k); }
      if (t.about) { const s = D.createElementNS(H, "small"); s.textContent = t.about; b.append(s); }
      b.toggleAttribute("on", !!on);
      b.addEventListener("click", () => { p.hidePopup(); t.run(w); });
      box.append(b);
    }
    for (const h of box.querySelectorAll("h3")) if (!h.nextSibling || h.nextSibling.localName === "h3") h.remove();
    p.replaceChildren(box);
    p.openPopup(near, "bottomright topright");
  },
  dress(w) {
    const D = w.document;
    // AntiBloat has the key for the whole PC. This is for those who run the browser alone.
    w.addEventListener("keydown", e => { if (e.isTrusted && e.ctrlKey && e.altKey && !e.shiftKey && e.code === "KeyH" && !e.getModifierState("AltGraph")) { e.preventDefault(); e.stopImmediatePropagation(); lazy.Acts.panic(); } }, true);
    const streamer = () => { const on = get("privacy.streamer"); D.documentElement.toggleAttribute("bloat-streamer", on); for (const t of w.gBrowser.tabs) for (const c of t.linkedBrowser?.browsingContext?.getAllBrowsingContextsInSubtree?.() ?? []) try { c.currentWindowGlobal.getActor("BloatPage").sendAsyncMessage("streamer", on); } catch {} };
    const o = { observe: () => streamer() };
    Services.prefs.addObserver("bloat.privacy.streamer", o);
    w.addEventListener("unload", () => Services.prefs.removeObserver("bloat.privacy.streamer", o), { once: true });
    if (get("privacy.streamer")) streamer();
    // Somebody shares the screen: hide without being asked, and show again afterwards
    w.gBrowser.tabContainer.addEventListener("TabAttrModified", e => { if (!get("privacy.streamer.auto") || !e.detail.changed.includes("sharing")) return; const shares = [...w.gBrowser.tabs].some(t => t.getAttribute("sharing") === "screen"); if (shares && !get("privacy.streamer")) { this.auto = true; set("privacy.streamer", true); } else if (!shares && this.auto) { this.auto = false; set("privacy.streamer", false); } });
    const links = D.getElementById("contentAreaContextMenu"), item = (id, label, run, seen) => { const i = D.createXULElement("menuitem"); i.id = id; i.setAttribute("label", label); i.addEventListener("command", () => run(w.gContextMenu)); links.append(i); links.addEventListener("popupshowing", e => { if (e.target === links) i.hidden = !seen(w.gContextMenu); }); };
    item("bloat-c-hyper", "Open Link in Hyper Private", m => lazy.Hyper.open(m.linkURL), m => m?.onLink && /^https?:/.test(m.linkURL ?? ""));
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
