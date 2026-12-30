// Beside Discord's page: presses its own buttons and reads whether they are on. It never reads messages, names or the sign-in.
export class BloatCordChild extends JSWindowActorChild {
  handleEvent(e) {
    if (e.type === "DOMContentLoaded") return this.sendAsyncMessage("cord-here");
    // A press on a message makes the page ask for its window, which may be out of sight
    const W = this.contentWindow.wrappedJSObject, was = W.focus;
    Cu.exportFunction(() => { this.sendAsyncMessage("cord-focus"); was.call(W); }, W, { defineAs: "focus" });
  }
  /** Discord's class names are a name and a hash. The first two switches in the corner of the user are the microphone and the headphones, in every language. */
  corner() { return this.document?.querySelector('[class*="panels_"]'); }
  switches() { return [...this.corner()?.querySelectorAll('button[role="switch"]') ?? []].slice(0, 2); }
  receiveMessage({ name, data }) {
    switch (name) {
      case "cord-state": { const [m, d] = this.switches().map(b => b.getAttribute("aria-checked") === "true"); return { mute: m, deaf: d, call: !!this.corner()?.querySelector('[class*="rtcConnectionStatus"], [class*="connection_"] [class*="voiceButton"]') }; }
      case "cord-press": this.switches()[data === "deaf" ? 1 : 0]?.click(); return null;
      case "cord-colors": this.dress(data); return null;
    }
    return null;
  }
  dress(css) {
    const u = this.contentWindow?.windowUtils;
    if (!u) return;
    if (this.sheet) { try { u.removeSheet(this.sheet, u.AUTHOR_SHEET); } catch {} this.sheet = null; }
    if (css) { this.sheet = Services.io.newURI("data:text/css;charset=utf-8," + encodeURIComponent(css)); u.loadSheet(this.sheet, u.AUTHOR_SHEET); }
  }
}
