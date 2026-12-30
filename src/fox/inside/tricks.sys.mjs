// Trick spotter: looks at a page for the usual ways to hurry somebody or to sell more than was asked for. Runs beside the page.
const seen = e => { const r = e.getBoundingClientRect(); return r.width > 1 && r.height > 1 && e.checkVisibility?.({ checkOpacity: true, checkVisibilityCSS: true }) !== false; };
const text = e => (e.innerText ?? "").replace(/\s+/g, " ").trim();
const SMALL = [
  [/\b(only|just|nur( noch)?|last|letzte)\s+\d{1,2}\s+(left|remaining|rooms?|items?|in stock|seats?|übrig|verfügbar|auf lager|stück|zimmer|plätze)\b|\b\d{1,2}\s+(left in stock|übrig)\b/i, "Says that only a few are left. Nobody can check that"],
  [/\b\d[\d.,]*\s*(other\s+)?(people|persons|users|customers|guests|personen|andere|kunden|nutzer|gäste)\s+(are|have|is|sehen|haben|schauen|viewing|looking|bought|booked)/i, "Counts other people to hurry you"],
  [/\b(offer|deal|sale|price|angebot|aktion|preis)\b[^.]{0,40}\b(ends?|expires?|endet|läuft ab|nur (noch )?heute|only today)\b/i, "Says the offer ends soon"],
  [/\bno,?\s+(thanks|thank you),?\s+i\b.{6,}|\bnein,?\s+(danke,?\s+)?ich\s+(möchte|will|verzichte|mag|zahle)\b.{6,}/i, "The no is worded so that you feel bad about it"],
  [/\b(renews?|continues?|verlängert sich|geht)\s+(automatically|automatisch)|\bauto-?renew|\bthen\s+[$€£]\s?\d|\bdanach\s+\d+[.,]?\d*\s?€|cancel any\s?time before|jederzeit kündbar vor/i, "Goes on and costs money by itself after a while"],
  [/\b(service|handling|booking|processing|convenience|bearbeitungs|service|buchungs)[- ]?(fee|charge|gebühr)/i, "A fee beside the price"],
];
export const tricks = W => {
  const D = W.document, out = [], used = new Set();
  const add = (e, why) => { if (out.length < 20 && !used.has(e) && seen(e)) { used.add(e); out.push({ e, why, what: text(e).slice(0, 110) }); } };
  for (const i of D.querySelectorAll("input[type=checkbox]:checked")) {
    // Set by the page and not by the user
    if (!i.defaultChecked) continue;
    const l = i.labels?.[0] ?? i.closest("label") ?? i.parentElement;
    if (l && /newsletter|email|e-mail|offers?|angebot|partner|marketing|insurance|versicherung|protect|schutz|donat|spende|subscri|abo|updates|premium|extra/i.test(text(l))) add(l, "Was ticked before you came");
  }
  const w = D.createTreeWalker(D.body ?? D.documentElement, W.NodeFilter.SHOW_TEXT);
  for (let n, k = 0; (n = w.nextNode()) && k < 20_000; k++) {
    const p = n.parentElement;
    if (!p || n.data.trim().length < 6 || /^(script|style|noscript|textarea|p|li|blockquote|code|pre)$/i.test(p.localName) && text(p).length > 240) continue;
    const t = n.data.length < 40 ? text(p.closest("button, a, label, div, span, p, li") ?? p).slice(0, 220) : n.data;
    for (const [re, why] of SMALL) if (re.test(t)) add(p, why);
  }
  return { out, clocks: [...D.querySelectorAll("*")].filter(e => !e.children.length && /^\s*(\d{1,2}\s*[:hm]\s*)?\d{1,2}\s*[:m]\s*\d{2}\s*s?\s*$/.test(e.textContent) && seen(e)).slice(0, 5) };
};
/** A clock that runs down. Looked at twice, because a time of day looks the same. */
export const watched = async (W, clocks, later) => { const s = e => e.textContent.match(/\d+/g)?.reduce((a, x) => a * 60 + +x, 0) ?? 0, was = clocks.map(s); await new Promise(r => later(r, 2100)); return clocks.filter((e, i) => { const d = was[i] - s(e); return d >= 1 && d <= 4; }).map(e => ({ e, why: "A clock that runs down. Many start again when you load the page", what: text(e) })); };
