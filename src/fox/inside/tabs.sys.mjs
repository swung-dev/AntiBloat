// What can be done with many tabs at once, and with one tab in another way
import { site, siteOf } from "resource://bloat/net.sys.mjs";
import { Limits } from "resource://bloat/limits.sys.mjs";
import { Spaces } from "resource://bloat/spaces.sys.mjs";
const lazy = {};
ChromeUtils.defineESModuleGetters(lazy, { SessionStore: "resource:///modules/sessionstore/SessionStore.sys.mjs" });
const of = t => site(t.linkedBrowser.currentURI), web = t => /^https?$/.test(t.linkedBrowser.currentURI.scheme);
const COLORS = ["blue", "green", "orange", "purple", "pink", "cyan", "red", "yellow"];
export const Tabs = {
  /** Those of one page that is open twice */
  twice(w) { const seen = new Set(), out = []; for (const t of [...w.gBrowser.tabs].sort((a, b) => b.selected - a.selected || b.pinned - a.pinned)) { const k = t.linkedBrowser.currentURI.spec + "|" + t.userContextId; if (!web(t)) continue; if (seen.has(k) && !t.pinned && !Limits.busy(t)) out.push(t); seen.add(k); } return out; },
  close(w, l) { const n = l.length; for (const t of l) w.gBrowser.removeTab(t, { animate: false }); return n; },
  /** Same pages once, tabs of one site together */
  tidy(w) {
    const gone = this.close(w, this.twice(w)), g = w.gBrowser, by = new Map();
    for (const t of g.tabs) if (web(t) && !t.pinned && !t.group && !t.splitview) by.set(of(t), [...by.get(of(t)) ?? [], t]);
    let groups = 0;
    for (const [s, l] of by) if (l.length > 1) g.addTabGroup(l, { label: s.split(".")[0], color: COLORS[groups++ % COLORS.length] });
    return { gone, groups };
  },
  about(w, name) { const n = name.toLowerCase().replace(/\s+/g, ""); return [...w.gBrowser.tabs].filter(t => web(t) && (of(t).replace(/\..*$/, "").includes(n) || of(t) === n || t.label.toLowerCase().includes(name.toLowerCase()))); },
  /** This tab and up to three others beside each other */
  split(w, l = null) {
    const g = w.gBrowser, me = g.selectedTab;
    if (me.splitview && !l) { g.unsplitTabs ? g.unsplitTabs(me.splitview) : me.splitview.unsplitTabs?.(); return 0; }
    const chosen = l ?? (g.selectedTabs.length > 1 ? g.selectedTabs : [me, g.addTrustedTab(w.BROWSER_NEW_TAB_URL)]), four = [...new Set(chosen)].filter(t => !t.pinned && !t.splitview).slice(0, 4);
    if (four.length < 2) return 0;
    g.addTabSplitView(four);
    return four.length;
  },
  /** The same page with other sign-ins */
  second(w) { const s = of(w.gBrowser.selectedTab), name = `${s} 2`, id = Spaces.list().find(x => x.name === name)?.id ?? Spaces.make(name.slice(0, 40), "purple"); Spaces.open(w, id, w.gBrowser.currentURI.spec); return name; },
  /** Everything that was closed, newest first: { kind, title, about, at, back } */
  closed(w) {
    const S = lazy.SessionStore, out = [];
    try { S.getClosedTabDataForWindow(w).forEach((t, i) => { const e = t.state?.entries?.at(-1); out.push({ kind: "tab", title: t.title, about: e ? siteOf(e.url) : "", at: t.closedAt, back: () => S.undoCloseTab(w, i, w) }); }); } catch {}
    try { S.getClosedWindowData().forEach((x, i) => out.push({ kind: "window", title: x.title || "Window", about: `${x.tabs.length} tabs`, at: x.closedAt, back: () => S.undoCloseWindow(i) })); } catch {}
    return out;
  },
  siteOf,
};
