// Small things that are kept: notes, rules, text that was typed. Each kind is one file, locked with the sign-in of Windows.
import { System } from "resource://bloat/system.sys.mjs";
import { wrong } from "resource://bloat/problems.sys.mjs";
import { setTimeout, clearTimeout } from "resource://gre/modules/Timer.sys.mjs";
const all = new Map(), waits = new Map();
const write = n => { clearTimeout(waits.get(n)); waits.delete(n); const s = System.seal(new TextEncoder().encode(JSON.stringify(all.get(n)))); if (s) System.write(n + ".keep", s); else wrong("keep", n + " could not be locked"); };
export const Keep = {
  /** The one object of this kind. Change it, then call `save`. */
  of(name, usual) {
    if (!all.has(name)) {
      let v = null;
      try { const b = System.read(name + ".keep"); if (b) { const o = System.seal(b, true); if (o) v = JSON.parse(new TextDecoder().decode(o)); else System.file(name + ".keep").renameTo(null, name + ".keep.old"); } } catch (e) { wrong("keep " + name, e); }
      all.set(name, v ?? usual);
    }
    return all.get(name);
  },
  save(name) { clearTimeout(waits.get(name)); waits.set(name, setTimeout(() => { try { write(name); } catch (e) { wrong("keep " + name, e); } }, 800)); },
  /** Before the browser ends */
  end() { for (const n of [...waits.keys()]) try { write(n); } catch (e) { wrong("keep " + n, e); } },
};
Services.obs.addObserver(() => Keep.end(), "profile-before-change");
