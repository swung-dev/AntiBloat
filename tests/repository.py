"""Looks through every file of the repository for what must not be in it.

Secrets and personal data (see scan.py), names the project no longer has, everything that asks where a PC is,
unfinished places, and links in the documents that lead nowhere. A find is named by its file and line.
"""
import re
import subprocess
from pathlib import Path

import scan

ROOT = Path(__file__).resolve().parent.parent
# They name what they look for
SELF = {"tests/repository.py", "tests/scan.py"}

OLD_NAMES = re.compile(r"antibloat|(?-i:\bBloat(?=[A-Z]))|\bbloat(?:browser|cord|music|clip|gram|term|board|paint|files)\b|chrome://bloat|[\"']bloat\.", re.I)
# These have to know them, so that nobody who comes from there loses settings, changes or the look of Spotify
CARRY_OVER = {
    "shared/was.rs", "shared/install.rs", "shared/sys/spicetify.rs", "tools/music/plugins.rs", "tools/music/weave.rs",
    "tools/debloat/allow.rs", "tools/debloat/journal.rs", "tools/debloat/keep.rs",
}
# Settings and pages of hBrowser have these names in the profiles of people who use it already
IN_PROFILES = re.compile(r"chrome://bloat|[\"']bloat\.", re.I)
# Windows takes the first ones as a question about where the PC is. The others tell the place behind an address.
PLACE = re.compile(r"Wlan(?:Get|Scan|Open)|wlan show|Geolocator|ILocation\b|Devices_Geolocation|ipinfo\.io|ip-api\.com|ipapi\.co|ipify\.org|ifconfig\.(?:me|co)|icanhazip|freegeoip|geojs\.io|am\.i\.mullvad", re.I)
UNFINISHED = re.compile(r"\[\[GAP|\bdbg!\(|\btodo!\(|\bunimplemented!\(|\b(?:TODO|FIXME|XXX)\b|^(?:<{7}|>{7}) ")
LINK = re.compile(r"!?\[[^\]]*\]\(([^)\s]+)\)|(?:src|href)=\"([^\"]+)\"")
# A picture on another server tells that one who reads the page
FOREIGN_PICTURE = re.compile(r"!\[[^\]]*\]\(https?:|<img[^>]+src=\"https?:", re.I)


def files():
    """Everything git has or would take, as text. Pictures and other data are left out here."""
    listed = subprocess.run(["git", "ls-files", "-co", "--exclude-standard", "-z"], cwd=ROOT, capture_output=True).stdout.decode("utf-8")
    names = {name for name in listed.split("\0") if name and (ROOT / name).is_file()}
    if not names:
        # A copy without git, such as the ZIP that GitHub makes
        names = {path.relative_to(ROOT).as_posix() for path in ROOT.rglob("*") if path.is_file() and path.relative_to(ROOT).parts[0] not in ("target", "dist")}
    return sorted(names)


def headings(path):
    """The addresses GitHub gives to the headings of a document."""
    lines = re.sub(r"(?ms)^```.*?^```", "", path.read_text(encoding="utf-8")).split("\n")
    return {re.sub(r"[^\w\- ]", "", line.lstrip("#").strip().lower()).replace(" ", "-") for line in lines if line.startswith("#")}


def links(name, text):
    """What a document leads to inside of the repository: the good ones as files, the others as written."""
    good, bad = set(), []
    for link in (first or second for first, second in LINK.findall(text)):
        if re.match(r"[a-z]+:", link):
            continue
        path, _, heading = link.partition("#")
        to = ((ROOT / name).parent / path if path else ROOT / name).resolve()
        if not to.exists() or heading and to.suffix == ".md" and heading not in headings(to):
            bad.append(f"{name} ({link})")
        else:
            good.add(to)
    return good, bad


def test(report):
    report.part("The files of the repository")
    names, used = files(), set()
    missed, wrong = scan.self_test()
    report.check("the search for secrets finds all made-up ones", not missed and not wrong, f"{missed} {wrong}" if missed or wrong else "")
    found = {what: [] for what in ("no secrets and no personal data", "no old names", "nothing asks where the PC is", "nothing unfinished", "no pictures from other servers", "every link leads somewhere")}
    found["no secrets and no personal data"] = [": ".join(hit) for hit in scan.scan([ROOT])[0]]
    for name in names:
        data = (ROOT / name).read_bytes()
        if name in SELF or b"\0" in data:
            continue
        text = data.decode("utf-8", errors="replace")
        for number, line in enumerate(text.split("\n"), 1):
            place = f"{name}:{number}"
            if name not in CARRY_OVER and OLD_NAMES.search(IN_PROFILES.sub("", line) if name.startswith(("tools/browser/", "tests/browser/", "docs/")) else line):
                found["no old names"].append(place)
            if PLACE.search(line):
                found["nothing asks where the PC is"].append(place)
            if UNFINISHED.search(line):
                found["nothing unfinished"].append(place)
            if name.endswith(".md") and FOREIGN_PICTURE.search(line):
                found["no pictures from other servers"].append(place)
        if name.endswith(".md"):
            good, bad = links(name, text)
            used |= good
            found["every link leads somewhere"] += bad
    found["every picture is shown somewhere"] = [name for name in names if name.startswith("docs/images/") and (ROOT / name).resolve() not in used]
    report.say(f"{len(names)} files")
    for what, places in found.items():
        report.check(what, not places, f"{len(places)}: {'; '.join(places[:12])}" if places else "")
