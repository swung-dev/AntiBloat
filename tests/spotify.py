"""Puts a look on a small stand-in for Spotify, looks at the page in a browser, and takes it out again.

The stand-in has a package with one page, as Spotify has, and a program that ends at once. It lies in the folder of the test.
The real Spotify of this PC is never looked for.
"""
import functools
import http.server
import json
import os
import shutil
import threading
import time
import zipfile
from pathlib import Path

from desktop import ENTER, TAB, Desktop, close, press, until, user

PAGE = """<html><head><title>Stand-in</title><link rel="stylesheet" href="/song.css"></head>
<body class="encore-dark-theme"><div id="main"><div id="global-nav-bar">Bar</div><div id="main-view"><h1>Songs</h1></div>
<div data-testid="now-playing-bar"><div data-testid="now-playing-widget"><img src="/cover.svg" width="48" height="48"></div>
<span data-testid="playback-position">0:01</span></div><button data-testid="upgrade-button">Buy</button></div></body></html>"""
STYLES = "#main-view{background-color:#121212;color:#fff}#main-view h1{color:#fff}"
COVER = '<svg xmlns="http://www.w3.org/2000/svg" width="48" height="48"><rect width="48" height="48" fill="#d02090"/></svg>'
# Runs in the page. It reports to the test what somebody would see, before and after another look was chosen.
LOOK = """<script>addEventListener("load", async () => {
  const wait = ms => new Promise(done => setTimeout(done, ms));
  const one = name => document.querySelector(name);
  const seen = () => ({ panel: getComputedStyle(one("#main-view")).backgroundColor, offer: getComputedStyle(one("[data-testid='upgrade-button']")).display,
    behind: !!one("#hmusic-back img.is-there"), cover: document.documentElement.style.getPropertyValue("--k-cover") });
  const steps = [];
  await wait(1500); steps.push(seen());
  await fetch("/test/another-look");
  for (let n = 0; n < 60 && !(seen().behind && seen().cover); n++) await wait(250);
  steps.push(seen());
  await fetch("/test/done", { method: "POST", body: JSON.stringify(steps) });
});</script>"""


def package(path, text=PAGE):
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as archive:
        for name, content in (("index.html", text), ("song.css", STYLES), ("cover.svg", COVER)):
            archive.writestr(name, content)


def everything(folder):
    return {path.relative_to(folder).as_posix(): path.read_bytes() for path in folder.rglob("*") if path.is_file()}


def browser():
    """Spotify is made of Chromium, so one of that family has to show the page."""
    places = [os.environ.get(name, "") for name in ("ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA")]
    ways = (r"Microsoft\Edge\Application\msedge.exe", r"Google\Chrome\Application\chrome.exe", r"BraveSoftware\Brave-Browser\Application\brave.exe")
    return next((Path(place) / way for way in ways for place in places if place and (Path(place) / way).exists()), None)


def click(window, x, y):
    """A press at a place of the window as it is on a screen without scaling."""
    place = (user.GetDpiForWindow(window) or 96) / 96
    where = int(y * place) << 16 | int(x * place)
    for message, buttons in ((0x200, 0), (0x201, 1), (0x202, 0)):
        user.PostMessageW(window, message, buttons, where)


def page(desktop, pages, window, chosen):
    """Shows the pages in a browser without a window and gives back what it saw."""
    told, done = [], threading.Event()

    class Answers(http.server.SimpleHTTPRequestHandler):
        def log_message(self, *_):
            pass

        def send(self, body, kind):
            self.send_response(200)
            self.send_header("Content-Type", kind)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def do_GET(self):
            if self.path == "/":
                return self.send(((pages / "index.html").read_text(encoding="utf-8") + LOOK).encode(), "text/html")
            if self.path == "/test/another-look":
                before = chosen.read_bytes()
                # The third look of the first page, "Glass"
                press(window, TAB, TAB, TAB, ENTER)
                until(lambda: chosen.read_bytes() != before, 5)
                return self.send(b"", "text/plain")
            return super().do_GET()

        def do_POST(self):
            told.extend(json.loads(self.rfile.read(int(self.headers["Content-Length"]))))
            self.send(b"", "text/plain")
            done.set()

    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(Answers, directory=str(pages)))
    threading.Thread(target=server.serve_forever, daemon=True).start()
    # It can reach this one address and nothing else
    desktop.start(f'--headless=new --no-first-run --disable-gpu --user-data-dir="{desktop.home / "browser"}" '
                  f'--host-resolver-rules="MAP * ~NOTFOUND, EXCLUDE 127.0.0.1" http://127.0.0.1:{server.server_port}/', browser())
    done.wait(60)
    server.shutdown()
    return told


def test(report, program):
    report.part("A look for Spotify, on a stand-in")
    with Desktop(program) as desktop:
        spotify = desktop.roaming / "Spotify"
        apps, kept = spotify / "Apps", desktop.local / "Hyper Desktop" / "Music"
        apps.mkdir(parents=True)
        # A part of Windows that has a version, no window, and ends at once
        shutil.copy(Path(os.environ["SystemRoot"]) / "System32" / "rundll32.exe", spotify / "Spotify.exe")
        package(apps / "xpui.spa")
        first = everything(apps)
        worn = apps / "xpui" / "hmusic" / "look.json"

        def opened():
            tool = desktop.start("--music")
            window = tool.window("Hyper.Music")
            # It looks at Spotify first
            time.sleep(1.5)
            return tool, window

        def put_on(window):
            press(window, ENTER)
            return until(lambda: worn.exists() and not (apps / "xpui.spa").exists() and not (apps / "xpui.old").exists(), 30)

        def take_out(window, gone):
            # The button "Take it out" stands beside the large one, below a text that can be of any height
            for y in range(290, 520, 14):
                click(window, 900, y)
                if until(gone, 0.4):
                    break
            return until(gone, 15)

        tool, window = opened()
        report.check("the window opens", window)
        report.check("nothing is changed by opening it", everything(apps) == first)
        report.check("the look is put on", put_on(window))
        time.sleep(1)
        if browser():
            steps = page(desktop, apps / "xpui", window, worn)
            if report.check("the page is shown and answers", len(steps) == 2):
                before, after = steps
                report.check("panels have the colour of the look", before["panel"] not in ("rgb(18, 18, 18)", "rgba(0, 0, 0, 0)"), before["panel"])
                report.check("offers stay as long as nobody hides them", before["offer"] != "none")
                report.check("nothing lies behind the first look", not before["behind"] and not before["cover"])
                report.check("another look is followed at once, with the cover behind it and its colour", after["behind"] and after["cover"].startswith("rgb("), after["cover"])
        else:
            report.say("not tested: how the page looks. That needs Edge, Chrome or Brave")
        report.check("the look is taken out", take_out(window, lambda: (apps / "xpui.spa").exists() and not (apps / "xpui").exists()))
        time.sleep(0.5)
        report.check("Spotify is as it was, bit by bit", everything(apps) == first, ", ".join(sorted(set(everything(apps)) ^ set(first))))
        report.check("nothing is kept that nobody needs", not (kept / "xpui.spa").exists() and not (kept / "version.txt").exists())

        # Pressed and closed at once: what was begun is brought to its end
        press(window, ENTER)
        close(window)
        report.check("closing in the middle finishes the work", tool.ended(60) and worn.exists() and not any((apps / name).exists() for name in ("xpui.spa", "xpui.old", "xpui.fresh")))

        # Spotify brings new pages, as each update does
        package(apps / "xpui.spa", PAGE.replace("Stand-in", "Newer"))
        report.check("after an update, starting Spotify through hMusic puts the look on again", desktop.start("--music play").ended(60) and worn.exists() and not (apps / "xpui.spa").exists())
        package(apps / "xpui.spa", PAGE.replace("Stand-in", "Newer"))
        newer = (apps / "xpui.spa").read_bytes()
        tool, window = opened()
        report.check("after an update, what is left can be taken out", take_out(window, lambda: not (apps / "xpui").exists()))
        time.sleep(0.5)
        report.check("only the new pages of Spotify are there", everything(apps) == {"xpui.spa": newer})
        close(window)
        report.check("the window ends", tool.ended())
        report.check("nothing went wrong", "music:" not in desktop.log() and "crash" not in desktop.log(), desktop.log()[-300:].strip() if "music:" in desktop.log() else "")
