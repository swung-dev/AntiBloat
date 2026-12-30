const lazy = {};
ChromeUtils.defineESModuleGetters(lazy, { Cord: "resource://bloat/cord.sys.mjs" });
export class BloatCordParent extends JSWindowActorParent {
  receiveMessage({ name }) { if (name === "cord-focus") lazy.Cord.show(); else if (name === "cord-here") lazy.Cord.wear(); }
}
