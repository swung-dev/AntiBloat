// Settings of BloatBrowser are prefs that begin with "bloat."
export const USUAL = {
  "limits.on": true, "limits.memory": 1200, "limits.tabs": 10, "limits.idle": 15, "limits.cpu": 0, "limits.show": true, "limits.tidy": true,
  "privacy.level": 0, "privacy.forget": false, "privacy.kept": "[]", "privacy.leak": true, "privacy.straight": true, "privacy.home": true, "privacy.embeds": false, "privacy.photos": true, "privacy.expire": true, "privacy.vpn": false, "privacy.streamer": false, "privacy.streamer.auto": true,
  "pretend.place": false, "pretend.at": "52.5200, 13.4050", "pretend.devices": false, "pretend.clipboard": false,
  "mail.pattern": "", "panic.on": true, "panic.lock": true,
  "id.level": 1, "id.as": "", "id.zone": "", "id.language": "",
  "safe.lookalike": true, "safe.clipboard": true, "safe.downloads": true, "safe.logins": true, "safe.cookies": true, "safe.signin": true, "hyper.hide": true, "hyper.lock": 5,
  "texts": true, "read.on": false, "gestures": true, "peek": true, "simple": false, "old": false,
  "night.on": false, "night.from": "21:00", "night.to": "06:30", "night.strength": 40, "sync.folder": "", "sync.last": 0,
  "look.follow": true, "start.tiles": true, "start.clock": false,
};
const kind = v => typeof v === "boolean" ? "Bool" : typeof v === "number" ? "Int" : "String";
export const get = n => { const u = USUAL[n]; return Services.prefs[`get${kind(u)}Pref`]("bloat." + n, u); };
export const set = (n, v) => Services.prefs[`set${kind(USUAL[n])}Pref`]("bloat." + n, v);
/** Calls `f` with the name whenever one of ours changes */
export const watch = f => { const o = { observe: (s, t, n) => f(n.slice(6)) }; Services.prefs.addObserver("bloat.", o); return () => Services.prefs.removeObserver("bloat.", o); };
/** The window something belongs to. The engine has renamed this once already. */
export const windowOf = n => n.documentGlobal ?? n.ownerGlobal ?? n.ownerDocument?.defaultView;
/** The folder above the profile, shared with AntiBloat */
export const home = () => PathUtils.parent(PathUtils.profileDir);
