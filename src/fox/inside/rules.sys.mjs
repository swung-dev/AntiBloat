// My page, my rules: what the user wants different on a site. Hidden parts, a changed look, own styles and scripts, and protections that are off there.
import { Keep } from "resource://bloat/keep.sys.mjs";
import { site, siteOf } from "resource://bloat/net.sys.mjs";
const ANY = "bloat.rules.any";
/** Changes of the look, with what they do. Values come from here, never from a page. */
export const REMIX = {
  size: ["Size of letters", [90, 100, 110, 125, 150, 175], v => v === 100 ? "" : `:root { font-size: ${v}% !important; } body { zoom: ${v / 100}; }`, v => v + " %"],
  wide: ["Width of the text", [0, 60, 75, 95], v => v ? `body > :is(main, article, #content, .content, #main), main, article { max-width: ${v}ch !important; margin-inline: auto !important; }` : "", v => v ? v + " letters" : "As it is"],
  font: ["Letters", [0, 1, 2], v => ["", `body, body :not(i, [class*=icon], pre, code, kbd) { font-family: "Segoe UI", sans-serif !important; }`, `p, li, blockquote, article { font-family: Georgia, serif !important; }`][v], v => ["Of the page", "Plain", "Like a book"][v]],
  dark: ["Dark", [0, 1], v => v ? `:root { filter: invert(.92) hue-rotate(180deg); background: #111 !important; } img, video, picture, canvas, iframe, svg image, [style*="background-image"] { filter: invert(1) hue-rotate(180deg); }` : "", v => v ? "On" : "Off"],
  still: ["Movement", [0, 1], v => v ? "*, *::before, *::after { animation: none !important; transition: none !important; scroll-behavior: auto !important; }" : "", v => v ? "Still" : "As it is"],
  bare: ["Pictures and films", [0, 1], v => v ? "img, video, picture, iframe { visibility: hidden !important; }" : "", v => v ? "Hidden" : "Shown"],
};
const EMPTY = () => ({ hide: [], mix: {}, css: "", js: "", off: false });
export const Rules = {
  all: () => Keep.of("rules", {}),
  of(s) { return this.all()[s] ?? null; },
  /** `f` changes the rules of a site. Nothing left means nothing kept. */
  change(s, f) {
    const l = this.all(), r = l[s] ?? EMPTY();
    f(r);
    if (r.hide.length || Object.values(r.mix).some(Boolean) || r.css.trim() || r.js.trim() || r.off) l[s] = r; else delete l[s];
    Services.prefs.setBoolPref(ANY, Object.keys(l).length > 0);
    Keep.save("rules");
    this.wear(s);
  },
  css(s) {
    const r = this.of(s);
    if (!r) return "";
    // A selector that is wrong would take the ones beside it along, so each stands alone
    return r.hide.map(h => `${h} { display: none !important; }`).join("\n") + "\n" + Object.entries(r.mix).map(([k, v]) => REMIX[k]?.[1].includes(v) ? REMIX[k][2](v) : "").join("\n") + "\n" + r.css;
  },
  js(s) { return this.of(s)?.js ?? ""; },
  /** The user has switched our protections off for this site, because it did not work */
  off(s) { return !!this.of(s)?.off; },
  /** Tabs that are open change at once */
  wear(s) { for (const w of Services.wm.getEnumerator("navigator:browser")) for (const b of w.gBrowser.browsers) if (site(b.currentURI) === s) for (const c of b.browsingContext?.getAllBrowsingContextsInSubtree() ?? []) try { c.currentWindowGlobal.getActor("BloatPage").sendAsyncMessage("rules", { css: this.css(siteOf(c.currentWindowGlobal.documentURI.spec)) }); } catch {} },
};
