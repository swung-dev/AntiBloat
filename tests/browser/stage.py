"""The stage for the tests of hBrowser: an invisible desktop, the engine with a profile of its own, small sites on this PC, and a way to talk to the browser from inside (Marionette, the engine's own door for tests).

Nothing of the real desktop, the real browser or the clipboard is touched, and nothing goes to the internet: every name of a site used here ends in .test and leads to this PC.

    ENGINE   folder of an engine that `HyperDesktop.exe --web` has loaded (the one with hBrowser.exe in it)
    HYPER    the program, only for the sets that start it
    STAGE    where profiles are made, usually target/tests/stage"""
import base64, ctypes, ctypes.wintypes as W, hashlib, http.server, json, os, shutil, socket, struct, sys, threading, time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.environ.get('ROOT') or next(p for p in (os.path.normpath(os.path.join(HERE, *['..'] * n)) for n in range(1, 5)) if os.path.exists(os.path.join(p, 'Cargo.toml')))
INSIDE = os.environ.get('INSIDE') or os.path.join(ROOT, 'tools', 'browser', 'inside')
ENGINE = os.environ.get('ENGINE') or os.path.join(ROOT, 'target', 'run', 'engine')
HYPER = os.environ.get('HYPER') or os.path.join(ROOT, 'target', 'release', 'HyperDesktop.exe')
HOME = os.path.join(os.environ.get('STAGE') or os.path.join(ROOT, 'target', 'tests', 'stage'), f'{os.path.splitext(os.path.basename(sys.argv[0]))[0]}-{os.getpid()}')
PICTURES = os.environ.get('PICTURES')
os.makedirs(HOME, exist_ok=True)

# ---- Windows
u, k, g = ctypes.WinDLL('user32', use_last_error=True), ctypes.WinDLL('kernel32', use_last_error=True), ctypes.WinDLL('gdi32')
P = ctypes.c_void_p
for f, a, r in [(u.CreateDesktopW, None, W.HANDLE), (u.SetThreadDesktop, [W.HANDLE], None), (u.PostMessageW, [W.HWND, W.UINT, W.WPARAM, W.LPARAM], None), (u.GetDC, [W.HWND], W.HDC), (u.PrintWindow, [W.HWND, W.HDC, W.UINT], None), (g.CreateCompatibleDC, [W.HDC], W.HDC), (g.CreateCompatibleBitmap, [W.HDC, ctypes.c_int, ctypes.c_int], W.HBITMAP), (g.SelectObject, [W.HDC, P], P), (g.GetDIBits, [W.HDC, W.HBITMAP, W.UINT, W.UINT, P, P, W.UINT], None), (u.GetWindowTextW, [W.HWND, W.LPWSTR, ctypes.c_int], None), (u.GetPropW, [W.HWND, W.LPCWSTR], P), (k.CreateJobObjectW, None, W.HANDLE), (k.SetInformationJobObject, [W.HANDLE, ctypes.c_int, P, W.DWORD], None), (k.AssignProcessToJobObject, [W.HANDLE, W.HANDLE], None), (u.SetWindowPos, [W.HWND, W.HWND, ctypes.c_int, ctypes.c_int, ctypes.c_int, ctypes.c_int, W.UINT], None)]:
    if a: f.argtypes = a
    if r: f.restype = r
class Start(ctypes.Structure): _fields_ = [('cb', W.DWORD), ('r', W.LPWSTR), ('desk', W.LPWSTR), ('t', W.LPWSTR)] + [(n, W.DWORD) for n in 'x y xs ys xc yc fa fl'.split()] + [('sw', W.WORD), ('c2', W.WORD), ('r2', P), ('i', W.HANDLE), ('o', W.HANDLE), ('e', W.HANDLE)]
class Process(ctypes.Structure): _fields_ = [('p', W.HANDLE), ('t', W.HANDLE), ('pid', W.DWORD), ('tid', W.DWORD)]
# STATION=1: a window station of its own as well. It has its own clipboard, and the one of the user is never touched
STATION = 'WinSta0'
if os.environ.get('STATION'):
    u.CreateWindowStationW.restype = W.HANDLE; u.SetProcessWindowStation.argtypes = [W.HANDLE]
    station = u.CreateWindowStationW(None, 0, 0x10000000, None); assert station and u.SetProcessWindowStation(station), ctypes.WinError(ctypes.get_last_error())
    _n = ctypes.create_unicode_buffer(200); u.GetUserObjectInformationW.argtypes = [W.HANDLE, ctypes.c_int, P, W.DWORD, P]; assert u.GetUserObjectInformationW(station, 2, _n, 400, None); STATION = _n.value; assert STATION != 'WinSta0'
DESK = f'Hyper test {os.getpid()}'
desk = u.CreateDesktopW(DESK, None, None, 0, 0x10000000, None)
assert desk and u.SetThreadDesktop(desk)
# Whatever is started here ends with this script
job = k.CreateJobObjectW(None, None)
_limit = ctypes.create_string_buffer(144)
struct.pack_into('<I', _limit, 16, 0x2000)
assert k.SetInformationJobObject(job, 9, _limit, 144)
def run(command):
    s, p = Start(), Process()
    s.cb, s.desk = ctypes.sizeof(s), STATION + '\\' + DESK
    if not k.CreateProcessW(None, ctypes.create_unicode_buffer(command), None, None, False, 4, None, None, ctypes.byref(s), ctypes.byref(p)): raise ctypes.WinError(ctypes.get_last_error())
    k.AssignProcessToJobObject(job, W.HANDLE(p.p)); k.ResumeThread(W.HANDLE(p.t))
    return p
def ended(p, seconds=12): return k.WaitForSingleObject(W.HANDLE(p.p), int(seconds * 1000)) == 0
_each = ctypes.WINFUNCTYPE(W.BOOL, W.HWND, W.LPARAM)
def windows(cls='MozillaWindowClass', hidden=False):
    l = []
    def one(h, _):
        b = ctypes.create_unicode_buffer(100); u.GetClassNameW(h, b, 100)
        if b.value == cls and (hidden or STATION != 'WinSta0' or u.IsWindowVisible(h)): l.append(h)
        return True
    u.EnumDesktopWindows(desk, _each(one), 0)
    return l
def title(h): b = ctypes.create_unicode_buffer(300); u.GetWindowTextW(h, b, 300); return b.value
def close(h): u.PostMessageW(h, 0x10, 0, 0)
def press(h, x, y):
    for m, w in ((0x200, 0), (0x201, 1), (0x202, 0)): u.PostMessageW(h, m, w, (int(y) << 16) | int(x))
def until(f, what='', seconds=15):
    end = time.time() + seconds
    while time.time() < end:
        try:
            r = f()
            if r: return r
        except Exception: pass
        time.sleep(.05)
    if what: print('   too late:', what)
    return None
def shot(h, name):
    """A picture of a window, only if somebody has asked for pictures"""
    if not PICTURES or not h: return
    from PIL import Image
    r = W.RECT(); u.GetWindowRect(h, ctypes.byref(r)); w, hh = r.right - r.left, r.bottom - r.top; dc = u.GetDC(None); m = g.CreateCompatibleDC(dc); b = g.CreateCompatibleBitmap(dc, w, hh); g.SelectObject(m, b); u.PrintWindow(h, m, 2)
    head = struct.pack('<IiiHHIIiiII', 40, w, -hh, 1, 32, 0, 0, 0, 0, 0, 0); buf = ctypes.create_string_buffer(w * hh * 4); g.GetDIBits(m, b, 0, hh, buf, ctypes.create_string_buffer(head + b'\0' * 12), 0)
    os.makedirs(PICTURES, exist_ok=True); Image.frombuffer('RGB', (w, hh), buf, 'raw', 'BGRX', 0, 1).save(os.path.join(PICTURES, name + '.png'))

# ---- What is right and what is not
bad = []
def ok(name, good, more=''):
    if not good: bad.append(name)
    print(('ok   ' if good else 'BAD  ') + name, '' if good and not os.environ.get('LOUD') else str(more)[:500], flush=True)
    return good
def step(name, f):
    """`f` gives whether it is right, or that and what was seen"""
    try: r = f()
    except Exception as e: return ok(name, False, str(e)[:500])
    return ok(name, *r) if isinstance(r, tuple) else ok(name, r)
def done():
    """The last line of every set"""
    left = [b for b in browsers if b.process and not ended(b.process, 0)]
    for b in left: k.TerminateProcess(W.HANDLE(b.process.p), 0)
    k.TerminateJobObject(job, 0); time.sleep(.6)
    if not bad: shutil.rmtree(HOME, ignore_errors=True)
    print(f'{os.path.basename(sys.argv[0])}: ' + ('all right' if not bad else f'{len(bad)} BAD, profile in {HOME}: ' + ', '.join(bad)), flush=True)
    sys.stdout.flush(); os._exit(1 if bad else 0)

# ---- Sites on this PC
class Site:
    """`pages`: path to HTML, or to a function that gets the request and answers itself. `hits` hears every request."""
    def __init__(s, pages=None, https=None):
        s.pages, s.hits, me = dict(PAGES, **(pages or {})), [], s
        class H(http.server.BaseHTTPRequestHandler):
            def log_message(*_): pass
            def answer(h, body=b'', kind='text/html; charset=utf-8', code=200, **heads):
                body = body.encode() if isinstance(body, str) else body
                h.send_response(code)
                for n, v in {'Content-Type': kind, 'Content-Length': str(len(body)), 'Access-Control-Allow-Origin': '*', **{n.replace('_', '-'): v for n, v in heads.items()}}.items(): h.send_header(n, v)
                h.end_headers(); h.wfile.write(body)
            def do_GET(h):
                n = int(h.headers.get('Content-Length') or 0); h.body = h.rfile.read(n) if n else b''
                host = (h.headers.get('Host') or '').split(':')[0]; me.hits.append((host, h.path, h.body.decode('latin1'), h.headers)); p = h.path.split('?')[0]
                what = me.pages.get(p)
                if callable(what): return what(h)
                h.answer(what if what is not None else '', code=200 if what is not None or h.command == 'POST' else 404)
            do_POST = do_OPTIONS = do_GET
            do_HEAD = do_GET
        class S(http.server.ThreadingHTTPServer): daemon_threads = True; handle_error = lambda *_: None
        s.server = S(('127.0.0.1', 443 if https else 0), H); s.port = s.server.server_port
        if https:
            import ssl
            c = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER); c.load_cert_chain(certificate(https)); s.server.socket = c.wrap_socket(s.server.socket, server_side=True, do_handshake_on_connect=False)
        threading.Thread(target=s.server.serve_forever, daemon=True).start()
    def __call__(s, host, path='/'): return f'http://{host}.test:{s.port}{path}'
    def seen(s, host=None, path=None): return [x for x in s.hits if (host is None or x[0] in (host, host + '.test')) and (path is None or path in x[1])]
def certificate(names):
    """A certificate nobody trusts, for a stand-in of a site that only speaks HTTPS. Needs the package cryptography."""
    import datetime
    from cryptography import x509
    from cryptography.hazmat.primitives import hashes, serialization
    from cryptography.hazmat.primitives.asymmetric import ec
    key, name, now = ec.generate_private_key(ec.SECP256R1()), x509.Name([x509.NameAttribute(x509.NameOID.COMMON_NAME, 'stand-in')]), datetime.datetime.now(datetime.timezone.utc)
    c = x509.CertificateBuilder().subject_name(name).issuer_name(name).public_key(key.public_key()).serial_number(1).not_valid_before(now - datetime.timedelta(days=1)).not_valid_after(now + datetime.timedelta(days=2)).add_extension(x509.SubjectAlternativeName([x509.DNSName(n) for n in names]), False).sign(key, hashes.SHA256())
    f = os.path.join(HOME, 'stand-in.pem'); open(f, 'wb').write(key.private_bytes(serialization.Encoding.PEM, serialization.PrivateFormat.PKCS8, serialization.NoEncryption()) + c.public_bytes(serialization.Encoding.PEM))
    return f
def line(heard):
    """A WebSocket for a page. `heard` gets what arrives, and "closed" at the end."""
    def talk(h):
        k2 = base64.b64encode(hashlib.sha1((h.headers['Sec-WebSocket-Key'] + '258EAFA5-E914-47DA-95CA-C5AB0DC85B11').encode()).digest()).decode()
        h.wfile.write(f'HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {k2}\r\n\r\n'.encode()); h.wfile.flush(); h.close_connection = True
        while len(x := h.rfile.read(2)) == 2 and x[0] & 15 != 8: m = h.rfile.read(4); heard.append(bytes(c ^ m[i % 4] for i, c in enumerate(h.rfile.read(x[1] & 127))).decode())
        heard.append('closed')
    return talk
PAGES = {
    '/': '<!doctype html><title>Test site</title><h1>Hello</h1><a id=a href="/two">two</a>',
    '/two': '<!doctype html><title>Second page</title><h1>Two</h1>',
    '/tall': '<!doctype html><title>Tall</title><div style="height:4000px">tall</div>',
    '/art': '<!doctype html><html lang=en><title>How bread rises</title><article><h1>How bread rises</h1><p>Yeast eats sugar and makes gas. ' + 'The dough holds it in small rooms, and heat makes them grow. ' * 30 + '</p><h2>Time</h2><ul><li>One hour warm</li><li>A <b>night</b> cold</li></ul><p>See <a href="/two">the second part</a> &lt;now&gt;.</p><table><tr><th>Flour</th><th>Water</th></tr><tr><td>1.234,5</td><td>=1+1</td></tr><tr><td>007</td><td>Rye &amp; salt</td></tr></table><p id=ad class="banner promo">Buy this oven</p><p>Write to anna.berg@mail.example or +49 30 1234567, card 4111 1111 1111 1111.</p></article>',
    '/form': '<!doctype html><title>Form</title><form id=f><textarea id=t name=comment></textarea><input id=m type=email><input id=p type=password><input id=c name=cardnumber><button id=go>Send</button></form><div id=e contenteditable></div>',
    '/shop': '<!doctype html><title>Shop</title><label><input type=checkbox checked> Yes, send me the newsletter with offers</label><p>Only 2 left in stock</p><p>14 people are looking at this</p><span id=k>00:59</span><button>No thanks, I do not want to save money</button><p>Free for 14 days, then renews automatically</p><script>let n=59;setInterval(()=>k.textContent="00:"+String(--n).padStart(2,"0"),1000)</script>',
    '/keeps': '<!doctype html><title>Keeps</title><script>document.cookie="a=1;max-age=99999";localStorage.x="1"</script>',
}

# ---- The browser
def dress(engine=ENGINE):
    """Puts our files into the engine, as `put` in tools/browser/mod.rs does before every start"""
    place = {'bloat.cfg': 'bloat.cfg', 'bloat.js': r'defaults\pref\bloat.js', 'policies.json': r'distribution\policies.json'}
    shutil.rmtree(os.path.join(engine, 'bloat'), ignore_errors=True)
    for d, _, l in os.walk(INSIDE):
        for f in l:
            n = os.path.relpath(os.path.join(d, f), INSIDE); to = os.path.join(engine, place.get(n) or os.path.join('bloat', n))
            os.makedirs(os.path.dirname(to), exist_ok=True); shutil.copyfile(os.path.join(d, f), to)
class Said(Exception): pass
class Wire:
    """Marionette: every message is its length, a colon, and JSON"""
    def __init__(s, port, seconds=40):
        end = time.time() + seconds
        while True:
            try: s.s = socket.create_connection(('127.0.0.1', port), 70); break
            except OSError:
                if time.time() > end: raise
                time.sleep(.1)
        s.b, s.n = b'', 0
        s.get()
    def get(s):
        while b':' not in s.b: s.more()
        n, r = s.b.split(b':', 1); n = int(n); s.b = r
        while len(s.b) < n: s.more()
        r, s.b = s.b[:n], s.b[n:]
        return json.loads(r)
    def more(s):
        x = s.s.recv(1 << 20)
        if not x: raise Said('the browser has ended')
        s.b += x
    def ask(s, name, what=None):
        s.n += 1; d = json.dumps([0, s.n, name, what or {}]).encode(); s.s.sendall(str(len(d)).encode() + b':' + d)
        while True:
            r = s.get()
            if r[0] == 1 and r[1] == s.n: break
        if r[2]:
            if r[2].get('error') == 'unexpected alert open' and name != 'WebDriver:GetAlertText':
                try: asked = s.ask('WebDriver:GetAlertText'); s.ask('WebDriver:DismissAlert')
                except Said: asked = '?'
                raise Said(f'{name}: the browser asks: {asked}')
            raise Said(f"{name}: {r[2].get('error', '')} {r[2].get('message', '')[:500]}")
        r = r[3]
        return r['value'] if isinstance(r, dict) and 'value' in r else r
browsers = []
LOOK = {'dark': True, 'back': '#0e0e0e', 'card': '#161616', 'raised': '#2a2a2a', 'line': '#2b2b2b', 'ink': '#ececec', 'quiet': '#9a9a9a', 'accent': '#ececec', 'on': '#0e0e0e', 'corner': 10}
# These run in the browser itself, with all rights. `load` opens a tab, waits for its page and looks at it.
HEAD = """const W = Services.wm.getMostRecentWindow("navigator:browser"), sleep = ms => new Promise(r => W.setTimeout(r, ms));
const use = n => ChromeUtils.importESModule(`resource://bloat/${n}.sys.mjs`), pref = (n, v) => typeof v === "boolean" ? Services.prefs.setBoolPref(n, v) : typeof v === "number" ? Services.prefs.setIntPref(n, v) : Services.prefs.setStringPref(n, v);
const load = async (u, o = {}, w = W) => { const t = w.gBrowser.addTrustedTab(u, o); w.gBrowser.selectedTab = t; for (let n = 0; n < 150; n++) { await sleep(50); if (!t.linkedBrowser.webProgress?.isLoadingDocument && t.linkedBrowser.currentURI.spec !== "about:blank") break; } await sleep(250); return t; };
const page = () => W.gBrowser.selectedBrowser.browsingContext.currentWindowGlobal.getActor("HyperPage");
"""
class Browser:
    """One profile. `prefs` count as settings of the user."""
    def __init__(s, name='profile', prefs=None, look=None, args='', address=''):
        s.home = os.path.join(HOME, name); s.profile = os.path.join(s.home, 'profile'); os.makedirs(s.profile, exist_ok=True)
        s.process, s.look = None, dict(LOOK, **(look or {}))
        s.prefs = {'security.sandbox.gpu.level': 0, 'media.wmf.media-engine.enabled': 0, 'remote.prefs.recommended': False, 'network.trr.mode': 5, 'network.dns.localDomains': 'news.test,shop.test,mail.test,auth.test,first.test,other.test', 'dom.security.https_only_mode': False, 'network.stricttransportsecurity.preloadlist': False, **(prefs or {})}
        browsers.append(s)
        s.write('look.json', json.dumps(s.look))
        s.start(args, address)
    def write(s, name, text): open(os.path.join(s.home, name), 'w', encoding='utf-8').write(text)
    def file(s, name): return os.path.join(s.profile, name)
    @property
    def program(s): return next(p for p in (os.path.join(ENGINE, n) for n in ('hBrowser.exe', 'firefox.exe')) if os.path.exists(p))
    def start(s, args='', address=''):
        q = socket.socket(); q.bind(('127.0.0.1', 0)); port = q.getsockname()[1]; q.close()
        open(s.file('user.js'), 'w').write(''.join(f'user_pref({json.dumps(n)}, {json.dumps(v)});\n' for n, v in {**s.prefs, 'marionette.port': port}.items() if v is not None))
        before = set(windows()); t = time.perf_counter()
        s.process = run(f'"{s.program}" -profile "{s.profile}" -marionette -remote-allow-system-access {args} ' + (f'"{address}"' if address else ''))
        s.h = until(lambda: [h for h in windows() if h not in before][0], 'a window', 40); s.seconds = time.perf_counter() - t
        s.wire = Wire(port); s.wire.ask('WebDriver:NewSession', {'capabilities': {'alwaysMatch': {'unhandledPromptBehavior': 'ignore'}}}); s.wire.ask('Marionette:SetContext', {'value': 'chrome'})
        s.do('for (let n = 0; n < 200 && !W?.gBrowserInit?.delayedStartupFinished; n++) await new Promise(r => ChromeUtils.importESModule("resource://gre/modules/Timer.sys.mjs").setTimeout(r, 50));')
    def word(s, w): return run(f'"{s.program}" -profile "{s.profile}" ' + (f'-bloat {w}' if w else ''))
    def _js(s, code, args, seconds, box):
        r = s.wire.ask('WebDriver:ExecuteAsyncScript', {'script': 'const done = arguments[arguments.length - 1]; (async () => {' + code + '})().then(v => done({ v }), e => done({ e: String(e) + " " + (e?.stack ?? "") }))', 'args': list(args), 'scriptTimeout': int(seconds * 1000), **box})
        if isinstance(r, dict) and 'e' in r: raise Said(r['e'][:900])
        return r.get('v') if isinstance(r, dict) else r
    def do(s, code, *args, seconds=30):
        """Runs in the browser itself"""
        return s._js(HEAD + code, args, seconds, {'newSandbox': True, 'sandbox': 'system'})
    def at_page(s):
        s.wire.ask('WebDriver:SwitchToWindow', {'handle': s.do('return ChromeUtils.importESModule("chrome://remote/content/shared/NavigableManager.sys.mjs").NavigableManager.getIdForBrowser(W.gBrowser.selectedBrowser)'), 'focus': False}); s.wire.ask('Marionette:SetContext', {'value': 'content'})
    def page(s, code, *args, seconds=25, beside=False):
        """Runs in the page in front, as the page itself. `beside`: with the rights of an actor."""
        s.at_page()
        try: return s._js(code, args, seconds, {'sandbox': 'system'} if beside else {})
        finally: s.wire.ask('Marionette:SetContext', {'value': 'chrome'})
    def type(s, css, text):
        s.at_page()
        try: e = list(s.wire.ask('WebDriver:FindElement', {'using': 'css selector', 'value': css}).values())[0]; s.wire.ask('WebDriver:ElementSendKeys', {'id': e, 'text': text})
        finally: s.wire.ask('Marionette:SetContext', {'value': 'chrome'})
    def click(s, css):
        s.at_page()
        try: e = list(s.wire.ask('WebDriver:FindElement', {'using': 'css selector', 'value': css}).values())[0]; s.wire.ask('WebDriver:ElementClick', {'id': e})
        finally: s.wire.ask('Marionette:SetContext', {'value': 'chrome'})
    def load(s, url, **o): return s.do('await load(arguments[0], arguments[1]);', url, o)
    def quit(s):
        try: s.wire.ask('Marionette:Quit', {'flags': ['eForceQuit']})
        except (Said, OSError): pass
        r = ended(s.process, 20); time.sleep(.3)
        return r
    def problems(s):
        f = s.file('bloat-problem.txt')
        return [x for x in open(f, encoding='utf-8').read().split('\n\n') if x.strip()] if os.path.exists(f) else []
    def quiet(s): step('nothing went wrong inside', lambda: (not s.problems(), '\n'.join(s.problems())[:1500]))
