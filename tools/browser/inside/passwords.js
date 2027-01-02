import { el, fill, card, button, win, use } from "chrome://bloat/content/kit.js";
const { Logins } = use("logins");
const page = document.getElementById("page");
let leaked = null, said = "";
const change = x => win().openTrustedLinkIn("https://" + x.site + "/.well-known/change-password", "tab");
const show = async () => {
  const l = await Logins.health(), out = new Map((leaked ?? []).map(x => [x.id, x.times])), bad = l.filter(x => x.weak || x.twice || out.has(x.id)).sort((a, b) => out.has(b.id) - out.has(a.id) || b.weak - a.weak), num = (n, s) => el("div", {}, el("b", { textContent: n }), el("span", { textContent: s }));
  const check = button("Check for leaks", async () => { check.disabled = true; check.textContent = "Checking…"; try { leaked = await Logins.leaked(); said = leaked.length ? "" : "None of them is in a known leak."; } catch (e) { said = "The check did not work: " + e.message; } show(); }, "main");
  fill(page, el("h1", { textContent: "Password health" }), el("p", { textContent: "Looks at the passwords saved here, on this PC. The check for leaks asks haveibeenpwned.com with the first five letters of a checksum of each password. It cannot tell which one is meant, and it only runs when you press it." }),
    el("div", { className: "sum" }, num(l.length, "saved"), num(l.filter(x => x.weak).length, "easy to guess"), num(l.filter(x => x.twice).length, "used more than once"), num(leaked ? leaked.length : "–", "known from leaks")),
    ...bad.map(x => card(x.site, [x.user, out.has(x.id) ? `in ${out.get(x.id).toLocaleString()} leaks` : "", x.weak ? "easy to guess" : "", x.twice ? "used on several sites" : ""].filter(Boolean).join(" · "), button("Change it", () => change(x)))),
    l.length && !bad.length ? el("p", { textContent: "Nothing to change." }) : null, said ? el("p", { textContent: said }) : null,
    el("div", { className: "row" }, l.length ? check : null, button("All passwords", () => win().openTrustedLinkIn("about:logins", "tab"))));
};
show();
