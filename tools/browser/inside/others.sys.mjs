// Opens a page in another browser of this PC
const ROOTS = [[0x80000002 | 0, 0x100], [0x80000002 | 0, 0x200], [0x80000001 | 0, 0x100]];
const key = (root, path, view) => { const k = Cc["@mozilla.org/windows-registry-key;1"].createInstance(Ci.nsIWindowsRegKey); k.open(root, path, Ci.nsIWindowsRegKey.ACCESS_READ | view); return k; };
export const Others = {
  /** Name and program, as they stand in the registry of Windows */
  list() {
    const out = new Map(), base = "Software\\Clients\\StartMenuInternet";
    for (const [root, view] of ROOTS) try {
      const k = key(root, base, view);
      for (let i = 0; i < k.childCount; i++) try {
        const n = k.getChildName(i), at = `${base}\\${n}`, exe = /^"([^"]+\.exe)"|^(\S+\.exe)/i.exec(key(root, at + "\\shell\\open\\command", view).readStringValue("")), p = exe?.[1] ?? exe?.[2];
        let name = n;
        try { name = key(root, at, view).readStringValue("") || n; } catch {}
        if (!p || /hBrowser|IEXPLORE|Hyper/i.test(n + p) || out.has(p.toLowerCase())) continue;
        const f = Cc["@mozilla.org/file/local;1"].createInstance(Ci.nsIFile);
        f.initWithPath(p);
        if (f.exists()) out.set(p.toLowerCase(), { name: name.replace(/\..*$/, ""), file: f });
      } catch {}
    } catch {}
    return [...out.values()];
  },
  /** Controlled folder access of Windows Security is on. What a company has set goes first */
  guarded() { for (const p of ["Policies\\", ""]) try { return key(ROOTS[0][0], `Software\\${p}Microsoft\\Windows Defender\\Windows Defender Exploit Guard\\Controlled Folder Access`, 0x100).readIntValue("EnableControlledFolderAccess") === 1; } catch {} return false; },
  /** Hyper itself, with these words */
  hyper(...words) {
    const exe = /^"([^"]+)"/.exec(key(ROOTS[2][0], "Software\\Clients\\StartMenuInternet\\hBrowser\\shell\\open\\command", 0x100).readStringValue(""))[1];
    const f = Cc["@mozilla.org/file/local;1"].createInstance(Ci.nsIFile), p = Cc["@mozilla.org/process/util;1"].createInstance(Ci.nsIProcess);
    f.initWithPath(exe); p.init(f); p.runw(false, words, words.length);
  },
  open(b, url) { if (!/^https?:\/\/[^\s"]+$/i.test(url)) return false; const p = Cc["@mozilla.org/process/util;1"].createInstance(Ci.nsIProcess); p.init(b.file); p.runw(false, [url], 1); return true; },
};
