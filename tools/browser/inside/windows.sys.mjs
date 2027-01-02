// What a window of hBrowser has beside what the engine gives it
import { Limits } from "resource://bloat/limits.sys.mjs";
import { Tools } from "resource://bloat/tools.sys.mjs";
import { get, watch, windowOf } from "resource://bloat/store.sys.mjs";
const START = "chrome://bloat/content/start.html";
export const SETTINGS = "chrome://bloat/content/settings.html";
let once = false;
const icons = new Map();
export const Windows = {
  /** Opens a page of ours, or goes to it if it is there */
  own(win, url) { win.switchToTabHavingURI ? win.switchToTabHavingURI(url, true, { ignoreFragment: "whenComparingAndReplace" }) : win.openTrustedLinkIn(url, "tab"); },
  dress(win) {
    if (!once) { once = true; this.widgets(); }
    win.gInitialPages.push(START, SETTINGS, ...["receipt", "glass", "letters", "lab", "passwords", "find", "kept", "rules", "slow", "help", "closed", "first"].map(n => `chrome://bloat/content/${n}.html`));
    win.document.documentElement.setAttribute("bloat", "");
    this.icon(win);
    const show = () => { const b = win.document.getElementById("bloat-memory"); if (!b) return; b.hidden = !get("limits.show"); b.setAttribute("label", Limits.used ? `${Math.round(Limits.used / 1048576)} MB` : ""); b.toggleAttribute("over", get("limits.on") && get("limits.memory") > 0 && Limits.used > get("limits.memory") * 1048576); };
    Limits.hear.add(show);
    const stop = watch(show);
    win.addEventListener("unload", () => { Limits.hear.delete(show); stop(); }, { once: true });
    show();
    Tools.dress(win);
  },
  widgets() {
    const { CustomizableUI: C } = ChromeUtils.importESModule("moz-src:///browser/components/customizableui/CustomizableUI.sys.mjs");
    const { AboutNewTab } = ChromeUtils.importESModule("resource:///modules/AboutNewTab.sys.mjs");
    AboutNewTab.newTabURL = START;
    C.createWidget({ id: "bloat-memory", type: "button", label: "Memory", tooltiptext: "Memory of hBrowser. Click for the limits", defaultArea: C.AREA_NAVBAR, onCommand: e => this.own(windowOf(e.target), SETTINGS + "#limits") });
    C.createWidget({ id: "bloat-tools", type: "button", label: "Tools", tooltiptext: "Privacy, tools and settings of hBrowser", defaultArea: C.AREA_NAVBAR, onCommand: e => Tools.open(windowOf(e.target), e.target) });
  },
  /** The picture in the title bar and in Alt + Tab */
  icon(win, name = "web.ico") {
    const { ctypes: c } = ChromeUtils.importESModule("resource://gre/modules/ctypes.sys.mjs");
    const h = win.docShell.treeOwner.QueryInterface(Ci.nsIInterfaceRequestor).getInterface(Ci.nsIBaseWindow).nativeHandle;
    const f = Services.dirsvc.get("GreD", Ci.nsIFile).clone();
    f.append("bloat"); f.append(name);
    const u = c.open("user32.dll"), P = c.voidptr_t;
    try {
      const load = u.declare("LoadImageW", c.winapi_abi, P, P, c.char16_t.ptr, c.uint32_t, c.int, c.int, c.uint32_t), send = u.declare("SendMessageW", c.winapi_abi, c.intptr_t, P, c.uint32_t, c.uintptr_t, P);
      for (const [which, size] of [[0, 16], [1, 32]]) { const k = name + size; if (!icons.has(k)) icons.set(k, load(null, f.path, 1, size, size, 0x10)); const i = icons.get(k); if (!i.isNull()) send(P(c.UInt64(h)), 0x80, which, i); }
    } finally { u.close(); }
  },
};
