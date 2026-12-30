// What a site is told instead of the truth. The part of the engine that finds places stays locked off, also here: a page that asks gets an answer that only holds the numbers the user typed in.
import { get, watch } from "resource://bloat/store.sys.mjs";
const P = Services.prefs;
export const place = s => { const m = /^\s*(-?\d{1,2}(?:\.\d+)?)\s*[,;\s]\s*(-?\d{1,3}(?:\.\d+)?)\s*$/.exec(s ?? ""); return m && Math.abs(+m[1]) <= 90 && Math.abs(+m[2]) <= 180 ? [+m[1], +m[2]] : null; };
export const Pretend = {
  begin() { this.wear(); watch(n => { if (["pretend.place", "pretend.at", "pretend.devices"].includes(n)) this.wear(); }); },
  wear() {
    P.setBoolPref("media.navigator.streams.fake", get("pretend.devices"));
    // Processes of pages see no settings that are text
    const at = place(get("pretend.at"));
    for (const [n, v] of [["lat", at?.[0]], ["lng", at?.[1]]]) at ? P.setIntPref("bloat.pretend." + n, Math.round(v * 1e4)) : P.clearUserPref("bloat.pretend." + n);
    // Sites that look first whether they may ask
    P.unlockPref("permissions.default.geo");
    P.getDefaultBranch("").setIntPref("permissions.default.geo", get("pretend.place") ? 0 : 2);
    P.lockPref("permissions.default.geo");
  },
};
/** Puts a made-up `navigator.geolocation` into the window of a page, before its first script */
export const answer = (window, [latitude, longitude], later) => {
  const W = window.wrappedJSObject;
  if (!window.isSecureContext || !W?.Navigator) return;
  const out = f => Cu.exportFunction(f, W), geo = Cu.createObjectIn(W), on = new Map();
  let next = 0;
  const say = ok => { if (typeof ok === "function") ok(Cu.cloneInto({ coords: { latitude, longitude, accuracy: 40, altitude: null, altitudeAccuracy: null, heading: null, speed: null }, timestamp: Date.now() }, W)); };
  for (const [n, f] of Object.entries({
    getCurrentPosition: ok => { later(() => say(ok), 180); },
    watchPosition: ok => { const id = ++next; on.set(id, true); later(() => on.has(id) && say(ok), 180); return id; },
    clearWatch: id => { on.delete(id); },
  })) Object.defineProperty(geo, n, { value: out(f), enumerable: true });
  Object.defineProperty(W.Navigator.prototype, "geolocation", { get: out(() => geo), enumerable: true, configurable: true });
};
