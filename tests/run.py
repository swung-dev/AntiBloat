"""Tests the built program from outside, on an invisible desktop and with settings of its own.

    python tests/run.py                       everything
    python tests/run.py repository            only the files: no secrets, no personal data, no old names
    python tests/run.py tools --rest 1800     every tool, half an hour at rest, to find leaks
    python tests/run.py spotify               the look for Spotify, on a small stand-in
    python tests/browser/run.py               hBrowser, needs an engine, see its --help

It needs Python 3.10 or newer and nothing else. Build first: .\\scripts\\build.cmd
"""
import sys
sys.dont_write_bytecode = True  # no folders beside the sources
import argparse
from pathlib import Path

import repository
import spotify
import tools
from report import Report

ROOT = Path(__file__).resolve().parent.parent
PLACES = [ROOT / "dist", ROOT / "target" / "release", ROOT / "target" / "debug"]


def main():
    asked = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    asked.add_argument("parts", nargs="*", metavar="part", help="repository, tools, spotify. Without one: all")
    asked.add_argument("--program", type=Path, help="HyperDesktop.exe to test. Without it: the newest one that was built")
    asked.add_argument("--rest", type=float, default=20, help="seconds for which the use at rest is measured")
    asked.add_argument("--pictures", type=Path, help="folder for a picture of every window (needs Pillow)")
    given = asked.parse_args()
    known = ["repository", "tools", "spotify"]
    if wrong := [part for part in given.parts if part not in known]:
        asked.error(f"no such part: {', '.join(wrong)}. There are {', '.join(known)}")
    parts = given.parts or known

    program = given.program
    if set(parts) - {"repository"}:
        built = [place / "HyperDesktop.exe" for place in PLACES if (place / "HyperDesktop.exe").exists()]
        program = program or max(built, key=lambda path: path.stat().st_mtime, default=None)
        if not program or not program.exists():
            sys.exit("There is no HyperDesktop.exe yet. Build it first: .\\scripts\\build.cmd")
        print(f"Testing {program}")

    report = Report()
    if "repository" in parts:
        repository.test(report)
    if "tools" in parts:
        tools.test(report, program, given.rest, given.pictures)
    if "spotify" in parts:
        spotify.test(report, program)
    print(f"\n{len(report.failed)} failed: {', '.join(report.failed)}" if report.failed else "\nEverything is fine.")
    sys.exit(bool(report.failed))


if __name__ == "__main__":
    main()
