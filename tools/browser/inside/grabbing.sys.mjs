// Takes a page apart for "Grab it" and "Watch this page". Runs beside the page and only gives plain data.
const lazy = {};
ChromeUtils.defineESModuleGetters(lazy, { ReaderMode: "moz-src:///toolkit/components/reader/ReaderMode.sys.mjs" });
const line = s => s.replace(/\s+/g, " ").trim();
export const tables = D => [...D.querySelectorAll("table, [role=table], [role=grid]")].map(t => { const rows = [...t.querySelectorAll("tr, [role=row]")].filter(r => r.closest("table, [role=table], [role=grid]") === t).slice(0, 20_000).map(r => [...r.querySelectorAll("th, td, [role=cell], [role=gridcell], [role=columnheader], [role=rowheader]")].filter(c => c.closest("tr, [role=row]") === r).slice(0, 200).map(c => line(c.innerText ?? c.textContent).slice(0, 5000))); return { name: line(t.caption?.textContent ?? "").slice(0, 60), rows: rows.filter(r => r.some(Boolean)) }; }).filter(t => t.rows.length > 1 && t.rows.some(r => r.length > 1)).slice(0, 40);
const KEEP = new Set("p h1 h2 h3 h4 h5 h6 ul ol li blockquote pre code em strong b i a br hr table thead tbody tr th td figure figcaption sub sup dl dt dd".split(" "));
/** The article as a tree of [name, attributes, children]. Only what stands in KEEP, so no script and no style can come along. */
const tree = (n, base) => { const out = []; for (const c of n.childNodes) { if (c.nodeType === 3) { if (c.data.trim() || out.length) out.push(c.data.replace(/\s+/g, " ")); continue; } if (c.nodeType !== 1) continue; const k = c.localName, kids = tree(c, base); if (!KEEP.has(k)) { out.push(...kids); if (/^(div|section|article)$/.test(k)) out.push(" "); continue; } let a = null; if (k === "a") try { const u = new URL(c.getAttribute("href") ?? "", base).href; if (/^https?:/.test(u)) a = u; } catch {} out.push([k, a, k === "pre" ? [c.textContent] : kids]); } return out; };
export const article = async D => {
  const a = await lazy.ReaderMode.parseDocument(D).catch(() => null), P = new (D.defaultView.DOMParser)(), url = D.documentURI;
  const body = a?.content ? P.parseFromString(a.content, "text/html").body : D.body;
  return { title: line(a?.title || D.title).slice(0, 200), by: line(a?.byline ?? "").slice(0, 120), lang: /^[a-z-]{2,12}$/i.test(a?.lang ?? "") ? a.lang : "en", url, tree: tree(body, url) };
};
/** What stands on the page, or in one part of it, without the things that change on every visit */
export const words = (D, part = "") => { const of = e => line(e?.innerText ?? e?.textContent ?? "").slice(0, 60_000), t = of(part && D.querySelector(part) || D.querySelector("main, article")); return t.length < 200 && !part ? of(D.body) : t; };
/** An address of an element that still fits after the page is loaded again */
export const selector = e => {
  const D = e.ownerDocument, one = s => { try { return D.querySelectorAll(s).length === 1; } catch { return false; } }, C = D.defaultView.CSS, fine = c => !/\d{3,}|^(active|open|hover|focus|show|is-|has-)|[A-Za-z0-9]{12,}/.test(c);
  const parts = [];
  for (let n = e; n && n !== D.documentElement && parts.length < 8; n = n.parentElement) {
    if (n.id && fine(n.id)) { parts.unshift("#" + C.escape(n.id)); if (one(parts.join(" > "))) return parts.join(" > "); }
    else {
      let s = n.localName + [...n.classList].filter(fine).slice(0, 3).map(c => "." + C.escape(c)).join("");
      const like = [...n.parentElement?.children ?? []].filter(x => x.matches(s));
      if (like.length > 1) s += `:nth-of-type(${[...n.parentElement.children].filter(x => x.localName === n.localName).indexOf(n) + 1})`;
      parts.unshift(s);
      if (one(parts.join(" > "))) return parts.join(" > ");
    }
  }
  return parts.join(" > ");
};
