// What Hyper may ask from outside: "firefox -bloat panic". Only words from this list, never code or addresses.
import { wrong } from "resource://bloat/problems.sys.mjs";
const lazy = {};
ChromeUtils.defineESModuleGetters(lazy, { Acts: "resource://bloat/acts.sys.mjs", Hyper: "resource://bloat/hyper.sys.mjs", Look: "resource://bloat/look.sys.mjs" });
const BROWSER = { panic: () => lazy.Acts.panic(), hyper: () => lazy.Hyper.open(), look: () => lazy.Look.follow(), clear: () => lazy.Acts.clear() };
const ID = Components.ID("{6f3f1a54-0d5e-4b7e-9c26-5f3f0c1a77d1}"), NAME = "@hyper/words;1";
const handler = {
  QueryInterface: ChromeUtils.generateQI(["nsICommandLineHandler", "nsIFactory"]),
  createInstance(iid) { return this.QueryInterface(iid); },
  helpInfo: "",
  handle(c) {
    try {
      const w = c.handleFlagWithParam("bloat", false);
      if (w) { c.preventDefault = w !== "clear" || c.state !== Ci.nsICommandLine.STATE_INITIAL_LAUNCH; /* the dialog needs a window to lie in */ if (Object.hasOwn(BROWSER, w)) Promise.resolve(BROWSER[w]()).catch(e => wrong("word " + w, e)); }
      // Opened again while it hides: that is a way back, not a second window
      else if (lazy.Acts.hidden) { if (!c.length) c.preventDefault = true; lazy.Acts.back(); }
    } catch (e) { wrong("words", e); }
  },
};
export const Words = { begin() { Components.manager.QueryInterface(Ci.nsIComponentRegistrar).registerFactory(ID, "hBrowser words", NAME, handler); Services.catMan.addCategoryEntry("command-line-handler", "a-bloat", NAME, false, true); } };
