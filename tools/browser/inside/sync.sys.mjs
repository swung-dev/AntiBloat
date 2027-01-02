// Takes bookmarks, notes, rules, dates and settings along to other PCs, through a folder of the user (Syncthing, a cloud, a USB stick). Everything in it is encrypted with a word only the user knows.
import { Keep } from "resource://bloat/keep.sys.mjs";
import { USUAL, get, set, watch } from "resource://bloat/store.sys.mjs";
import { System } from "resource://bloat/system.sys.mjs";
import { level } from "resource://bloat/forget.sys.mjs";
import { wrong } from "resource://bloat/problems.sys.mjs";
import { setInterval, setTimeout } from "resource://gre/modules/Timer.sys.mjs";
const lazy = {};
ChromeUtils.defineESModuleGetters(lazy, { PlacesUtils: "resource://gre/modules/PlacesUtils.sys.mjs" });
const ROUNDS = 600_000, KEY = "sync.key", b64 = b => { let s = ""; for (const c of b) s += String.fromCharCode(c); return btoa(s); }, raw = s => Uint8Array.from(atob(s), c => c.charCodeAt(0));
const secret = async (word, salt) => crypto.subtle.deriveKey({ name: "PBKDF2", hash: "SHA-256", salt, iterations: ROUNDS }, await crypto.subtle.importKey("raw", new TextEncoder().encode(word), "PBKDF2", false, ["deriveKey"]), { name: "AES-GCM", length: 256 }, false, ["encrypt", "decrypt"]);
export const lock = async (word, o) => { const salt = crypto.getRandomValues(new Uint8Array(16)), iv = crypto.getRandomValues(new Uint8Array(12)); return JSON.stringify({ bloat: 1, salt: b64(salt), iv: b64(iv), data: b64(new Uint8Array(await crypto.subtle.encrypt({ name: "AES-GCM", iv }, await secret(word, salt), new TextEncoder().encode(JSON.stringify(o))))) }); };
export const unlock = async (word, s) => { const o = JSON.parse(s); if (o.bloat !== 1) throw new Error("another kind of file"); return JSON.parse(new TextDecoder().decode(await crypto.subtle.decrypt({ name: "AES-GCM", iv: raw(o.iv) }, await secret(word, raw(o.salt)), raw(o.data)))); };
/** Settings that belong to one PC stay there, and what the browser sets by itself: sites somebody signs in to, and a screen that is shared */
const HERE = /^(asks\.|sync\.|limits\.|privacy\.(vpn|kept|streamer)$|panic\.|safe\.)/, goes = n => n in USUAL && !HERE.test(n), now = () => Math.floor(Date.now() / 1000);
export const Sync = {
  said: "", /** Settings of another PC are being taken in */ takes: false,
  word() { const b = System.read(KEY), p = b && System.seal(b, true); return p ? new TextDecoder().decode(p) : ""; },
  /** When a setting was changed the last time, here or where it comes from. Each PC writes its file every time, so the age of the file says nothing. */
  begin() { watch(n => { if (goes(n) && !this.takes) set("sync.changed", Math.max(now(), get("sync.changed") + 1)); }); const go = () => this.round().catch(e => { this.said = "It did not work: " + (e.name === "OperationError" ? "the word does not fit to what is in the folder" : e.message); wrong("sync", e); }); setTimeout(go, 45_000); setInterval(go, 15 * 60_000); },
  async start(folder, word) { if (word.length < 10) throw new Error("the word needs ten characters or more"); if (!await IOUtils.exists(folder)) throw new Error("there is no such folder"); System.write(KEY, System.seal(new TextEncoder().encode(word))); set("sync.folder", folder); set("sync.changed", 0); await this.round(); },
  stop() { set("sync.folder", ""); System.remove(KEY); },
  me() { let n = Services.prefs.getStringPref("bloat.sync.me", ""); if (!n) Services.prefs.setStringPref("bloat.sync.me", n = Services.uuid.generateUUID().toString().slice(1, 9)); return n; },
  async mine() {
    const marks = [], walk = (n, path) => { for (const c of n.children ?? []) if (c.uri && /^https?:/i.test(c.uri)) marks.push([c.uri, c.title ?? "", path]); else if (c.children) walk(c, [...path, c.title ?? ""]); };
    for (const [g, name] of [[lazy.PlacesUtils.bookmarks.toolbarGuid, "toolbar"], [lazy.PlacesUtils.bookmarks.menuGuid, "menu"], [lazy.PlacesUtils.bookmarks.unfiledGuid, "other"]]) walk(await lazy.PlacesUtils.promiseBookmarksTree(g) ?? {}, [name]);
    return { at: Date.now(), changed: get("sync.changed"), marks, notes: Keep.of("notes", {}), rules: Keep.of("rules", {}), dates: Keep.of("dates", []), settings: Object.fromEntries(Object.keys(USUAL).filter(n => goes(n) && Services.prefs.prefHasUserValue("bloat." + n)).map(n => [n, get(n)])) };
  },
  /** Only adds: a bookmark that was deleted on one PC stays on the others */
  async take(o) {
    const B = lazy.PlacesUtils.bookmarks, P = { toolbar: B.toolbarGuid, menu: B.menuGuid, other: B.unfiledGuid }, have = new Set((await this.mine()).marks.map(m => m[0])), folders = new Map();
    let many = 0;
    for (const [url, title, path] of (Array.isArray(o.marks) ? o.marks : []).slice(0, 20_000)) {
      if (have.has(url) || !/^https?:/i.test(url) || !Array.isArray(path)) continue;
      let at = P[path[0]] ?? B.unfiledGuid, name = path[0];
      for (const f of path.slice(1, 12)) { name += "/" + f; if (!folders.has(name)) { const kids = (await lazy.PlacesUtils.promiseBookmarksTree(at))?.children ?? []; folders.set(name, kids.find(k => k.children && k.title === f)?.guid ?? (await B.insert({ parentGuid: at, type: B.TYPE_FOLDER, title: String(f).slice(0, 200) })).guid); } at = folders.get(name); }
      await B.insert({ parentGuid: at, url, title: String(title).slice(0, 500) });
      have.add(url); many++;
    }
    const notes = Keep.of("notes", {});
    for (const [u, n] of Object.entries(o.notes ?? {})) if (/^https?:/i.test(u) && typeof n?.text === "string" && !(notes[u]?.at >= n.at)) { notes[u] = { text: n.text, title: String(n.title ?? ""), at: +n.at || 0 }; many++; }
    Keep.save("notes");
    const dates = Keep.of("dates", []);
    for (const d of Array.isArray(o.dates) ? o.dates : []) if (d.at > Date.now() && typeof d.text === "string" && !dates.some(x => x.id === d.id)) dates.push({ at: +d.at, text: d.text, url: /^https?:/i.test(d.url) ? d.url : "", id: String(d.id) });
    Keep.save("dates");
    // Scripts of the user run on pages, so they only come along where there is nothing yet
    const rules = Keep.of("rules", {});
    for (const [s, r] of Object.entries(o.rules ?? {})) if (!rules[s] && Array.isArray(r?.hide)) { rules[s] = { hide: r.hide.map(String), mix: r.mix ?? {}, css: String(r.css ?? ""), js: String(r.js ?? ""), off: false }; Services.prefs.setBoolPref("bloat.rules.any", true); }
    Keep.save("rules");
    if (o.changed > get("sync.changed")) {
      this.takes = true;
      try {
        const l = Object.entries(o.settings ?? {}).filter(([n, v]) => goes(n) && typeof v === typeof USUAL[n]), deep = l.find(x => x[0] === "privacy.level")?.[1];
        // A level is more than its number
        if ([0, 1, 2].includes(deep) && deep !== get("privacy.level")) level(deep);
        for (const [n, v] of l) set(n, v);
      } finally { this.takes = false; }
      set("sync.changed", o.changed);
    }
    return many;
  },
  async round() {
    const f = get("sync.folder"), w = this.word();
    if (!f || !w) return;
    if (!await IOUtils.exists(f)) { this.said = "The folder is not there right now"; return; }
    let many = 0, pcs = 0;
    for (const p of await IOUtils.getChildren(f)) {
      const n = PathUtils.filename(p);
      if (!/^bloat-[0-9a-f]{8}\.sync$/.test(n) || n.includes(this.me()) || (await IOUtils.stat(p)).size > 60 << 20) continue;
      many += await this.take(await unlock(w, await IOUtils.readUTF8(p)));
      pcs++;
    }
    if (!get("sync.changed")) set("sync.changed", now());
    const at = PathUtils.join(f, `bloat-${this.me()}.sync`);
    await IOUtils.writeUTF8(at, await lock(w, await this.mine()), { tmpPath: at + ".tmp", flush: true });
    set("sync.last", now());
    this.said = `${pcs} other PCs, ${many} new things`;
  },
};
