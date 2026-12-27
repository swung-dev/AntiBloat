// Connects Spotify with the panel of AntiBloat on this PC: likes, the queue and the words of a song.
// AntiBloat writes this file. It talks to 127.0.0.1 only, and sends nothing anywhere else.
(async function antibloat() {
  const wait = (ms) => new Promise((r) => setTimeout(r, ms));
  const seen = () => !!document.querySelector(".Root__main-view, .main-view-container, #main main");
  const ready = () => window.Spicetify?.Player?.origin && window.Spicetify?.CosmosAsync && window.Spicetify?.Platform;
  for (let n = 0; !ready(); n++) {
    await wait(250);
    // Now and then Spotify has loaded everything before Spicetify starts to listen, and both wait for each other.
    // One more empty piece makes Spotify look through its list again.
    if (n === 24 && seen()) {
      const list = Object.keys(window).find((k) => k.startsWith("webpackChunk"));
      try { window[list]?.push([[Symbol("antibloat")], {}, (r) => r.O && r.O()]); } catch { /* another version of Spotify */ }
    }
  }
  const { Player } = Spicetify;
  let socket, words = false, last = "", pause = 2000;
  const send = (m) => { if (socket?.readyState === 1) socket.send(JSON.stringify(m)); };
  const names = (l) => (l || []).map((a) => a.name).filter(Boolean).join(", ");

  const song = () => {
    const d = Player.data;
    const next = (d?.nextItems || []).filter((t) => t.uri?.startsWith("spotify:") && !t.uri.startsWith("spotify:delimiter")).slice(0, 30)
      .map((t) => ({ uri: t.uri, uid: t.uid || "", title: t.name || t.metadata?.title || "", by: names(t.artists) || t.metadata?.artist_name || "" })).filter((t) => t.title);
    let liked = null;
    try { liked = !!Player.getHeart(); } catch { /* not for this kind */ }
    const m = JSON.stringify({ t: "song", uri: d?.item?.uri || "", liked, next });
    if (m !== last && socket?.readyState === 1) { last = m; socket.send(m); }
  };
  // The slider in Spotify itself. The one in the mixer of Windows is another one
  const volume = () => {
    let on = null;
    try { on = [Number(Player.getVolume()), !!Player.getMute()]; } catch { /* another version of Spotify */ }
    if (on && !Number.isNaN(on[0])) send({ t: "volume", at: on[0], mute: on[1] });
  };
  const lyrics = async () => {
    const uri = Player.data?.item?.uri || "";
    if (!words || !uri) return;
    let lines = [];
    if (uri.startsWith("spotify:track:")) {
      try {
        const r = await Spicetify.CosmosAsync.get(`https://spclient.wg.spotify.com/color-lyrics/v2/track/${uri.split(":")[2]}?format=json&vocalRemoval=false&market=from_token`);
        const timed = r?.lyrics?.syncType !== "UNSYNCED";
        lines = (r?.lyrics?.lines || []).map((l) => [timed ? Number(l.startTimeMs) : -1, l.words]);
      } catch { /* Spotify has no words for it */ }
    }
    if (uri === Player.data?.item?.uri) send({ t: "words", uri, lines });
  };
  const jump = async (m) => {
    try { await Spicetify.Platform.PlayerAPI.skipTo({ uri: m.uri, uid: m.uid }); }
    catch { for (let n = 0; n <= m.n; n++) { Player.next(); await wait(120); } }
  };
  const connect = () => {
    socket = new WebSocket("ws://127.0.0.1:__PORT__/__KEY__");
    socket.onopen = async () => {
      pause = 2000; last = "";
      send({ t: "hello", shown: seen() });
      song(); volume();
      if (!seen()) { for (let n = 0; n < 60 && !seen(); n++) await wait(500); send({ t: "hello", shown: seen() }); }
    };
    socket.onmessage = (e) => {
      const m = JSON.parse(e.data);
      if (m.do === "like") { Player.toggleHeart(); setTimeout(song, 500); setTimeout(song, 1500); }
      else if (m.do === "jump") jump(m);
      else if (m.do === "play") Player.play();
      else if (m.do === "volume") Player.setVolume(Math.min(1, Math.max(0, m.at)));
      else if (m.do === "mute") { Player.setMute(!!m.on); setTimeout(volume, 150); }
      else if (m.do === "words") { words = m.on; lyrics(); }
    };
    // AntiBloat is not running: ask again, less and less often
    socket.onclose = () => { setTimeout(connect, pause); pause = Math.min(pause * 1.5, 30000); };
  };
  Player.addEventListener("songchange", () => { song(); lyrics(); setTimeout(song, 700); });
  try { Spicetify.Platform.PlayerAPI._events.addListener("queue_update", () => setTimeout(song, 100)); } catch { /* the next song tells it as well */ }
  try { Spicetify.Platform.PlaybackAPI._events.addListener("volume", volume); } catch { setInterval(volume, 2000); }
  connect();
})();
