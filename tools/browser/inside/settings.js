// The modules the browser itself uses, not copies of them
import { siteOfProcess, sure } from "chrome://bloat/content/kit.js";
const { get, set } = ChromeUtils.importESModule("resource://bloat/store.sys.mjs");
const { ASKS, Asks } = ChromeUtils.importESModule("resource://bloat/asks.sys.mjs");
const { Limits } = ChromeUtils.importESModule("resource://bloat/limits.sys.mjs");
const { level } = ChromeUtils.importESModule("resource://bloat/forget.sys.mjs");
const P = Services.prefs, el = (t, o = {}, ...k) => { const e = Object.assign(document.createElement(t), o); e.append(...k.filter(x => x != null)); return e; };
/** A setting of ours is `own`, one of the engine is `pref` with the values for off and on */
const of = r => r.is ? r.is() : r.own ? get(r.own) : r.values ? (() => { const v = read(r.pref); return r.values.findIndex(x => x[1] === v); })() : read(r.pref) === (r.on ?? true);
const read = n => { const t = P.getPrefType(n); return t === P.PREF_BOOL ? P.getBoolPref(n) : t === P.PREF_INT ? P.getIntPref(n) : t === P.PREF_STRING ? P.getStringPref(n) : undefined; };
const write = (n, v) => typeof v === "boolean" ? P.setBoolPref(n, v) : typeof v === "number" ? P.setIntPref(n, v) : P.setStringPref(n, v);
const DNS = [["Quad9", 2, "https://dns.quad9.net/dns-query"], ["Mullvad", 2, "https://dns.mullvad.net/dns-query"], ["Cloudflare", 2, "https://mozilla.cloudflare-dns.com/dns-query"], ["As Windows does it", 5, ""]];
const PAGES = [
  { id: "limits", name: "Limits", about: "How much hBrowser may take. Tabs you don't look at are unloaded first. They stay in the bar and open again when you press them. A tab that plays something, is in a call or has something typed in it stays.", live: true, rows: [
    { own: "limits.on", title: "Keep to these limits" },
    { own: "limits.memory", title: "Memory", about: "More than this, and unused tabs go", slide: [0, 8000, 100], unit: v => v ? `${(v / 1000).toFixed(1)} GB` : "No limit" },
    { own: "limits.tabs", title: "Tabs that are loaded at once", slide: [0, 60, 1], unit: v => v || "No limit" },
    { own: "limits.idle", title: "Unload tabs nobody looked at for", slide: [0, 240, 5], unit: v => v ? `${v} min` : "Never" },
    { own: "limits.cpu", title: "Processor", about: "The browser never gets more than this, all its pages together. Videos can stutter below 20 %", slide: [0, 95, 5], unit: v => v ? `${v} %` : "No limit" },
    { own: "limits.tidy", title: "Tidy up while another program is in front", about: "Gives back what is only kept to be quicker" },
    { own: "limits.show", title: "Show the memory beside the address" },
    { pref: "browser.tabs.unloadOnLowMemory", title: "Unload tabs when the PC runs short of memory" },
  ] },
  { id: "asks", name: "Connections", about: "Everything hBrowser can ask the internet for by itself, and what it sends. What is off here is not asked for. The glass box in Tools shows every connection that was made.", rows: [
    ...Object.entries(ASKS).filter(([n]) => n !== "names").map(([n, a]) => ({ own: "asks." + n, title: a.title, about: a.about, careful: a.good && n !== "addons" ? "This protects you from harmful sites and stolen certificates." : "" })),
    { title: ASKS.names.title, about: "This service gets the names of the sites you open, instead of whoever carries your internet", choose: DNS.map(d => d[0]), at: () => P.getIntPref("network.trr.mode", 0) === 5 ? 3 : Math.max(0, DNS.findIndex(d => d[2] === P.getStringPref("network.trr.uri", ""))), take: n => { if (DNS[n][2]) { P.setStringPref("network.trr.uri", DNS[n][2]); P.setStringPref("network.trr.custom_uri", DNS[n][2]); } P.setIntPref("network.trr.mode", DNS[n][1]); set("asks.names", n !== 3); } },
    { title: "Newer versions of the engine", about: "Once a day Hyper-Suite asks product-details.mozilla.org for the newest number, and loads what is new from download.mozilla.org. Nothing about you is sent", is: () => Asks.newer(), put: v => Asks.setNewer(v), careful: "Security holes in the engine are found every month. Without newer versions they stay open." },
  ] },
  { id: "privacy", name: "Privacy", about: "No telemetry, no advertising, no account. Sites never get your location: the engine has no way left to ask for it.", rows: [
    { title: "How private", about: "Everyday: trackers and leaks are stopped, and every site works. Strict: sites are forgotten when you leave them and nothing of a page stays on the disk. If names of sites are looked up encrypted, it is never done in another way. Maximum: also looks like everybody else to sites, and turns off what attacks like to use. Pages get slower, and calls in them don't work", choose: ["Everyday", "Strict", "Maximum"], at: () => get("privacy.level"), take: n => { level(n); open(); } },
    { own: "privacy.forget", title: "Forget sites when you leave them", about: "Cookies, storage and cache of a site go a minute after its last tab is closed. Sites where you type a password or use 'Sign in with' are kept. If you sign in with a code or a passkey, choose 'Keep this site' in its menu" },
    { button: ["uBlock Origin", w => w.BrowserAddonUI ? w.BrowserAddonUI.openAddonsMgr("addons://list/extension") : null], title: "uBlock Origin and Privacy Badger", about: "uBlock Origin blocks ads, trackers, harmful sites and cookie banners. Privacy Badger finds trackers by what they do. You switch them on under Connections", label: "Open" },
    { pref: "cookiebanners.service.mode", on: 1, off: 0, title: "Reject cookie banners", about: "Presses 'Reject all' where there is one" },
    { pref: "dom.security.https_only_mode", title: "Only encrypted pages", about: "Asks before a page without encryption is opened" },
    { pref: "privacy.query_stripping.enabled", title: "Take trackers out of links" },
    { pref: "privacy.globalprivacycontrol.enabled", title: "Tell sites not to sell your data" },
    { pref: "permissions.default.desktop-notification", on: 0, off: 2, title: "Sites may ask to send notifications" },
    { pref: "dom.push.connection.enabled", title: "Messages from sites that are closed", about: "Needs a line to Mozilla's server that is always open" },
    { pref: "browser.search.suggest.enabled", also: ["browser.urlbar.suggest.searches"], title: "Suggestions of the search engine while you type", about: "Sends every letter to it" },
  ] },
  { id: "tools", name: "Protection", about: "Each of these looks at what pages send, before it leaves this PC.", rows: [
    { own: "privacy.leak", title: "Leak Guard", about: "Stops what you type from going to other companies before you send it, also as a checksum of it. It can't see what a page has garbled itself" },
    { own: "privacy.straight", title: "Straight links", about: "Skips redirects that only count what you press" },
    { own: "privacy.home", title: "Home network shield", about: "Sites from outside can't look at your router, your devices or other programs on this PC" },
    { own: "privacy.photos", title: "Photo cleaner", about: "Removes place, time and camera from a picture (JPEG, PNG, WebP) you choose for a page. Pictures you drag into a page or paste are not cleaned" },
    { own: "privacy.embeds", title: "Click to load", about: "Videos and buttons of other companies in a page stay off until you press them" },
    { own: "privacy.expire", title: "Permissions run out", about: "What a site may do, but hasn't for 30 days, it may not any more" },
    { own: "privacy.vpn", title: "VPN lock", about: "Pages load nothing while no VPN is on. A call or a chat that is open already is not cut" },
    { own: "privacy.streamer.auto", title: "Streamer mode when you share your screen", about: "Hides bookmarks, history, addresses and numbers by itself" },
    { own: "panic.lock", title: "Ask for the Windows sign-in after the panic key" },
  ] },
  { id: "identity", name: "Fingerprint", about: "Sites can recognise a PC without a cookie, by its fonts, its graphics card and dozens of small things. 'Blend in' changes the ones that tell most and leaves sites working. 'Maximum' is what Tor Browser uses: every PC looks the same, but the time is wrong, windows have borders and some sites ask more often if you are human.", identity: true, rows: [
    { title: "Level", choose: ["Real", "Blend in", "Maximum", "Custom"], at: () => get("id.level"), take: n => { set("id.level", n); open(); } },
  ] },
  { id: "security", name: "Security", about: "Every site runs in a process of its own, and pages without encryption are asked about first. These come on top.", rows: [
    { own: "safe.lookalike", title: "Lookalike alarm", about: "Warns when an address only looks like one you know" },
    { own: "safe.downloads", title: "Download check", about: "Stops files that hide what they are, like 'invoice.pdf.exe'" },
    { own: "safe.clipboard", title: "Clipboard guard", about: "Removes commands for Windows from the clipboard when a page put them there" },
    { own: "safe.signin", title: "Protect cookies that sign you in", about: "Scripts of a page can't read them. Turn it off if a site signs you out all the time" },
    { own: "safe.cookies", title: "Lock cookies when the browser is closed", about: "Only your Windows account on this PC can open them. While the browser runs they lie open, no browser can change that" },
    { own: "safe.logins", title: "Lock saved passwords", about: "Only your Windows account on this PC can open them. Export them before you reset the password of that account" },
    { own: "hyper.hide", title: "Hyper Private can't be seen in screenshots", about: "It is black in pictures, recordings and shared screens" },
    { own: "hyper.lock", title: "Hyper Private locks itself after", slide: [0, 60, 1], unit: v => v ? `${v} min` : "Never" },
  ] },
  { id: "pretend", name: "Pretend", about: "Gives sites an answer that isn't true instead of a refusal. The place is only what you type in here. hBrowser never asks Windows where you are.", rows: [
    { own: "pretend.place", title: "A made-up place" },
    { own: "pretend.at", title: "The place", about: "Latitude and longitude, for example 52.5200, 13.4050", field: v => /^\s*-?\d{1,2}(\.\d+)?\s*[,;\s]\s*-?\d{1,3}(\.\d+)?\s*$/.test(v) },
    { own: "pretend.devices", title: "A made-up camera and microphone", about: "A test picture and a tone. Real calls don't work while this is on" },
  ] },
  { id: "spaces", name: "Spaces", about: "Each Space has sign-ins of its own, so two accounts of one site work side by side. If you like, it also has its own way out and stops when your VPN drops. Hold the button for a new tab to choose one.", spaces: true, rows: [] },
  { id: "mail", name: "Email", about: "A different address for each site shows you who passes it on. Many providers accept '+something' before the @, and with a domain of your own anything works.", rows: [
    { own: "mail.pattern", title: "What your addresses look like", about: "{site} becomes the name of the site: me+{site}@mail.example", field: v => !v || /^[^\s@]*\{site\}[^\s@]*@[^\s@]+\.[^\s@]+$/.test(v) },
  ] },
  { id: "helpers", name: "Helpers", rows: [
    { own: "texts", title: "Never lose text", about: "Keeps what you type into larger fields for two weeks, locked on this PC. The right button in a field brings it back" },
    { own: "read.on", title: "Find what I read", about: "Remembers the words of pages you look at, on this PC only. Never private windows or pages with a password field" },
    { own: "gestures", title: "Mouse gestures", about: "Hold the right button and draw: left goes back, right goes on, down opens a tab, down and right closes it, down and left brings it back, up and down loads again" },
    { own: "peek", title: "Peek at links", about: "The right button on a link opens it in a sheet above the page" },
    { button: ["", w => w.switchToTabHavingURI("about:keyboard", true)], title: "Keyboard shortcuts", about: "Change every one of them", label: "Open" },
    { button: ["", w => w.switchToTabHavingURI("chrome://bloat/content/rules.html", true, { ignoreFragment: "whenComparingAndReplace" })], title: "My page, my rules", about: "What you changed on which site", label: "Open" },
  ] },
  { id: "focus", name: "Focus", about: "Closes sites for a while, or after so many minutes a day. The time only counts while you look at the site.", focus: true, rows: [] },
  { id: "comfort", name: "Comfort", rows: [
    { own: "night.on", title: "Night comfort", about: "Warmer and darker pages in the evening" },
    { own: "night.from", title: "From", field: v => /^([01]?\d|2[0-3]):[0-5]\d$/.test(v) }, { own: "night.to", title: "Until", field: v => /^([01]?\d|2[0-3]):[0-5]\d$/.test(v) },
    { own: "night.strength", title: "How strong", slide: [10, 100, 5], unit: v => v + " %" },
    { own: "simple", title: "Simple mode", about: "Everything larger, and only the buttons everybody needs" },
    { own: "old", title: "Old computer mode", about: "Fewer processes, little movement, tabs rest early. Works completely after the next start" },
  ] },
  { id: "sync", name: "Sync", about: "Takes bookmarks, notes, rules, reminders and settings to your other PCs through a folder of yours: Syncthing, a cloud, a USB stick. Everything in it is encrypted with a word only you know (AES-256). There is no server and no account. It only adds: what you delete on one PC stays on the others.", sync: true, rows: [] },
  { id: "look", name: "Look", rows: [
    { own: "look.follow", title: "The colours of Hyper-Suite", about: "Follows light, dark and your accent at once" },
    { pref: "browser.uidensity", on: 1, off: 0, title: "Low bars" },
    { pref: "sidebar.verticalTabs", also: ["sidebar.revamp"], title: "Tabs at the side" },
    { title: "Bookmarks below the address", choose: ["Always", "On a new tab", "Never"], at: () => ["always", "newtab", "never"].indexOf(P.getStringPref("browser.toolbars.bookmarks.visibility", "newtab")), take: n => P.setStringPref("browser.toolbars.bookmarks.visibility", ["always", "newtab", "never"][n]) },
    { own: "start.tiles", title: "Sites you visit most on a new tab" },
  ] },
  { id: "start", name: "Start and search", rows: [
    { button: ["", () => ChromeUtils.importESModule("resource://bloat/system.sys.mjs").System.main()], title: "Main browser", about: "Windows opens its own page for this. Choose hBrowser there", label: "Open" },
    { pref: "browser.startup.page", on: 3, off: 1, title: "Tabs of last time come back", about: "Each is loaded when you look at it" },
    { button: ["Search engines", w => w.openPreferences("paneSearch")], title: "Search engine", about: "Which one gets what you type, and shortcuts for others", label: "Choose" },
    { pref: "browser.download.useDownloadDir", on: false, off: true, title: "Ask where every file goes" },
  ] },
  { id: "bring", name: "Bring over", about: "From Chrome, Brave, Edge, Opera, Vivaldi or Firefox: bookmarks, history and what they let out. Browsers of today lock their passwords to themselves. Export them there as a CSV file and take that in here.", rows: [
    { button: ["", w => w.MigrationUtils ? w.MigrationUtils.showMigrationWizard(w, {}) : w.openPreferences("general-migrate")], title: "From another browser", label: "Begin" },
    { button: ["", w => w.openTrustedLinkIn("about:logins", "tab")], title: "Passwords", about: "Look at them, or take a CSV file in from the menu there", label: "Open" },
  ] },
  { id: "engine", name: "Engine", about: "hBrowser runs on Mozilla's engine Gecko, the version with long support. It is loaded from Mozilla, its signature is checked, and what nobody needs is removed. Newer versions come by themselves, unless you switch that off under Connections. hBrowser is not made or endorsed by Mozilla.", rows: [
    { title: "Version", text: () => Services.appinfo.version },
    { button: ["", w => w.openPreferences("paneLanguages")], title: "Language of the menus", about: "The engine speaks about 100 languages. The pages of hBrowser itself are in English", label: "Choose" },
    { title: "Every site in a process of its own", about: "A page that breaks out finds nothing of the others", text: () => Services.appinfo.fissionAutostart ? "On" : "Off" },
    { button: ["", w => w.openPreferences()], title: "All settings of the engine", label: "Open" },
    { button: ["", w => w.openTrustedLinkIn("about:addons", "tab")], title: "Extensions", label: "Open" },
  ] },
];
const win = () => window.browsingContext.topChromeWindow;
const row = r => {
  const t = el("div", {}, el("b", { textContent: r.title }), r.about ? el("p", { textContent: r.about }) : null);
  let c;
  if (r.text) c = el("span", { textContent: r.text() });
  else if (r.button) { c = el("button", { textContent: r.label }); c.onclick = () => r.button[1](win()); }
  else if (r.choose) { c = el("select"); c.append(...r.choose.map((n, i) => el("option", { value: i, textContent: n }))); c.value = r.at(); c.onchange = () => r.take(+c.value); }
  else if (r.field) { c = el("input", { type: "text", value: get(r.own), spellcheck: false }); c.style.width = "250px"; c.onchange = () => { const good = r.field(c.value); c.style.borderColor = good ? "" : "#e8a33d"; if (good) set(r.own, c.value.trim()); }; }
  else if (r.slide) { const [min, max, step] = r.slide, i = el("input", { type: "range", min, max, step }), o = el("output"); i.value = get(r.own); const say = () => o.textContent = r.unit(+i.value); say(); i.oninput = say; i.onchange = () => set(r.own, +i.value); c = el("div", { className: "slide" }, i, o); }
  else {
    c = el("input", { type: "checkbox", className: "switch", checked: of(r) });
    c.onchange = async () => {
      if (r.careful && !c.checked) { c.checked = true; if (!await sure("Turn this off?", `${r.title}. ${r.careful}`, "Turn off")) return; c.checked = false; }
      if (r.put) return r.put(c.checked);
      if (r.own) return set(r.own, c.checked);
      for (const p of [r.pref, ...(r.also ?? [])]) write(p, c.checked ? r.on ?? true : r.off ?? false);
    };
  }
  (c.matches(".slide") ? c.firstChild : c).setAttribute("aria-label", r.title);
  return el("div", { className: "card" }, t, c);
};
const mb = n => `${Math.round(n / 1048576)} MB`;
const NAMES = { browser: "The browser itself", gpu: "Graphics", extension: "Extensions", rdd: "Video", utility: "Sound and helpers", socket: "Network", privilegedabout: "Own pages", web: "Pages", file: "Files" };
/** What takes how much right now */
const live = () => {
  const box = el("div");
  const show = () => {
    if (!box.isConnected && box.dataset.was) { Limits.hear.delete(show); return; }
    box.dataset.was = "1";
    const l = [...Limits.parts].sort((a, b) => b.memory - a.memory), pages = l.filter(p => /^web/.test(p.kind)), own = l.filter(p => p.kind === "browser"), sum = a => a.reduce((s, p) => s + p.memory, 0), all = Math.max(Limits.used, 1);
    box.replaceChildren(el("div", { className: "card" }, el("div", {}, el("b", { textContent: `${mb(Limits.used)} in ${l.length} processes` }), el("div", { className: "bar" }, ...[pages, own].map(a => { const i = el("i"); i.style.width = 100 * sum(a) / all + "%"; return i; })), el("p", { textContent: `Pages ${mb(sum(pages))}, the browser itself ${mb(sum(own))}, the rest ${mb(all - sum(pages) - sum(own))}. ${Limits.unloaded} tabs unloaded since the start` })), Object.assign(el("button", { textContent: "Tidy up now" }), { onclick: async () => { for (const t of Limits.tabs().filter(t => Limits.loaded(t) && !Limits.busy(t))) await Limits.unload(t); Limits.tidy(); setTimeout(() => Limits.look(), 1500); } })),
      el("div", { className: "list" }, ...l.slice(0, 7).map(p => el("div", {}, el("span", { textContent: p.kind === "webIsolated" ? siteOfProcess(p.origin || "") : NAMES[p.kind] ?? p.kind }), el("span", { textContent: mb(p.memory) })))));
  };
  Limits.hear.add(show);
  addEventListener("unload", () => Limits.hear.delete(show));
  show();
  return box;
};
/** The list of Spaces, and a new one */
const spaces = () => {
  const { Spaces, way } = ChromeUtils.importESModule("resource://bloat/spaces.sys.mjs"), box = el("div");
  const show = () => box.replaceChildren(...Spaces.list().map(s => {
    const name = el("input", { type: "text", value: s.name }), proxy = el("input", { type: "text", value: s.proxy ?? "", placeholder: "Way out: socks5://10.64.0.1:1080", spellcheck: false }), vpn = el("input", { type: "checkbox", className: "switch", checked: !!s.vpn, title: "Only through a VPN" });
    proxy.style.width = "240px"; name.style.width = "130px";
    for (const [i, n] of [[name, "Name"], [proxy, "Way out"], [vpn, "Only through a VPN"]]) i.setAttribute("aria-label", `${n}: ${s.name}`);
    name.onchange = () => name.value.trim() && Spaces.change(s.id, { name: name.value.trim().slice(0, 40) });
    proxy.onchange = () => { const good = !proxy.value.trim() || way(proxy.value); proxy.style.borderColor = good ? "" : "#e8a33d"; if (good) Spaces.change(s.id, { proxy: proxy.value }); };
    vpn.onchange = () => Spaces.change(s.id, { vpn: vpn.checked });
    const go = el("button", { textContent: "Open" }), out = el("button", { textContent: "Delete", className: "bad" });
    go.onclick = () => Spaces.open(win(), s.id);
    out.onclick = async () => { if (await sure(`Delete the Space '${s.name}'?`, "Its tabs are closed, and you are signed out of every site in it.", "Delete")) { await Spaces.drop(s.id); show(); } };
    return el("div", { className: "card" }, el("div", {}, name), proxy, el("label", { title: "Only through a VPN" }, "VPN ", vpn), go, out);
  }), (() => { const b = el("button", { textContent: "New Space", className: "main" }); b.onclick = () => { Spaces.make("New Space", ["blue", "green", "orange", "purple", "pink", "red", "turquoise", "yellow"][Spaces.list().length % 8]); show(); }; return b; })());
  show();
  return box;
};
const focus = () => {
  const { Focus } = ChromeUtils.importESModule("resource://bloat/focus.sys.mjs"), f = Focus.now(), box = el("div"), again = () => open();
  const add = el("input", { type: "text", placeholder: "site.example", ariaLabel: "Another site to close", spellcheck: false }), name = v => { const u = v.trim().toLowerCase().replace(/^https?:\/\//, "").replace(/^www\./, "").replace(/\/.*$/, ""); return /^[a-z0-9-]+(\.[a-z0-9-]+)+$/.test(u) ? u : ""; };
  const go = el("button", { textContent: Focus.on() ? "End it" : "Start", className: "main" }), min = el("select", { ariaLabel: "How long" }, ...[15, 25, 45, 60, 90, 120, 240].map(m => el("option", { value: m, textContent: m + " min", selected: m === 25 }))), put = el("button", { textContent: "Add" });
  go.onclick = () => { Focus.on() ? Focus.stop() : Focus.start(+min.value); again(); };
  put.onclick = () => { const s = name(add.value); if (s) { Focus.change(x => { if (!x.sites.includes(s)) x.sites.push(s); }); again(); } else add.style.borderColor = "#e8a33d"; };
  // One that is switched off stays in the list until it is taken out
  const sites = f.known = [...new Set([...f.known ?? [], ...f.sites, ...Object.keys(f.limits)])];
  return [el("div", { className: "card" }, el("div", {}, el("b", { textContent: Focus.on() ? `Focus until ${new Date(f.until).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })}` : "Focus" }), el("p", { textContent: "The marked sites are closed for this time" })), Focus.on() ? null : min, go),
    ...sites.map(s => { const c = el("input", { type: "checkbox", className: "switch", checked: f.sites.includes(s), ariaLabel: `Close ${s} while focusing` }), l = el("select", { ariaLabel: `Minutes a day for ${s}` }, ...[0, 10, 20, 30, 45, 60, 90, 120].map(m => el("option", { value: m, textContent: m ? m + " min a day" : "No limit", selected: m === (f.limits[s] ?? 0) }))), x = el("button", { textContent: "Remove" }); c.onchange = () => Focus.change(y => { y.sites = y.sites.filter(z => z !== s); if (c.checked) y.sites.push(s); }); l.onchange = () => Focus.change(y => { if (+l.value) y.limits[s] = +l.value; else delete y.limits[s]; }); x.onclick = () => { Focus.change(y => { y.sites = y.sites.filter(z => z !== s); y.known = y.known.filter(z => z !== s); delete y.limits[s]; }); again(); }; return el("div", { className: "card" }, el("div", {}, el("b", { textContent: s }), f.limits[s] ? el("p", { textContent: `${Math.round((f.used[s] ?? 0) / 60)} minutes today` }) : null), l, c, x); }),
    el("div", { className: "card" }, el("div", {}, add), put)];
};
const sync = () => {
  const { Sync } = ChromeUtils.importESModule("resource://bloat/sync.sys.mjs"), at = get("sync.folder");
  if (at) { const stop = el("button", { textContent: "Stop", className: "bad" }), now = el("button", { textContent: "Now", className: "main" }); stop.onclick = () => { Sync.stop(); open(); }; now.onclick = async () => { now.disabled = true; try { await Sync.round(); } catch (e) { Sync.said = "It did not work: " + e.message; } open(); }; return [el("div", { className: "card" }, el("div", {}, el("b", { textContent: at }), el("p", { textContent: [get("sync.last") ? "Last " + new Date(get("sync.last") * 1000).toLocaleString() : "", Sync.said].filter(Boolean).join(" · ") })), now, stop)]; }
  const where = el("input", { type: "text", placeholder: "C:\\Users\\…\\Sync", ariaLabel: "Folder", spellcheck: false }), word = el("input", { type: "password", placeholder: "Ten letters or more", ariaLabel: "Your word" }), pick = el("button", { textContent: "Choose" }), go = el("button", { textContent: "Begin", className: "main" }), said = el("p");
  pick.onclick = () => { const f = Cc["@mozilla.org/filepicker;1"].createInstance(Ci.nsIFilePicker); f.init(win().browsingContext, "Folder for sync", Ci.nsIFilePicker.modeGetFolder); f.open(r => { if (r === Ci.nsIFilePicker.returnOK) where.value = f.file.path; }); };
  go.onclick = async () => { go.disabled = true; said.textContent = "Working…"; try { await Sync.start(where.value.trim(), word.value); open(); } catch (e) { Sync.stop(); go.disabled = false; said.textContent = e.name === "OperationError" ? "The word does not fit to what is already in the folder" : "It did not work: " + e.message; } };
  return [el("div", { className: "card" }, el("div", {}, el("b", { textContent: "Folder" })), where, pick), el("div", { className: "card" }, el("div", {}, el("b", { textContent: "Your word" }), el("p", { textContent: "The same on each PC. If you forget it, the files in the folder are lost, your data here is not" })), word), el("div", { className: "row" }, go, said)];
};
/** An identity of your choice */
const custom = () => {
  const { AS, goodZone, goodLanguage } = ChromeUtils.importESModule("resource://bloat/identity.sys.mjs"), ids = ["", ...Object.keys(AS)];
  return [{ title: "Looks like", about: "Sites that look closely still notice the engine behind it. Some send a different page to phones", choose: ids.map(i => i ? AS[i][0] : "What it is"), at: () => ids.indexOf(get("id.as")), take: n => set("id.as", ids[n]) },
    { own: "id.zone", title: "Time zone", about: "For example Europe/London. Empty: the one of this PC", field: goodZone },
    { own: "id.language", title: "Language", about: "For example en-GB. Empty: the one of the browser", field: goodLanguage }].map(row);
};
const open = () => {
  const id = location.hash.slice(1), at = PAGES.find(p => p.id === id) ?? PAGES[0];
  for (const a of document.querySelectorAll("nav a")) a.classList.toggle("on", a.hash === "#" + at.id);
  document.title = at.name;
  document.getElementById("page").replaceChildren(el("section", {}, el("h1", { textContent: at.name }), at.about ? el("p", { textContent: at.about }) : null, at.live ? live() : null, at.spaces ? spaces() : null, ...at.rows.map(row), ...(at.identity && get("id.level") === 3 ? custom() : []), ...(at.focus ? focus() : []), ...(at.sync ? sync() : [])));
};
document.getElementById("nav").append(...PAGES.map(p => el("a", { href: "#" + p.id, textContent: p.name })));
addEventListener("hashchange", open);
open();
