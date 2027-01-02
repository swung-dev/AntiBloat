import { el, fill, card, button, use, sure } from "chrome://bloat/content/kit.js";
const { Rules, REMIX } = use("rules");
const page = document.getElementById("page");
const show = () => {
  const s = decodeURIComponent(location.hash.slice(1)), r = Rules.of(s) ?? { hide: [], mix: {}, css: "", js: "", off: false }, others = Object.keys(Rules.all()).filter(x => x !== s).sort();
  const area = (name, about, k, hint) => { const t = el("textarea", { value: r[k], placeholder: hint, spellcheck: false, ariaLabel: name, style: "min-height:110px;font-family:Consolas,monospace;font-size:12.5px;width:100%" }); return el("div", {}, el("h2", { textContent: name }), el("p", { textContent: about, style: "margin-bottom:8px" }), t, el("div", { className: "row" }, button("Save", () => { Rules.change(s, x => { x[k] = t.value.slice(0, 200_000); }); show(); }, "main"))); };
  fill(page, el("h1", { textContent: s || "My page, my rules" }), el("p", { textContent: s ? "What you want different on this site. It stays until you change it here." : "Choose a site, or open one and choose 'My page, my rules' in Tools." }),
    ...(s ? [el("h2", { textContent: "Remix" }), ...Object.entries(REMIX).map(([k, [name, values, , say]]) => { const c = el("select", { ariaLabel: name }, ...values.map(v => el("option", { value: v, textContent: say(v) }))), usual = k === "size" ? 100 : 0; c.value = r.mix[k] ?? usual; c.onchange = () => Rules.change(s, x => { const v = +c.value; if (v === usual) delete x.mix[k]; else x.mix[k] = v; }); return card(name, null, c); }),
      el("h2", { textContent: "Hidden parts" }), r.hide.length ? null : el("p", { textContent: "Press the right button on something in a page and choose 'Hide this for good'." }), ...r.hide.map(h => card(h, null, button("Show again", () => { Rules.change(s, x => { x.hide = x.hide.filter(y => y !== h); }); show(); }))),
      area("Styles", "CSS of your own for this site.", "css", "h1 { color: tomato; }"), area("Script", "JavaScript of your own, after the page is loaded. It can do everything there that you can. Only put in what you understand.", "js", "document.title = 'Mine';"),
      r.off ? card("Protections are off for this site", "Leak Guard, straight links, photo cleaner and the home network shield", button("Switch on again", () => { Rules.change(s, x => { x.off = false; }); show(); })) : null] : []),
    others.length ? el("h2", { textContent: "Other sites with rules" }) : null, ...others.map(x => card(x, null, button("Change", () => { location.hash = encodeURIComponent(x); }), button("Delete", async () => { if (await sure(`Delete all rules for ${x}?`, "Hidden parts, styles and scripts for this site are gone.", "Delete")) { Rules.change(x, y => Object.assign(y, { hide: [], mix: {}, css: "", js: "", off: false })); show(); } }))));
};
addEventListener("hashchange", show);
show();
