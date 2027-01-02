"""Starts every tool once: its window opens and answers, needs next to nothing at rest, and its process ends with the window.

The goals of the project are the limits here: a window within 2 seconds, less than 100 MB of memory of its own,
less than 1 % of the processor and nothing of the graphics card at rest.
"""
import os
import struct
import time

from desktop import Desktop, GraphicsCard, answers, close, picture, processor_name, taken, windows_version

SECONDS, MEGABYTES, PROCESSOR, CARD = 2.0, 100, 1.0, 0.5
# Name, class of the window, command line. {files} is a folder with made-up files.
TOOLS = [
    ("Settings and debloater", "Hyper.Settings", "--settings"),
    ("Files", "Hyper.Files", '--files "{files}"'),
    ("Notepad", "Hyper.Notepad", '--edit "{files}\\Notes.txt"'),
    ("Viewer", "Hyper.View", '--view "{files}\\Picture.bmp"'),
    ("Task Manager", "Hyper.Tasks", "--tasks"),
    ("hTerm", "Hyper.Term", '--term -d "{files}" -p cmd'),
    ("hBoard", "Hyper.Board", "--board"),
    ("hClip", "Hyper.Clip", "--clip"),
    ("hMusic", "Hyper.Music", "--music"),
]
# Tools that exist only once, and the name by which they know each other
ONE = {"Files": "Hyper.Files", "Notepad": "Hyper.Notepad", "hClip": "Hyper.hClip"}


def furnish(folder):
    """Something to open, made up here."""
    (folder / "Notes.txt").write_text("Milk\nBread\nA lamp for the hall\n", encoding="utf-8")
    wide, high = 320, 200
    pixels = b"".join(bytes((x * 255 // wide, y * 255 // high, 160, 0)) for y in range(high) for x in range(wide))
    head = b"BM" + struct.pack("<IHHI", 54 + len(pixels), 0, 0, 54) + struct.pack("<IiiHHIIiiII", 40, wide, high, 1, 32, 0, len(pixels), 0, 0, 0, 0)
    (folder / "Picture.bmp").write_bytes(head + pixels)


def test(report, program, rest=20, pictures=None):
    report.part(f"Every tool on its own, {rest} seconds at rest")
    report.say(f"{processor_name()}, {os.cpu_count()} threads, {windows_version()}")
    rows = []
    with Desktop(program) as desktop:
        furnish(desktop.files)
        # A new file is looked through by the virus scanner once. That time is not the program's.
        desktop.start("--nothing").ended(30)
        for name, kind, words in TOOLS:
            line = words.format(files=desktop.files)
            # Of some tools there may only be one. If yours is open, the one here waits for it for a moment.
            waits = name in ONE and taken(ONE[name])
            # The best of three, because other programs are at work here as well
            for attempt in range(3):
                tool = desktop.start(line)
                window = tool.window(kind)
                if not window or tool.opened < SECONDS or waits or attempt == 2:
                    break
                close(window)
                tool.ended()
            if not report.check(f"{name} opens", window, f"{tool.opened:.2f} s"):
                continue
            if waits:
                report.say(f"        (waited for the {name} that is open on this PC, so the time is not judged)")
            else:
                report.check(f"{name} is there within {SECONDS:.0f} seconds", tool.opened < SECONDS)
            rows.append((name, tool, window, tool.opened))

        time.sleep(4)
        card = GraphicsCard()
        before = [(tool.processor_seconds(), tool.memory()[0], tool.handles()) for _, tool, _, _ in rows]
        began = time.perf_counter()
        time.sleep(rest)
        lasted, shares = time.perf_counter() - began, card.used()
        table = []
        for (name, tool, window, opened), (seconds, memory, handles) in zip(rows, before):
            processor = (tool.processor_seconds() - seconds) / lasted / os.cpu_count() * 100
            private, working = tool.memory()
            used = None if shares is None else shares.get(tool.id, 0)
            table.append((name, opened, processor, used, private, working, private - memory, tool.handles() - handles))
            report.check(f"{name} still answers", answers(window))
            report.check(f"{name} rests", processor < PROCESSOR and (used or 0) < CARD, f"{processor:.3f} % processor, {'not measured' if used is None else f'{used:.1f} %'} graphics card")
            report.check(f"{name} is small", private < MEGABYTES, f"{private:.1f} MB")
            if pictures:
                save(picture(window), pictures / f"{name}.png")
            close(window)
        for name, tool, _, _ in rows:
            report.check(f"{name} ends with its window", tool.ended())
        report.check("nothing crashed", "crash" not in desktop.log() and "stopped:" not in desktop.log(), desktop.log()[-300:].strip() if "crash" in desktop.log() else "")

    report.say("")
    report.say(f"{'':24}{'window':>9}{'processor':>11}{'card':>7}{'private':>10}{'working set':>13}{'more memory':>13}{'more handles':>14}")
    for name, opened, processor, used, private, working, more, handles in table:
        card = "-" if used is None else f"{used:.1f} %"
        report.say(f"{name:24}{opened:7.2f} s{processor:9.3f} %{card:>7}{private:7.1f} MB{working:10.1f} MB{more:10.1f} MB{handles:14}")


def save(shown, path):
    """Pillow is only needed for this."""
    from PIL import Image
    path.parent.mkdir(parents=True, exist_ok=True)
    wide, high, data = shown
    Image.frombuffer("RGB", (wide, high), data, "raw", "BGRX", 0, 1).save(path)
