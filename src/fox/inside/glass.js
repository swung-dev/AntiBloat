import { el, fill, button, use, ago } from "chrome://bloat/content/kit.js";
const { Guard } = use("guard");
const page = document.getElementById("page");
/** What a connection of the browser itself is for */
const WHY = [[/safebrowsing\.googleapis|shavar\.services/, "Lists of harmful sites, compared on this PC"], [/firefox\.settings\.services|remote-settings|firefox-settings-attachments/, "Lists of revoked certificates and harmful extensions"], [/addons\.mozilla|addons\.cdn|services\.addons/, "Extensions and their updates"], [/quad9|cloudflare-dns|dns\.mullvad/, "Encrypted names of sites"], [/product-details|download-installer|aus5/, "Updates of the engine"], [/content-signature|autograph/, "Checks that those lists are genuine"], [/ocsp|\.crl|digicert|lencr|pki\./, "Certificates"], [/tracking-protection/, "Lists of trackers"]];
const show = () => {
  const l = new Map();
  for (const r of Guard.own) { const h = l.get(r.host) ?? { many: 0, last: 0, stop: null }; h.many++; h.last = Math.max(h.last, r.at); h.stop ??= r.stop; l.set(r.host, h); }
  fill(page, el("h1", { textContent: "Glass box" }), el("p", { textContent: "Every connection BloatBrowser has made by itself since it was started, and what for. Nothing of it says what you do. There is no address for reports: that part is not in the engine any more." }),
    l.size ? el("table", {}, el("tr", {}, ...["Address", "What for", "Requests", "Last"].map(h => el("th", { textContent: h }))), ...[...l].sort((a, b) => b[1].last - a[1].last).map(([h, x]) => el("tr", {}, el("td", { textContent: h }), el("td", { className: "quiet", textContent: WHY.find(w => w[0].test(h))?.[1] ?? "Icons and pictures for a page of the browser" }), el("td", { textContent: x.many }), el("td", { textContent: ago(x.last) })))) : el("p", { textContent: "None so far." }),
    el("div", { className: "row" }, button("Look again", show)));
};
show();
