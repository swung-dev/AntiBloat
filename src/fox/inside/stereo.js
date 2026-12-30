// The own voice in stereo and as the microphone gives it. Discord's page does the same by itself when a screen is shared with its sound; for a voice it asks for mono and lets echo cancelling, a noise filter and automatic volume work on it.
// Runs in the page before its own scripts, and only if it is switched on. Nothing is sent anywhere else, and no part of Discord is replaced.
() => {
  const LEAST = 128_000, MOST = 510_000, AS_IT_IS = { channelCount: { ideal: 2 }, sampleRate: { ideal: 48_000 }, echoCancellation: false, noiseSuppression: false, autoGainControl: false };
  const devices = MediaDevices.prototype, ask = devices.getUserMedia;
  devices.getUserMedia = function (c) { return ask.call(this, c?.audio ? { ...c, audio: { ...(typeof c.audio === "object" ? c.audio : {}), ...AS_IT_IS } } : c); };
  /** What the other side is said to want decides what the engine sends */
  const wide = sdp => {
    const n = /a=rtpmap:(\d+) opus\/48000/i.exec(sdp)?.[1];
    return n ? sdp.replace(new RegExp(`(a=fmtp:${n} )([^\\r\\n]*)`, "g"), (_, a, old) => a + [...old.split(";").map(p => p.trim()).filter(p => p && !/^(stereo|sprop-stereo|usedtx|maxaveragebitrate)=/i.test(p)), "stereo=1", "sprop-stereo=1", "usedtx=0", `maxaveragebitrate=${MOST}`].join(";")) : sdp;
  };
  const peer = RTCPeerConnection.prototype, take = peer.setRemoteDescription;
  peer.setRemoteDescription = function (d, ...r) { return take.call(this, d?.sdp ? { type: d.type, sdp: wide(d.sdp) } : d, ...r); };
  // The rate of the channel stays if it is higher
  const sender = RTCRtpSender.prototype, set = sender.setParameters;
  sender.setParameters = function (p, ...r) { if (this.track?.kind === "audio") for (const e of p?.encodings ?? []) e.maxBitrate = Math.max(e.maxBitrate ?? 0, LEAST); return set.call(this, p, ...r); };
}
