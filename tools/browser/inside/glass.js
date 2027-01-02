import { el, fill, button, win, use, ago } from "chrome://bloat/content/kit.js";
const { Guard } = use("guard"), { ASKS } = use("asks");
const page = document.getElementById("page");
/** What a connection of the browser itself is for */
const why = h => Object.values(ASKS).find(a => a.hosts.test(h))?.title ?? (/addons\.(cdn\.)?mozilla/.test(h) ? "Extensions you have added" : /ocsp|\.crl|digicert|lencr|pki\./.test(h) ? "Certificates" : "Icons and pictures for a page of the browser, or something you have asked for");
const show = () => {
  const l = new Map();
  for (const r of Guard.own) { const h = l.get(r.host) ?? { many: 0, last: 0, stop: null }; h.many++; h.last = Math.max(h.last, r.at); h.stop ??= r.stop; l.set(r.host, h); }
  fill(page, el("h1", { textContent: "Glass box" }), el("p", { textContent: "Every connection hBrowser has made by itself since it was started, and what for. None of them says what you do. The engine has no address any more to which it could send reports." }),
    l.size ? el("table", {}, el("tr", {}, ...["Address", "What for", "Requests", "Last"].map(h => el("th", { textContent: h }))), ...[...l].sort((a, b) => b[1].last - a[1].last).map(([h, x]) => el("tr", {}, el("td", { textContent: h }), el("td", { className: "quiet", textContent: why(h) + (x.stop ? ". Stopped: " + x.stop.toLowerCase() : "") }), el("td", { textContent: x.many }), el("td", { textContent: ago(x.last) })))) : el("p", { textContent: "None so far." }),
    el("div", { className: "row" }, button("Refresh", show), button("Choose what it may ask for", () => win().switchToTabHavingURI("chrome://bloat/content/settings.html#asks", true, { ignoreFragment: "whenComparingAndReplace" }))));
};
show();
