"""What looks at requests and pages: Leak Guard, home network shield, Airlock, photo cleaner, click to load, straight links, burn, Spaces, VPN lock, email addresses, the panic key."""
from stage import *
import io

PRIV = '<!doctype html><title>Priv</title><form id=f onsubmit="return false"><input id=m type=email name=mail><input id=u type=file><button>Send</button></form><iframe id=e width=400 height=300></iframe><script>log=[];u.onchange=async()=>{for(const f of u.files){const b=new Uint8Array(await f.arrayBuffer());log.push([f.name,f.type,b.length,new TextDecoder("latin1").decode(b).includes("SECRETPLACE")])}}</script>'
site = Site({'/priv': PRIV})
b = Browser(prefs={'network.dns.localDomains': 'first.test,other.test,shop.test,www.youtube.com,www.google.com', 'bloat.limits.on': False, 'privacy.trackingprotection.enabled': False, 'bloat.panic.lock': False, 'network.lna.enabled': False})
GO = "const go=(u,o={})=>fetch(u,{mode:'no-cors',...o}).then(()=>'sent',()=>'stopped');"
O = site('other')[:-1]; A = site('first')[:-1]; MAIL = 'anna.berg@mail.example'

b.load(A + '/priv'); b.type('#m', MAIL); time.sleep(.5)
step('Leak Guard: plain, encoded, in a body, as a sum', lambda: (lambda r: (r == ['stopped'] * 5 + ['sent', 'sent'], r))(b.page(GO + """const [O, A, m] = arguments, md5 = '%s';
return [await go(`${O}/a?x=${m}`), await go(`${O}/b?x=` + encodeURIComponent(m)), await go(`${O}/c?x=` + btoa(m)), await go(`${O}/d`, { method: 'POST', body: JSON.stringify({ m }) }), await go(`${O}/e?h=` + md5), await go(`${O}/f?x=hello`), await go(`${A}/g?x=${m}`)]""" % __import__('hashlib').md5(MAIL.encode()).hexdigest(), O, A, MAIL)))
step('and nothing of it has arrived', lambda: not any('anna' in x[1] + x[2] for x in site.seen('other')))
b.click('#f button'); time.sleep(.3)
step('after sending it may', lambda: b.page(GO + 'return go(arguments[0])', f'{O}/h?x={MAIL}') == 'sent')
step('home network shield', lambda: (lambda r: (r == ['stopped'] * 4, r))(b.page(GO + "return Promise.all(arguments[0].map(u => go(u)))", [f'http://127.0.0.1:{site.port}/x', 'http://192.168.0.1/', f'http://localhost:{site.port}/x', f'http://[::ffff:127.0.0.1]:{site.port}/x'])))
b.do('use("guard").Guard.shut(W.gBrowser.selectedTab, true)')
step('Airlock shuts, and the page is still there', lambda: b.page(GO + "return [await go(arguments[0] + '/y'), await go(arguments[1] + '/y'), document.title]", A, O) == ['stopped', 'stopped', 'Priv'])
b.do('use("guard").Guard.shut(W.gBrowser.selectedTab, false)'); step('Airlock opens', lambda: b.page(GO + "return go(arguments[0] + '/y')", A) == 'sent')

# ---- photos, made here: a place in them, and a second picture behind the first one as phones do it
def photos():
    from PIL import Image
    from PIL.PngImagePlugin import PngInfo
    i = Image.radial_gradient('L').resize((640, 480)).convert('RGB'); x = Image.Exif(); x[0x0112] = 6; x[0x010e] = 'SECRETPLACE'; out = {}
    def save(kind, **o): f = io.BytesIO(); i.save(f, kind, **o); return f.getvalue()
    n = PngInfo(); n.add_text('Comment', 'SECRETPLACE')
    j = save('JPEG', exif=x, quality=88); q = save('JPEG', exif=x, quality=88, progressive=True)
    return {'photo.jpg': j, 'progressive.jpg': q, 'phone.jpg': save('JPEG', quality=88) + j, 'photo.png': save('PNG', pnginfo=n), 'photo.webp': save('WEBP', exif=x)}
PUT = """const [bytes, name] = arguments, u = document.getElementById('u'), type = 'image/' + name.split('.')[1].replace('jpg', 'jpeg');
u.mozSetFileArray([new File([new Uint8Array(bytes)], name, { type })]); for (const n of ['input', 'change']) window.windowUtils.dispatchDOMEventViaPresShellForTesting(u, new Event(n, { bubbles: true }));"""
BACK = """const { Photos } = use("photos"); const n = Photos.bytes(new Uint8Array(arguments[0])); return n && Array.from(n);"""
for name, raw in photos().items():
    before = b.page('return log.length'); b.page(PUT, list(raw), name, beside=True)
    until(lambda: b.page('return log.length') > before); time.sleep(.4)
    step(f'photo cleaner: {name}', lambda: (lambda l: (b'SECRETPLACE' in raw and len(l) == 1 and l[0][3] is False, l))(b.page('return log')[before:]))
    if name.endswith('jpg'):
        def same():
            from PIL import Image, ImageChops
            c = bytes(b.do(BACK, list(raw))); x, y = Image.open(io.BytesIO(raw)), Image.open(io.BytesIO(c)); x.load(); y.load()
            return (ImageChops.difference(x, y).getbbox() is None and x.getexif().get(0x0112) == y.getexif().get(0x0112), [len(raw), len(c), y.size])
        step(f'  and the picture is the same, and the same way up: {name}', same)
step('photo cleaner: a broken picture stays as it is', lambda: b.do("const { Photos } = use('photos'); return [[255, 216, 255, 225, 255, 255, 1], [255, 216, 255, 218, 0, 4, 1, 1, 5, 5], [1, 2, 3]].map(x => Photos.bytes(new Uint8Array(x)))") == [None] * 3)

# ---- click to load
b.do("pref('bloat.privacy.embeds', true)"); b.page("e.src = arguments[0]; return 1", f'http://www.youtube.com:{site.port}/two'); time.sleep(1)
step('click to load keeps it out', lambda: (not [x for x in site.hits if x[0] == 'www.youtube.com'] and b.page('return getComputedStyle(e).display') == 'none', ''))
shot(b.h, 'click-to-load')
r = b.page('const r = e.previousElementSibling.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]'); top = b.do('return W.gBrowser.selectedBrowser.getBoundingClientRect().top'); press(b.h, r[0], r[1] + top)
step('and lets it in when it is pressed', lambda: bool(until(lambda: [x for x in site.hits if x[0] == 'www.youtube.com'], seconds=5)))

# ---- straight links
b.load(f'http://www.google.com:{site.port}/url?q={O}/two&sa=D')
step('straight links skip the detour', lambda: (lambda u: (u == O + '/two' and not [x for x in site.hits if x[0] == 'www.google.com'], u))(b.do('return W.gBrowser.currentURI.spec')))
step('Google is not told which browser asks', lambda: (lambda r: (r == ['https://www.google.com/search?q=two+words', None, None], r))(b.do('const { straight } = use("guard"); return ["https://www.google.com/search?client=firefox-b-e&channel=entpr&q=two+words", "https://www.google.com/search?q=two+words", "https://www.google.com/search?client=other&q=a"].map(u => straight(u) ?? null)')))
step('a detour only ever leads to a page of the web', lambda: (lambda r: (r == [None] * 4, r))(b.do('const { straight } = use("guard"); return ["javascript:alert(1)", "file:///C:/x", "chrome://bloat/content/settings.html", "%"].map(u => { try { return straight("https://www.google.com/url?q=" + u) ?? null; } catch (e) { return String(e); } })')))

# ---- burn, New identity, and the engine's own clearing: nothing that was noted may be left behind
b.do("pref('bloat.read.on', true)")
NOTE = """const { Texts } = use("texts"), { Read } = use("read"), { Notes, Watched } = use("remind"), { Forget } = use("forget"), { SessionStore } = ChromeUtils.importESModule("resource:///modules/sessionstore/SessionStore.sys.mjs");
const about = s => [Services.cookies.cookies.filter(c => c.host.endsWith(s)).length, Texts.of(s).length, Read.find("dough").filter(p => p.site === s).length, Watched.all().filter(x => x.url.includes(s)).length, Forget.kept(s) ? 1 : 0, SessionStore.getClosedTabDataForWindow(W).filter(t => JSON.stringify(t).includes(s)).length + SessionStore.getClosedWindowData().filter(t => JSON.stringify(t).includes(s)).length, [...W.gBrowser.tabs].filter(t => t.linkedBrowser.currentURI.spec.includes(s)).length], notes = s => Notes.list().filter(n => n.url.includes(s)).length;
const note = s => { const u = `http://${s}/a`; Texts.hear(u, "#t", "something long that was typed"); Read.hear(u, "Bread", "words about dough and yeast ".repeat(20)); Notes.set(u, "Bread", "mine"); Watched.add(u, "Bread", "", "x"); Forget.keep(s); };
"""
def noted():
    for s0 in ('other', 'first'): b.load(site(s0, '/keeps?closed')); b.do('W.gBrowser.removeCurrentTab(); await sleep(200)'); b.load(site(s0, '/keeps'))
    return b.do(NOTE + 'for (const s of ["other.test", "first.test"]) note(s); return ["other.test", "first.test"].map(about)')
r = noted(); step('there is something to forget', lambda: (all(x > 0 for l in r for x in l), r))
r = b.do(NOTE + 'const ok = await use("acts").Acts.burn("other.test"); await sleep(300); return [ok, about("other.test"), about("first.test"), notes("other.test")]')
step('burn this site: nothing of it is left but the note', lambda: (r[0] and r[1] == [0] * 7 and all(x > 0 for x in r[2]) and r[3] == 1, r))
noted(); r = b.do(NOTE + 'const ok = await use("acts").Acts.anew(); await sleep(300); return [ok, about("other.test"), about("first.test"), notes("first.test"), W.gBrowser.tabs.length]')
step('New identity: the same for all, watched pages stay', lambda: (r[0] and r[1] == r[2] == [0, 0, 0, 1, 0, 0, 0] and r[3:] == [1, 1], r))
noted(); r = b.do(NOTE + """const { Sanitizer } = ChromeUtils.importESModule("resource:///modules/Sanitizer.sys.mjs"), now = Date.now(); Texts.list().push({ site: "old.test", where: "#t", url: "http://old.test/", at: now - 5 * 3600_000, text: "typed long before" }); await Sanitizer.sanitize(["browsingHistoryAndDownloads"], { range: [(now - 3600_000) * 1000, now * 1000 + 1e6], ignoreTimespan: false }); await sleep(500); const hour = [Texts.of("first.test").length, Read.count(), Texts.of("old.test").length];
await Sanitizer.sanitize(["browsingHistoryAndDownloads"], { ignoreTimespan: true }); await sleep(500); return [hour, Texts.list().length, Read.count()]""")
step('and the clearing of the engine takes typed text and read words along, as far back as it goes', lambda: (r == [[0, 0, 1], 0, 0], r))

# ---- Spaces
space = b.do("const { Spaces } = use('spaces'), id = Spaces.make('Test', 'green'); Spaces.open(W, id, arguments[0]); await sleep(1500); return id", A + '/two')
step('a Space has sign-ins of its own', lambda: b.page('return document.cookie') == '')
b.do("use('spaces').Spaces.change(arguments[0], { proxy: arguments[1] })", space, f'http://127.0.0.1:{site.port}'); site.hits.clear(); b.do("use('spaces').Spaces.open(W, arguments[0], 'http://nowhere.example/through'); await sleep(1500)", space)
step('and a way out of its own', lambda: (any('nowhere.example' in x[0] + x[1] for x in site.hits), [x[:2] for x in site.hits[:3]]))
b.do("use('spaces').Spaces.change(arguments[0], { proxy: 'socks5://127.0.0.1:9' })", space); site.hits.clear(); b.do("use('spaces').Spaces.open(W, arguments[0], arguments[1]); await sleep(1500)", space, A + '/two?dead')
step('a way out that is dead is not gone around', lambda: not site.seen(path='dead'))

# ---- VPN lock, with a pretended cable
b.do("const { Vpn } = use('vpn'); Vpn.look = () => ({ type: 6, name: 'Realtek Ethernet' }); Vpn.at = 0; pref('bloat.privacy.vpn', true)"); b.load(A + '/two?v')
step('VPN lock without a VPN', lambda: not site.seen(path='two?v'))
b.do("const { Vpn } = use('vpn'); Vpn.look = () => ({ type: 53, name: 'WireGuard Tunnel' }); Vpn.at = 0"); b.load(A + '/two?w')
step('VPN lock with one', lambda: bool(site.seen(path='two?w'))); b.do("pref('bloat.privacy.vpn', false)")

step('email addresses', lambda: b.do("const { Mail } = use('mail'); return [Mail.of('me+{site}@mail.example', 'shop-name.co.uk'), Mail.good('x@y.z'), Mail.good('{site}@a.example')]") == ['me+shop-name-co@mail.example', False, True])
def panic(): b.do("await use('acts').Acts.panic()"); return bool(u.IsWindowVisible(b.h))
step('the panic key hides and shows', lambda: (lambda r: (r == [False, True], r))([panic(), panic()]))
for t, wait in (('receipt', 1500), ('glass', 1200), ('letters', 1200)):
    if t == 'receipt': b.load(A + '/priv'); b.page(GO + "go(arguments[0]); return 1", O + '/z'); time.sleep(.5)
    step(f'the page "{t}" opens', lambda: (lambda x: (len(x) > 40, x))(b.do("await use('tools').Tools.run(W, arguments[0]); await sleep(arguments[1]); return W.gBrowser.selectedBrowser.contentDocument.body.innerText", t, wait))); shot(b.h, t)
b.quiet(); b.quit(); done()
