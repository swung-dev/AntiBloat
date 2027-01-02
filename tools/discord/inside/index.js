// hCord: Discord's own desktop program with a profile, colours and a voice of its own. This runs before Discord's first line, and then hands over to it (`_app.asar`).
// The sign-in stays Discord's business: nothing here reads it, or a message, or a name.
"use strict";
const fs = require("fs"), path = require("path");
const RES = process.resourcesPath, HOME = path.join(RES, "..", "..", "..");

// `load.rs` has no Brotli of its own, so it asks for the packages of Discord to be opened. No window comes up for that.
const pack = process.argv.indexOf("--hyper-unpack");
if (pack > 0) {
  try { const d = process.argv[pack + 1], z = require("zlib"); for (const f of fs.readdirSync(d)) if (f.endsWith(".distro")) fs.writeFileSync(path.join(d, f.replace(/distro$/, "tar")), z.brotliDecompressSync(fs.readFileSync(path.join(d, f)))); process.exit(0); } catch { process.exit(1); }
}

const electron = require("electron"), { app, BrowserWindow, Tray, Menu, ipcMain, nativeImage, session, shell } = electron;
const read = f => { try { return JSON.parse(fs.readFileSync(f, "utf8")); } catch { return {}; } };
const FILE = path.join(HOME, "hcord.json"), LOOK = path.join(HOME, "look.json"), DATA = path.join(HOME, "data"), ICON = path.join(__dirname, "cord.ico"), PLUGINS = path.join(HOME, "plugins", "patcher.js");
const wish = { place: "stable", design: true, unseen: false, stereo: false, plugins: true, ...read(FILE) };
const save = () => { fs.writeFileSync(`${FILE}.new`, JSON.stringify(wish)); fs.renameSync(`${FILE}.new`, FILE); };
/** The colours of Hyper-Suite, and where its program lies */
let look = read(LOOK);

// Nothing is shared with a Discord that is installed: not its folder, its updater or its place in the taskbar
process.env.DISCORD_USER_DATA_DIR = DATA;
/** The plugins lie beside the program. They are a project of their own. */
const plugins = wish.plugins && fs.existsSync(PLUGINS);
process.env.EQUICORD_USER_DATA_DIR = path.join(DATA, "plugins");
// With plugins the one called Stereo decides, and can do that during a call
process.env.HYPER_STEREO = wish.stereo && !plugins ? "1" : "0";
require(path.join(RES, "build_info.json")).releaseChannel = wish.place;
app.setAppUserModelId("Hyper.Cord");
// Discord clears a folder below this one at its start, and that would be the one of an installed Discord
const TEMP = path.join(DATA, "temp");
fs.mkdirSync(TEMP, { recursive: true });
app.setPath("temp", TEMP);
// Hyper-Suite wants the one that runs to end. Both have to name the same folder to find each other.
if (process.argv.includes("--hyper-quit")) { app.setPath("userData", path.join(DATA, `discord${wish.place === "stable" ? "" : wish.place}`)); app.requestSingleInstanceLock(); app.exit(0); }
app.on("second-instance", (_, args) => { if (args.includes("--hyper-quit")) app.quit(); });
app.setAppUserModelId = () => {};
// For notifications the engine writes a link into the Start menu that leads past Hyper-Suite, into the folder of one version. `start` has told Windows the name and this number already, so the link goes again.
app.setToastActivatorCLSID("{6E0B7C52-3D1F-4B0A-9C7E-1F5A2D84C3B6}");
const LINK = path.join(app.getPath("appData"), "Microsoft", "Windows", "Start Menu", "Programs", "hCord.lnk");
const unlink = () => { try { if (shell.readShortcutLink(LINK).target.toLowerCase() === process.execPath.toLowerCase()) fs.unlinkSync(LINK); } catch {} };
app.whenReady().then(() => { for (const s of [3, 10, 60]) setTimeout(unlink, s * 1000); });
app.on("quit", unlink);

/* ---- The browser of the user is for links somebody has pressed, not for signing in (see also `page.js`) ---- */
const BROWSER = /^https?:\/\/([\w-]+\.)*discord(app)?\.com\/handoff\b/i, outside = shell.openExternal;
shell.openExternal = (u, ...r) => BROWSER.test(u) ? Promise.resolve() : outside.call(shell, u, ...r);

/* ---- Memory ---- */
// The engine keeps smaller stores of pictures and compiled script then. Its script part would also clean up all the time, so that gets larger steps.
app.commandLine.appendSwitch("enable-low-end-device-mode");
app.commandLine.appendSwitch("js-flags", "--heap-growing-percent=150");
/** Lets a page throw away what it no longer needs. That stops it for a moment. */
async function tidy(w) {
  if (w.isDestroyed() || w.webContents.isDevToolsOpened() || w.webContents.debugger.isAttached()) return;
  const d = w.webContents.debugger;
  try { d.attach("1.3"); await d.sendCommand("HeapProfiler.collectGarbage"); await d.sendCommand("Memory.simulatePressureNotification", { level: "critical" }); } catch {} finally { try { d.detach(); } catch {} }
}
// Loading leaves the most behind. After that it is the turn of windows nobody looks at: a minute after they were left, and then now and then.
const AWAY = 60_000, AGAIN = 1_800_000;
app.on("browser-window-created", (_, w) => {
  let loaded = 0, last = 0, left = Date.now();
  w.webContents.on("did-finish-load", () => { loaded = Date.now(); last = 0; });
  for (const e of ["blur", "hide", "minimize"]) w.on(e, () => { left ||= Date.now(); });
  for (const e of ["focus", "show", "restore"]) w.on(e, () => { left = 0; });
  const clock = setInterval(async () => {
    const now = Date.now(), gone = left && now - left > AWAY;
    if (!loaded || now - loaded < 20_000) return;
    if (last ? !gone || last > left + AWAY && now - last < AGAIN : !left && electron.powerMonitor.getSystemIdleTime() < 3) return;
    last = now;
    await tidy(w);
    // Out of sight altogether: Windows gets the memory back, and hands out again what is really used
    if (gone && windows().every(w => w.isMinimized() || !w.isVisible())) hyper("rest", String(process.pid));
  }, 5000);
  w.on("closed", () => clearInterval(clock));
});

/* ---- Reports about the user go nowhere ---- */
const REPORTS = /^https:\/\/(?:[\w-]+\.)*(?:discord(?:app)?\.com\/(?:api\/(?:v\d+\/)?(?:science|metrics|track|typing-metrics)(?:[/?]|$)|error-reporting-proxy\/)|sentry\.io\/)/;
const WHERE = ["discord.com", "discordapp.com"].flatMap(h => ["science", "metrics", "track", "typing-metrics"].map(n => `*://*.${h}/api/*${n}*`).concat(`*://*.${h}/error-reporting-proxy/*`)).concat("*://*.sentry.io/*");
app.whenReady().then(() => {
  // A session has room for one listener, and Discord's core wants it as well
  const w = session.defaultSession.webRequest, set = w.onBeforeRequest.bind(w);
  const hear = (urls, f) => set({ urls: [...new Set([...WHERE, ...urls])] }, (d, done) => REPORTS.test(d.url) ? done({ cancel: true }) : f ? f(d, done) : done({}));
  w.onBeforeRequest = (a, b) => typeof a === "function" ? hear(["<all_urls>"], a) : hear(a?.urls ?? [], b ?? null);
  hear([], null);
  session.defaultSession.registerPreloadScript({ type: "frame", filePath: path.join(__dirname, "page.js") });
});
// Results of connection tests, packed into the names it looks up
const dns = require("dns");
for (const o of [dns, dns.promises, dns.Resolver.prototype, dns.promises.Resolver.prototype]) for (const k of Object.getOwnPropertyNames(o).filter(k => /^(resolve|lookup$)/.test(k))) {
  const was = o[k];
  o[k] = function (name, ...r) { if (!/(^|\.)dc-telemetry\.net$/i.test(name)) return was.call(this, name, ...r); const e = Object.assign(new Error("ENOTFOUND"), { code: "ENOTFOUND" }), f = r.at(-1); if (typeof f === "function") return void setImmediate(f, e); return Promise.reject(e); };
}

/* ---- Colours ---- */
const text = n => fs.readFileSync(path.join(__dirname, n), "utf8");
const mix = (a, b, p) => { const n = s => [1, 3, 5].map(i => parseInt(s.slice(i, i + 2), 16)), [x, y] = [n(a), n(b)]; return "#" + x.map((v, i) => Math.round(v * p + y[i] * (1 - p)).toString(16).padStart(2, "0")).join(""); };
/** Discord goes on believing that it is dark, so its colours for program code would be too pale on a light ground */
const CODE = { "": "ink", variable: "ink", comment: "quiet", keyword: "#a11f4b", operator: "#a11f4b", section: "#a11f4b", deletion: "#a11f4b", error: "#a11f4b", string: "#1c6b3c", regexp: "#1c6b3c", addition: "#1c6b3c", number: "#8a4300", builtin: "#7a5200", decorator: "#7a5200", title: "#3d46b8", tag: "#8b2a86", type: "#8b2a86", escape: "#8b2a86", attribute: "#14599a", bullet: "#14599a", link: "#14599a", namespace: "#14599a", property: "#0f6464" };
const code = () => `:root, .theme-dark { ${Object.entries(CODE).map(([n, c]) => `--text-code${n && `-${n}`}: ${c[0] === "#" ? c : `var(--b-${c})`} !important;`).join(" ")} }\n`;
const light = c => { const [r, g, b] = [1, 3, 5].map(i => parseInt(c.slice(i, i + 2), 16) / 255).map(v => v <= .04045 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4); return .2126 * r + .7152 * g + .0722 * b; };
/** Discord writes white on its brand colour in hundreds of places. So that colour is the accent, as dark as white needs it. */
const deep = c => { let p = 1, d = c; while (1.05 / (light(d) + .05) < 5) d = mix(c, "#000000", p -= .02); return d; };
/** As Discord writes colours it wants to see through: "235 86% 65%" */
const hsl = c => { const [r, g, b] = [1, 3, 5].map(i => parseInt(c.slice(i, i + 2), 16) / 255), hi = Math.max(r, g, b), lo = Math.min(r, g, b), d = hi - lo, l = (hi + lo) / 2; const h = !d ? 0 : hi === r ? (g - b) / d % 6 : hi === g ? (b - r) / d + 2 : (r - g) / d + 4; return `${Math.round((h * 60 + 360) % 360)} ${Math.round(d && d / (1 - Math.abs(2 * l - 1)) * 100)}% ${Math.round(l * 100)}%`; };
function design() {
  const sign = text("sign.css");
  if (!wish.design || !look.back) return sign;
  const l = look, n = [1, 3, 5].map(i => parseInt(l.accent.slice(i, i + 2), 16));
  // An accent without colour cannot mark a link or a mention
  const grey = Math.max(...n) - Math.min(...n) < 24;
  const brand = deep(l.accent);
  const v = { back: l.back, card: l.card, raised: l.raised, line: l.line, ink: l.ink, quiet: l.quiet, accent: l.accent, on: l.on, round: `${Math.max(6, l.corner)}px`, "card-round": `${Math.max(8, l.corner + 4)}px`, soft: mix(l.ink, l.quiet, .55), "accent-soft": mix(l.accent, l.back, .86), link: grey ? l.ink : l.accent, mark: grey ? (l.dark ? "#e8a33d" : "#b26a00") : l.accent, bad: l.dark ? "#f0685e" : "#c8362c", good: l.dark ? "#6fcf97" : "#1b7f45", "bad-ground": "#d83a42", "good-ground": "#23854f", brand, "brand-hsl": hsl(brand) };
  /** Discord's calls are dark in every theme, and so are the parts that lie in them */
  const call = `@call.callContainer { ${Object.entries({ back: "#0c0c0c", card: "#141414", raised: "#2a2a2a", line: "#3a3a3a", ink: "#ececec", quiet: "#969696", soft: "#c5c5c5", link: "#ececec", bad: "#f0685e", good: "#6fcf97" }).map(([k, x]) => `--b-${k}: ${x};`).join(" ")} color: var(--b-ink) !important; }\n@body.username[style*="color"] { filter: brightness(.6); }\n`;
  return `:root { ${Object.entries(v).map(([k, x]) => `--b-${k}: ${x};`).join(" ")} }\n${l.dark ? "" : code()}${text("discord.css")}${l.dark ? "" : call}${sign}`;
}
const windows = () => BrowserWindow.getAllWindows().filter(w => !w.isDestroyed());
const wear = () => { const css = design(); for (const w of windows()) w.webContents.send("hyper-design", css); };
ipcMain.on("hyper-design", e => { e.returnValue = design(); });
let soon;
fs.watch(HOME, (_, f) => { if (f === "look.json") { clearTimeout(soon); soon = setTimeout(() => { const l = read(LOOK); if (l.back) { look = l; wear(); } }, 150); } });

/* ---- The window ---- */
app.on("browser-window-created", (_, w) => {
  const title = w.setTitle;
  w.setTitle = t => title.call(w, t.replace(/Discord$/, "hCord"));
  w.setTitle(w.getTitle());
  w.setIcon(ICON);
  w.setContentProtection(wish.unseen);
});

/* ---- Our lines in the menu of Discord's own icon beside the clock ---- */
const again = () => { app.relaunch(); app.quit(); };
/** Hyper-Suite asks in its own window */
const hyper = (...words) => { if (look.program) require("child_process").spawn(look.program, ["--cord", ...words], { detached: true, stdio: "ignore" }).on("error", () => {}).unref(); };
const flip = (key, then) => () => { wish[key] = !wish[key]; save(); then(); };
const ours = () => [
  { type: "separator" },
  ...plugins ? [] : [{ label: "My voice in stereo, unfiltered (starts again, use headphones)", type: "checkbox", checked: wish.stereo, enabled: fs.existsSync(path.join(RES, "standalone_modules", "discord_voice", "stereo.js")), click: flip("stereo", again) }],
  { label: "Colours of Hyper-Suite", type: "checkbox", checked: wish.design, click: flip("design", wear) },
  { label: "Black in shared screens and screenshots", type: "checkbox", checked: wish.unseen, click: flip("unseen", () => { for (const w of windows()) w.setContentProtection(wish.unseen); }) },
  { label: "Plugins, themes and stereo (starts again)", type: "checkbox", checked: plugins, enabled: fs.existsSync(PLUGINS), click: flip("plugins", again) },
  { label: "Version", submenu: [["stable", "Stable"], ["ptb", "Public test (PTB)"], ["canary", "Canary"]].map(([id, label]) => ({ label, type: "radio", checked: wish.place === id, click: () => { if (wish.place !== id) { wish.place = id; save(); again(); } } })) },
  { label: "Reload", click: () => { for (const w of windows()) w.webContents.reload(); } },
  { label: "Sign out and erase everything here", click: () => hyper("forget") },
];
/** Ours instead of Discord's, with a red dot when something is unread. Muted, deafened and speaking keep their pictures. */
let dot;
const face = f => {
  if (typeof f !== "string" || /(muted|deafened|speaking)/.test(path.basename(f))) return f;
  if (!path.basename(f).includes("unread")) return ICON;
  if (dot) return dot;
  const n = 32, b = nativeImage.createFromPath(ICON).resize({ width: n, height: n }).toBitmap();
  for (let y = 0; y < n; y++) for (let x = 0; x < n; x++) if (Math.hypot(x - 23.5, y - 23.5) < 8) b.set([0x3f, 0x43, 0xed, 0xff], (y * n + x) * 4);
  return dot = nativeImage.createFromBitmap(b, { width: n, height: n });
};
const called = t => t?.replace(/\bDiscord\b/g, "hCord");
/** Without the number of Discord's own icon: Windows gives that to one program only */
function Icon(image) {
  const t = new Tray(face(image)), menu = t.setContextMenu, picture = t.setImage, tip = t.setToolTip;
  t.setImage = i => picture.call(t, face(i));
  t.setToolTip = s => tip.call(t, called(s));
  t.setContextMenu = m => menu.call(t, m && Menu.buildFromTemplate([
    // hCord is not renewed by Discord's updater
    ...m.items.filter(i => !/check for updates/i.test(i.label)).map((i, n) => ({ label: called(i.label), type: i.type, role: i.role, checked: i.checked, enabled: i.enabled, visible: i.visible, click: i.click, icon: n ? i.icon : undefined })), ...ours()]));
  return t;
}
const own = require.cache[require.resolve("electron")];
delete own.exports;
// Reports of crashes are blocked above, so the program that writes them is not needed either
own.exports = { ...electron, Tray: Icon, crashReporter: { start() {}, getParameters: () => ({}), addExtraParameter() {}, removeExtraParameter() {}, getLastCrashReport: () => null, getUploadedReports: () => [], getUploadToServer: () => false, setUploadToServer() {} } };

/* ---- Start with Windows: through Hyper-Suite, which brings the newest version ---- */
const entry = s => ({ path: look.program, name: "hCord", args: ["--cord", ...(s?.get("START_MINIMIZED", false) ? ["--start-minimized"] : [])] });
const Module = require("module"), load = Module._load;
Module._load = function (name, ...r) {
  const m = load.call(this, name, ...r);
  if (name !== "discord_desktop_core") return m;
  return { ...m, startup: b => { const s = b.appSettings.getSettings(), set = (on, done) => { if (look.program) app.setLoginItemSettings({ openAtLogin: on, ...entry(s) }); done?.(); }; return m.startup({ ...b, autoStart: { install: d => set(true, d), uninstall: d => set(false, d), update: d => d?.(), isInstalled: d => d(!!look.program && app.getLoginItemSettings(entry(s)).executableWillLaunchAtLogin) } }); } };
};
app.setAppPath(path.join(RES, "_app.asar"));
// The plugins put themselves in front of Discord in the same way, and hand over to the same file
if (plugins) require(PLUGINS); else require("../_app.asar");
