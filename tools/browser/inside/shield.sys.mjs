// uBlock Origin and Privacy Badger come from Mozilla's store, once somebody has said yes to them. Taken out by the user, they stay out.
import { get, set } from "resource://bloat/store.sys.mjs";
import { wrong } from "resource://bloat/problems.sys.mjs";
import { setTimeout } from "resource://gre/modules/Timer.sys.mjs";
const lazy = {};
ChromeUtils.defineESModuleGetters(lazy, { AddonManager: "resource://gre/modules/AddonManager.sys.mjs", ExtensionPermissions: "resource://gre/modules/ExtensionPermissions.sys.mjs" });
const from = n => `https://addons.mozilla.org/firefox/downloads/latest/${n}/latest.xpi`;
/** By the names of the choices in `asks.sys.mjs` */
const EACH = {
  blocker: { name: "uBlock Origin", id: "uBlock0@raymondhill.net", from: from("ublock-origin"), given: "bloat.shield.given" },
  badger: { name: "Privacy Badger", id: "jid1-MnnxcxisBPnSXQ@jetpack", from: from("privacy-badger17"), given: "bloat.badger.given" },
};
export const Shield = {
  begin() { return Promise.all(Object.keys(EACH).map(n => this.one(n))); },
  async one(which) {
    const { name, id, given } = EACH[which], ask = "asks." + which;
    if (!get(ask)) return;
    const a = await lazy.AddonManager.getAddonByID(id);
    if (a) { Services.prefs.setBoolPref(given, true); return; }
    if (Services.prefs.getBoolPref(given, false)) return set(ask, false);
    // Without the internet it is tried again a little later, and at the next start
    for (const wait of [0, 20_000, 120_000]) { await new Promise(r => setTimeout(r, wait)); if (!get(ask)) return; try { await this.load(EACH[which]); return; } catch (e) { wrong(name, e); } }
  },
  /** Somebody has just said yes or no. Switched off it asks for nothing any more, and its settings stay. */
  async wear(which, on) {
    const a = await lazy.AddonManager.getAddonByID(EACH[which].id);
    if (a) return on ? a.enable() : a.disable();
    if (on) { Services.prefs.clearUserPref(EACH[which].given); await this.one(which); }
  },
  async load({ id, from, given }) {
    await lazy.ExtensionPermissions.add(id, { permissions: ["internal:privateBrowsingAllowed"], origins: [], data_collection: [] });
    const i = await lazy.AddonManager.getInstallForURL(from, { telemetryInfo: { source: "internal" } });
    // Only what Mozilla has signed for this name
    const a = await new Promise((yes, no) => { i.addListener({ onDownloadEnded: x => { if (x.addon?.id !== id || x.addon.signedState <= lazy.AddonManager.SIGNEDSTATE_MISSING) { no(new Error("this is something else")); return false; } }, onInstallEnded: (x, a) => yes(a), onDownloadFailed: x => no(new Error("download " + x.error)), onInstallFailed: x => no(new Error("install " + x.error)), onInstallCancelled: () => no(new Error("cancelled")) }); i.install(); });
    if (a.userDisabled) await a.enable();
    Services.prefs.setBoolPref(given, true);
  },
};
