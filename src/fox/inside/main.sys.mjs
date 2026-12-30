// Starts everything of BloatBrowser inside the engine. Each part is a file of its own and only loads when it is needed.
import { wrong } from "resource://bloat/problems.sys.mjs";
import { Guard } from "resource://bloat/guard.sys.mjs";
import { Pretend } from "resource://bloat/pretend.sys.mjs";
import { Spaces } from "resource://bloat/spaces.sys.mjs";
import { Identity } from "resource://bloat/identity.sys.mjs";
import { Alarms } from "resource://bloat/alarms.sys.mjs";
import { Hyper } from "resource://bloat/hyper.sys.mjs";
import { Words } from "resource://bloat/words.sys.mjs";
import { Logins } from "resource://bloat/logins.sys.mjs";
import { Cord } from "resource://bloat/cord.sys.mjs";
import { Shield } from "resource://bloat/shield.sys.mjs";
import { Undo } from "resource://bloat/undo.sys.mjs";
import { Gestures } from "resource://bloat/gestures.sys.mjs";
import { Remind } from "resource://bloat/remind.sys.mjs";
import { Focus, Night, Old, Simple } from "resource://bloat/focus.sys.mjs";
import { Sync } from "resource://bloat/sync.sys.mjs";
import { watch } from "resource://bloat/store.sys.mjs";
import { Crash } from "resource://bloat/crash.sys.mjs";
import { Limits } from "resource://bloat/limits.sys.mjs";
import { System } from "resource://bloat/system.sys.mjs";
import { Look } from "resource://bloat/look.sys.mjs";
import { Cookies } from "resource://bloat/cookies.sys.mjs";
import { Windows } from "resource://bloat/windows.sys.mjs";

const part = (name, f) => { try { const r = f(); r?.catch?.(e => wrong(name, e)); } catch (e) { wrong(name, e); } };

/** While the engine reads its settings: only what cannot wait. The settings of the user are not there yet. */
export function begin() {
  // The name of the engine's maker is not ours to use
  part("name", () => L10nRegistry.getInstance().registerSources([new L10nFileSource("bloat", "app", ["en-US"], "resource://bloat/l10n/")]));
  // Before the engine starts its helpers, so that they are in it as well
  part("processor", () => System.job());
  if (Cord.is()) part("cord", () => Cord.early());
  // Before anybody asks for a cookie
  part("cookies", () => Cookies.open());
  const o = { observe() { Services.obs.removeObserver(o, "final-ui-startup"); rest(); } };
  Services.obs.addObserver(o, "final-ui-startup");
}

function rest() {
  part("limit", () => System.limit());
  part("crash", () => Crash.begin());
  part("look", () => Look.begin());
  part("page", () => ChromeUtils.registerWindowActor("BloatPage", { parent: { esModuleURI: "resource://bloat/actors/BloatPageParent.sys.mjs" }, child: { esModuleURI: "resource://bloat/actors/BloatPageChild.sys.mjs", events: { DOMWindowCreated: {}, DOMContentLoaded: {}, input: { capture: true }, change: { capture: true }, submit: { capture: true }, click: { capture: true }, pagehide: {} } }, matches: ["https://*/*", "http://*/*", "file:///*"], allFrames: true, messageManagerGroups: ["browsers"] }));
  part("cookies", () => Cookies.begin());
  part("words", () => Words.begin());
  // The same engine with another profile, and a window that only shows Discord or Telegram
  if (Cord.is()) return cord();
  part("logins", () => Logins.begin());
  part("guard", () => Guard.begin());
  part("pretend", () => Pretend.begin());
  part("spaces", () => Spaces.begin());
  part("identity", () => Identity.begin());
  part("alarms", () => Alarms.begin());
  part("focus", () => Focus.begin());
  watch(n => { if (n.startsWith("night.")) part("night", () => Night.wear()); if (n === "simple") part("simple", () => Simple.wear()); if (n === "old") part("old", () => Old.set(Services.prefs.getBoolPref("bloat.old", false))); });
  let first = true;
  Services.obs.addObserver(win => {
    part("window", () => Windows.dress(win));
    part("hyper", () => Hyper.dress(win));
    part("alarms", () => Alarms.dress(win));
    part("identity", () => Identity.dress(win));
    part("gestures", () => Gestures.dress(win));
    part("night", () => Night.wear());
    if (Services.prefs.getBoolPref("bloat.simple", false)) win.document.documentElement.setAttribute("bloat-simple", "");
    if (!first) return;
    first = false;
    part("limits", () => Limits.begin());
    part("shield", () => Shield.begin(win));
    part("undo", () => Undo.begin());
    part("night", () => Night.begin());
    part("remind", () => Remind.begin());
    part("sync", () => Sync.begin());
    part("old permissions", async () => { await new Promise(r => win.setTimeout(r, 60_000)); await ChromeUtils.importESModule("resource://bloat/acts.sys.mjs").Acts.expire(); });
    part("bring", async () => (await ChromeUtils.importESModule("resource://bloat/bring.sys.mjs")).Bring.old(win));
  }, "browser-delayed-startup-finished");
}

function cord() {
  if (Cord.page.id === "gram") part("page of Telegram", () => ChromeUtils.registerWindowActor("BloatGram", { parent: { esModuleURI: "resource://bloat/actors/BloatCordParent.sys.mjs" }, child: { esModuleURI: "resource://bloat/actors/BloatGramChild.sys.mjs", events: { DOMWindowCreated: {}, DOMContentLoaded: {} } }, matches: ["https://web.telegram.org/*"], messageManagerGroups: ["browsers"] }));
  else part("page of Discord", () => ChromeUtils.registerWindowActor("BloatCord", { parent: { esModuleURI: "resource://bloat/actors/BloatCordParent.sys.mjs" }, child: { esModuleURI: "resource://bloat/actors/BloatCordChild.sys.mjs", events: { DOMWindowCreated: {}, DOMContentLoaded: {} } }, matches: ["https://discord.com/*", "https://ptb.discord.com/*", "https://canary.discord.com/*"], messageManagerGroups: ["browsers"] }));
  part("cord", () => Cord.begin());
  Services.obs.addObserver(win => { part("window", () => Windows.icon(win, Cord.page.icon)); part("cord", () => Cord.dress(win)); }, "browser-delayed-startup-finished");
}
