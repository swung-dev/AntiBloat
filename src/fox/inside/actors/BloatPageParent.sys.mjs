const lazy = {};
ChromeUtils.defineESModuleGetters(lazy, { Forget: "resource://bloat/forget.sys.mjs", Rules: "resource://bloat/rules.sys.mjs", Texts: "resource://bloat/texts.sys.mjs", Read: "resource://bloat/read.sys.mjs", site: "resource://bloat/net.sys.mjs", Clips: "resource://bloat/clips.sys.mjs", Guard: "resource://bloat/guard.sys.mjs", Say: "resource://bloat/say.sys.mjs", wrong: "resource://bloat/problems.sys.mjs" });
export class BloatPageParent extends JSWindowActorParent {
  get browser() { return this.browsingContext?.top?.embedderElement; }
  receiveMessage(m) { try { return this.take(m); } catch (e) { lazy.wrong("page " + m.name, e); return null; } }
  take(m) {
    if (m.name === "wrong") { lazy.wrong("beside a page", m.data); return null; }
    const b = this.browser;
    if (!b) return null;
    switch (m.name) {
      case "typed": b.bloatTyped = true; this.held = b; return null;
      case "private": lazy.Guard.hear(b, this.manager.innerWindowId + "/" + m.data.id, m.data.v); return null;
      case "sent": lazy.Guard.sent(b); b.bloatTyped = false; return null;
      // Somebody signs in here
      case "signs": if (!this.browsingContext.usePrivateBrowsing) lazy.Forget.keep(lazy.site(this.browsingContext.top.currentWindowGlobal.documentPrincipal.URI ?? b.currentURI)); return null;
      // Whose rules, is what the engine says and not the page
      case "rules": { const s = lazy.site(this.manager.documentPrincipal.URI ?? this.manager.documentURI); return { css: lazy.Rules.css(s), js: lazy.Rules.js(s) }; }
      case "text": if (!this.browsingContext.usePrivateBrowsing) lazy.Texts.hear(this.manager.documentURI.spec, String(m.data.where), String(m.data.text)); return null;
      case "read": if (!this.browsingContext.usePrivateBrowsing) lazy.Read.hear(this.manager.documentURI.spec, String(m.data.title), String(m.data.words)); return null;
      case "pressed": lazy.Clips.look(b, this.manager); return null;
      case "want": lazy.Guard.want(b, m.data.url); return true;
      case "cleaned": lazy.Say.now(b, m.data.many === 1 ? "Place and camera were taken out of the picture" : `Place and camera were taken out of ${m.data.many} pictures`); return null;
    }
    return null;
  }
  /** Another page, and nothing typed there yet */
  didDestroy() { if (this.held) this.held.bloatTyped = false; }
}
