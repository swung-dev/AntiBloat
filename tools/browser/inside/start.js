const { get } = ChromeUtils.importESModule("resource://bloat/store.sys.mjs");
const { PlacesUtils } = ChromeUtils.importESModule("resource://gre/modules/PlacesUtils.sys.mjs");
const box = document.getElementById("tiles");
const win = window.browsingContext.topChromeWindow, words = document.getElementById("words");
/** Its own picture. Without one the engine gives a globe that is hard to see on a dark ground, so the first letter stands there instead. */
const drawn = async url => { try { return !!await PlacesUtils.favicons.getFaviconForPage(Services.io.newURI(url)); } catch { return false; } };
/** The sites that are visited most, one tile for each */
const sites = async () => {
  const db = await PlacesUtils.promiseDBConnection();
  const rows = await db.executeCached("SELECT url, title, frecency FROM moz_places WHERE hidden = 0 AND visit_count > 0 AND frecency <> 0 AND substr(url, 1, 4) = 'http' ORDER BY frecency DESC, visit_count DESC, last_visit_date DESC LIMIT 80");
  const off = new Set(JSON.parse(Services.prefs.getStringPref("bloat.start.off", "[]"))), seen = new Map();
  for (const r of rows) { const u = new URL(r.getResultByName("url")), h = u.hostname.replace(/^www\./, ""); if (!seen.has(h) && !off.has(h)) seen.set(h, u.origin + "/"); if (seen.size === 8) break; }
  return [...seen];
};
const fill = async () => {
  box.replaceChildren(...await Promise.all((get("start.tiles") ? await sites() : []).map(async ([host, url]) => {
    const a = Object.assign(document.createElement("a"), { href: url }), i = document.createElement("i"), s = Object.assign(document.createElement("span"), { textContent: host }), x = Object.assign(document.createElement("button"), { textContent: "×", title: "Do not show this site here" });
    const word = () => { i.className = "word"; i.textContent = host[0].toUpperCase(); };
    if (await drawn(url)) { const p = Object.assign(new Image(), { src: "page-icon:" + url, alt: "" }); p.onerror = word; i.append(p); } else word();
    x.onclick = e => { e.preventDefault(); const l = JSON.parse(Services.prefs.getStringPref("bloat.start.off", "[]")); Services.prefs.setStringPref("bloat.start.off", JSON.stringify([...l, host].slice(-500))); fill(); };
    a.append(i, s, x);
    return a;
  })));
};
fill();
/** An address opens, everything else goes to the search engine, as in the bar above */
document.getElementById("ask").onsubmit = e => {
  e.preventDefault();
  const t = words.value.trim();
  if (!t) return;
  // This page may do everything, so what somebody pastes here may only be an address or words, never something that runs
  const f = Services.uriFixup, how = f.FIXUP_FLAG_ALLOW_KEYWORD_LOOKUP | f.FIXUP_FLAG_FIX_SCHEME_TYPOS, is = f.getFixupURIInfo(t, how), i = /^(https?|file|about)$/.test(is.preferredURI?.scheme) ? is : f.keywordToURI(t, false);
  if (i.preferredURI) win.openTrustedLinkIn(i.preferredURI.spec, "current", { postData: i.postData });
};
words.placeholder = win.gURLBar?.inputField?.placeholder || "Search, or type an address";
