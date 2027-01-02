import { el, fill, card, button, win, use } from "chrome://bloat/content/kit.js";
const { Rules } = use("rules"), { Others } = use("others"), { siteOf } = use("net"), { Tools } = use("tools");
const { ContentBlockingAllowList } = ChromeUtils.importESModule("resource://gre/modules/ContentBlockingAllowList.sys.mjs");
const page = document.getElementById("page");
const show = () => {
  const id = +location.hash.slice(1), w = win(), b = [...w.gBrowser.browsers].find(x => x.browserId === id);
  if (!b || !/^https?$/.test(b.currentURI.scheme)) return fill(page, el("h1", { textContent: "Site not working?" }), el("p", { textContent: "Go to the site first, then open this from Tools." }));
  const s = siteOf(b.currentURI.spec), url = b.currentURI.spec, again = () => { b.reload(); w.gBrowser.selectedTab = w.gBrowser.getTabForBrowser(b); };
  const sw = (on, f) => { const c = el("input", { type: "checkbox", className: "switch", checked: on }); c.onchange = () => { f(c.checked); show(); }; return c; };
  fill(page, el("h1", { textContent: `${s} not working?` }), el("p", { textContent: "Try these from the top, one after the other, and load the page again after each. They only count for this site." }),
    card("1. Reload it without anything old", "Without anything that was kept from before", button("Load", () => { b.reloadWithFlags(Ci.nsIWebNavigation.LOAD_FLAGS_BYPASS_CACHE); w.gBrowser.selectedTab = w.gBrowser.getTabForBrowser(b); })),
    card("2. uBlock Origin", "Press its shield beside the address, then the large button in it. That is the most frequent reason", button("Go there", again)),
    card("3. Protection of the engine", "Trackers and cookies of others are kept out", sw(!ContentBlockingAllowList.includes(b), on => on ? ContentBlockingAllowList.remove(b) : ContentBlockingAllowList.add(b))),
    card("4. Protections of hBrowser", "Leak Guard, straight links, photo cleaner, home network shield, click to load", sw(!Rules.off(s), on => Rules.change(s, r => { r.off = !on; }))),
    card("5. Erase what the site has kept", "You are signed out of it", button("Burn it", () => { w.gBrowser.selectedTab = w.gBrowser.getTabForBrowser(b); Tools.run(w, "burn"); }, "bad")),
    el("div", { className: "row" }, button("Reload the page", again, "main")),
    el("h2", { textContent: "Or open it in another browser" }), el("div", { className: "row" }, ...Others.list().map(o => button(o.name, () => Others.open(o, url)))));
};
addEventListener("hashchange", show);
show();
