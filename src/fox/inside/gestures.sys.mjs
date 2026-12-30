// Mouse gestures: hold the right button and draw. Left goes back, right goes on, down and right closes, down opens, up and down loads again.
import { get } from "resource://bloat/store.sys.mjs";
import { Say } from "resource://bloat/say.sys.mjs";
export const GESTURES = {
  L: ["Back", w => w.gBrowser.canGoBack && w.gBrowser.goBack()], R: ["Forward", w => w.gBrowser.canGoForward && w.gBrowser.goForward()],
  D: ["New tab", w => w.gBrowser.selectedTab = w.gBrowser.addTrustedTab(w.BROWSER_NEW_TAB_URL)], DR: ["Close the tab", w => w.gBrowser.removeCurrentTab({ animate: true })],
  UD: ["Load again", w => w.gBrowser.reload()], DL: ["Open the closed tab again", w => w.SessionWindowUI?.undoCloseTab(w) ?? w.undoCloseTab?.()],
  UL: ["Tab to the left", w => w.gBrowser.tabContainer.advanceSelectedTab(-1, true)], UR: ["Tab to the right", w => w.gBrowser.tabContainer.advanceSelectedTab(1, true)],
};
/** The way as letters. `step`: how far one has to move, so that a shaking hand draws nothing. */
export const way = (l, step = 34) => { let [x, y] = l[0], s = ""; for (const [a, b] of l) { const dx = a - x, dy = b - y; if (Math.hypot(dx, dy) < step) continue; const d = Math.abs(dx) > Math.abs(dy) ? dx < 0 ? "L" : "R" : dy < 0 ? "U" : "D"; if (s.at(-1) !== d) s += d; [x, y] = [a, b]; } return s; };
export const Gestures = {
  dress(w) {
    let l = null, drew = false;
    const on = (n, f) => w.addEventListener(n, f, true), inside = e => e.composedTarget?.localName === "browser";
    on("mousedown", e => { drew = false; l = get("gestures") && e.button === 2 && inside(e) ? [[e.screenX, e.screenY]] : null; });
    on("mousemove", e => { if (l) { if (!(e.buttons & 2)) l = null; else if (l.length < 2000) l.push([e.screenX, e.screenY]); } });
    on("mouseup", e => { if (!l || e.button !== 2) return; const s = way(l); l = null; if (!s) return; drew = true; const g = GESTURES[s]; e.preventDefault(); e.stopImmediatePropagation(); if (g) { g[1](w); Say.now(w, g[0]); } });
    // Windows opens the menu when the button is let go, so a drawn way can still stop it
    on("contextmenu", e => { if (drew) { drew = false; e.preventDefault(); e.stopImmediatePropagation(); } });
  },
};
