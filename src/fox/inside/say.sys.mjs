// A short word to the user at the lower edge of a window
import { windowOf } from "resource://bloat/store.sys.mjs";
export const Say = {
  now(near, words, act = null, name = "") {
    const w = near?.gBrowser ? near : windowOf(near);
    if (!w || w.closed) return;
    const D = w.document;
    D.getElementById("bloat-say")?.remove();
    const b = D.createElementNS("http://www.w3.org/1999/xhtml", "div");
    b.id = "bloat-say";
    b.setAttribute("role", "status");
    b.append(words);
    const gone = () => b.remove();
    if (act) { const k = D.createElementNS("http://www.w3.org/1999/xhtml", "button"); k.textContent = name; k.addEventListener("click", () => { gone(); act(); }); b.append(k); }
    (D.getElementById("browser") ?? D.documentElement).append(b);
    w.setTimeout(gone, act ? 12_000 : 5000);
  },
};
