"""Looks for secrets and personal data before something is published. Needs only Python 3.

    python tests/scan.py                       this repository: every file git has, and every commit
    python tests/scan.py <folder, file, zip>   every file of a folder, or one file, such as the finished download
    python tests/scan.py --words <file> ...    also words of your own, one on each line. Keep that file out of the repository
    python tests/scan.py --self-test           puts made-up secrets into a temporary folder and checks that each one is found

Binary files are read as well, also text of Windows (UTF-16), what pictures carry with them, and zip files.
It says where something is, never what it is. It ends with 1 if there is anything.
What belongs to this PC (your name, its name, your addresses) is asked from the PC and stands nowhere in here.
"""
import io
import math
import os
import re
import socket
import struct
import subprocess
import sys
import tempfile
import uuid
import zipfile

KINDS = [(kind, re.compile(text.encode(), flags)) for kind, text, flags in [
    ("private key", r"-----BEGIN [A-Z ]*PRIVATE KEY|PuTTY-User-Key-[F]ile", 0),
    ("GitHub token", r"\bgh[pousr]_[A-Za-z0-9]{30,}|\bgithub_pat_\w{40,}", 0),
    ("API key", r"\bsk-[A-Za-z0-9_-]{20,}|\bAIza[\w-]{35}|\bxox[abeprs]-[\w-]{10,}|\b(?:AKIA|ASIA)[0-9A-Z]{16}\b|\bglpat-[\w-]{20}"
                r"|\bnpm_[A-Za-z0-9]{36}|\bcrates-io[a-z0-9]{30,}|\bcio[A-Za-z0-9]{32}\b|\b[rs]k_live_\w{20,}", 0),
    ("Discord token", r"\b[MNO][\w-]{23,27}\.[\w-]{6}\.[\w-]{27,}|\bmfa\.[\w-]{60,}", 0),
    ("web hook", r"discord(?:app)?\.com/api/webhooks/\d+|hooks\.slack\.com/services/\w+", re.I),
    ("Telegram bot", r"\b\d{8,10}:AA[\w-]{33}\b", 0),
    ("signed token", r"\beyJ[\w-]{10,}\.eyJ[\w-]{10,}\.", 0),
    ("password in an address", r"\b[a-z][a-z0-9+.-]{1,15}://[^/\s:@\"'<>{}]{1,60}:[^/\s@\"'<>{}]{3,80}@[\w.-]+", re.I),
    ("password of a proxy or server", r"(?<![\w/])[\w.-]{3,80}:[^\s:@\"'<>{}/]{6,80}@(?:[a-z0-9-]+\.)+[a-z]{2,}:\d{2,5}\b", re.I),
    ("password or key", r"(?<![a-z])(?:password|passwd|secret|api[_-]?key|access[_-]?key|client[_-]?secret|(?:access|auth|bearer|refresh)[_-]?token|private[_-]?key)"
                        r"[\"']?\s{0,3}[:=]\s{0,3}[\"']([^\"'\s{}$<>%]{12,})[\"']", re.I),
    ("folder of a person", r"(?:\b[a-z]:|/[a-z]|/mnt/[a-z])(?:\\\\|\\|/)users(?:\\\\|\\|/)([^\\/\s\"'`<>|:*?,;()\[\]{}\x00-\x1f\x7f-\xff]{1,40})", re.I),
    ("e-mail address", r"(?<![\w.+-])([a-z0-9][\w.+-]{1,50})@((?:[a-z0-9-]{1,40}\.){1,3}([a-z]{2,8}))(?![\w-])", 0),
    ("IP address", r"(?<![\w.])(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})(?![\w.])", 0),
    ("MAC address", r"(?<![\w:-])[0-9a-f]{2}([:-])(?:[0-9a-f]{2}\1){4}[0-9a-f]{2}(?![\w:-])", re.I),
    ("account number of Windows", r"\bS-1-5-21-\d{6,10}-\d{6,10}-\d{6,10}", 0),
    ("product key", r"(?<![\w-])[B-DF-HJKMP-TV-Y2-9]{5}(?:-[B-DF-HJKMP-TV-Y2-9]{5}){4}(?![\w-])", 0),
    ("invitation", r"\bdiscord(?:\.gg|(?:app)?\.com/invite)/[\w-]{5,}", re.I),
]]
# Only in files of text: numbers and random signs are everywhere in the others
NUMBER = re.compile(rb"(?<![\w.])\d{17,19}(?![\w.])")
SIGNS = re.compile(rb"(?<![\w/+=.\\-])[A-Za-z0-9_+/-]{32,}={0,2}(?![\w/+=.\\-])")
# Made-up people in examples and tests
NOBODY = {b"public", b"default", b"all users", b"me", b"a", b"b", b"x", b"you", b"name", b"user", b"username", b"somebody", b"robin", b"tom", b"...", b"%username%"}
ENDINGS = set(b"com org net de at ch eu uk us io dev me app info biz co nl fr it es pl se no dk fi cz ru ua cn jp in br ca au xyz online email gg tv ai ng cc ly lol pro edu gov".split())
# The name of an extension only looks like an address
MAILS = re.compile(rb"@(?:[\w-]+\.)*example\.(?:com|org|net)$|@users\.noreply\.github\.com$|^noreply@|^uBlock0@raymondhill\.net$|^git@github\.com$")
# Servers for names that everybody uses
SERVERS = {"1.1.1.1", "1.0.0.1", "8.8.8.8", "8.8.4.4", "9.9.9.9", "149.112.112.112"}
# The first ones beyond the ranges for homes. The test of the home network shield has to know them.
NEIGHBOURS = {"11.0.0.1", "172.15.0.1", "172.32.0.1", "192.169.0.1", "100.63.0.1", "100.128.0.1"}
WRONG_FILES = re.compile(
    r"(?:^|/)(?:\.env[^/]*|id_(?:rsa|ed25519|ecdsa)|\.git-credentials|\.netrc|\.npmrc|credentials(?:\.\w+)?"
    r"|(?:brief|plan|progress|prompt\w*|notes|todo)\.(?:md|txt)|thumbs\.db|desktop\.ini"
    r"|[^/]*\.(?:pem|pfx|p12|snk|kdbx|ppk|pdb|dmp|log|lnk|sqlite|db|mp4|mkv|mov|bak|orig|rej|swp|tmp|exe|dll|msi))$", re.I)
LARGE = 5 << 20


def run(*command):
    try:
        return subprocess.run(command, capture_output=True, timeout=60).stdout
    except (OSError, subprocess.TimeoutExpired):
        return b""


def of_this_pc():
    """Words that only fit to this PC and to who sits in front of it: (kind, search)."""
    found, user, pc = [], os.environ.get("USERNAME") or os.environ.get("USER") or "", socket.gethostname()
    if len(user) > 1:
        # The name alone can be a common word, so it counts only where the name of a person stands
        name, host = re.escape(user.encode()), re.escape(pc.encode())
        found.append(("your user name", re.compile(rb"(?:users|home)(?:\\\\|\\|/)" + name + rb"(?!\w)|(?<!\w)" + name + rb"@(?=\w)|(?<!\w)" + host + rb"\\+" + name, re.I)))
    if len(pc) > 4:
        found.append(("name of this PC", re.compile(rb"(?<!\w)" + re.escape(pc.encode()) + rb"(?!\w)", re.I)))
    card = uuid.getnode()
    if not card >> 40 & 1:
        found.append(("MAC address of this PC", re.compile(b"[:-]?".join(b"%02x" % (card >> shift & 255) for shift in range(40, -8, -8)), re.I)))
    for mail in set(run("git", "config", "--get-all", "user.email").split() + run("git", "config", "--global", "--get-all", "user.email").split()):
        if not MAILS.search(mail):
            found.append(("your e-mail address", re.compile(re.escape(mail), re.I)))
    if sys.platform == "win32":
        import winreg
        for path, value, kind in [
            (r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", "RegisteredOwner", "your name"),
            (r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", "ProductId", "number of this Windows"),
            (r"SOFTWARE\Microsoft\Cryptography", "MachineGuid", "number of this PC"),
            (r"HARDWARE\DESCRIPTION\System\BIOS", "SystemSerialNumber", "serial number of this PC"),
        ]:
            try:
                with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, path) as key:
                    word = str(winreg.QueryValueEx(key, value)[0]).strip()
            except OSError:
                continue
            # "User" and the like are no names
            nothing = ("windows user", "microsoft", "default string", "system serial number", "to be filled by o.e.m.")
            if len(word) > 7 and word.lower() != user.lower() and word.lower() not in nothing:
                found.append((kind, re.compile(rb"(?<!\w)" + re.escape(word.encode()) + rb"(?!\w)", re.I)))
    return found


def harmless(kind, match):
    """It looks like one and is none."""
    if kind == "folder of a person":
        return match[1].lower().rstrip(b".") in NOBODY or match[1].startswith(b"...")
    if kind == "e-mail address":
        return match[3] not in ENDINGS or MAILS.search(match[0]) is not None
    if kind == "IP address":
        # Versions, and ranges for examples, homes and providers
        n = [int(part) for part in match.groups()]
        return (max(n) > 255 or n[1:] == [0, 0, 0] or n[0] in (0, 10, 127) or n[0] >= 224
                or n[:2] in ([192, 168], [169, 254]) or n[0] == 172 and 16 <= n[1] < 32 or n[0] == 100 and 64 <= n[1] < 129
                or n[:3] in ([192, 0, 2], [198, 51, 100], [203, 0, 113]) or match[0].decode() in SERVERS | NEIGHBOURS
                # Drivers for Windows are counted like this
                or n[0] in (31, 32) and n[1] == 0 and n[2] < 30
                or b"ersion" in match.string[max(0, match.start() - 24):match.start()])
    if kind == "MAC address":
        return len(set(re.split(rb"[:-]", match[0].lower()))) < 4
    if kind == "password or key":
        return disorder(match[1]) < 3
    return False


def disorder(signs):
    """Shannon's measure, in bits for each sign."""
    shares = [signs.count(one) / len(signs) for one in set(signs)]
    return -sum(share * math.log2(share) for share in shares)


def looks_random(signs):
    """Signs without any order. Sums in hex, names in code and an alphabet are none."""
    signs = signs.rstrip(b"=")
    if len(signs) > 40 and len(set(signs)) == len(signs):
        return False
    ordered = re.fullmatch(rb"[0-9a-fA-F-]+|[a-z0-9_/.-]+|[A-Z0-9_/.-]+|[A-Za-z/_-]+", signs)
    return not ordered and disorder(signs) > 4.4 and len(re.findall(rb"\d", signs)) > 2 and signs.count(b"/") < 4


def notes_in_picture(data):
    """What a picture carries besides itself."""
    if data[:8] == b"\x89PNG\r\n\x1a\n":
        at = 8
        while at + 12 <= len(data):
            size, kind = struct.unpack(">I4s", data[at:at + 8])
            if kind in (b"tEXt", b"iTXt", b"zTXt", b"eXIf", b"tIME"):
                yield f"details in the picture ({kind.decode()})", at
            at += 12 + size
            if kind == b"IEND":
                break
        if at < len(data):
            yield "something behind the end of the picture", at
    elif data[:3] == b"\xff\xd8\xff":
        at = 2
        while at + 4 <= len(data) and data[at] == 0xFF and data[at + 1] != 0xDA:
            if data[at + 1] in (0xE1, 0xED):
                yield "details in the picture (Exif, XMP or IPTC)", at
            at += 2 + struct.unpack(">H", data[at + 2:at + 4])[0]
    elif data[:4] == b"\0\0\1\0" and len(data) > 6:
        # An icon holds several pictures
        for index in range(struct.unpack("<H", data[4:6])[0]):
            size, at = struct.unpack("<II", data[6 + 16 * index + 8:6 + 16 * index + 16])
            if data[at:at + 4] == b"\x89PNG":
                for kind, _ in notes_in_picture(data[at:at + size]):
                    yield kind, at


def look(name, data, mine, found):
    """All of one file. `mine`: words of this PC. `found` hears the file, the place in it, and the kind."""
    is_text = b"\0" not in data[:8192]

    def place(at):
        return "line %d" % (data.count(b"\n", 0, at) + 1) if is_text else f"byte {at}"

    for kind, at in notes_in_picture(data):
        found(name, f"byte {at}", kind)
    views = [(data, 0, 1)]
    if not is_text and re.search(rb"(?:[ -~]\0){6}", data):
        views += [(re.sub(rb"[^ -~]", b"\n", data[start::2]), start, 2) for start in (0, 1)]
    for view, start, step in views:
        for kind, search in KINDS + mine:
            for match in search.finditer(view):
                if not harmless(kind, match):
                    found(name, place(start + match.start() * step), kind)
    if is_text:
        for match in NUMBER.finditer(data):
            if len(set(match[0])) > 5 and not match[0].endswith(b"00000"):
                found(name, place(match.start()), "long number, perhaps of an account")
        for match in SIGNS.finditer(data):
            if looks_random(match[0]):
                found(name, place(match.start()), "random signs, perhaps a key")
    if data[:4] == b"PK\3\4":
        with zipfile.ZipFile(io.BytesIO(data)) as archive:
            for entry in archive.infolist():
                if not entry.is_dir():
                    look(f"{name} > {entry.filename}", archive.read(entry), mine, found)


def commits(folder, mine, found):
    lines = run("git", "-C", folder, "log", "--all", "--format=%h%x00%ae%x00%ce%x00%an %cn %B%x01").split(b"\1")
    for commit in (line.strip().split(b"\0") for line in lines):
        if len(commit) < 4:
            continue
        name = f"commit {commit[0].decode()}"
        if any(not mail.endswith((b"@users.noreply.github.com", b"noreply@github.com")) for mail in commit[1:3]):
            found(name, "author", "e-mail address that is not GitHub's noreply")
        look(name, commit[3], mine, found)


def scan(places, words=()):
    """What was found, as (file, place, kind), and how many files were looked at."""
    mine = of_this_pc() + [("one of your words", re.compile(rb"(?<!\w)" + re.escape(word.encode()) + rb"(?!\w)", re.I)) for word in words]
    hits, seen = [], 0

    def found(*hit):
        if hit not in hits:
            hits.append(hit)

    for folder in map(str, places):
        if os.path.isfile(folder):
            with open(folder, "rb") as file:
                look(folder, file.read(), mine, found)
            seen += 1
            continue
        if not os.path.isdir(folder):
            sys.exit(f"{folder}: not there")
        if os.path.exists(os.path.join(folder, ".git")):
            names = run("git", "-C", folder, "ls-files", "-z").decode("utf-8", "replace").split("\0")[:-1]
            if not names:
                sys.exit(f"{folder}: git names no files")
            commits(folder, mine, found)
        else:
            names = [os.path.relpath(os.path.join(root, name), folder).replace("\\", "/") for root, _, files in os.walk(folder) for name in files]
        for name in names:
            path = os.path.join(folder, name)
            # Git still names a file that was deleted a moment ago
            if not os.path.isfile(path):
                continue
            seen += 1
            if WRONG_FILES.search(name):
                found(name, "name", "does not belong into a repository")
            if os.path.getsize(path) > LARGE:
                found(name, "size", "very large")
            with open(path, "rb") as file:
                look(name, file.read(), mine, found)
    return hits, seen


def self_test():
    """The secrets stand here in pieces, so that this file does not find itself."""
    join = "".join
    bad = {
        "key.txt": join(["-----BEGIN RSA ", "PRIVATE KEY-----"]),
        "gh.rs": join(['let t = "gh', "p_", "a1B2" * 9, '";']),
        "api.js": join(["x = 'sk", "-", "Ab12" * 8, "'"]),
        "pass.json": join(['{ "pass', 'word": "', "tR0ub4dor-and-3", '" }']),
        "url.cfg": join(["http://somebody:", "h4rdw0rd", "@proxy.host.net"]),
        "proxy.ini": join(["-S someone", ":h4rdw0rd", "@gate.host.net:2222 %h"]),
        "path.md": join([r"C:\Us", r"ers\Kowalski\Desktop"]),
        "path2.py": join(["'C:\\\\Us", "ers\\\\kowalski\\\\x'"]),
        "path3.sh": join(["cd /c/Us", "ers/kowalski"]),
        "mail.txt": join(["write to jan.kowalski", "@", "mail.com"]),
        "ip.log.txt": join(["from 84.", "17.33.12 port"]),
        "mac.txt": join(["1c:", "4d:70:2a:9e:f3"]),
        "sid.txt": join(["S-1-5-", "21-1234567890-987654321-1122334455-1001"]),
        "account.json": join(["[4", "81516234299137", "4210]"]),
        "random.toml": join(['v = "', "q8Zt3LxW0vB7nKc5", "RmYp2HdJf9GsAe6U", '"']),
        "prompting.md": "x",
        "program.bin": b"\0\1\2" + join([r"D:\Us", r"ers\kowalski\src\main.rs"]).encode("utf-16-le"),
        "odd.bin": b"\0\1\0" + join([r"D:\Us", r"ers\kowalski\a"]).encode("utf-16-le"),
        "picture.png": b"\x89PNG\r\n\x1a\n" + struct.pack(">I4s", 6, b"tEXt") + b"Author0000" + struct.pack(">I4s", 0, b"IEND") + b"0000",
        "photo.jpg": b"\xff\xd8\xff\xe1\0\x08Exif\0\0\xff\xda",
    }
    good = {
        "a.rs": r'let p = r"C:\Users\me\a.txt"; let q = "C:\\Users\\...\\Pictures"; // a@example.com, 192.168.1.20, 127.0.0.1, 203.0.113.7, 1.1.1.1, version="6.0.0.0"',
        "Cargo.lock": 'checksum = "' + "0123456789abcdef" * 4 + '"',
        "b.css": ".about-logo@2x.png .reaction@reaction.reactionMe",
        "c.bin": bytes(range(256)) * 40,
        "d.js": "lockPref('toolkit.telemetry.shutdownPingSender.enabledFirstSession', false); ExtensionPermissions_getAllOfThem_2026_andMore()",
        "e.txt": "{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7} 133000000000000000",
        "f.c": "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/",
    }
    with tempfile.TemporaryDirectory() as folder:
        for name, content in {**bad, **good}.items():
            with open(os.path.join(folder, name), "wb") as file:
                file.write(content if isinstance(content, bytes) else content.encode())
        with zipfile.ZipFile(os.path.join(folder, "all.zip"), "w") as archive:
            archive.writestr("in/deep.txt", bad["path.md"])
        hits = {hit[0] for hit in scan([folder])[0]}
    return sorted((set(bad) | {"all.zip > in/deep.txt"}) - hits), sorted(hits & set(good))


def main(given):
    if given == ["--self-test"]:
        missed, wrong = self_test()
        sys.exit(f"not found: {missed}, found without reason: {wrong}" if missed or wrong else print("Every made-up secret was found, and nothing else."))
    words = []
    if given[:1] == ["--words"]:
        with open(given[1], encoding="utf-8") as file:
            words = [line.strip() for line in file if line.strip()]
        given = given[2:]
    hits, seen = scan(given or [os.path.dirname(os.path.dirname(os.path.abspath(__file__)))], words)
    for hit in hits:
        print(": ".join(hit))
    print(f"{seen} files, " + (f"{len(hits)} findings" if hits else "nothing found"))
    sys.exit(bool(hits) or not seen)


if __name__ == "__main__":
    main(sys.argv[1:])
