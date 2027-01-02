// Safe screenshots: the whole page as a picture, with addresses, numbers and names in fields covered first
const lazy = {};
ChromeUtils.defineESModuleGetters(lazy, { Downloads: "resource://gre/modules/Downloads.sys.mjs" });
export const Shots = {
  async take(w, safe = true) {
    const b = w.gBrowser.selectedBrowser, g = b.browsingContext.currentWindowGlobal, a = g.getActor("HyperPage"), many = safe ? await a.sendQuery("cover", true) : 0;
    try {
      const { width, height } = await a.sendQuery("size"), scale = Math.min(w.devicePixelRatio, 16_000 / Math.max(width, height, 1)), P = 4000, C = new w.OffscreenCanvas(Math.max(1, Math.floor(width * scale)), Math.max(1, Math.floor(height * scale))), c = C.getContext("2d");
      // In pieces, because the engine draws no picture without end
      for (let t = 0; t < height; t += P) { const h = Math.min(P, height - t), i = await g.drawSnapshot(new w.DOMRect(0, t, width, h), scale, "rgb(255,255,255)"); c.drawImage(i, 0, Math.floor(t * scale)); i.close(); }
      const data = new Uint8Array(await (await C.convertToBlob({ type: "image/png" })).arrayBuffer()), d = await lazy.Downloads.getPreferredDownloadsDirectory(), p = await IOUtils.createUniqueFile(d, `Screenshot ${new Date().toLocaleString("sv").replace(/:/g, ".")}.png`);
      await IOUtils.write(p, data);
      const t = Cc["@mozilla.org/widget/transferable;1"].createInstance(Ci.nsITransferable), img = Cc["@mozilla.org/image/tools;1"].getService(Ci.imgITools).decodeImageFromArrayBuffer(data.buffer, "image/png");
      t.init(null); t.addDataFlavor("image/png"); t.setTransferData("image/png", img);
      Services.clipboard.setData(t, null, Ci.nsIClipboard.kGlobalClipboard);
      return { path: p, many };
    } finally { if (safe) a.sendAsyncMessage("cover", false); }
  },
};
