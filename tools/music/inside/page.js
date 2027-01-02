// Dresses Spotify in the look that was chosen in hMusic, and follows every change of it at once. It changes
// looks only: playing, requests and adverts between songs stay Spotify's own.
(() => {
  if (window !== top || window.hmusic) return;
  window.hmusic = true;
  const HOME = "/hmusic/";
  const root = document.documentElement;
  let look = {}, turn = 0, timer, changed = 0, next, glances;

  const fresh = path => fetch(`${HOME}${path}?${Date.now()}`, { cache: "no-store" });
  const back = () => document.getElementById("hmusic-back") ?? document.body.insertBefore(Object.assign(document.createElement("div"), { id: "hmusic-back" }), document.body.firstChild);

  const settle = piece => {
    // Only what came before it: something newer may still be on its way.
    for (let old = piece.previousElementSibling; old; old = old.previousElementSibling) {
      const gone = old;
      gone.classList.remove("is-there");
      setTimeout(() => { gone.remove(); if (gone.held) URL.revokeObjectURL(gone.held); }, 1000);
    }
    requestAnimationFrame(() => piece.classList.add("is-there"));
  };
  const fail = piece => piece.remove();

  const film = ({ name }) => {
    const piece = Object.assign(document.createElement("video"), { muted: true, loop: true, autoplay: true, playsInline: true, disablePictureInPicture: true });
    piece.defaultPlaybackRate = piece.playbackRate = look.speed;
    piece.oncanplay = () => { piece.oncanplay = null; piece.playbackRate = look.speed; settle(piece); rest(); };
    // Spotify hands out films without saying what they are, and the player wants to know.
    piece.onerror = async () => {
      piece.onerror = () => fail(piece);
      piece.held = URL.createObjectURL(new Blob([await (await fetch(HOME + name)).blob()], { type: name.endsWith("webm") ? "video/webm" : "video/mp4" }));
      piece.src = piece.held;
    };
    piece.src = HOME + name;
    back().append(piece);
  };
  const still = address => {
    if (look.tile) {
      const piece = document.createElement("div");
      piece.style.background = `url("${address}")`;
      back().append(piece);
      return settle(piece);
    }
    const piece = Object.assign(new Image(), { src: address, onload: () => settle(piece), onerror: () => fail(piece) });
    back().append(piece);
  };

  const show = () => {
    clearTimeout(timer);
    if (look.behind === "nothing") return document.getElementById("hmusic-back")?.remove();
    back().classList.toggle("drifts", look.drift);
    if (look.behind === "the cover") return cover(true);
    const all = look.behind === "my own" ? look.back : [];
    if (!all.length) return [...back().children].forEach(fail);
    const one = all[turn++ % all.length];
    one.film ? film(one) : still(HOME + one.name);
    if (all.length > 1 && look.every) timer = setTimeout(show, look.every * 60_000);
  };

  // The cover of the song that plays, in the largest size there is.
  let seen;
  const cover = again => {
    const picture = document.querySelector('[data-testid="now-playing-widget"] img');
    const address = picture?.src.replace("ab67616d00004851", "ab67616d0000b273").replace("ab67616d00001e02", "ab67616d0000b273");
    if (!address || address === seen && !again) return;
    seen = address;
    if (look.behind === "the cover") still(address);
    if (look.cover) tint(picture.src);
  };

  // The liveliest colour of a cover. Grey ones say nothing, so the look's own colour stays.
  const tint = address => {
    const picture = Object.assign(new Image(), { crossOrigin: "anonymous", src: address });
    picture.onload = () => {
      const canvas = Object.assign(document.createElement("canvas"), { width: 24, height: 24 });
      const brush = canvas.getContext("2d");
      brush.drawImage(picture, 0, 0, 24, 24);
      const { data } = brush.getImageData(0, 0, 24, 24), sums = new Map();
      for (let i = 0; i < data.length; i += 4) {
        const [r, g, b] = data.slice(i, i + 3), high = Math.max(r, g, b), span = high - Math.min(r, g, b);
        if (span < 40 || high < 60) continue;
        const hue = Math.round((high === r ? (g - b) / span + 6 : high === g ? (b - r) / span + 2 : (r - g) / span + 4) % 6 * 2) % 12;
        const sum = sums.get(hue) ?? { weight: 0, r: 0, g: 0, b: 0 };
        sums.set(hue, { weight: sum.weight + span, r: sum.r + r * span, g: sum.g + g * span, b: sum.b + b * span });
      }
      const best = [...sums.values()].sort((a, b) => b.weight - a.weight)[0];
      if (!best) return root.style.removeProperty("--k-cover");
      let parts = [best.r, best.g, best.b].map(part => part / best.weight);
      const light = (parts[0] * .299 + parts[1] * .587 + parts[2] * .114) / 255;
      // Letters in this colour have to be read on the panels.
      const wanted = look.dark ? Math.max(light, .52) : Math.min(light, .46);
      parts = parts.map(part => look.dark ? part + (255 - part) * (wanted - light) / (1 - light || 1) : part * wanted / (light || 1));
      root.style.setProperty("--k-cover", `rgb(${parts.map(Math.round).join(" ")})`);
    };
  };

  // Nothing moves while nobody sees it.
  const rest = () => {
    const rests = look.rest && document.hidden;
    document.querySelectorAll("#hmusic-back video").forEach(piece => rests ? piece.pause() : piece.play().catch(() => {}));
    document.getElementById("hmusic-back")?.getAnimations({ subtree: true }).forEach(motion => rests ? motion.pause() : motion.play());
  };
  document.addEventListener("visibilitychange", () => { rest(); glance(); follow(); });
  addEventListener("blur", () => { changed = Date.now(); follow(); });

  // A song plays while its time goes on. The name of the button would tell as well, but in every language with other words.
  let time, stands = 2;
  const plays = () => {
    const now = document.querySelector('[data-testid="playback-position"]')?.textContent;
    stands = time && now !== time ? 0 : stands + 1;
    time = now;
    return stands < 2;
  };

  // Songs change rarely, and the bar changes often, so one glance per second is less work than listening to it.
  // Only looks that go by the song need it.
  const glance = () => {
    clearInterval(glances);
    if (document.hidden || look.behind !== "the cover" && !look.cover && !look.turns) return;
    glances = setInterval(() => {
      if (look.behind === "the cover" || look.cover) cover();
      if (look.turns) root.classList.toggle("hmusic-plays", plays());
    }, 1000);
  };

  const follow = async () => {
    clearTimeout(next);
    // Goes on as soon as somebody sees the window again
    if (document.hidden) return;
    try {
      const news = await (await fresh("look.json")).json();
      if (news.mark !== look.mark) {
        const old = look;
        look = news;
        changed = Date.now();
        if (old.mark) {
          const sheet = document.getElementById("hmusic-look"), now = Object.assign(sheet.cloneNode(), { href: `${HOME}look.css?${look.mark}` });
          now.onload = () => sheet.remove();
          sheet.after(now);
        }
        if (!look.cover) root.style.removeProperty("--k-cover");
        const same = ["behind", "back", "tile", "speed", "every"].every(name => JSON.stringify(old[name]) === JSON.stringify(look[name]));
        if (!same) { turn = 0; show(); } else document.getElementById("hmusic-back")?.classList.toggle("drifts", look.drift);
        if (look.cover && !old.cover) cover(true);
        glance();
      }
    } catch { /* Spotify is being dressed right now. The next look finds everything in place. */ }
    // Whoever changes something will change more. While somebody is busy in Spotify itself, nobody changes its look.
    clearTimeout(next);
    next = setTimeout(follow, Date.now() - changed < 60_000 ? 1200 : document.hasFocus() ? 30_000 : 5000);
  };

  document.body ? follow() : document.addEventListener("DOMContentLoaded", follow);
})();
