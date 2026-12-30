// Small helpers for all pages of ours
export const el = (t, o = {}, ...k) => { const { style, data, ...r } = o, e = Object.assign(document.createElement(t), r); if (style) e.style.cssText = style; for (const [n, v] of Object.entries(data ?? {})) e.dataset[n] = v; e.append(...k.filter(x => x != null)); return e; };
export const card = (title, about, ...right) => el("div", { className: "card" }, el("div", {}, el("b", { textContent: title }), about ? el("p", { textContent: about }) : null), ...right);
export const button = (name, run, kind = "") => el("button", { textContent: name, className: kind, onclick: run });
export const win = () => window.browsingContext.topChromeWindow;
export const use = n => ChromeUtils.importESModule(`resource://bloat/${n}.sys.mjs`);
export const ago = t => { const s = Math.round((Date.now() - t) / 1000); return s < 60 ? "just now" : s < 3600 ? `${Math.round(s / 60)} min ago` : s < 86400 ? `${Math.round(s / 3600)} h ago` : new Date(t).toLocaleDateString(); };
/** Puts these into a place, leaving out what is not there */
export const fill = (at, ...k) => at.replaceChildren(...k.filter(x => x != null));
