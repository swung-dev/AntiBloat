// A different address for each site, made from the pattern of the user: "me+{site}@mail.example" or "{site}@my-own.example"
import { get } from "resource://bloat/store.sys.mjs";
import { siteOf } from "resource://bloat/net.sys.mjs";
import { Say } from "resource://bloat/say.sys.mjs";
const lazy = {};
ChromeUtils.defineESModuleGetters(lazy, { Windows: "resource://bloat/windows.sys.mjs" });
export const Mail = {
  good: p => /^[^\s@]*\{site\}[^\s@]*@[^\s@]+\.[^\s@]+$/.test(p),
  of: (pattern, site) => pattern.replace("{site}", site.replace(/\.[a-z]{2,}$/i, "").replace(/[^a-z0-9]+/gi, "-").replace(/^-+|-+$/g, "").toLowerCase().slice(0, 40)),
  async write(w) {
    const p = get("mail.pattern"), s = siteOf(w.gBrowser.currentURI.spec);
    if (!this.good(p)) return Say.now(w, "First say what your addresses look like", () => lazy.Windows.own(w, "chrome://bloat/content/settings.html#mail"), "Settings");
    const a = this.of(p, s);
    const c = w.gBrowser.selectedBrowser.browsingContext.getAllBrowsingContextsInSubtree();
    let done = false;
    for (const x of c) try { done ||= await x.currentWindowGlobal.getActor("HyperPage").sendQuery("write", a); } catch {}
    if (!done) Cc["@mozilla.org/widget/clipboardhelper;1"].getService(Ci.nsIClipboardHelper).copyString(a);
    Say.now(w, done ? `${a} is written in` : `${a} is copied`);
  },
};
