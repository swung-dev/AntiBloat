// In front of Discord's part for voice (`discord.js`). If this version of Discord allows it, the changed one is used (`stereo.js`, see `stereo.rs`): one channel goes through the filters for echo, noise and volume as always, two pass them by.
// Who asks for two channels is the plugin Stereo. Without plugins it is done here, if it was chosen in the menu of the icon. Only with Discord's own options.
"use strict";
const there = require("fs").existsSync(require("path").join(__dirname, "stereo.js")), V = module.exports = require(there ? "./stereo.js" : "./discord.js");
/** For the plugin: whether two channels can arrive as two */
V.hCordStereo = there;
if (there && process.env.HYPER_STEREO === "1") {
  /** Bits a second. Opus takes up to 510 000, and above 320 000 nobody hears a difference */
  const RATE = 320_000;
  const wide = o => {
    const n = { ...o };
    if (n.audioEncoder) n.audioEncoder = { ...n.audioEncoder, channels: 2, rate: Math.max(n.audioEncoder.rate ?? 0, RATE), params: { ...n.audioEncoder.params, stereo: "1" } };
    if (n.encodingVoiceBitRate != null) n.encodingVoiceBitRate = Math.max(n.encodingVoiceBitRate, RATE);
    // Repairs for lost packets make Opus take its narrow way for speech
    if ("fec" in n || n.audioEncoder) n.fec = false;
    return n;
  };
  const make = V.createVoiceConnectionWithOptions;
  // Streams have their own function and are in stereo already
  V.createVoiceConnectionWithOptions = (...a) => { const c = make(...a), set = c.setTransportOptions; c.setTransportOptions = o => set(wide(o)); return c; };
}
