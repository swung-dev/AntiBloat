// Some pages put a command into the clipboard and ask you to paste it into Windows. It is taken out again before you can.
import { get } from "resource://bloat/store.sys.mjs";
import { System } from "resource://bloat/system.sys.mjs";
import { command } from "resource://bloat/alarms.sys.mjs";
import { Say } from "resource://bloat/say.sys.mjs";
const C = Ci.nsIClipboard, put = s => Cc["@mozilla.org/widget/clipboardhelper;1"].getService(Ci.nsIClipboardHelper).copyString(s);
export const Clips = {
  last: 0,
  begin() { this.last = System.clip(); },
  text() { const t = Cc["@mozilla.org/widget/transferable;1"].createInstance(Ci.nsITransferable); t.init(null); t.addDataFlavor("text/plain"); Services.clipboard.getData(t, C.kGlobalClipboard, globalThis.windowContext ?? null); const o = {}; try { t.getTransferData("text/plain", o); return o.value.QueryInterface(Ci.nsISupportsString).data; } catch { return ""; } },
  look(browser, from) {
    const n = System.clip();
    if (n === this.last) return;
    this.last = n;
    if (!get("safe.clipboard")) return;
    const t = this.text();
    if (!command(t)) return;
    put("");
    this.last = System.clip();
    const site = from.documentPrincipal?.baseDomain || "This page";
    Say.now(browser, `${site} has put a command for Windows into your clipboard. It was taken out.`, () => { put(t); this.last = System.clip(); }, "I want it");
  },
};
