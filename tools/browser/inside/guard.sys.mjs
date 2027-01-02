// The protections that look at requests: Airlock, Leak Guard, straight links, the home network, embedded parts, the VPN lock, and the two records.
import { get } from "resource://bloat/store.sys.mjs";
import { Net, isPrivate, siteOf } from "resource://bloat/net.sys.mjs";
import { Rules } from "resource://bloat/rules.sys.mjs";
import { Vpn } from "resource://bloat/vpn.sys.mjs";
const T = Ci.nsIContentPolicy, lazy = {};
ChromeUtils.defineESModuleGetters(lazy, { Say: "resource://bloat/say.sys.mjs", Windows: "resource://bloat/windows.sys.mjs" });

/** Redirects that only count who presses what: site, path, and the parameter with the real address */
const DETOURS = [[/^(www\.)?google\.[a-z.]+$/, /^\/url$/, ["q", "url"]], [/^lm?\.(facebook|instagram|messenger)\.com$/, /^\/l\.php$/, ["u"]], [/^l\.instagram\.com$/, /^\/$/, ["u"]], [/^out\.reddit\.com$/, /./, ["url"]], [/^(www\.)?youtube\.com$/, /^\/redirect$/, ["q"]], [/^t\.umblr\.com$/, /^\/redirect$/, ["z"]], [/^steamcommunity\.com$/, /^\/linkfilter\/?$/, ["u", "url"]], [/^(www\.)?(html\.)?duckduckgo\.com$/, /^\/l\/?$/, ["uddg"]], [/^away\.vk\.com$/, /^\/away\.php$/, ["to"]], [/^(www\.)?vk\.com$/, /^\/away\.php$/, ["to"]], [/^(www\.)?linkedin\.com$/, /^\/(redir\/redirect|safety\/go)\/?$/, ["url"]], [/^(www\.)?deviantart\.com$/, /^\/users\/outgoing$/, [""]], [/^slack-redir\.net$/, /^\/link$/, ["url"]], [/^(www\.)?curseforge\.com$/, /^\/linkout$/, ["remoteUrl"]], [/^(www\.)?awin1\.com$/, /^\/cread\.php$/, ["ued", "p"]], [/^click\.linksynergy\.com$/, /./, ["murl", "RD_PARM1"]], [/^(www\.)?pixiv\.net$/, /^\/jump\.php$/, [""]]];
export const straight = s => {
  // Mozilla is paid for searches, so Google is told with each one where it came from
  if (/^https:\/\/www\.google\.[a-z.]+\/search\?/.test(s)) { const u = new URL(s); if (!/^firefox/.test(u.searchParams.get("client") ?? "")) return null; for (const p of ["client", "channel"]) u.searchParams.delete(p); return u.href; }
  let u;
  try { u = new URL(s); } catch { return null; }
  if (/^(www\.)?bing\.com$/.test(u.hostname) && u.pathname === "/ck/a") { try { const t = atob(u.searchParams.get("u").slice(2).replace(/-/g, "+").replace(/_/g, "/")); return /^https?:\/\//.test(t) ? new URL(t).href : null; } catch { return null; } }
  const d = DETOURS.find(d => d[0].test(u.hostname) && d[1].test(u.pathname));
  if (!d) return null;
  for (const p of d[2]) { let t = p ? u.searchParams.get(p) : decodeURIComponent(u.search.slice(1)); for (let n = 0; t && n < 2 && /^https?%3A/i.test(t); n++) t = decodeURIComponent(t); if (t && /^https?:\/\//i.test(t)) try { const to = new URL(t); if (to.hostname !== u.hostname) return to.href; } catch {} }
  return null;
};
/** Parts of other sites that are looked at only when somebody wants them */
const EMBEDS = { "youtube.com": "YouTube", "youtube-nocookie.com": "YouTube", "vimeo.com": "Vimeo", "dailymotion.com": "Dailymotion", "twitch.tv": "Twitch", "tiktok.com": "TikTok", "facebook.com": "Facebook", "instagram.com": "Instagram", "twitter.com": "X", "x.com": "X", "reddit.com": "Reddit", "spotify.com": "Spotify", "soundcloud.com": "SoundCloud", "pinterest.com": "Pinterest", "disqus.com": "Disqus", "google.com": "Google Maps", "linkedin.com": "LinkedIn", "threads.net": "Threads" };

export const Guard = {
  /** What was typed and not sent yet, per tab. Only in memory. */ typed: new WeakMap(), /** Embedded parts that were asked for */ wanted: new Set(), /** What each page has contacted */ told: new WeakMap(), /** What the browser itself has contacted */ own: [], leaks: 0,
  begin() {
    const always = f => Object.assign(f, { always: true });
    Net.trusts = s => Rules.off(s);
    Net.rules.push(always(r => this.airlock(r)), always(r => this.vpn(r)), r => this.home(r), r => this.detour(r), r => this.leak(r), r => this.embed(r));
    Net.ears.push((r, what) => this.record(r, what));
    Net.begin();
  },
  /** Tabs that are cut off */ shuts: new Set(),
  /** A site can also ask through a worker that belongs to no tab. While one of its tabs is cut off, that one is as well. */
  airlock(r) {
    for (const t of this.shuts) if (!t.isConnected) this.shuts.delete(t);
    if (!this.shuts.size) return null;
    const of = r.top || r.own ? "" : siteOf(r.info.loadingPrincipal?.spec ?? "");
    return this.shuts.has(r.tab) || of && [...this.shuts].some(t => siteOf(t.linkedBrowser.currentURI.spec) === of) ? { stop: "Airlock" } : null;
  },
  shut(tab, on = !this.shuts.has(tab)) { tab.toggleAttribute("bloat-airlock", on); this.shuts[on ? "add" : "delete"](tab); const c = tab.linkedBrowser?.browsingContext; if (c) { c.forceOffline = on; for (const x of on ? c.getAllBrowsingContextsInSubtree() : []) try { x.currentWindowGlobal.getActor("HyperPage").sendAsyncMessage("offline"); } catch {} } return on; },
  /** If nobody can say whether there is a VPN, there is none */
  vpn(r) { if (!get("privacy.vpn") && !Vpn.spaces.has(r.space) || isPrivate(r.host)) return null; let up = false; try { up = Vpn.up(); } catch {} return up ? null : { stop: "VPN lock" }; },
  /** A site from outside that asks for something in here: the router, a printer, another program on this PC */
  home(r) { return get("privacy.home") && !r.page && !r.own && r.top && isPrivate(r.host) && !isPrivate(r.first) ? { stop: "Home network" } : null; },
  detour(r) { if (!r.page || !get("privacy.straight") || r.ch.requestMethod !== "GET") return null; const to = straight(r.uri.spec); return to ? { to } : null; },
  /** Something private that was typed goes to another company before it was sent */
  leak(r) {
    if (!get("privacy.leak") || r.page || !r.top || !r.foreign) return null;
    const l = this.typed.get(r.browser);
    if (!l?.size) return null;
    const url = r.uri.spec, all = url + "\n" + r.body;
    for (const forms of l.values()) if (forms.some(f => all.includes(f))) { this.leaks++; return { stop: "Leak Guard" }; }
    return null;
  },
  /** `v` as it could be written in a request: plain, encoded, or as a sum */
  forms(v) {
    const low = v.trim().toLowerCase(), out = new Set([v, low, encodeURIComponent(v), encodeURIComponent(low)]), bytes = new TextEncoder().encode(low);
    for (const s of [v, low]) try { out.add(btoa(s).replace(/=+$/, "")); } catch {}
    for (const h of ["md5", "sha1", "sha256"]) { const c = Cc["@mozilla.org/security/hash;1"].createInstance(Ci.nsICryptoHash); c.initWithString(h); c.update(bytes, bytes.length); const d = c.finish(false); out.add([...d].map(x => x.charCodeAt(0).toString(16).padStart(2, "0")).join("")); }
    return [...out];
  },
  hear(browser, id, v) { let l = this.typed.get(browser); if (!l) this.typed.set(browser, l = new Map()); if (v) l.set(id, this.forms(v)); else l.delete(id); },
  /** `inner`: the page or frame that has sent it, or is gone */
  sent(browser, inner) { const l = this.typed.get(browser); for (const id of [...l?.keys() ?? []]) if (id.startsWith(inner + "/")) l.delete(id); },
  embed(r) {
    if (!get("privacy.embeds") || r.kind !== T.TYPE_SUBDOCUMENT || !r.foreign) return null;
    const name = EMBEDS[r.site];
    if (!name || r.site === "google.com" && !/^\/maps/.test(r.uri.filePath) || this.wanted.has(r.browser?.browserId + " " + r.site)) return null;
    const f = r.info.frameBrowsingContext;
    if (!f?.parent) return null;
    f.parent.currentWindowGlobal?.getActor("HyperPage").sendAsyncMessage("embed", { id: f.id, name, url: r.uri.spec });
    return { stop: "Click to load" };
  },
  said: new Set(),
  /** A page that does not come, or a site that may not work now: whoever has stopped it says so, for a site once. Otherwise nobody would know where to look. */
  tell(r, b, why) {
    const t = r.tab, key = `${why} ${r.first}`, own = p => lazy.Windows.own(b.ownerGlobal, "chrome://bloat/content/" + p);
    if (!t?.selected || !r.page && this.said.has(key)) return;
    const [words, name, act] = r.page ? { "VPN lock": ["No VPN is on, so this page was not loaded", "VPN lock", () => own(r.space && Vpn.spaces.has(r.space) ? "settings.html#spaces" : "settings.html#tools")], "Airlock": ["This tab is cut off from the internet, so the page was not loaded", "Let it out", () => { this.shut(t, false); b.fixupAndLoadURIString(r.uri.spec, { triggeringPrincipal: Services.scriptSecurityManager.createNullPrincipal({}) }); }] }[why] ?? []
      : { "Leak Guard": [`Leak Guard kept what you typed here from going to ${r.site} before you sent it`], "Home network": [`${r.first} wanted to look at your home network or at programs on this PC. That was stopped`] }[why] ?? [];
    if (!words) return;
    this.said.add(key);
    lazy.Say.now(b, words, act ?? (() => own("help.html#" + b.browserId)), name ?? "Site not working?");
  },
  want(browser, url) { this.wanted.add(browser.browserId + " " + siteOf(url)); },
  record(r, what) {
    if (r.own) { this.own.push({ at: Date.now(), host: r.host, path: r.uri.filePath.slice(0, 80), stop: what?.stop }); if (this.own.length > 600) this.own.splice(0, 100); return; }
    const b = r.browser;
    if (!b) return;
    if (what?.stop) this.tell(r, b, what.stop);
    if (r.page && !what?.to) this.told.set(b, { site: r.site, at: Date.now(), hosts: new Map() });
    const t = this.told.get(b);
    if (!t || t.hosts.size > 400) return;
    const h = t.hosts.get(r.host) ?? { site: r.site, many: 0, stopped: {}, foreign: r.foreign, cookies: false };
    h.many++;
    if (what?.stop) h.stopped[what.stop] = (h.stopped[what.stop] ?? 0) + 1;
    try { h.cookies ||= !!r.ch.getRequestHeader("Cookie"); } catch {}
    t.hosts.set(r.host, h);
  },
};
