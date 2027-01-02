// Keeps the browser small: tabs nobody looks at are unloaded when they are too many, too old, or when memory gets short. They stay in the bar and load again when they are looked at.
import { setInterval, setTimeout } from "resource://gre/modules/Timer.sys.mjs";
import { get, home, windowOf } from "resource://bloat/store.sys.mjs";

const MB = 1024 * 1024;
/** What a process really holds, the number the Task Manager shows. Without it: what Windows has promised to it. */
const held = (() => {
  let ask;
  return pids => {
    try {
      const { ctypes: c } = ChromeUtils.importESModule("resource://gre/modules/ctypes.sys.mjs");
      if (!ask) {
        const k = c.open("kernel32.dll"), P = c.voidptr_t, B = c.uint8_t.array(96);
        const open = k.declare("OpenProcess", c.winapi_abi, P, c.uint32_t, c.bool, c.uint32_t), info = k.declare("K32GetProcessMemoryInfo", c.winapi_abi, c.bool, P, B.ptr, c.uint32_t), close = k.declare("CloseHandle", c.winapi_abi, c.bool, P);
        // PROCESS_MEMORY_COUNTERS_EX2: the private working set stands at byte 80
        ask = id => { const h = open(0x1000, false, id); if (h.isNull()) return 0; const b = new B(); b[0] = 96; const ok = info(h, b.address(), 96); close(h); return ok ? Number(c.cast(b.addressOfElement(80), c.uint64_t.ptr).contents) : 0; };
      }
      return pids.map(ask);
    } catch { return pids.map(() => 0); }
  };
})();
export const Limits = {
  /** In bytes, and per process */ used: 0, parts: [], unloaded: 0, away: 0, rested: false, hear: new Set(),
  /** Looking costs 12 ms of the processor, so less often while another program is in front */
  begin() { let turn = 0; setInterval(() => { if (this.windows().some(w => w.document.hasFocus()) || ++turn % 3 === 0) this.look(); }, 10_000); setTimeout(() => this.look(), 3000); },
  windows: () => [...Services.wm.getEnumerator("navigator:browser")].filter(w => !w.closed && w.gBrowser),
  tabs() { return this.windows().flatMap(w => [...w.gBrowser.tabs]); },
  loaded: t => !t.hasAttribute("pending") && t.linkedBrowser?.isConnected && !!t.linkedPanel,
  /** Something would be lost or missed: sound, a call, a download page that works, half-written text */
  busy: t => t.selected || t.multiselected || t.soundPlaying || t.hasAttribute("sharing") || t.hasAttribute("busy") || t.hasAttribute("pictureinpicture") || t.undiscardable || t.linkedBrowser?.bloatTyped?.size || !/^(https?|file):/.test(t.linkedBrowser?.currentURI?.spec ?? ""),
  async unload(t) { const g = windowOf(t).gBrowser; await g.prepareDiscardBrowser(t); if (this.busy(t) || !g.discardBrowser(t, true)) return false; this.unloaded++; return true; },
  tidy() { for (let n = 0; n < 3; n++) Services.obs.notifyObservers(null, "memory-pressure", "heap-minimize"); },
  async measure() {
    const i = await ChromeUtils.requestProcInfo();
    this.parts = [{ kind: "browser", memory: i.memory, cpu: i.cpuTime, pid: i.pid, pages: [] }, ...i.children.map(c => ({ kind: c.type, origin: c.origin, memory: c.memory, cpu: c.cpuTime, pid: c.pid, pages: c.windows?.map(w => w.documentURI?.spec).filter(Boolean) ?? [] }))];
    held(this.parts.map(p => p.pid)).forEach((v, n) => { this.parts[n].promised = this.parts[n].memory; if (v > 0) this.parts[n].memory = v; });
    this.used = this.parts.reduce((a, p) => a + p.memory, 0);
    return this.used;
  },
  async look() {
    await this.measure();
    for (const f of this.hear) try { f(this); } catch {}
    if (!get("limits.on") || this.works) return;
    this.works = true;
    try { await this.keep(); } finally { this.works = false; }
  },
  works: false,
  async keep() {
    const now = Date.now(), idle = get("limits.idle") * 60_000, many = get("limits.tabs"), most = get("limits.memory") * MB;
    // Hyper puts this file there while a game runs
    const game = await IOUtils.exists(PathUtils.join(home(), "rest")).catch(() => false);
    const open = this.tabs().filter(this.loaded), free = open.filter(t => !this.busy(t)).sort((a, b) => a.lastAccessed - b.lastAccessed);
    let left = open.length, over = most > 0 && this.used > most, gone = 0;
    for (const t of free) {
      const old = idle > 0 && now - t.lastAccessed > idle;
      if (!old && !game && !(many > 0 && left > many) && !(over && now - t.lastAccessed > 30_000)) continue;
      if (await this.unload(t).catch(() => false)) { left--; gone++; // Its process needs a moment to be gone. Without that wait every tab would go.
        if (over) { await new Promise(r => setTimeout(r, 700)); over = await this.measure() > most; } }
    }
    // Nobody looks at any window: what is only kept to be quicker goes, once
    const seen = this.windows().some(w => w.document.hasFocus());
    this.away = seen ? 0 : this.away || now;
    const rests = this.away && now - this.away > 60_000;
    if (gone || get("limits.tidy") && rests && !this.rested) this.tidy();
    this.rested = !!rests;
  },
};
