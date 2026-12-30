// uBlock Origin comes from Mozilla's store on the first start. Taken out by the user, it stays out.
import { wrong } from "resource://bloat/problems.sys.mjs";
const lazy = {};
ChromeUtils.defineESModuleGetters(lazy, { AddonManager: "resource://gre/modules/AddonManager.sys.mjs", ExtensionPermissions: "resource://gre/modules/ExtensionPermissions.sys.mjs" });
const ID = "uBlock0@raymondhill.net", FROM = "https://addons.mozilla.org/firefox/downloads/latest/ublock-origin/latest.xpi", GIVEN = "bloat.shield.given";
export const Shield = {
  async begin(win) {
    if (Services.prefs.getBoolPref(GIVEN, false)) return;
    if (await lazy.AddonManager.getAddonByID(ID)) { Services.prefs.setBoolPref(GIVEN, true); return; }
    // Without the internet it is tried again a little later, and at the next start
    for (const wait of [0, 20_000, 120_000]) { await new Promise(r => win.setTimeout(r, wait)); try { await this.load(); return; } catch (e) { wrong("uBlock Origin", e); } }
  },
  async load() {
    await lazy.ExtensionPermissions.add(ID, { permissions: ["internal:privateBrowsingAllowed"], origins: [], data_collection: [] });
    const i = await lazy.AddonManager.getInstallForURL(FROM, { telemetryInfo: { source: "internal" } });
    // Only what Mozilla has signed for this name
    const a = await new Promise((yes, no) => { i.addListener({ onDownloadEnded: x => { if (x.addon?.id !== ID || x.addon.signedState <= lazy.AddonManager.SIGNEDSTATE_MISSING) { no(new Error("this is something else")); return false; } }, onInstallEnded: (x, a) => yes(a), onDownloadFailed: x => no(new Error("download " + x.error)), onInstallFailed: x => no(new Error("install " + x.error)), onInstallCancelled: () => no(new Error("cancelled")) }); i.install(); });
    if (a.userDisabled) await a.enable();
    Services.prefs.setBoolPref(GIVEN, true);
  },
};
