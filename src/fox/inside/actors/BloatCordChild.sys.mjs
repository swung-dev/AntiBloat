import { names, find, weave } from "resource://bloat/parts.sys.mjs";
import { setTimeout, clearTimeout } from "resource://gre/modules/Timer.sys.mjs";
// Beside Discord's page: presses its own buttons and reads whether they are on. It never reads messages, names or the sign-in.
export class BloatCordChild extends JSWindowActorChild {
  handleEvent(e) {
    if (e.type === "DOMContentLoaded") return this.sendAsyncMessage("cord-here");
    // A press on a message makes the page ask for its window, which may be out of sight
    const W = this.contentWindow.wrappedJSObject, was = W.focus;
    Cu.exportFunction(() => { this.sendAsyncMessage("cord-focus"); was.call(W); }, W, { defineAs: "focus" });
    const g = Services.cpmm.sharedData.get("bloat-more");
    // Discord does not allow its page to run text as code, so this is a room of its own beside it that shares its objects
    if (g?.on.stereo) Cu.evalInSandbox(`(${g.code})()`, new Cu.Sandbox(this.contentWindow, { sandboxPrototype: this.contentWindow, sameZoneAs: this.contentWindow, wantXrays: false }));
  }
  /** Discord's class names are a name and a hash. The first two switches in the corner of the user are the microphone and the headphones, in every language. */
  corner() { return this.document?.querySelector('[class*="panels_"]'); }
  switches() { return [...this.corner()?.querySelectorAll('button[role="switch"]') ?? []].slice(0, 2); }
  receiveMessage({ name, data }) {
    switch (name) {
      case "cord-state": { this.wear(); const [m, d] = this.switches().map(b => b.getAttribute("aria-checked") === "true"); return { mute: m, deaf: d, call: !!this.corner()?.querySelector('[class*="rtcConnectionStatus"], [class*="connection_"] [class*="voiceButton"]') }; }
      case "cord-press": this.switches()[data === "deaf" ? 1 : 0]?.click(); return null;
      case "cord-design": this.dress(data); return null;
    }
    return null;
  }
  /** `css`: our design with places instead of classes. Empty: Discord as it is. */
  dress(css) {
    this.css = css;
    this.count = -1;
    // Discord loads the styles of a part when it is needed for the first time
    this.sees ??= (() => { const W = this.contentWindow, o = new W.MutationObserver(() => { clearTimeout(this.soon); this.soon = setTimeout(() => this.wear(), 120); }); o.observe(this.document.head, { childList: true }); return o; })();
    this.wear();
  }
  wear() {
    const D = this.contentWindow && !Cu.isDeadWrapper(this.contentWindow) ? this.document : null, u = D && this.contentWindow.windowUtils;
    if (!u) return;
    const n = D.styleSheets.length;
    if (n === this.count) return;
    this.count = n;
    const letters = this.css ? find(names(D.styleSheets)) : {}, text = this.css ? weave(this.css, letters) : "", was = this.sheet;
    if (text === this.text) return;
    this.text = text;
    this.sheet = text ? Services.io.newURI("data:text/css;charset=utf-8," + encodeURIComponent(text)) : null;
    // First the new one, then the old one goes, so nothing blinks
    if (this.sheet) u.loadSheet(this.sheet, u.AUTHOR_SHEET);
    if (was) try { u.removeSheet(was, u.AUTHOR_SHEET); } catch {}
  }
}
