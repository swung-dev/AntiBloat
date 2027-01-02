// Cookies are sign-ins. On the disk they are locked with the sign-in of Windows as soon as the browser is closed, and scripts of a page cannot read those that sign you in.
// The list of open tabs is locked as well: it holds the cookies that go with the session, and what was typed into pages.
import { get } from "resource://bloat/store.sys.mjs";
import { wrong } from "resource://bloat/problems.sys.mjs";
import { System } from "resource://bloat/system.sys.mjs";
const FILES = { "cookies.sqlite": "cookies.lock", "read.sqlite": "read.lock", "sessionstore.jsonlz4": "tabs.lock", "sessionstore-backups/previous.jsonlz4": "tabs-before.lock" };
/** Names that servers give and only servers read */
const SIGNIN = /^(__Secure-|__Host-)?(phpsessid|jsessionid|asp\.net_sessionid|\.aspxauth|\.aspnetcore\..*|connect\.sid|laravel_session|wordpress_(sec|logged_in)_.*|sessionid|session_id|sid|ssid|_session|_session_id|.*_session|user_session|auth_token|access_token|refresh_token|remember_token|remember_web_.*|next-auth\.session-token(\.\d)?|authjs\.session-token(\.\d)?)$/i;
export const isSignIn = n => SIGNIN.test(n);
export const Cookies = {
  /** Before the engine opens them */
  open() { for (const [f, l] of Object.entries(FILES)) try { this.unlock(f, l); } catch (e) { wrong(f, e); } },
  unlock(DB, LOCK) {
    const b = System.read(LOCK);
    if (!b) return;
    // Both are there only if the PC went off in between, and then the open one is the newer one
    if (!System.file(DB).exists()) {
      const p = System.seal(b, true), l = System.file(LOCK);
      if (!p) { l.renameTo(null, LOCK + ".old"); throw new Error("it cannot be opened with this sign-in of Windows"); }
      // Without it the browser would begin empty, and what it writes at the end would take the place of the old one
      try { System.write(DB, p); } catch { System.over(LOCK, p); l.renameTo(System.file(DB).parent, System.file(DB).leafName); return; }
    }
    System.remove(LOCK);
  },
  begin() {
    // The engine writes the head of an answer into its cache, together with the cookies in it. Such an answer is only kept in memory.
    Services.obs.addObserver(ch => { try { if (get("safe.cookies") && ch.QueryInterface(Ci.nsIHttpChannel).getResponseHeader("Set-Cookie")) ch.loadFlags |= Ci.nsIRequest.INHIBIT_PERSISTENT_CACHING; } catch {} }, "http-on-examine-response");
    Services.obs.addObserver(() => { if (get("safe.cookies")) for (const [f, l] of Object.entries(FILES)) try { this.lock(f, l); } catch (e) { wrong(f, e); } }, "profile-before-change-telemetry");
    Services.obs.addObserver(s => { try { this.sign(s.QueryInterface(Ci.nsICookieNotification)); } catch (e) { wrong("cookie", e); } }, "cookie-changed");
    Services.obs.addObserver(s => { try { this.sign(s.QueryInterface(Ci.nsICookieNotification)); } catch (e) { wrong("cookie", e); } }, "private-cookie-changed");
  },
  lock(DB, LOCK) {
    const f = System.file(DB), end = Date.now() + 3000;
    // The engine closes it on a thread of its own
    Services.tm.spinEventLoopUntil("hBrowser: cookies are closed", () => Date.now() > end || !f.exists() || System.free(f.path));
    if (!f.exists() || !System.free(f.path)) return false;
    if (DB.endsWith(".sqlite")) {
      // What was written last still stands in a second file
      const db = Services.storage.openUnsharedDatabase(f), wal = System.file(DB + "-wal");
      try { db.executeSimpleSQL("PRAGMA wal_checkpoint(TRUNCATE)"); db.executeSimpleSQL("PRAGMA journal_mode = DELETE"); } finally { db.close(); }
      if (wal.exists() && wal.fileSize > 0) return false;
    }
    const b = System.read(DB), s = System.seal(b);
    if (!s) return false;
    System.write(LOCK, s);
    // Only when it opens again the other one goes
    const again = System.seal(System.read(LOCK), true);
    if (again?.length !== b.length || again.some((x, n) => x !== b[n])) { System.remove(LOCK); return false; }
    for (const x of [DB, DB + "-wal", DB + "-shm"]) System.remove(x);
    return true;
  },
  sign(n) {
    if (n.action !== Ci.nsICookieNotification.COOKIE_ADDED && n.action !== Ci.nsICookieNotification.COOKIE_CHANGED || !get("safe.signin")) return;
    const c = n.cookie.QueryInterface(Ci.nsICookie);
    if (c.isHttpOnly || !isSignIn(c.name)) return;
    Services.cookies.add(c.host, c.path, c.name, c.value, c.isSecure, true, c.isSession, c.expiry, c.originAttributes, c.sameSite, c.schemeMap, c.isPartitioned);
  },
};
