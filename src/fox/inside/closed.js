import { el, fill, button, win, use } from "chrome://bloat/content/kit.js";
const { Focus } = use("focus"), { siteOf } = use("net");
let url = "";
try { url = decodeURIComponent(location.hash.slice(1)); } catch {}
const s = /^https?:/i.test(url) ? siteOf(url) : "", page = document.getElementById("page");
const show = () => {
  const why = Focus.closed(s), f = Focus.now();
  const on = () => win().gBrowser.selectedBrowser.fixupAndLoadURIString(url, { triggeringPrincipal: Services.scriptSecurityManager.createNullPrincipal({}) });
  if (!why) return fill(page, el("h1", { textContent: s || "Open again" }), el("p", { textContent: "It is open again." }), s ? el("div", { className: "row" }, button("Go there", on, "main")) : null);
  const left = Math.max(1, Math.round((f.until - Date.now()) / 60_000));
  fill(page, el("h1", { textContent: `${s} is closed` }), el("p", { textContent: why === "focus" ? `You wanted to focus. ${left} ${left === 1 ? "minute" : "minutes"} left.` : `You had your ${f.limits[s]} minutes for today. Tomorrow it is open again.` }),
    el("div", { className: "row" }, button("Go back", () => { const g = win().gBrowser; if (g.canGoBack) g.goBack(); else g.removeCurrentTab(); }, "main"), button("Change it", () => win().switchToTabHavingURI("chrome://bloat/content/settings.html#focus", true, { ignoreFragment: "whenComparingAndReplace" }))));
};
show();
setInterval(show, 20_000);
