// Undo everything: closed tabs and windows, deleted bookmarks, and what our own tools did
import { Tabs } from "resource://bloat/tabs.sys.mjs";
const lazy = {};
ChromeUtils.defineESModuleGetters(lazy, { PlacesUtils: "resource://gre/modules/PlacesUtils.sys.mjs" });
const mine = [];
export const Undo = {
  begin() {
    lazy.PlacesUtils.observers.addListener(["bookmark-removed"], l => { for (const e of l) if (e.url && !e.isTagging && !e.isDescendantRemoval) this.add({ kind: "bookmark", title: e.title || e.url, about: "Bookmark", back: () => lazy.PlacesUtils.bookmarks.insert({ parentGuid: e.parentGuid, index: e.index, url: e.url, title: e.title }).catch(() => lazy.PlacesUtils.bookmarks.insert({ parentGuid: lazy.PlacesUtils.bookmarks.unfiledGuid, url: e.url, title: e.title })) }); });
  },
  add(x) { mine.unshift({ at: Date.now(), ...x }); mine.splice(60); },
  list(w) { return [...mine, ...Tabs.closed(w)].sort((a, b) => b.at - a.at); },
  async last(w) { const x = this.list(w)[0]; if (x) await this.back(x); return x ?? null; },
  async back(x) { const n = mine.indexOf(x); if (n >= 0) mine.splice(n, 1); await x.back(); },
};
