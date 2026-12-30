// One search for everything, and commands in plain words. Nothing here is sent anywhere: the words are compared with this list.
import { Tabs } from "resource://bloat/tabs.sys.mjs";
import { Limits } from "resource://bloat/limits.sys.mjs";
import { Tools, page } from "resource://bloat/tools.sys.mjs";
import { Undo } from "resource://bloat/undo.sys.mjs";
import { Read, plain } from "resource://bloat/read.sys.mjs";
import { Notes, Dates } from "resource://bloat/remind.sys.mjs";
import { Focus } from "resource://bloat/focus.sys.mjs";
import { Spaces } from "resource://bloat/spaces.sys.mjs";
import { get, set } from "resource://bloat/store.sys.mjs";
const lazy = {};
ChromeUtils.defineESModuleGetters(lazy, { PlacesUtils: "resource://gre/modules/PlacesUtils.sys.mjs", Downloads: "resource://gre/modules/Downloads.sys.mjs", Windows: "resource://bloat/windows.sys.mjs", Hyper: "resource://bloat/hyper.sys.mjs" });
const UNIT = { s: 1, m: 60, h: 3600, d: 86400 }, tabs = n => `${n} ${n === 1 ? "tab" : "tabs"}`;
const loud = (w, l, off) => { let n = 0; for (const t of l) if (t.muted !== off && (t.soundPlaying || t.muted)) { t.toggleMuteAudio(); n++; } return n; };
/** Pattern, what it will do in words, and the deed. The first one that fits is offered. */
const SAY = [
  [/^(?:close|shut|schließe?)\s+(?:all\s+)?(?:duplicates?|double(?:s| tabs)|doppelte)(?:\s+tabs?)?$/, w => `Close ${tabs(Tabs.twice(w).length)} that are open twice`, w => Tabs.close(w, Tabs.twice(w))],
  [/^(?:close|shut|schließe?)\s+(?:all\s+)?(?:the\s+)?other(?:s|\s+tabs)?$/, () => "Close all other tabs", w => Tabs.close(w, [...w.gBrowser.tabs].filter(t => !t.selected && !t.pinned))],
  [/^(?:close|shut|schließe?)\s+(?:all\s+)?(?:tabs\s+(?:of|from)\s+)?(.+?)(?:\s+tabs?)?$/, (w, m) => { const n = Tabs.about(w, m[1]).length; return n ? `Close ${tabs(n)} of ${m[1]}` : null; }, (w, m) => Tabs.close(w, Tabs.about(w, m[1]))],
  [/^(mute|unmute)(?:\s+(?:all|everything|all tabs))?$/, (w, m) => m[1] === "mute" ? "Mute every tab" : "Unmute every tab", (w, m) => loud(w, [...w.gBrowser.tabs], m[1] === "mute")],
  [/^(mute|unmute)\s+(.+?)(?:\s+tabs?)?$/, (w, m) => Tabs.about(w, m[2]).length ? `${m[1] === "mute" ? "Mute" : "Unmute"} ${m[2]}` : null, (w, m) => loud(w, Tabs.about(w, m[2]), m[1] === "mute")],
  [/^(?:tidy|clean|sort|group)(?:\s+up)?(?:\s+(?:my\s+)?tabs)?$/, () => "Tidy the tabs: the same page once, one group for each site", w => Tabs.tidy(w)],
  [/^(?:sleep|unload|rest)(?:\s+(?:all\s+)?(?:the\s+)?(?:other\s+)?tabs)?$/, () => "Unload every tab nobody looks at", async () => { for (const t of Limits.tabs().filter(t => Limits.loaded(t) && !Limits.busy(t))) await Limits.unload(t); }],
  [/^(?:undo|reopen|bring back)(?:\s+(?:last|closed|the last)(?:\s+tab)?)?$/, w => { const x = Undo.list(w)[0]; return x ? `Bring back “${x.title}”` : null; }, w => Undo.last(w)],
  [/^(?:split|side by side)(?:\s+(?:view|screen))?$/, () => "Split view", w => Tabs.split(w)],
  [/^(?:focus|concentrate)(?:\s+(?:for\s+)?(\d{1,3})\s*(m|min|minutes?|h|hours?)?)?$/, (w, m) => `Focus for ${m[1] ?? 25} ${/^h/.test(m[2] ?? "") ? "hours" : "minutes"}`, (w, m) => Focus.start((+m[1] || 25) * (/^h/.test(m[2] ?? "") ? 60 : 1))],
  [/^(?:stop|end)\s+focus$/, () => Focus.on() ? "End focus" : null, () => Focus.stop()],
  [/^remind\s+me\s+in\s+(\d{1,4})\s*(s|m|h|d)[a-z]*\s*(?:to|that|about|of)?\s+(.+)$/, (w, m) => `Remind you in ${m[1]} ${{ s: "seconds", m: "minutes", h: "hours", d: "days" }[m[2]]}: ${m.said[3]}`, (w, m) => Dates.add(Date.now() + m[1] * UNIT[m[2]] * 1000, m.said[3])],
  [/^(?:forget|burn|erase)\s+(?:this\s+(?:site|page)|it)$/, () => "Burn this site", w => Tools.run(w, "burn")],
  [/^(?:new\s+)?(?:hyper|private|secret)(?:\s+(?:window|tab|private))?$/, () => "Open Hyper Private", () => lazy.Hyper.open()],
  [/^(?:new\s+)?space\s+(.{1,40})$/, (w, m) => `Open the Space “${m.said[1]}”`, (w, m) => { const s = Spaces.list().find(x => x.name.toLowerCase() === m[1].toLowerCase()); Spaces.open(w, s?.id ?? Spaces.make(m.said[1])); }],
  [/^(?:warm|night|evening)(?:\s+(?:light|mode|colou?rs))?(?:\s+(on|off))?$/, () => get("night.on") ? "Night comfort off" : "Night comfort on", () => set("night.on", !get("night.on"))],
  [/^(?:screenshot|picture|capture)(?:\s+(?:of\s+)?(?:this\s+)?(?:page|site))?$/, () => "Safe screenshot of the page", w => Tools.run(w, "shot")],
  [/^(?:save|grab)(?:\s+(?:this|the)?\s*(?:page|site|it))?\s+as\s+(pdf|markdown|md|text|epub|book|excel|table|spreadsheet)$/, (w, m) => `Save the page as ${m[1].toUpperCase().replace("MD", "Markdown")}`, (w, m) => Tools.run(w, { pdf: "g-pdf", markdown: "g-text", md: "g-text", text: "g-text", epub: "g-book", book: "g-book" }[m[1]] ?? "g-tables")],
];
const WEB = /^(https?:\/\/\S+|[\w-]+(\.[\w-]+)+(:\d+)?(\/\S*)?)$/i;
export const Find = {
  command(w, q) { const s = q.trim().replace(/[.!?]+$/, "").replace(/\s+/g, " "); for (const [re, say, run] of SAY) { const m = re.exec(s.toLowerCase()); if (m) m.said = new RegExp(re.source, "i").exec(s) ?? m; const t = m && say(w, m); if (t) return { kind: "Do", title: t, about: "", run: () => run(w, m) }; } return null; },
  /** Everything that fits, best first within each kind */
  async all(w, q) {
    const out = [], c = this.command(w, q), l = plain(q).split(/\s+/).filter(Boolean), fits = s => { const t = plain(s); return l.every(x => t.includes(x)); };
    if (c) out.push(c);
    if (!l.length) return out;
    const open = url => () => w.switchToTabHavingURI(url, true), seen = new Set(), put = (kind, title, about, run, url = "") => { if (url && seen.has(url)) return; if (url) seen.add(url); out.push({ kind, title, about, run }); };
    for (const x of Services.wm.getEnumerator("navigator:browser")) if (x.document.documentElement.hasAttribute("privatebrowsingmode") === w.document.documentElement.hasAttribute("privatebrowsingmode")) for (const t of x.gBrowser.tabs) if (fits(t.label + " " + t.linkedBrowser.currentURI.spec)) put("Open tab", t.label, t.linkedBrowser.currentURI.spec, () => { x.focus(); x.gBrowser.selectedTab = t; }, t.linkedBrowser.currentURI.spec);
    for (const t of Tools.list) if (t.id && fits(`${t.name} ${t.about ?? ""}`)) put("Tool", t.name, t.about ?? "", () => Tools.run(w, t.id));
    for (const n of Notes.list()) if (fits(n.text + " " + n.title)) put("Note", n.text.slice(0, 90), n.title || n.url, open(n.url));
    const db = await lazy.PlacesUtils.promiseDBConnection(), v = Object.fromEntries(l.slice(0, 5).map((x, i) => ["w" + i, `%${x.replace(/[\\%_]/g, "\\$&")}%`]));
    const rows = await db.execute(`SELECT p.url, COALESCE(b.title, p.title) AS title, b.id IS NOT NULL AS mark FROM moz_places p LEFT JOIN moz_bookmarks b ON b.fk = p.id AND b.type = 1 WHERE substr(p.url, 1, 4) = 'http' AND (p.visit_count > 0 OR b.id IS NOT NULL) AND ${Object.keys(v).map(k => `(p.url LIKE :${k} ESCAPE '\\' OR COALESCE(b.title, p.title, '') LIKE :${k} ESCAPE '\\')`).join(" AND ")} GROUP BY p.url ORDER BY mark DESC, p.frecency DESC LIMIT 14`, v);
    for (const r of rows) { const u = r.getResultByName("url"); put(r.getResultByName("mark") ? "Bookmark" : "Visited", r.getResultByName("title") || u, u, open(u), u); }
    for (const p of Read.find(q, 8)) put("You have read", p.title || p.url, p.words, open(p.url), p.url);
    try { for (const d of (await (await lazy.Downloads.getList(lazy.Downloads.ALL)).getAll()).reverse()) { const n = PathUtils.filename(d.target.path); if (fits(n)) put("Download", n, d.target.path, () => d.showContainingDirectory()); if (out.length > 60) break; } } catch {}
    out.push(WEB.test(q.trim()) ? { kind: "Go to", title: q.trim(), about: "", run: () => w.openTrustedLinkIn(/^https?:/i.test(q) ? q.trim() : "https://" + q.trim(), "tab") } : { kind: "Search the web", title: q.trim(), about: "", run: () => w.SearchUIUtils?.loadSearch ? w.SearchUIUtils.loadSearch({ window: w, searchText: q.trim(), where: "tab", triggeringPrincipal: Services.scriptSecurityManager.getSystemPrincipal(), sapSource: "system" }) : w.openTrustedLinkIn("https://duckduckgo.com/?q=" + encodeURIComponent(q.trim()), "tab") });
    return out;
  },
  open(w) { lazy.Windows.own(w, page("find.html")); },
};
