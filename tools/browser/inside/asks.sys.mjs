// What the browser may ask the internet for by itself. Everything is off until the user switches it on. This is the one list of it: the first page, the settings and the glass box show what stands here, and requests go by it.
import { get, set, watch } from "resource://bloat/store.sys.mjs";
import { Net } from "resource://bloat/net.sys.mjs";
import { System } from "resource://bloat/system.sys.mjs";
import { wrong } from "resource://bloat/problems.sys.mjs";
const lazy = {};
ChromeUtils.defineESModuleGetters(lazy, { GMPInstallManager: "resource://gre/modules/GMPInstallManager.sys.mjs", Windows: "resource://bloat/windows.sys.mjs", SessionStore: "resource:///modules/sessionstore/SessionStore.sys.mjs", Shield: "resource://bloat/shield.sys.mjs", Others: "resource://bloat/others.sys.mjs", RemoteSettings: "resource://services-settings/remote-settings.sys.mjs", Utils: "resource://services-settings/Utils.sys.mjs" });
const P = Services.prefs, DNS = "https://dns.quad9.net/dns-query";
/** `hosts`: what belongs to it. `prefs`: how the engine has to be set, first off, then on. `good`: what most people want. */
export const ASKS = {
  lists: { title: "Lists of revoked certificates and harmful extensions", about: "From Mozilla, once a day. Sent: the version of the engine and which lists are here already. Without them the browser does not notice a stolen certificate. Trackers are known from here too", good: true, hosts: /(^|\.)(settings\.services\.mozilla\.com|(content-signature-2|firefox-settings-attachments)\.cdn\.mozilla\.net|shavar\.services\.mozilla\.com)$/, prefs: [] },
  harmful: { title: "Lists of harmful sites", about: "From Google, about twice an hour. Compared on this PC. Sent: which list is here already, and if an address looks like one of them, the first letters of its checksum", good: true, hosts: /(^|\.)safebrowsing\.(googleapis|google)\.com$/, prefs: [["browser.safebrowsing.malware.enabled", false, true], ["browser.safebrowsing.phishing.enabled", false, true], ["browser.safebrowsing.downloads.enabled", false, true]] },
  blocker: { title: "Block ads and trackers with uBlock Origin", about: "Downloaded once from addons.mozilla.org, 4 MB. It gets new lists every few days from the people who make them, on GitHub and other servers. Sent: nothing about you", good: true, hosts: /^$/, prefs: [] },
  addons: { title: "Newer versions of extensions", about: "Asks addons.mozilla.org once a day. Sent: names and versions of your extensions", good: true, hosts: /^(versioncheck(-bg)?|services)\.addons\.mozilla\.org$/, prefs: [["extensions.update.enabled", false, true]] },
  badger: { title: "Privacy Badger as a second net", about: "Made by the EFF. Finds trackers by what they do, and replaces buttons of social networks. uBlock Origin stops most of them already. Downloaded once from addons.mozilla.org, 3 MB. It asks eff.org once a day for its list. Sent: nothing about you", good: false, hosts: /^$/, prefs: [] },
  names: { title: "Look up names of sites encrypted", about: "Quad9 in Switzerland gets the names of the sites you open, instead of whoever carries your internet. Off: as Windows does it", good: false, hosts: /^dns\.quad9\.net$/, prefs: [] },
  films: { title: "Protected videos", about: "Netflix, Disney+ and others need a part made by Google. It is downloaded from Google, and Mozilla is asked once a day for a newer one. Sent to Mozilla: the exact version of Windows. A site that needs it asks as well", good: false, hosts: /^(aus5\.mozilla\.org|update\.googleapis\.com)$|(^|\.)gvt1\.com$|^www\.google\.com$/, prefs: [["media.eme.enabled", false, true], ["media.gmp-widevinecdm.enabled", false, true]] },
  calls: { title: "Video calls in H.264", about: "Some calls need a part made by Cisco for that. It is downloaded from Cisco, and Mozilla is asked once a day for a newer one. Sent to Mozilla: the exact version of Windows", good: false, hosts: /^(aus5\.mozilla\.org|ciscobinary\.openh264\.org)$/, prefs: [["media.gmp-gmpopenh264.enabled", false, true]] },
  files: { title: "Ask Google about programs you download", about: "Sent: name, address and checksum of the file, and who has signed it", good: false, hosts: /^sb-ssl\.google\.com$/, prefs: [["browser.safebrowsing.downloads.remote.enabled", false, true]] },
};
/** Newer versions of the engine are loaded by Hyper, so this choice lies in a file beside the profile */
const NEWER = "updates.txt";
export const Asks = {
  newer() { try { return System.readHome(NEWER).trim() !== "off"; } catch { return true; } },
  setNewer(on) { System.writeHome(NEWER, on ? "on" : "off"); },
  /** The first page, until somebody has chosen. And a word about an engine that has got old. */
  async first(win) {
    // Before that the engine puts its first page into whatever tab is in front
    await lazy.SessionStore.promiseAllWindowsRestored;
    if (!get("asks.done")) { win.gBrowser.selectedTab = win.gBrowser.addTrustedTab("chrome://bloat/content/first.html"); return; }
    const box = win.gNotificationBox;
    // Once, for those who had the browser before it asked
    if (this.was) await box.appendNotification("bloat-asks", { label: "You can now choose what hBrowser asks the internet for by itself, like lists of harmful sites and encrypted names. All of it is on, as it was until now.", priority: box.PRIORITY_INFO_HIGH }, [{ label: "Choose", callback: () => lazy.Windows.own(win, "chrome://bloat/content/settings.html#asks") }]);
    // Mozilla makes a new one every four weeks. Much older although it may be renewed: something is in the way, and nobody has said so
    if (this.age() < (this.newer() ? 60 : 45)) return;
    await box.appendNotification("bloat-age", { label: `The engine is ${this.age()} days old, and holes in it get known with time. ${this.newer() ? "A newer one should be there at the next start. If you read this again, it could not be loaded." : "You have switched its updates off."}`, priority: box.PRIORITY_WARNING_MEDIUM }, [{ label: "Look for a newer one", callback: () => { try { lazy.Others.hyper("--web", "renew", "now"); } catch (e) { wrong("newer engine", e); } } }]);
  },
  /** Days since Mozilla has built it, read from its number: 20261202012535 */
  age(now = Date.now(), n = Services.appinfo.appBuildID) { return Math.floor((now - Date.UTC(+n.slice(0, 4), +n.slice(4, 6) - 1, +n.slice(6, 8))) / 864e5); },
  /** What somebody has asked for by hand may go out, also while the daily look is off */
  byHand: r => r.host === "services.addons.mozilla.org" && /\/language-tools\//.test(r.uri.filePath),
  begin() {
    // One who had the browser before it asked keeps what it did then
    if (!get("asks.done") && P.getBoolPref("bloat.shield.given", false)) this.before();
    for (const n of Object.keys(ASKS)) this.wear(n);
    // The engine looks here before each of its lists
    Object.defineProperty(lazy.Utils, "shouldSkipRemoteActivity", { get: () => !get("asks.lists"), configurable: true });
    Net.rules.unshift(Object.assign(r => this.stop(r), { always: true }));
    watch(n => { if (n.startsWith("asks.") && ASKS[n.slice(5)]) this.wear(n.slice(5), true); });
    // The engine has a question of its own when a page needs the part for films
    P.addObserver("media.eme.enabled", () => { const on = P.getBoolPref("media.eme.enabled", false); if (on !== get("asks.films")) set("asks.films", on); });
  },
  was: false,
  before() { this.was = true; for (const n of Object.keys(ASKS)) if (n !== "badger") set("asks." + n, true); if (!P.prefHasUserValue("network.trr.mode")) P.setIntPref("network.trr.mode", 2); set("asks.done", true); },
  stop(r) { if (!r.own) return null; const l = Object.keys(ASKS).filter(n => ASKS[n].hosts.test(r.host)); return l.length && !l.some(n => get("asks." + n)) && !this.byHand(r) ? { stop: "Not switched on" } : null; },
  /** `now`: somebody has just changed it */
  wear(n, now = false) {
    const on = get("asks." + n);
    for (const [p, off, yes] of ASKS[n].prefs) { const v = on ? yes : off; if (P.getBoolPref(p, !v) !== v) P.setBoolPref(p, v); }
    // Films and calls have the parts of others in common
    const parts = get("asks.films") || get("asks.calls");
    if (P.getBoolPref("media.gmp-manager.updateEnabled", !parts) !== parts) P.setBoolPref("media.gmp-manager.updateEnabled", parts);
    if (!now) return;
    if (n === "calls" && on) { for (const p of ["lastCheck", "lastEmptyCheck"]) P.clearUserPref("media.gmp-manager." + p); new lazy.GMPInstallManager().simpleCheckAndInstall().catch(e => wrong("H.264", e)); }
    // Another service of the user stays
    if (n === "names") { if (!on) P.setIntPref("network.trr.mode", 5); else if (P.getIntPref("network.trr.mode", 5) === 5) { P.setStringPref("network.trr.uri", DNS); P.setStringPref("network.trr.custom_uri", DNS); P.setIntPref("network.trr.mode", 2); } }
    if (n === "blocker" || n === "badger") lazy.Shield.wear(n, on).catch(e => wrong(n, e));
    if (n === "lists" && on) lazy.RemoteSettings.pollChanges({ trigger: "timer" }).catch(e => wrong("lists", e));
  },
};
