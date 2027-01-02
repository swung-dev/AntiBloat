import { el, fill, card, button, win, use } from "chrome://bloat/content/kit.js";
const { ASKS, Asks } = use("asks"), { get, set } = use("store");
const page = document.getElementById("page");
const sw = (title, on, f) => { const c = el("input", { type: "checkbox", className: "switch", checked: on, ariaLabel: title }); c.onchange = () => f(c.checked); return c; };
const go = () => { set("asks.done", true); const w = win(), me = w.gBrowser.selectedTab; if (w.gBrowser.tabs.length > 1) w.gBrowser.removeTab(me); else w.openTrustedLinkIn(w.BROWSER_NEW_TAB_URL, "current"); };
fill(page, el("h1", { textContent: "Before you start" }),
  el("p", { textContent: "hBrowser asks the internet for nothing on its own until you say so here. The first four keep you safer. Whatever you choose, you find it again under Settings, Connections." }),
  ...Object.entries(ASKS).map(([n, a]) => card(a.title, a.about, sw(a.title, get("asks." + n), v => set("asks." + n, v)))),
  card("Newer versions of the engine", "Security holes in it are found every month. Once a day Hyper-Suite asks product-details.mozilla.org for the newest number and downloads what is new from download.mozilla.org. Nothing about you is sent", sw("Newer versions of the engine", Asks.newer(), v => Asks.setNewer(v))),
  el("div", { className: "row" }, button("Switch on the first four and begin", () => { for (const [n, a] of Object.entries(ASKS)) if (a.good) set("asks." + n, true); go(); }, "main"), button("Begin with my choice", go)));
