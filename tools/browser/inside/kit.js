// Small helpers for all pages of ours
export const el = (t, o = {}, ...k) => { const { style, data, ...r } = o, e = Object.assign(document.createElement(t), r); if (style) e.style.cssText = style; for (const [n, v] of Object.entries(data ?? {})) e.dataset[n] = v; e.append(...k.filter(x => x != null)); return e; };
export const card = (title, about, ...right) => el("div", { className: "card" }, el("div", {}, el("b", { textContent: title }), about ? el("p", { textContent: about }) : null), ...right);
export const button = (name, run, kind = "") => el("button", { textContent: name, className: kind, onclick: run });
export const win = () => window.browsingContext.topChromeWindow;
const hidden = w => w.document.documentElement.hasAttribute("privatebrowsingmode");
/** The windows this page may speak of: a private one is only known to private ones */
export const windows = () => [...Services.wm.getEnumerator("navigator:browser")].filter(w => hidden(w) === hidden(win()));
/** The site of a process, as the engine writes it: "webIsolated=https://a.example^privateBrowsingId=1" */
export const siteOfProcess = o => /privateBrowsingId/.test(o) && !hidden(win()) ? "A private page" : o.replace(/^\w+=/, "").replace(/^\w+:\/\//, "").replace(/\^.*/, "");
/** A question before something is lost, see `ask.sys.mjs` */
export const sure = (title, text, verb) => use("ask").sure(document, title, text, verb);
export const use = n => ChromeUtils.importESModule(`resource://bloat/${n}.sys.mjs`);
export const ago = t => { const s = Math.round((Date.now() - t) / 1000); return s < 60 ? "just now" : s < 3600 ? `${Math.round(s / 60)} min ago` : s < 86400 ? `${Math.round(s / 3600)} h ago` : new Date(t).toLocaleDateString(); };
/** Puts these into a place, leaving out what is not there */
export const fill = (at, ...k) => at.replaceChildren(...k.filter(x => x != null));
