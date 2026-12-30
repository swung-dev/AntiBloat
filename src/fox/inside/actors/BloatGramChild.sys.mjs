import { setTimeout, clearTimeout } from "resource://gre/modules/Timer.sys.mjs";
// Beside Telegram's page: puts our design on, says whether there is a call, and starts `gram.js` if something of it is switched on.
/** Runs in the page before its own scripts. The page starts its background part as a worker: ours comes first in the same one. */
const START = String((code, on) => {
  if (/[?&]noWorker=1/.test(location.search)) return void (0, eval)(code)(on);
  const make = t => URL.createObjectURL(new Blob([t], { type: "text/javascript" })), first = make(`(${code})(${JSON.stringify(on)});`);
  for (const n of ["SharedWorker", "Worker"]) if (window[n]) window[n] = new Proxy(window[n], { construct: (T, [u, o], N) => Reflect.construct(T, [/\/index\.worker[\w.-]*\.js/.test(u) ? make(`import ${JSON.stringify(first)};\nimport ${JSON.stringify(String(u))};`) : u, o], N) });
});
/** Also without our design */
const MARKS = `.bubble[bloat-gone] .bubble-content-wrapper { opacity: .55; } .bubble[bloat-gone] .time-inner::before { content: "deleted  "; } .bubble[bloat-was]:not([bloat-gone]) .time-inner { text-decoration: underline dotted; }`;
export class BloatGramChild extends JSWindowActorChild {
  handleEvent(e) {
    const W = this.contentWindow, P = W.wrappedJSObject;
    if (e.type === "DOMContentLoaded") { this.sendAsyncMessage("cord-here"); if (this.on) this.marks(); return; }
    // A press on a message makes the page ask for its window, which may be out of sight
    const was = P.focus;
    Cu.exportFunction(() => { this.sendAsyncMessage("cord-focus"); was.call(P); }, P, { defineAs: "focus" });
    const g = Services.cpmm.sharedData.get("bloat-gram");
    if (!g || !Object.values(g.on).some(Boolean)) return;
    this.on = g.on;
    P.eval(`(${START})(${JSON.stringify(g.code)}, ${JSON.stringify(g.on)})`);
  }
  receiveMessage({ name, data }) {
    if (name === "cord-design") this.dress(data);
    return name === "cord-state" ? this.state() : null;
  }
  /** Only how many chats have something new, and whether there is a call */
  async state() {
    const call = !!this.document?.querySelector(".call-container, .group-call");
    let unread = 0;
    try { const n = await this.contentWindow.wrappedJSObject.rootScope.managers.dialogsStorage.getFolderUnreadCount(0); unread = Number(n?.unreadUnmutedCount) || 0; } catch {}
    return { call, unread };
  }
  /** `css`: our design. Empty: Telegram as it is. */
  dress(css) {
    const u = this.contentWindow?.windowUtils, was = this.sheet;
    if (!u || css === this.css) return;
    this.css = css;
    this.sheet = css ? Services.io.newURI("data:text/css;charset=utf-8," + encodeURIComponent(css)) : null;
    // First the new one, then the old one goes, so nothing blinks
    if (this.sheet) u.loadSheet(this.sheet, u.AUTHOR_SHEET);
    if (was) try { u.removeSheet(was, u.AUTHOR_SHEET); } catch {}
  }
  /** Which messages were deleted or changed: `gram.js` says it, and here they get their sign */
  marks() {
    const W = this.contentWindow, D = this.document, known = new Map(), LOW = 2 ** 32;
    W.windowUtils.loadSheet(Services.io.newURI("data:text/css;charset=utf-8," + encodeURIComponent(MARKS)), W.windowUtils.AUTHOR_SHEET);
    const put = () => {
      const n = W.localStorage.getItem("current_account") || "1";
      for (const b of D.querySelectorAll(".bubble[data-mid]")) {
        const k = known.get(`${n}:${b.dataset.peerId}:${b.dataset.mid % LOW}`);
        if (!k) continue;
        if (k.gone) b.setAttribute("bloat-gone", "");
        if (k.was.length) { b.setAttribute("bloat-was", ""); b.querySelector(".time-inner")?.setAttribute("title", "Before: " + k.was.join("\n— ")); }
      }
    };
    const soon = () => { clearTimeout(this.soon); this.soon = setTimeout(() => { if (!Cu.isDeadWrapper(W)) put(); }, 60); };
    const c = this.channel = new W.BroadcastChannel("bloatgram");
    c.onmessage = e => { for (const [k, gone, was] of e.data?.marks ?? []) known.set(k, { gone, was }); soon(); };
    c.postMessage(Cu.cloneInto({ ask: true }, W));
    // The part in the background may not be there yet
    setTimeout(() => { if (!Cu.isDeadWrapper(W)) c.postMessage(Cu.cloneInto({ ask: true }, W)); }, 4000);
    new W.MutationObserver(soon).observe(D.body, { childList: true, subtree: true });
  }
}
