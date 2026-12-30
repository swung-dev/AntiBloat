// What only Windows can do, asked for from inside of the browser
import { NetUtil } from "resource://gre/modules/NetUtil.sys.mjs";
import { get, watch } from "resource://bloat/store.sys.mjs";
const lazy = {};
ChromeUtils.defineESModuleGetters(lazy, { ctypes: "resource://gre/modules/ctypes.sys.mjs" });
let job = null, limit = () => {};
/** Copies between the memory of Windows and ours */
const copy = (k, c, to, from, n) => k.declare("RtlMoveMemory", c.winapi_abi, c.void_t, c.voidptr_t, c.voidptr_t, c.size_t)(to, from, n);
export const System = {
  handle: win => win.docShell.treeOwner.QueryInterface(Ci.nsIInterfaceRequestor).getInterface(Ci.nsIBaseWindow).nativeHandle,
  /** The window is black in every picture and every shared screen */
  unseen(win, yes) { const c = lazy.ctypes, u = c.open("user32.dll"); try { return u.declare("SetWindowDisplayAffinity", c.winapi_abi, c.bool, c.voidptr_t, c.uint32_t)(c.voidptr_t(c.UInt64(this.handle(win))), yes ? 0x11 : 0); } finally { u.close(); } },
  /** Milliseconds since somebody touched the PC */
  idle() { const c = lazy.ctypes, u = c.open("user32.dll"), k = c.open("kernel32.dll"); try { const I = c.StructType("LASTINPUTINFO", [{ cbSize: c.uint32_t }, { dwTime: c.uint32_t }]), i = I(8, 0); u.declare("GetLastInputInfo", c.winapi_abi, c.bool, I.ptr)(i.address()); return (k.declare("GetTickCount", c.winapi_abi, c.uint32_t)() - i.dwTime) >>> 0; } finally { u.close(); k.close(); } },
  /** Locked with the sign-in of Windows: only this account on this PC can open it again. On a stick that goes from PC to PC nothing can be locked that way. */
  seal(bytes, open = false) {
    if (this.homeFile("portable").exists()) return bytes;
    const c = lazy.ctypes, d = c.open("crypt32.dll"), k = c.open("kernel32.dll"), P = c.voidptr_t, B = c.StructType("DATA_BLOB", [{ n: c.uint32_t }, { p: c.uint8_t.ptr }]);
    try {
      const f = open ? d.declare("CryptUnprotectData", c.winapi_abi, c.bool, B.ptr, P, P, P, P, c.uint32_t, B.ptr) : d.declare("CryptProtectData", c.winapi_abi, c.bool, B.ptr, P, P, P, P, c.uint32_t, B.ptr), a = c.uint8_t.array(bytes.length)(bytes), i = B(bytes.length, a.addressOfElement(0)), o = B();
      if (!f(i.address(), null, null, null, null, 1, o.address())) return null;
      const n = o.n, room = c.uint8_t.array(n)();
      copy(k, c, room.address(), o.p, n);
      const out = room.readTypedArray?.() ?? Uint8Array.from(room);
      k.declare("LocalFree", c.winapi_abi, P, P)(c.cast(o.p, P));
      return out;
    } finally { d.close(); k.close(); }
  },
  /** Gives the memory of these processes back to Windows. What is needed again comes from there, so this is only for a window nobody sees. */
  letGo(pids) { const c = lazy.ctypes, k = c.open("kernel32.dll"), P = c.voidptr_t, A = c.winapi_abi; try { const open = k.declare("OpenProcess", A, P, c.uint32_t, c.bool, c.uint32_t), empty = k.declare("K32EmptyWorkingSet", A, c.bool, P), close = k.declare("CloseHandle", A, c.bool, P); for (const id of pids) { const h = open(0x1100, false, id); if (!h.isNull()) { empty(h); close(h); } } } finally { k.close(); } },
  /** So that AntiBloat can tell this window from the others */
  mark(win, name) { this.user("SetPropW", "bool", ["voidptr_t", "char16_t.ptr", "voidptr_t"], this.at(win), name, lazy.ctypes.voidptr_t(1)); },
  show(win, how) { this.user("ShowWindow", "bool", ["voidptr_t", "int"], this.at(win), how); },
  /** A message for the window of AntiBloat with this class, if there is one */
  call(name, message) { const h = this.user("FindWindowW", "voidptr_t", ["char16_t.ptr", "char16_t.ptr"], name, null); if (!h.isNull()) this.user("PostMessageW", "bool", ["voidptr_t", "uint32_t", "uintptr_t", "intptr_t"], h, message, 0, 0); },
  at: win => lazy.ctypes.voidptr_t(lazy.ctypes.UInt64(System.handle(win))),
  user(f, gives, takes, ...v) { const c = lazy.ctypes, type = n => n.split(".").reduce((o, p) => o[p], c), u = c.open("user32.dll"); try { return u.declare(f, c.winapi_abi, type(gives), ...takes.map(type))(...v); } finally { u.close(); } },
  /** Opens an address of the web in the browser Windows uses for it */
  outside: url => /^https?:\/\/[^\s"<>]+$/i.test(url) && System.start(url),
  /** Windows decides which browser is the main one, so its own page opens */
  main: () => System.start("ms-settings:defaultapps?registeredAppUser=BloatBrowser"),
  /** Only for the two above */
  start(url) { const c = lazy.ctypes, s = c.open("shell32.dll"), P = c.voidptr_t, W = c.char16_t.ptr; try { return Number(c.cast(s.declare("ShellExecuteW", c.winapi_abi, P, P, W, W, W, W, c.int)(null, "open", url, null, null, 1), c.intptr_t).value) > 32; } finally { s.close(); } },
  /** Files beside the profile, which AntiBloat reads and writes */
  homeFile(name) { const f = Services.dirsvc.get("ProfD", Ci.nsIFile).parent; f.append(name); return f; },
  readHome(name) { const s = Cc["@mozilla.org/network/file-input-stream;1"].createInstance(Ci.nsIFileInputStream); s.init(this.homeFile(name), 1, 0, 0); try { return NetUtil.readInputStreamToString(s, s.available(), { charset: "UTF-8" }); } finally { s.close(); } },
  writeHome(name, text) { const s = Cc["@mozilla.org/network/safe-file-output-stream;1"].createInstance(Ci.nsIFileOutputStream); s.init(this.homeFile(name), 0x02 | 0x08 | 0x20, 0o600, 0); s.write(text, text.length); s.QueryInterface(Ci.nsISafeOutputStream).finish(); },
  /** Small files of the profile, at once and complete or not at all */
  file(name) { const f = Services.dirsvc.get("ProfD", Ci.nsIFile).clone(); f.append(name); return f; },
  read(name) { const f = this.file(name); if (!f.exists()) return null; const s = Cc["@mozilla.org/network/file-input-stream;1"].createInstance(Ci.nsIFileInputStream), r = Cc["@mozilla.org/binaryinputstream;1"].createInstance(Ci.nsIBinaryInputStream); s.init(f, 1, 0, 0); try { r.setInputStream(s); const n = f.fileSize, b = new ArrayBuffer(n); if (r.readArrayBuffer(n, b) !== n) throw new Error("the file is not complete"); return new Uint8Array(b); } finally { s.close(); } },
  write(name, bytes) { const s = Cc["@mozilla.org/network/safe-file-output-stream;1"].createInstance(Ci.nsIFileOutputStream), b = Cc["@mozilla.org/binaryoutputstream;1"].createInstance(Ci.nsIBinaryOutputStream); s.init(this.file(name), 0x02 | 0x08 | 0x20, 0o600, 0); b.setOutputStream(s); b.writeByteArray(bytes); b.flush(); s.QueryInterface(Ci.nsISafeOutputStream).finish(); },
  remove(name) { const f = this.file(name); if (f.exists()) f.remove(false); },
  limit: () => get("limits.cpu") > 0 && limit(),
  /** Nobody else has this file open any more */
  free(path) { const c = lazy.ctypes, k = c.open("kernel32.dll"), P = c.voidptr_t; try { const h = k.declare("CreateFileW", c.winapi_abi, P, c.char16_t.ptr, c.uint32_t, c.uint32_t, P, c.uint32_t, c.uint32_t, P)(path, 0x80000000, 0, null, 3, 0, null); if (h.toString() === P(c.Int64(-1)).toString()) return false; k.declare("CloseHandle", c.winapi_abi, c.bool, P)(h); return true; } finally { k.close(); } },
  /** Changes whenever somebody copies something */
  clip() { const c = lazy.ctypes, u = c.open("user32.dll"); try { return u.declare("GetClipboardSequenceNumber", c.winapi_abi, c.uint32_t)(); } finally { u.close(); } },
  /** All processes of the browser in one group, so that the processor can be limited for all of them together, also while they run */
  job() {
    const c = lazy.ctypes, k = c.open("kernel32.dll"), P = c.voidptr_t, A = c.winapi_abi;
    const make = k.declare("CreateJobObjectW", A, P, P, P), put = k.declare("AssignProcessToJobObject", A, c.bool, P, P), me = k.declare("GetCurrentProcess", A, P), set = k.declare("SetInformationJobObject", A, c.bool, P, c.int, c.uint32_t.ptr, c.uint32_t);
    job = make(null, null);
    if (job.isNull() || !put(job, me())) throw new Error("the processor cannot be limited");
    // JobObjectCpuRateControlInformation: on and never more, in hundredths of a percent
    limit = () => { const n = get("limits.on") ? get("limits.cpu") : 0, v = c.uint32_t.array(2)(n > 0 ? [5, Math.max(5, Math.min(100, n)) * 100] : [0, 0]); return set(job, 15, v.addressOfElement(0), 8); };
    watch(n => { if (n === "limits.cpu" || n === "limits.on") limit(); });
  },
};
