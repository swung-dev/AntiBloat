const lazy = {};
ChromeUtils.defineESModuleGetters(lazy, { Cord: "resource://bloat/cord.sys.mjs" });
export class BloatCordParent extends JSWindowActorParent {
  receiveMessage({ name }) { if (name === "cord-focus") lazy.Cord.show(); else if (name === "cord-here") lazy.Cord.here(); }
}
/** The engine looks for the name of the page. Both do the same here. */
export { BloatCordParent as BloatGramParent };
