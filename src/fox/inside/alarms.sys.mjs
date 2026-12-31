// Warns before something happens: a site that only looks like one you know, a download in disguise, a command somebody wants to slip into the clipboard.
import { get } from "resource://bloat/store.sys.mjs";
import { siteOf } from "resource://bloat/net.sys.mjs";
import { wrong } from "resource://bloat/problems.sys.mjs";
const lazy = {};
ChromeUtils.defineESModuleGetters(lazy, { PlacesUtils: "resource://gre/modules/PlacesUtils.sys.mjs", Downloads: "resource://gre/modules/Downloads.sys.mjs", Others: "resource://bloat/others.sys.mjs" });
/** Those that are imitated most */
const KNOWN = "paypal.com amazon.com amazon.de google.com microsoft.com live.com office.com apple.com icloud.com facebook.com instagram.com whatsapp.com netflix.com spotify.com steampowered.com steamcommunity.com discord.com discordapp.com epicgames.com riotgames.com roblox.com twitch.tv youtube.com twitter.com linkedin.com github.com dropbox.com adobe.com ebay.com ebay.de coinbase.com binance.com kraken.com blockchain.com metamask.io trezor.io ledger.com revolut.com wise.com n26.com klarna.com dhl.com dhl.de fedex.com ups.com usps.com sparkasse.de postbank.de commerzbank.de deutsche-bank.de ing.de comdirect.de volksbank.de chase.com bankofamerica.com wellsfargo.com telegram.org signal.org proton.me mullvad.net brave.com mozilla.org opera.com yahoo.com reddit.com tiktok.com booking.com airbnb.com".split(" ");
/** Letters that look alike become one */
const TWINS = [[/rn/g, "m"], [/vv/g, "w"], [/cl/g, "d"], [/[0οоօ]/g, "o"], [/[1lіı|!]/g, "i"], [/[3е]/g, "e"], [/[4а@]/g, "a"], [/[5ѕ$]/g, "s"], [/[7]/g, "t"], [/[8]/g, "b"], [/[рρ]/g, "p"], [/[сϲ]/g, "c"], [/[уү]/g, "y"], [/[хх]/g, "x"], [/[-_.]/g, ""]];
export const bare = s => { let t = s.toLowerCase(); try { t = Services.io.newURI("https://" + s).displayHost; } catch {} t = t.normalize("NFKD").replace(/[\u0300-\u036f]/g, ""); for (const [a, b] of TWINS) t = t.replace(a, b); return t; };
/** How many letters have to change, swapped neighbours count once */
export const apart = (a, b) => { if (Math.abs(a.length - b.length) > 2) return 9; const d = Array.from({ length: a.length + 1 }, (_, i) => [i, ...Array(b.length).fill(0)]); for (let j = 1; j <= b.length; j++) d[0][j] = j; for (let i = 1; i <= a.length; i++) for (let j = 1; j <= b.length; j++) { d[i][j] = Math.min(d[i - 1][j] + 1, d[i][j - 1] + 1, d[i - 1][j - 1] + (a[i - 1] === b[j - 1] ? 0 : 1)); if (i > 1 && j > 1 && a[i - 1] === b[j - 2] && a[i - 2] === b[j - 1]) d[i][j] = Math.min(d[i][j], d[i - 2][j - 2] + 1); } return d[a.length][b.length]; };
const label = s => s.split(".")[0];
/** The site that `s` imitates, if it does */
export const imitates = (s, known) => {
  if (!s || known.includes(s) || !s.includes(".")) return null;
  const own = label(s), raw = bare(own);
  for (const k of known) {
    const l = label(k), b = bare(l);
    if (l.length < 4 || own === l) continue;
    if (raw === b) return k;
    if (l.length >= 6 && apart(raw, b) === 1) return k;
    // paypal-login.example, secure-paypal.example
    if (l.length >= 5 && new RegExp(`(^|-)${l}(-|$)`).test(own) && /login|signin|secure|verify|account|support|service|update|konto|sicher|anmeld|bonus|gift|free|help|wallet|billing/.test(own)) return k;
  }
  return null;
};
const RUNS = "exe|scr|com|pif|bat|cmd|ps1|vbs|vbe|js|jse|wsf|wsh|hta|msi|msix|appx|cpl|jar|lnk|reg|iso|img|vhd|dll|scf|url|application|gadget", PAPERS = "pdf|docx?|xlsx?|pptx?|jpe?g|png|gif|webp|mp[34]|mkv|avi|mov|txt|rtf|odt|zip|rar|7z|csv|html?";
/** What is wrong with the name of a download */
export const disguised = n => {
  if (/[\u202a-\u202e\u2066-\u2069]/.test(n)) return "Its name is written backwards in part, to hide what it is";
  if (new RegExp(`\\.(${PAPERS})[\\s._]*\\.(${RUNS})$`, "i").test(n)) return "It calls itself a document, but it is a program";
  if (new RegExp(`\\s{5,}\\.?(${RUNS})$|\\.\\S*\\s{5,}\\S*\\.(${RUNS})$`, "i").test(n)) return "Its real ending is hidden behind empty space";
  return null;
};
/** Commands that pages want people to paste into Win + R or a terminal */
export const command = t => /\b(powershell|pwsh|mshta|cmd(\.exe)?\s*\/[ck]|rundll32|regsvr32|certutil|bitsadmin|wscript|cscript|msiexec|curl(\.exe)?\s.*\|\s*(iex|sh|bash|cmd)|wget\s.*\|\s*(sh|bash)|Invoke-(Expression|WebRequest|RestMethod)|\biex\b|DownloadString|FromBase64String|-enc(odedcommand)?\s+[A-Za-z0-9+/=]{20,}|base64\s+-d|osascript)\b/i.test(t);
export const Alarms = {
  asked: new Set(), often: [], time: 0,
  begin() { this.downloads().catch(e => wrong("downloads", e)); },
  /** Known ones, and those the user opens most */
  async known() {
    if (Date.now() - this.time > 3600_000) { this.time = Date.now(); try { const db = await lazy.PlacesUtils.promiseDBConnection(), r = await db.executeCached("SELECT url FROM moz_places WHERE visit_count > 8 AND typed > 0 ORDER BY frecency DESC LIMIT 60"); this.often = r.map(x => siteOf(x.getResultByIndex(0))).filter(Boolean); } catch {} }
    return [...KNOWN, ...this.often];
  },
  dress(w) {
    w.gBrowser.addTabsProgressListener({ onLocationChange: (b, p, r, u, f) => { if (p.isTopLevel && !(f & Ci.nsIWebProgressListener.LOCATION_CHANGE_SAME_DOCUMENT) && /^https?$/.test(u.scheme)) this.look(w, b, u).catch(e => wrong("lookalike", e)); } });
  },
  async look(w, b, u) {
    if (!get("safe.lookalike")) return;
    const s = siteOf(u.spec), like = imitates(s, await this.known());
    if (!like || this.asked.has(s) || siteOf(b.currentURI.spec) !== s) return;
    const box = w.gBrowser.getNotificationBox(b);
    if (box.getNotificationWithValue("bloat-lookalike")) return;
    await box.appendNotification("bloat-lookalike", { label: `This is ${s}, not ${like}. Somebody may want your sign-in.`, priority: box.PRIORITY_CRITICAL_HIGH }, [{ label: `Go to ${like}`, callback: () => { w.gBrowser.getTabForBrowser(b) && b.fixupAndLoadURIString("https://" + like, { triggeringPrincipal: Services.scriptSecurityManager.getSystemPrincipal() }); } }, { label: "It is right", callback: () => { this.asked.add(s); } }]);
  },
  async downloads() {
    const l = await lazy.Downloads.getList(lazy.Downloads.ALL);
    await l.addView({ onDownloadAdded: d => this.file(d).catch(e => wrong("download", e)), onDownloadChanged: d => this.blocked(d).catch(e => wrong("download", e)) });
  },
  /** Windows may keep the browser from writing into Documents or Pictures, and only says that it did not work */
  async blocked(d) {
    if (!d.error?.becauseTargetFailed || d.bloatTold || !lazy.Others.guarded()) return;
    d.bloatTold = true;
    const w = Services.wm.getMostRecentWindow("navigator:browser"), box = w?.gBrowser.getNotificationBox();
    if (!box || box.getNotificationWithValue("bloat-blocked")) return;
    await box.appendNotification("bloat-blocked", { label: `${PathUtils.filename(d.target.path).replace(/[\u202a-\u202e\u2066-\u2069]/g, "").slice(0, 80)} was not saved. Windows Security may be blocking this folder for hBrowser.`, priority: box.PRIORITY_WARNING_HIGH }, [{ label: "Allow it in Hyper", callback: () => { try { lazy.Others.hyper("system"); } catch (e) { wrong("hyper", e); } } }]);
  },
  async file(d) {
    if (!get("safe.downloads") || d.stopped && !d.startTime) return;
    const n = PathUtils.filename(d.target.path), why = disguised(n);
    if (!why || d.bloatSeen) return;
    d.bloatSeen = true;
    const w = Services.wm.getMostRecentWindow("navigator:browser");
    // Until somebody has decided it is not there
    await d.cancel(); await d.removePartialData();
    const p = Services.prompt, go = p.confirmEx(w, "This download is in disguise", `${n.replace(/[\u202a-\u202e\u2066-\u2069]/g, "⟲").slice(0, 160)}\n\n${why}. It was stopped.`, p.BUTTON_POS_0 * p.BUTTON_TITLE_IS_STRING + p.BUTTON_POS_1 * p.BUTTON_TITLE_IS_STRING + p.BUTTON_POS_0_DEFAULT, "Delete it", "Load it anyway", null, null, {});
    if (go === 1) await d.start(); else { const l = await lazy.Downloads.getList(lazy.Downloads.ALL); await l.remove(d); }
  },
};
