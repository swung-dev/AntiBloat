// What AntiBloat may ask from outside: "firefox -bloat panic". Only words from this list, never code or addresses.
import { wrong } from "resource://bloat/problems.sys.mjs";
const lazy = {};
ChromeUtils.defineESModuleGetters(lazy, { Acts: "resource://bloat/acts.sys.mjs", Hyper: "resource://bloat/hyper.sys.mjs", Cord: "resource://bloat/cord.sys.mjs" });
const BROWSER = { panic: () => lazy.Acts.panic(), hyper: () => lazy.Hyper.open() };
const ID = Components.ID("{6f3f1a54-0d5e-4b7e-9c26-5f3f0c1a77d1}"), NAME = "@antibloat/words;1";
const handler = {
  QueryInterface: ChromeUtils.generateQI(["nsICommandLineHandler", "nsIFactory"]),
  createInstance(iid) { return this.QueryInterface(iid); },
  helpInfo: "",
  handle(c) {
    try {
      const w = c.handleFlagWithParam("bloat", false), cord = lazy.Cord.is(), DO = cord ? lazy.Cord.WORDS : BROWSER;
      if (w) { c.preventDefault = true; if (Object.hasOwn(DO, w)) Promise.resolve(DO[w]()).catch(e => wrong("word " + w, e)); }
      // There is only one window of it
      else if (cord) { if (c.state !== Ci.nsICommandLine.STATE_INITIAL_LAUNCH) { c.preventDefault = true; lazy.Cord.show(); } }
      // Opened again while it hides: that is a way back, not a second window
      else if (lazy.Acts.hidden) { if (!c.length) c.preventDefault = true; lazy.Acts.back(); }
    } catch (e) { wrong("words", e); }
  },
};
export const Words = { begin() { Components.manager.QueryInterface(Ci.nsIComponentRegistrar).registerFactory(ID, "BloatBrowser words", NAME, handler); Services.catMan.addCategoryEntry("command-line-handler", "a-bloat", NAME, false, true); } };
