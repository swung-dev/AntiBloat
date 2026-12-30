// Mozilla's catcher stays in the engine, because without it Windows shows its own message box for every helper that breaks. What it writes down is thrown away at once: it holds parts of the memory, and nobody here is going to read it.
import { wrong } from "resource://bloat/problems.sys.mjs";
import { setTimeout } from "resource://gre/modules/Timer.sys.mjs";
export const Crash = {
  begin() { for (const t of ["ipc:content-shutdown", "ipc:utility-shutdown", "ipc:rdd-shutdown", "ipc:socket-shutdown", "compositor:process-aborted", "gmp-plugin-crash"]) Services.obs.addObserver(s => this.gone(t, s), t); },
  gone(what, s) {
    let id = "";
    try { const b = s.QueryInterface(Ci.nsIPropertyBag2); if (what.startsWith("ipc:") && !(b.hasKey("abnormal") && b.getPropertyAsBool("abnormal"))) return; if (b.hasKey("dumpID")) id = b.getPropertyAsAString("dumpID"); } catch {}
    wrong("a helper has ended", what);
    // Written by another process, a moment later
    if (/^[0-9a-f-]{36}$/.test(id)) for (const ms of [3000, 20_000]) setTimeout(() => this.drop(id), ms);
  },
  drop(id) { const d = Services.dirsvc.get("UAppData", Ci.nsIFile).path; for (const p of [PathUtils.join(PathUtils.profileDir, "minidumps"), PathUtils.join(d, "Crash Reports", "pending")]) for (const e of [".dmp", ".extra", ".memory.json.gz"]) IOUtils.remove(PathUtils.join(p, id + e), { ignoreAbsent: true }).catch(() => {}); },
};
