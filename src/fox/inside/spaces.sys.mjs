// Spaces: each with sign-ins of its own, and if wanted with a way out of its own and a VPN lock.
import { Vpn } from "resource://bloat/vpn.sys.mjs";
const lazy = {};
ChromeUtils.defineESModuleGetters(lazy, { ContextualIdentityService: "resource://gre/modules/ContextualIdentityService.sys.mjs" });
const S = Cc["@mozilla.org/network/protocol-proxy-service;1"].getService(Ci.nsIProtocolProxyService);
const I = () => lazy.ContextualIdentityService;
/** "socks5://10.64.0.1:1080" */
export const way = s => { const m = /^(socks5|socks4|http|https):\/\/([a-z0-9.-]+|\[[0-9a-f:]+\]):(\d{1,5})$/i.exec((s ?? "").trim()); return m && +m[3] > 0 && +m[3] < 65536 ? { type: m[1].toLowerCase() === "socks5" ? "socks" : m[1].toLowerCase(), host: m[2].replace(/^\[|\]$/g, ""), port: +m[3] } : null; };
export const Spaces = {
  /** id: { proxy, vpn } */ extra: {},
  begin() {
    this.extra = JSON.parse(Services.prefs.getStringPref("bloat.spaces", "{}"));
    this.take();
    S.registerChannelFilter({ QueryInterface: ChromeUtils.generateQI(["nsIProtocolProxyChannelFilter"]), applyFilter: (ch, usual, then) => {
      const w = way(this.extra[ch.loadInfo.originAttributes.userContextId]?.proxy);
      // Names of sites are asked through it as well, or whoever carries the internet would still see them
      then.onProxyFilterResult(w ? S.newProxyInfo(w.type, w.host, w.port, "", "", w.type.startsWith("socks") ? Ci.nsIProxyInfo.TRANSPARENT_PROXY_RESOLVES_HOST : 0, 10, null) : usual);
    } }, 0);
  },
  take() { Vpn.spaces.clear(); for (const [id, x] of Object.entries(this.extra)) if (x.vpn) Vpn.spaces.add(+id); },
  list() { return I().getPublicIdentities().map(i => ({ id: i.userContextId, name: I().getUserContextLabel(i.userContextId), color: i.color, icon: i.icon, ...this.extra[i.userContextId] })); },
  make(name, color = "blue", icon = "fingerprint") { return I().create(name, icon, color).userContextId; },
  change(id, o) {
    if (o.name || o.color) { const i = I().getPublicIdentityFromId(id); I().update(id, o.name ?? I().getUserContextLabel(id), i.icon, o.color ?? i.color); }
    this.extra[id] = { ...this.extra[id], ...("proxy" in o ? { proxy: way(o.proxy) ? o.proxy.trim() : "" } : {}), ...("vpn" in o ? { vpn: !!o.vpn } : {}) };
    Services.prefs.setStringPref("bloat.spaces", JSON.stringify(this.extra));
    this.take();
  },
  async drop(id) { await I().closeContainerTabs(id); I().remove(id); delete this.extra[id]; this.change(id, {}); delete this.extra[id]; Services.prefs.setStringPref("bloat.spaces", JSON.stringify(this.extra)); this.take(); },
  open(win, id, url = win.BROWSER_NEW_TAB_URL) { const t = win.gBrowser.addTrustedTab(url, { userContextId: id }); win.gBrowser.selectedTab = t; return t; },
};
