// Runs beside a page, never inside of it: the page cannot see it. What is only needed now and then is loaded then.
const lazy = {};
ChromeUtils.defineESModuleGetters(lazy, { Photos: "resource://bloat/photos.sys.mjs", answer: "resource://bloat/pretend.sys.mjs", setTimeout: "resource://gre/modules/Timer.sys.mjs" });
const on = (n, usual) => Services.prefs.getBoolPref("bloat." + n, usual);
/** Fields that hold something about a person: their kind, or what they are called */
const PRIVATE = /mail|phone|tel|name|address|street|zip|postal|city|birth|iban|card|cc-|cvc|ssn|passw|user|login|vorname|nachname|strasse|plz/i;
const isPrivate = e => ["email", "tel", "password"].includes(e.type) || PRIVATE.test(`${e.name} ${e.id} ${e.autocomplete ?? ""}`) || /^[^\s@]+@[^\s@]+\.[^\s@]{2,}$/.test(e.value.trim());
export class BloatPageChild extends JSWindowActorChild {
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
        if (e.type === "input" && e.isTrusted) this.typed(t);
        break;
      case "submit": case "pagehide": this.sendAsyncMessage("sent"); this.sent = true; break;
      case "DOMWindowCreated": if (on("pretend.place", false)) this.place(); break;
      case "DOMContentLoaded": this.arrived(); break;
      // Pages put something into the clipboard only after a press
      case "click": if (e.isTrusted && on("safe.clipboard", true)) lazy.setTimeout(() => this.safe(() => this.sendAsyncMessage("pressed")), 350); break;
    }
  }
  /** The place the user typed in, before the page can ask */
  place() { const [a, b] = ["lat", "lng"].map(n => Services.prefs.getIntPref("bloat.pretend." + n, 9e8) / 1e4); if (a <= 90) lazy.answer(this.contentWindow, [a, b], lazy.setTimeout); }
  arrived() { if (on("privacy.streamer", false)) this.hide(true); }
  typed(t) {
    if (!t || t.type === "search" || t.closest?.("[role=search], form[action*=search]")) return;
    if (!this.told) { this.told = true; this.sendAsyncMessage("typed"); }
    if (typeof t.value !== "string" || !on("privacy.leak", true)) return;
    if (!this.ids.has(t)) this.ids.set(t, ++this.next);
    const id = this.ids.get(t), v = t.value;
    // Short words are in every address, so they say nothing
    const send = () => this.sendAsyncMessage("private", { id, v: isPrivate(t) && v.trim().length >= 6 ? v.slice(0, 300) : "" });
    send();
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
  embed({ id, name }) {
    const D = this.document, f = [...D.querySelectorAll("iframe, embed, object")].find(x => x.browsingContext?.id === id);
    if (!f || f.previousElementSibling?.bloatEmbed) return;
    const box = D.createElement("div"), r = f.getBoundingClientRect(), root = box.openOrClosedShadowRoot ?? box.attachShadow({ mode: "closed" });
    box.bloatEmbed = true;
    box.style.cssText = `display:inline-block;width:${Math.max(r.width, 200)}px;height:${Math.max(Math.min(r.height, 800), 60)}px;max-width:100%`;
    const b = D.createElement("button");
    b.textContent = `Show this from ${name}`;
    b.style.cssText = "all:unset;box-sizing:border-box;width:100%;height:100%;display:grid;place-content:center;background:#151515;color:#eee;border-radius:12px;font:500 14px 'Segoe UI',sans-serif;cursor:pointer;text-align:center;padding:12px";
    b.addEventListener("click", e => { if (e.isTrusted) this.safe(async () => { await this.sendQuery("want", { url: f.src || f.data }); box.remove(); f.style.removeProperty("display"); const s = f.src; if (s) f.src = s; }); });
    root.append(b);
    f.before(box);
    f.style.setProperty("display", "none", "important");
  }
  receiveMessage(m) { return this.safe(() => this.take(m)); }
  take(m) {
    switch (m.name) {
      case "embed": return this.embed(m.data);
      case "streamer": return this.hide(m.data);
      case "write": { const e = this.document.activeElement; if (e && "value" in e) { e.setUserInput?.(m.data) ?? (e.value = m.data); return true; } return false; }
      case "facts": return this.facts();
    }
  }
  /** What a site can read here, for the fingerprint lab */
  facts() {
    const W = this.contentWindow.wrappedJSObject, n = W.navigator, s = W.screen, d = Intl.DateTimeFormat().resolvedOptions();
    const get = f => { try { return String(f()); } catch { return "?"; } };
    return { "Browser": get(() => n.userAgent), "System": get(() => n.platform), "Languages": get(() => n.languages.join(", ")), "Time zone": get(() => new W.Intl.DateTimeFormat().resolvedOptions().timeZone) || d.timeZone, "Processor cores": get(() => n.hardwareConcurrency), "Screen": get(() => `${s.width} × ${s.height}, ${s.colorDepth} bit`), "Window": get(() => `${W.innerWidth} × ${W.innerHeight}`), "Touch points": get(() => n.maxTouchPoints), "Do not sell": get(() => n.globalPrivacyControl), "Graphics card": get(() => { const g = W.document.createElement("canvas").getContext("webgl"), e = g?.getExtension("WEBGL_debug_renderer_info"); return g ? g.getParameter(e ? e.UNMASKED_RENDERER_WEBGL : g.RENDERER) : "none"; }), "Picture test": get(() => { const c = W.document.createElement("canvas"); c.width = 60; c.height = 20; const x = c.getContext("2d"); x.fillText("bloat", 2, 12); let h = 0; for (const ch of c.toDataURL()) h = (h * 31 + ch.charCodeAt(0)) >>> 0; return h.toString(16); }) };
  }
}
