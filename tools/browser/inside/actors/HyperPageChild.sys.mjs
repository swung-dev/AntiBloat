// Runs beside a page, never inside of it: the page cannot see it. What is only needed now and then is loaded then.
const lazy = {};
ChromeUtils.defineESModuleGetters(lazy, { tricks: "resource://bloat/tricks.sys.mjs", watched: "resource://bloat/tricks.sys.mjs", tables: "resource://bloat/grabbing.sys.mjs", article: "resource://bloat/grabbing.sys.mjs", words: "resource://bloat/grabbing.sys.mjs", selector: "resource://bloat/grabbing.sys.mjs", trial: "resource://bloat/dates.sys.mjs", ContentDOMReference: "resource://gre/modules/ContentDOMReference.sys.mjs", Photos: "resource://bloat/photos.sys.mjs", answer: "resource://bloat/pretend.sys.mjs", setTimeout: "resource://gre/modules/Timer.sys.mjs" });
const on = (n, usual) => Services.prefs.getBoolPref("bloat." + n, usual);
/** Fields that hold something about a person: their kind, or what they are called */
const PRIVATE = /mail|phone|tel|name|address|street|zip|postal|city|birth|iban|card|cc-|cvc|ssn|passw|user|login|vorname|nachname|strasse|plz/i;
const isPrivate = e => ["email", "tel", "password"].includes(e.type) || PRIVATE.test(`${e.name} ${e.id} ${e.autocomplete ?? ""}`) || /^[^\s@]+@[^\s@]+\.[^\s@]{2,}$/.test(e.value.trim());
export class HyperPageChild extends JSWindowActorChild {
  actorCreated() { this.ids = new WeakMap(); this.next = 0; }
  /** What goes wrong beside a page is told, and the page goes on */
  safe(f) { try { const r = f(); return r?.catch ? r.catch(e => this.wrong(e)) : r; } catch (e) { this.wrong(e); } }
  wrong(e) { try { this.sendAsyncMessage("wrong", `${e}\n${e?.stack ?? ""}`); } catch {} }
  handleEvent(e) { if (!this.passes) this.safe(() => this.hear(e)); }
  hear(e) {
    const t = e.composedTarget ?? e.target;
    switch (e.type) {
      case "input": case "change":
        // Both reach the page before it could be cleaned otherwise
        if (t?.type === "file") { if (!e.isTrusted || !on("privacy.photos", true) || !(t.files?.length || t.bloatClean)) break; e.stopImmediatePropagation(); if (!t.bloatClean) this.clean(t); break; }
        // What an extension fills in is no press of the user, but a page nobody has touched signs nobody in
        if (t?.type === "password" && t.value && !this.signs && (e.isTrusted || this.document.hasBeenUserGestureActivated)) { this.signs = true; this.sendAsyncMessage("signs"); }
        if (e.type === "input" && e.isTrusted) this.typed(t);
        break;
      // A page can make these up, so only a real one counts, and only for the form that was typed into
      case "submit": if (e.isTrusted && this.forms?.has(t)) this.sent(); break;
      case "pagehide": if (e.isTrusted && this.told) this.sent(); break;
      case "DOMWindowCreated": if (on("pretend.place", false)) this.place(); if (on("rules.any", false)) this.rules(); break;
      case "DOMContentLoaded": this.arrived(); break;
      // Pages can put something into the clipboard only after a press. This arrives before what they put there
      case "click": if (e.isTrusted && on("safe.clipboard", true)) this.sendAsyncMessage("pressed"); break;
      // Copied by hand, with the keys or the menu
      case "keydown": if (e.isTrusted && e.ctrlKey && /^(c|x|insert)$/i.test(e.key)) this.sendAsyncMessage("copies"); break;
      case "contextmenu": if (e.isTrusted) this.sendAsyncMessage("copies"); break;
    }
  }
  sent() { this.sendAsyncMessage("sent"); this.told = false; this.forms = null; }
  /** The place the user typed in, before the page can ask */
  place() { const [a, b] = ["lat", "lng"].map(n => Services.prefs.getIntPref("bloat.pretend." + n, 9e8) / 1e4); if (a <= 90) lazy.answer(this.contentWindow, [a, b], lazy.setTimeout); }
  /** What the user wants different here. Asked for, because processes of pages have no business with the rules of other sites. */
  async rules() {
    const r = await this.sendQuery("rules");
    if (!this.contentWindow || !r) return;
    this.sheet("rules", r.css);
    if (!r.js) return;
    const W = this.contentWindow, go = () => { const s = Cu.Sandbox(W, { sandboxPrototype: W, sameZoneAs: W, wantXrays: false }); try { Cu.evalInSandbox(r.js, s, null, "Your script", 1); } catch (e) { W.console.error("Your script for this site: " + e); } finally { this.sandbox = s; } };
    if (this.document.readyState === "loading") this.document.addEventListener("DOMContentLoaded", () => this.safe(go), { once: true }); else go();
  }
  arrived() {
    if (this.contentWindow === this.contentWindow.top && on("read.on", false) && !this.manager.browsingContext.usePrivateBrowsing) this.remember(); if (on("privacy.streamer", false)) this.hide(true); }
  /** Twelve seconds in front of somebody count as read */
  remember() {
    let left = 12;
    const W = this.contentWindow, step = () => { if (!this.contentWindow || Cu.isDeadWrapper(W)) return; const D = this.document; if (!D.hidden && --left <= 0) { if (!D.querySelector("input[type=password]")) this.sendAsyncMessage("read", { title: D.title.slice(0, 300), words: lazy.words(D).slice(0, 20_000) }); return; } lazy.setTimeout(step, 1000); };
    lazy.setTimeout(step, 1000);
  }
  /** Larger fields, for "Never lose text". What is private by its kind is left out. */
  keep(t) {
    if (!on("texts", true) || this.manager.browsingContext.usePrivateBrowsing) return;
    const e = t.isContentEditable ? t.closest('[contenteditable=""], [contenteditable=true], [contenteditable=plaintext-only]') ?? t : t.localName === "textarea" || t.localName === "input" && t.type === "text" && !PRIVATE.test(`${t.name} ${t.id} ${t.autocomplete ?? ""}`) ? t : null;
    if (!e || e.closest("[role=search]")) return;
    this.later ??= new WeakMap();
    if (this.later.get(e)) return;
    this.later.set(e, true);
    lazy.setTimeout(() => this.safe(() => { this.later.delete(e); if (this.contentWindow) this.sendAsyncMessage("text", { where: lazy.selector(e).slice(0, 300), text: (e.isContentEditable ? e.innerText : e.value ?? "").slice(0, 40_000) }); }), 1500);
  }
  typed(t) {
    if (!t || t.type === "search" || t.closest?.("[role=search], form[action*=search]")) return;
    if (!this.told) { this.told = true; this.sendAsyncMessage("typed"); }
    if (t.form) (this.forms ??= new WeakSet()).add(t.form);
    this.keep(t);
    if (typeof t.value !== "string" || !on("privacy.leak", true)) return;
    // Short words are in every address, so they say nothing
    const v = isPrivate(t) && t.value.trim().length >= 6 ? t.value.slice(0, 300) : "";
    if (!v && !this.ids.has(t)) return;
    if (!this.ids.has(t)) this.ids.set(t, ++this.next);
    this.sendAsyncMessage("private", { id: this.ids.get(t), v });
  }
  /** Pictures leave without the place, the time and the camera in them */
  async clean(t) {
    t.bloatClean = true;
    try {
      const l = await Promise.all([...t.files].map(f => lazy.Photos.clean(f, this.contentWindow)));
      if (l.some((f, n) => f !== t.files[n])) { t.mozSetFileArray(l); this.sendAsyncMessage("cleaned", { many: l.length }); }
    } catch (e) { this.wrong(e); } finally {
      const W = this.contentWindow;
      // Now it is for the page
      this.passes = true;
      try { for (const n of ["input", "change"]) t.dispatchEvent(new W.Event(n, { bubbles: true, composed: n === "input" })); } finally { this.passes = false; }
      // The second event of the same choice may still be on its way
      lazy.setTimeout(() => { t.bloatClean = false; }, 300);
    }
  }
  sheet(name, css) {
    const u = this.contentWindow?.windowUtils;
    if (!u) return;
    this.sheets ??= {};
    if (this.sheets[name]) { try { u.removeSheet(this.sheets[name], u.USER_SHEET); } catch {} this.sheets[name] = null; }
    if (css) { const s = Services.io.newURI("data:text/css;charset=utf-8," + encodeURIComponent(css)); u.loadSheet(s, u.USER_SHEET); this.sheets[name] = s; }
  }
  /** While others see the screen: names, addresses and numbers in fields, and whatever a page marks as such */
  hide(yes) { this.sheet("streamer", yes ? `input[type=email], input[type=tel], input[type=password], input[autocomplete*=name], input[autocomplete*=address], input[autocomplete*=cc-], input[name*=mail i], input[name*=phone i], [itemprop=email], [itemprop=telephone], a[href^="mailto:"], a[href^="tel:"], [data-private] { filter: blur(7px) !important; } input:focus { filter: none; }` : ""); }
  /** A part of another site stays out until it is pressed */
  embed({ id, name, url }) {
    const D = this.document, f = [...D.querySelectorAll("iframe, embed, object")].find(x => x.browsingContext?.id === id);
    if (!f || f.previousElementSibling?.bloatEmbed) return;
    const box = D.createElement("div"), r = f.getBoundingClientRect(), root = box.openOrClosedShadowRoot ?? box.attachShadow({ mode: "closed" });
    box.bloatEmbed = true;
    box.style.cssText = `display:inline-block;width:${Math.max(r.width, 200)}px;height:${Math.max(Math.min(r.height, 800), 60)}px;max-width:100%`;
    const b = D.createElement("button");
    b.textContent = `Show this from ${name}`;
    b.style.cssText = "all:unset;box-sizing:border-box;width:100%;height:100%;display:grid;place-content:center;background:#151515;color:#eee;border-radius:12px;font:500 14px 'Segoe UI',sans-serif;cursor:pointer;text-align:center;padding:12px";
    b.addEventListener("click", e => { if (e.isTrusted) this.safe(async () => { await this.sendQuery("want", { url }); box.remove(); f.style.removeProperty("display"); f.src = url; }); });
    root.append(b);
    f.before(box);
    f.style.setProperty("display", "none", "important");
  }
  receiveMessage(m) { return this.safe(() => this.take(m)); }
  take(m) {
    switch (m.name) {
      case "embed": return this.embed(m.data);
      // Offline only stops what is new. This also ends what is open: loads and WebSockets
      case "offline": return this.contentWindow.stop();
      case "streamer": return this.hide(m.data);
      case "write": { const e = this.document.activeElement; if (e && "value" in e) { e.setUserInput?.(m.data) ?? (e.value = m.data); return true; } return false; }
      case "facts": return this.facts();
      case "rules": return this.sheet("rules", m.data.css);
      case "pick": { const e = lazy.ContentDOMReference.resolve(m.data); return e && e !== this.document.body && e !== this.document.documentElement ? lazy.selector(e) : null; }
      case "put": { const e = (m.data.id && lazy.ContentDOMReference.resolve(m.data.id)) ?? this.document.activeElement; if (!e) return false; e.focus(); if (e.isContentEditable) return this.document.execCommand("insertText", false, m.data.text); if (!("value" in e)) return false; e.setUserInput?.(m.data.text); return true; }
      case "grab": return m.data === "tables" ? lazy.tables(this.document) : m.data === "article" ? lazy.article(this.document) : m.data === "words" ? lazy.words(this.document) : lazy.trial(this.document.body?.innerText.slice(0, 200_000) ?? "");
      case "tricks": return this.tricks();
      case "size": { const e = this.document.scrollingElement ?? this.document.documentElement; return { width: Math.min(e.scrollWidth, 8000), height: Math.min(e.scrollHeight, 30_000) }; }
      case "cover": return this.cover(m.data);
      case "media": for (const e of this.document.querySelectorAll("video, audio")) { if (m.data.volume >= 0) e.volume = Math.min(1, m.data.volume); if (m.data.speed > 0) e.playbackRate = Math.min(4, m.data.speed); } return;
    }
  }
  async tricks() {
    const { out, clocks } = lazy.tricks(this.contentWindow), all = [...out, ...await lazy.watched(this.contentWindow, clocks, lazy.setTimeout)];
    this.sheet("tricks", all.length ? "[data-bloat-trick] { outline: 3px solid #e8a33d !important; outline-offset: 2px !important; }" : "");
    for (const x of all) x.e.setAttribute("data-bloat-trick", "");
    return all.map(x => ({ why: x.why, what: x.what }));
  }
  /** Before a picture: fields, addresses, numbers of phones, cards and accounts are covered. The page itself is not changed. */
  cover(yes) {
    const W = this.contentWindow, H = W.CSS.highlights;
    this.sheet("cover", yes ? "::highlight(bloat-cover) { color: transparent !important; background-color: #8a8a8a !important; } input:not([type=button], [type=submit], [type=checkbox], [type=radio]), textarea { filter: blur(8px) !important; }" : "");
    if (!yes) { H?.delete("bloat-cover"); return 0; }
    const w = this.document.createTreeWalker(this.document.body, W.NodeFilter.SHOW_TEXT), l = [], re = /[\w.+-]+@[\w-]+(\.[\w-]+)+|\b[A-Z]{2}\d{2}(?:\s?[A-Z0-9]{4}){3,7}(?:\s?[A-Z0-9]{1,3})?\b|\b(?:\d[ -]?){13,19}\b|(?<![\w.])(?:\+|00)\d[\d\s()/-]{7,18}\d\b|\b0\d{2,5}[\s/-]\d[\d\s-]{4,12}\d\b|\b(?:\d{1,3}\.){3}\d{1,3}\b/g;
    for (let n; (n = w.nextNode()) && l.length < 3000;) for (const m of n.data.matchAll(re)) { const r = new W.Range(); r.setStart(n, m.index); r.setEnd(n, m.index + m[0].length); l.push(r); }
    H.set("bloat-cover", new W.Highlight(...l));
    return l.length;
  }
  /** What a site can read here, for the fingerprint lab */
  facts() {
    const W = this.contentWindow.wrappedJSObject, n = W.navigator, s = W.screen, d = Intl.DateTimeFormat().resolvedOptions();
    const get = f => { try { return String(f()); } catch { return "?"; } };
    return { "Browser": get(() => n.userAgent), "System": get(() => n.platform), "Languages": get(() => n.languages.join(", ")), "Time zone": get(() => new W.Intl.DateTimeFormat().resolvedOptions().timeZone) || d.timeZone, "Processor cores": get(() => n.hardwareConcurrency), "Screen": get(() => `${s.width} × ${s.height}, ${s.colorDepth} bit`), "Window": get(() => `${W.innerWidth} × ${W.innerHeight}`), "Touch points": get(() => n.maxTouchPoints), "Do not sell": get(() => n.globalPrivacyControl), "Graphics card": get(() => { const g = W.document.createElement("canvas").getContext("webgl"), e = g?.getExtension("WEBGL_debug_renderer_info"); return g ? g.getParameter(e ? e.UNMASKED_RENDERER_WEBGL : g.RENDERER) : "none"; }), "Picture test": get(() => { const c = W.document.createElement("canvas"); c.width = 60; c.height = 20; const x = c.getContext("2d"); x.fillText("bloat", 2, 12); let h = 0; for (const ch of c.toDataURL()) h = (h * 31 + ch.charCodeAt(0)) >>> 0; return h.toString(16); }) };
  }
}
