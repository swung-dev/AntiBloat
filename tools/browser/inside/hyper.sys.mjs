// Hyper Private: a private window that keeps everything in memory, cannot be seen in pictures and shared screens, and locks when nobody is there.
import { setInterval, clearInterval } from "resource://gre/modules/Timer.sys.mjs";
import { get } from "resource://bloat/store.sys.mjs";
import { wrong } from "resource://bloat/problems.sys.mjs";
const lazy = {};
ChromeUtils.defineESModuleGetters(lazy, { System: "resource://bloat/system.sys.mjs", Acts: "resource://bloat/acts.sys.mjs" });
const H = "http://www.w3.org/1999/xhtml";
export const Hyper = {
  waits: null,
  open(url = "about:blank") {
    const w = Services.wm.getMostRecentWindow("navigator:browser");
    this.waits = true;
    // Nothing of films on the disk either
    Services.prefs.setBoolPref("browser.privatebrowsing.forceMediaMemoryCache", true);
    if (w) return w.openTrustedLinkIn(url, "window", { private: true });
    const a = Cc["@mozilla.org/array;1"].createInstance(Ci.nsIMutableArray), s = Cc["@mozilla.org/supports-string;1"].createInstance(Ci.nsISupportsString);
    s.data = url; a.appendElement(s);
    Services.ww.openWindow(null, "chrome://browser/content/browser.xhtml", "_blank", "chrome,dialog=no,all,private", a);
  },
  dress(w) {
    if (!this.waits || !w.document.documentElement.hasAttribute("privatebrowsingmode")) return;
    this.waits = null;
    w.document.documentElement.setAttribute("bloat-hyper", "");
    if (get("hyper.hide") && !lazy.System.unseen(w, true)) wrong("hyper", "the window can be seen in pictures");
    const t = setInterval(() => { const m = get("hyper.lock"); if (m > 0 && lazy.System.idle() > m * 60_000) this.lock(w); }, 5000);
    w.addEventListener("unload", () => clearInterval(t), { once: true });
  },
  lock(w) {
    const D = w.document;
    if (D.getElementById("bloat-lock")) return;
    const quiet = [...w.gBrowser.tabs].filter(t => t.soundPlaying && !t.muted);
    quiet.forEach(t => t.toggleMuteAudio());
    const b = D.createElementNS(H, "div"), k = D.createElementNS(H, "button"), p = D.createElementNS(H, "b");
    b.id = "bloat-lock"; p.textContent = "Locked"; k.textContent = "Unlock";
    const root = D.documentElement;
    root.setAttribute("bloat-locked", "");
    // The taskbar and Alt + Tab would go on telling what is open
    const g = w.gBrowser, usual = g.getWindowTitleForBrowser;
    g.getWindowTitleForBrowser = () => "Locked";
    g.updateTitlebar();
    const stop = e => { if (!b.contains(e.composedTarget)) { e.preventDefault(); e.stopImmediatePropagation(); } }, all = ["keydown", "keypress", "keyup", "mousedown", "mouseup", "click", "contextmenu", "command", "dragstart"];
    all.forEach(n => w.addEventListener(n, stop, true));
    k.addEventListener("click", async () => { if (!await lazy.Acts.asks("Unlock Hyper Private", w)) return; all.forEach(n => w.removeEventListener(n, stop, true)); root.removeAttribute("bloat-locked"); g.getWindowTitleForBrowser = usual; g.updateTitlebar(); b.remove(); quiet.forEach(t => { if (t.isConnected && t.muted) t.toggleMuteAudio(); }); });
    b.append(p, k);
    root.append(b);
    k.focus();
  },
};
