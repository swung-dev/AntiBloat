// Passwords are locked on the disk with a key that only this Windows account can open. And a check of how good they are.
import { get, watch } from "resource://bloat/store.sys.mjs";
import { wrong } from "resource://bloat/problems.sys.mjs";
const lazy = {};
ChromeUtils.defineESModuleGetters(lazy, { System: "resource://bloat/system.sys.mjs" });
const text = b => new TextDecoder().decode(b), bytes = s => new TextEncoder().encode(s);
const token = () => Cc["@mozilla.org/security/internalkeytoken;1"].createInstance(Ci.nsIPKCS11Token);
const sum = (s, how) => { const c = Cc["@mozilla.org/security/hash;1"].createInstance(Ci.nsICryptoHash), b = bytes(s); c.initWithString(how); c.update(b, b.length); return [...c.finish(false)].map(x => x.charCodeAt(0).toString(16).padStart(2, "0")).join("").toUpperCase(); };
/** Rough: how many tries a program needs, as a power of ten */
export const strength = p => { let n = 0; if (/[a-z]/.test(p)) n += 26; if (/[A-Z]/.test(p)) n += 26; if (/\d/.test(p)) n += 10; if (/[^\w]/.test(p)) n += 32; const u = new Set(p).size, l = Math.min(p.length, u * 2); let s = l * Math.log10(n || 1); if (/^(.)\1+$|1234|abcd|qwer|asdf|passw|hallo|letmein|admin|welcome/i.test(p)) s = Math.min(s, 6); return s; };
const NAME = "logins.lock";
export const Logins = {
  begin() {
    watch(n => { if (n === "safe.logins") this.set(); });
    // "New identity" and the clearing of the engine sign out of its store as well, and then it would ask for a password nobody has ever seen
    Services.obs.addObserver(() => Services.tm.dispatchToMainThread(() => { try { if (get("safe.logins")) this.lock(); } catch (e) { wrong("logins", e); } }), "net:clear-active-logins");
    return this.set();
  },
  set() { return get("safe.logins") ? this.lock() : this.open(); },
  key() { const b = lazy.System.read(NAME), p = b && lazy.System.seal(b, true); return p ? text(p) : null; },
  /** The same word again: that signs in without a question */
  enter(t, p) { t.changePassword(p, p); return t.isLoggedIn; },
  lock() {
    const t = token(), k = this.key();
    if (k && t.hasPassword) return this.enter(t, k);
    // Somebody who has a primary password of their own keeps it
    if (t.hasPassword) return false;
    const p = [...crypto.getRandomValues(new Uint8Array(32))].map(x => x.toString(16).padStart(2, "0")).join(""), s = lazy.System.seal(bytes(p));
    if (!s) return false;
    // First the key, and only if it can be opened again, then the lock
    lazy.System.write(NAME, s);
    if (this.key() !== p) return false;
    t.changePassword("", p);
    return this.enter(t, p);
  },
  /** Without the lock again */
  open() { const t = token(), k = this.key(); if (!k) return false; if (t.hasPassword) t.changePassword(k, ""); lazy.System.remove(NAME); return true; },
  async list() { return (await Services.logins.getAllLogins()).filter(l => l.password); },
  /** Weak and used twice. Nothing leaves this PC for it. */
  async health() {
    const l = await this.list(), same = new Map();
    for (const x of l) same.set(x.password, [...(same.get(x.password) ?? []), x]);
    return l.map(x => ({ site: x.origin.replace(/^https?:\/\//, ""), user: x.username, id: x.guid, weak: strength(x.password) < 11, twice: new Set(same.get(x.password).map(y => y.origin)).size > 1 }));
  },
  /** Asks haveibeenpwned.com with five of forty letters of a sum, so it cannot know which password is meant */
  async leaked() {
    const out = [], seen = new Map();
    for (const x of await this.list()) {
      const h = sum(x.password, "sha1"), k = h.slice(0, 5);
      if (!seen.has(k)) { const r = await fetch("https://api.pwnedpasswords.com/range/" + k, { credentials: "omit", headers: { "Add-Padding": "true" } }); if (!r.ok) throw new Error("the list does not answer"); seen.set(k, await r.text()); }
      const m = new RegExp(`^${h.slice(5)}:(\\d+)`, "m").exec(seen.get(k));
      if (m && +m[1] > 0) out.push({ id: x.guid, times: +m[1] });
    }
    return out;
  },
};
