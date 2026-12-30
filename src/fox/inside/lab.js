import { el, fill, button, win, use } from "chrome://bloat/content/kit.js";
const { realZone } = use("identity");
const page = document.getElementById("page");
const truth = () => { const g = document.createElement("canvas").getContext("webgl"), x = g?.getExtension("WEBGL_debug_renderer_info"); return { "Browser": Cc["@mozilla.org/network/protocol;1?name=http"].getService(Ci.nsIHttpProtocolHandler).userAgent, "Languages": Services.locale.acceptLanguages, "Time zone": realZone(), "Processor cores": String(navigator.hardwareConcurrency), "Screen": `${screen.width} × ${screen.height}, ${screen.colorDepth} bit`, "Window": `${win().innerWidth} × ${win().innerHeight}`, "Graphics card": g ? String(g.getParameter(x ? x.UNMASKED_RENDERER_WEBGL : g.RENDERER)) : "none" }; };
const WHAT = { "Picture test": "A drawing that comes out a little different on every PC. With protection each site gets another one", "Graphics card": "Only the kind of it is told, not the model" };
const show = async () => {
  const id = +location.hash.slice(1), b = [...Services.wm.getEnumerator("navigator:browser")].flatMap(w => [...w.gBrowser.browsers]).find(b => b.browserId === id);
  let f = null;
  try { f = await b.browsingContext.currentWindowGlobal.getActor("BloatPage").sendQuery("facts"); } catch {}
  if (!f) return fill(page, el("h1", { textContent: "Fingerprint Lab" }), el("p", { textContent: "Open a site first, then come here from its tab." }));
  const t = truth(), same = Object.keys(t).filter(k => t[k] === f[k]).length;
  fill(page, el("h1", { textContent: "Fingerprint Lab" }), el("p", { textContent: `What ${b.currentURI.host || "this page"} can read about this PC right now, beside what is true. Not every line has to differ: what looks like many others is hidden best.` }),
    el("table", {}, el("tr", {}, ...["", "The site reads", "True is"].map(h => el("th", { textContent: h }))), ...Object.entries(f).map(([k, v]) => el("tr", {}, el("td", { textContent: k, title: WHAT[k] ?? "" }), el("td", { textContent: v, className: t[k] && t[k] !== v ? "good" : "" }), el("td", { textContent: t[k] ?? "", className: "quiet" })))),
    el("p", { style: "margin-top:14px", textContent: `${Object.keys(t).length - same} of ${Object.keys(t).length} are not the truth.` }),
    el("div", { className: "row" }, button("Look again", show), button("Change the protection", () => win().switchToTabHavingURI("chrome://bloat/content/settings.html#identity", true, { ignoreFragment: "whenComparingAndReplace" }))));
};
addEventListener("hashchange", show);
show();
