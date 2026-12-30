import { el, fill, card, button, win, use } from "chrome://bloat/content/kit.js";
const { Guard } = use("guard"), { Tools } = use("tools");
const page = document.getElementById("page");
const W = Ci.nsIWebProgressListener;
/** What the engine itself has noticed about the page */
const TRIED = [[W.STATE_BLOCKED_TRACKING_CONTENT, "Trackers that were kept out"], [W.STATE_BLOCKED_FINGERPRINTING_CONTENT, "Kept from recognising this PC"], [W.STATE_BLOCKED_SUSPICIOUS_FINGERPRINTING, "Looked at this PC in a suspicious way"], [W.STATE_BLOCKED_CRYPTOMINING_CONTENT, "Kept from mining on your PC"], [W.STATE_BLOCKED_SOCIALTRACKING_CONTENT, "Social networks that wanted to follow you"], [W.STATE_COOKIES_BLOCKED_TRACKER, "Cookies of trackers that were refused"], [W.STATE_COOKIES_PARTITIONED_TRACKER, "Cookies locked up in this site"], [W.STATE_ALLOWED_CANVAS_FINGERPRINTING, "Read a hidden picture to recognise you"], [W.STATE_ALLOWED_FONT_FINGERPRINTING, "Counted your fonts"], [W.STATE_PURGED_BOUNCETRACKER, "Data of a redirect tracker was erased"]].filter(t => t[0]);
const show = () => {
  const id = +location.hash.slice(1), b = [...Services.wm.getEnumerator("navigator:browser")].flatMap(w => [...w.gBrowser.browsers]).find(b => b.browserId === id), t = b && Guard.told.get(b);
  if (!t) return fill(page, el("h1", { textContent: "Privacy receipt" }), el("p", { textContent: "There is nothing to tell about this page any more. Load it again, then open the receipt from there." }));
  const l = [...t.hosts].sort((a, b) => b[1].many - a[1].many), sites = new Set(l.filter(h => h[1].foreign).map(h => h[1].site)), stopped = l.reduce((a, h) => a + Object.values(h[1].stopped).reduce((x, y) => x + y, 0), 0);
  let log = {};
  try { log = JSON.parse(b.getContentBlockingLog() || "{}"); } catch {}
  const states = Object.values(log).flat(), tried = TRIED.map(([s, name]) => [name, states.filter(e => e[0] === s).length]).filter(x => x[1]);
  const num = (n, s) => el("div", {}, el("b", { textContent: n }), el("span", { textContent: s }));
  fill(page, 
    el("h1", { textContent: t.site }), el("p", { textContent: "What this page has done since it was opened. uBlock Origin stops most of it before it gets this far, and counts for itself." }),
    el("div", { className: "sum" }, num(l.reduce((a, h) => a + h[1].many, 0), "requests"), num(sites.size, "other companies"), num(l.filter(h => h[1].cookies && h[1].foreign).length, "of them got a cookie"), num(stopped, "stopped here")),
    ...tried.map(([n, c]) => card(n, null, el("span", { textContent: c }))),
    el("h2", { textContent: "Contacted" }),
    el("table", {}, el("tr", {}, ...["Address", "Requests", "Cookie", "Stopped by"].map(h => el("th", { textContent: h }))), ...l.map(([h, x]) => el("tr", {}, el("td", { textContent: h, className: x.foreign ? "" : "quiet" }), el("td", { textContent: x.many }), el("td", { textContent: x.cookies ? "yes" : "", className: x.foreign ? "bad" : "" }), el("td", { textContent: Object.keys(x.stopped).join(", ") })))),
    el("div", { className: "row" }, button("Look again", show), button("Burn this site", () => { const w = win(); w.gBrowser.selectedTab = w.gBrowser.getTabForBrowser(b) ?? w.gBrowser.selectedTab; Tools.run(w, "burn"); }, "bad")));
};
addEventListener("hashchange", show);
show();
