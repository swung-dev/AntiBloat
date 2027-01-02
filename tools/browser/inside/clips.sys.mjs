// Some pages put a command into the clipboard and ask you to paste it into Windows. It is taken out again before you can.
import { get } from "resource://bloat/store.sys.mjs";
import { System } from "resource://bloat/system.sys.mjs";
import { command } from "resource://bloat/alarms.sys.mjs";
import { Say } from "resource://bloat/say.sys.mjs";
import { setTimeout } from "resource://gre/modules/Timer.sys.mjs";
const C = Ci.nsIClipboard, put = s => Cc["@mozilla.org/widget/clipboardhelper;1"].getService(Ci.nsIClipboardHelper).copyString(s);
/** A page may write for five seconds after a press */
const LOOKS = [350, 1500, 5300];
export const Clips = {
  /** The last press in a page: where, and what the clipboard was then */ press: null,
  pressed(browser, site) {
    if (!get("safe.clipboard")) return;
    this.look();
    const me = this.press = { browser, site, at: System.clip() };
    for (const ms of LOOKS) setTimeout(() => { if (this.press === me) this.look(); }, ms);
  },
  /** By hand: what comes now is what the user wants */
  copies() { this.look(); this.press = null; },
  text() { const t = Cc["@mozilla.org/widget/transferable;1"].createInstance(Ci.nsITransferable); t.init(null); t.addDataFlavor("text/plain"); Services.clipboard.getData(t, C.kGlobalClipboard, globalThis.windowContext ?? null); const o = {}; try { t.getTransferData("text/plain", o); return o.value.QueryInterface(Ci.nsISupportsString).data; } catch { return ""; } },
  look() {
    const p = this.press, n = p ? System.clip() : 0;
    if (!p || n === p.at) return;
    p.at = n;
    // Another program may have written meanwhile, and that is none of our business
    if (!System.clipOurs()) return;
    const t = this.text();
    if (!command(t)) return;
    put("");
    p.at = System.clip();
    Say.now(p.browser, `${p.site || "This page"} has put a command for Windows into your clipboard. It was removed.`, () => { this.press = null; put(t); }, "I want it");
  },
};
