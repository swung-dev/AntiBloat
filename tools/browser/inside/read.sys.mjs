// Find what I read: the words of pages that were open for a while, so that one can be found by what it said. Off until somebody switches it on. Never private windows, sign-ins or pages of the home network.
import { get } from "resource://bloat/store.sys.mjs";
import { siteOf, isPrivate } from "resource://bloat/net.sys.mjs";
import { System } from "resource://bloat/system.sys.mjs";
const FILE = "read.sqlite", MOST = 6000;
let db = null;
const open = () => {
  if (db) return db;
  db = Services.storage.openUnsharedDatabase(System.file(FILE));
  db.executeSimpleSQL("PRAGMA journal_mode = DELETE");
  db.executeSimpleSQL("CREATE TABLE IF NOT EXISTS pages (url TEXT PRIMARY KEY, title TEXT, site TEXT, at INTEGER, words TEXT) WITHOUT ROWID");
  return db;
};
const run = (sql, v = {}, f = null) => { const s = open().createStatement(sql); try { for (const [k, x] of Object.entries(v)) s.params[k] = x; const out = []; while (s.executeStep()) if (f) out.push(f(s.row)); return out; } finally { s.finalize(); } };
export const plain = s => s.normalize("NFKD").replace(/[\u0300-\u036f]/g, "").toLowerCase();
export const Read = {
  name: FILE,
  hear(url, title, words) {
    if (!get("read.on") || words.length < 200) return;
    let u;
    try { u = Services.io.newURI(url); } catch { return; }
    if (!/^https?$/.test(u.scheme) || isPrivate(u.host)) return;
    run("INSERT OR REPLACE INTO pages VALUES (:u, :t, :s, :a, :w)", { u: u.specIgnoringRef, t: title.slice(0, 300), s: siteOf(url), a: Date.now(), w: words.slice(0, 20_000) });
    if (++this.many % 50 === 0) run("DELETE FROM pages WHERE url IN (SELECT url FROM pages ORDER BY at DESC LIMIT -1 OFFSET :n)", { n: MOST });
  },
  many: 0,
  /** All words have to be there, in any order. The title counts most. */
  find(q, most = 20) {
    const l = plain(q).split(/\s+/).filter(w => w.length > 1).slice(0, 6);
    if (!l.length || !System.file(FILE).exists() && !db) return [];
    const like = w => "%" + w.replace(/[\\%_]/g, "\\$&") + "%", v = Object.fromEntries(l.map((w, i) => ["w" + i, like(w)]));
    return run(`SELECT url, title, site, at, words FROM pages WHERE ${l.map((_, i) => `(words LIKE :w${i} ESCAPE '\\' OR title LIKE :w${i} ESCAPE '\\')`).join(" AND ")} ORDER BY at DESC LIMIT 200`, v, r => ({ url: r.url, title: r.title, site: r.site, at: r.at, words: r.words }))
      .map(p => { const t = plain(p.title), w = plain(p.words), n = w.indexOf(l[0]); return { ...p, rank: l.filter(x => t.includes(x)).length * 10 + Math.min(9, w.split(l[0]).length), words: (n > 60 ? "…" : "") + p.words.slice(Math.max(0, n - 60), n + 120) + "…" }; }).sort((a, b) => b.rank - a.rank).slice(0, most);
  },
  count() { return System.file(FILE).exists() || db ? run("SELECT COUNT(*) AS n FROM pages", {}, r => r.n)[0] : 0; },
  /** Milliseconds, 0 for all */
  since(at) { if (!at) return this.forget(); if (System.file(FILE).exists() || db) run("DELETE FROM pages WHERE at >= :a", { a: at }); },
  forget(s = null) { if (!System.file(FILE).exists() && !db) return; if (s) run("DELETE FROM pages WHERE site = :s", { s }); else run("DELETE FROM pages"); open().executeSimpleSQL("VACUUM"); },
  end() { db?.close(); db = null; },
};
Services.obs.addObserver(() => { try { Read.end(); } catch {} }, "profile-before-change");
