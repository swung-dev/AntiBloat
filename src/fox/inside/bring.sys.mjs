// What the first BloatBrowser kept, written down by AntiBloat in `old.json`: bookmarks, history and open tabs. Taken over once.
import { PlacesUtils } from "resource://gre/modules/PlacesUtils.sys.mjs";
import { home } from "resource://bloat/store.sys.mjs";
const good = u => { try { return /^https?:$/.test(new URL(u).protocol); } catch { return false; } };
export const Bring = {
  async old(win) {
    const f = PathUtils.join(home(), "old.json");
    const o = await IOUtils.readJSON(f).catch(() => null);
    if (!o) return;
    const marks = (o.marks ?? []).filter(m => good(m.url)).slice(0, 20000), folders = new Map();
    const B = PlacesUtils.bookmarks;
    for (const m of marks) {
      let at = B.toolbarGuid;
      for (let n = 1, parts = (m.folder ?? "").split("/").filter(Boolean); n <= parts.length; n++) { const key = parts.slice(0, n).join("/"); if (!folders.has(key)) folders.set(key, (await B.insert({ parentGuid: at, type: B.TYPE_FOLDER, title: parts[n - 1] })).guid); at = folders.get(key); }
      await B.insert({ parentGuid: at, url: m.url, title: String(m.title ?? "").slice(0, 300) });
    }
    const past = (o.past ?? []).filter(v => good(v.url) && v.last > 0).slice(0, 20000).map(v => ({ url: v.url, title: String(v.title ?? "").slice(0, 300), visits: [{ date: new Date(Math.min(v.last * 1000, Date.now())), transition: PlacesUtils.history.TRANSITIONS.LINK }] }));
    if (past.length) await PlacesUtils.history.insertMany(past);
    for (const t of (o.tabs ?? []).filter(t => good(t.url)).slice(0, 200)) win.gBrowser.addTrustedTab(t.url, { createLazyBrowser: true, lazyTabTitle: String(t.title ?? t.url).slice(0, 200) });
    await IOUtils.remove(f);
  },
};
