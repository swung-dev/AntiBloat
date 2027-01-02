// Peek: looks at a link in a sheet above the page. Esc closes it, and nothing of the page behind is lost.
import { get } from "resource://bloat/store.sys.mjs";
export const Peek = {
  open(w, url) {
    if (!/^https?:/i.test(url)) return;
    this.close(w);
    const D = w.document, H = "http://www.w3.org/1999/xhtml", box = D.createElementNS(H, "div"), top = D.createElementNS(H, "div"), name = D.createElementNS(H, "span");
    box.id = "bloat-peek"; top.className = "b-top"; name.textContent = url;
    const button = (n, f) => { const b = D.createElementNS(H, "button"); b.textContent = n; b.addEventListener("click", f); return b; };
    const b = D.createXULElement("browser"), me = w.gBrowser.selectedTab;
    for (const [k, v] of Object.entries({ type: "content", remote: "true", maychangeremoteness: "true", messagemanagergroup: "browsers", disableglobalhistory: "true", autocompletepopup: "PopupAutoComplete", usercontextid: String(me.userContextId || 0), ...(w.document.documentElement.hasAttribute("privatebrowsingmode") ? { privatebrowsingid: "1" } : {}) })) b.setAttribute(k, v);
    const there = () => b.currentURI?.spec && b.currentURI.spec !== "about:blank" ? b.currentURI.spec : url;
    top.append(name, button("Open as a tab", () => { const u = there(); this.close(w); w.gBrowser.selectedTab = w.gBrowser.addTab(u, { userContextId: me.userContextId, triggeringPrincipal: Services.scriptSecurityManager.createNullPrincipal({}) }); }), button("Close", () => this.close(w)));
    box.append(top, b);
    D.getElementById("browser").append(box);
    b.fixupAndLoadURIString(url, { triggeringPrincipal: Services.scriptSecurityManager.createNullPrincipal({}), loadFlags: Ci.nsIWebNavigation.LOAD_FLAGS_DISALLOW_INHERIT_PRINCIPAL });
    b.addEventListener("pagetitlechanged", () => { name.textContent = b.contentTitle || there(); });
    const keys = e => { if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); this.close(w); } };
    w.addEventListener("keydown", keys, true);
    box.bloatEnd = () => w.removeEventListener("keydown", keys, true);
    const gone = () => { this.close(w); w.gBrowser.tabContainer.removeEventListener("TabSelect", gone); };
    w.gBrowser.tabContainer.addEventListener("TabSelect", gone);
    return b;
  },
  close(w) { const b = w.document.getElementById("bloat-peek"); if (b) { b.bloatEnd?.(); b.remove(); } },
  on: () => get("peek"),
};
