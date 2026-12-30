const { get } = ChromeUtils.importESModule("resource://bloat/store.sys.mjs");
const { PlacesUtils } = ChromeUtils.importESModule("resource://gre/modules/PlacesUtils.sys.mjs");
const box = document.getElementById("tiles");
/** The sites that are visited most, one tile for each */
const sites = async () => {
  const db = await PlacesUtils.promiseDBConnection();
  const rows = await db.executeCached("SELECT url, title, frecency FROM moz_places WHERE hidden = 0 AND visit_count > 0 AND frecency <> 0 AND substr(url, 1, 4) = 'http' ORDER BY frecency DESC, visit_count DESC, last_visit_date DESC LIMIT 80");
  const off = new Set(JSON.parse(Services.prefs.getStringPref("bloat.start.off", "[]"))), seen = new Map();
  for (const r of rows) { const u = new URL(r.getResultByName("url")), h = u.hostname.replace(/^www\./, ""); if (!seen.has(h) && !off.has(h)) seen.set(h, u.origin + "/"); if (seen.size === 8) break; }
  return [...seen];
};
const fill = async () => {
  box.replaceChildren(...(get("start.tiles") ? await sites() : []).map(([host, url]) => {
    const a = Object.assign(document.createElement("a"), { href: url }), i = document.createElement("i"), s = Object.assign(document.createElement("span"), { textContent: host }), x = Object.assign(document.createElement("button"), { textContent: "×", title: "Do not show this site here" });
    const p = Object.assign(new Image(), { src: "page-icon:" + url, alt: "" });
    p.onerror = () => { i.textContent = host[0].toUpperCase(); };
    i.append(p);
    x.onclick = e => { e.preventDefault(); const l = JSON.parse(Services.prefs.getStringPref("bloat.start.off", "[]")); Services.prefs.setStringPref("bloat.start.off", JSON.stringify([...l, host].slice(-500))); fill(); };
    a.append(i, s, x);
    return a;
  }));
};
fill();
