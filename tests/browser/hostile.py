"""A page that means harm: what it can reach of the browser, and whether it gets around what is there to protect against it."""
from stage import *

FRAME = '<!doctype html><title>Frame</title><script>onmessage=()=>location.replace("/two")</script>'
TYPED = '<!doctype html><title>Typed</title><form id=f><input id=m type=email name=mail><button>Send</button></form><textarea id=t></textarea><form id=other hidden><input></form><iframe id=i src="{frame}"></iframe>'
SW = 'onmessage=e=>e.waitUntil(fetch(e.data,{mode:"no-cors"}).then(()=>"sent",()=>"stopped").then(r=>e.source.postMessage(r)));onactivate=e=>e.waitUntil(clients.claim())'
heard = []
CHAT = '<!doctype html><title>Chat</title><script>const s=new WebSocket("ws://"+location.host+"/line");s.onopen=()=>s.send("one");onclick=()=>s.send("two")</script>'
site = Site({'/line': line(heard), '/chat': CHAT, '/frame': FRAME, '/sw.js': lambda h: h.answer(SW, 'text/javascript'), '/work': '<!doctype html><title>Work</title>', '/typed': None})
site.pages['/typed'] = TYPED.replace('{frame}', site('other', '/frame'))
b = Browser(prefs={'bloat.limits.on': False, 'privacy.trackingprotection.enabled': False, 'dom.securecontext.allowlist': 'first.test', 'dom.serviceWorkers.testing.enabled': True, 'bloat.privacy.home': False, 'network.lna.enabled': False})
GO = "const go=u=>fetch(u,{mode:'no-cors'}).then(()=>'sent',()=>'stopped');"

# ---- the pages and scripts of the browser itself
b.load(site('first', '/'))
step('a page cannot load, embed or open what belongs to the browser', lambda: (lambda r: (r == ['no'] * 5, r))(b.page("""
const script = u => new Promise(d => { const s = document.createElement('script'); s.type = 'module'; s.src = u; s.onload = () => d('yes'); s.onerror = () => d('no'); document.head.append(s); });
const image = u => new Promise(d => { const i = new Image(); i.onload = () => d('yes'); i.onerror = () => d('no'); i.src = u; });
const frame = u => new Promise(d => { const f = document.createElement('iframe'); f.onload = () => { let r = 'no'; try { r = f.contentDocument === null || f.contentDocument.title ? 'yes' : 'no'; } catch { r = 'no'; } d(r); }; f.src = u; document.body.append(f); setTimeout(() => d('no'), 1500); });
let w = 'no'; try { const x = open('chrome://bloat/content/settings.html'); w = x && x.location.href.startsWith('chrome') ? 'yes' : 'no'; } catch {}
return [await script('resource://bloat/store.sys.mjs'), await image('chrome://bloat/content/icon.png'), await image('resource://bloat/icon.png'), await frame('chrome://bloat/content/settings.html'), w];""")))
step('it sees nothing of what stands beside it', lambda: (lambda r: (r == [], r))(b.page("return Object.getOwnPropertyNames(window).filter(n => /bloat|hyper|\bactor/i.test(n)).concat(document.querySelectorAll('[class*=bloat],[id*=bloat]').length ? ['element'] : [])")))

# ---- Leak Guard: a page that pretends the form was sent
def leaks(how):
    b.load(site('first', '/typed')); time.sleep(.6); b.type('#m', 'anna.berg@mail.example'); time.sleep(.4)
    first = b.page(GO + "return go(arguments[0])", site('other', '/a?x=anna.berg@mail.example')); b.page(how + ';return 1'); time.sleep(.5)
    return first, b.page(GO + "return go(arguments[0])", site('other', '/b?x=anna.berg@mail.example'))
for name, how in [('a made-up submit', "f.onsubmit=e=>e.preventDefault(); f.dispatchEvent(new Event('submit',{bubbles:true,cancelable:true}))"), ('a made-up pagehide', "dispatchEvent(new PageTransitionEvent('pagehide'))"), ('another form', "other.onsubmit=e=>e.preventDefault(); other.requestSubmit()"), ('a frame that goes away', "i.contentWindow.postMessage(1,'*')")]:
    step(f'Leak Guard is not fooled by {name}', lambda: (lambda r: (r == ('stopped', 'stopped'), r))(leaks(how)))
b.load(site('first', '/typed')); time.sleep(.5); b.type('#m', 'anna.berg@mail.example'); b.page("f.onsubmit=e=>e.preventDefault(); return 1"); b.click('#f button'); time.sleep(.4)
step('after it was really sent it may', lambda: b.page(GO + "return go(arguments[0])", site('other', '/c?x=anna.berg@mail.example')) == 'sent')
step('half-written text stays although a frame goes away', lambda: (lambda r: (r == [True, True], r))([(b.load(site('first', '/typed')), time.sleep(.5), b.type('#t', 'a long letter that is not finished'), time.sleep(.3), b.do('return use("limits").Limits.busy.toString().length > 0 && !!(W.gBrowser.selectedBrowser.bloatTyped?.size ?? W.gBrowser.selectedBrowser.bloatTyped)'))[-1], (b.page("i.contentWindow.postMessage(1,'*');return 1"), time.sleep(.6), b.do('return !!(W.gBrowser.selectedBrowser.bloatTyped?.size ?? W.gBrowser.selectedBrowser.bloatTyped)'))[-1]]))

# ---- Airlock: through a worker that belongs to no tab
b.load(site('first', '/work'))
r = b.page("const r = await navigator.serviceWorker.register('/sw.js'); await navigator.serviceWorker.ready; for (let n = 0; n < 40 && !navigator.serviceWorker.controller; n++) await new Promise(r => setTimeout(r, 50)); return !!navigator.serviceWorker.controller")
ASK = "const w = navigator.serviceWorker, a = new Promise(d => { w.onmessage = e => d(e.data); setTimeout(() => d('no answer'), 5000); }); w.startMessages?.(); w.controller.postMessage(arguments[0]); return a"
step('a service worker works', lambda: (r and b.page(ASK, site('other', '/w0')) == 'sent', r))
b.do('use("guard").Guard.shut(W.gBrowser.selectedTab, true)')
step('Airlock also holds the worker of the site', lambda: (lambda r: (r == 'stopped' and not site.seen('other', '/w1'), r))(b.page(ASK, site('other', '/w1'))))
b.do('use("guard").Guard.shut(W.gBrowser.selectedTab, false)'); step('and lets it go again', lambda: b.page(ASK, site('other', '/w2')) == 'sent')

b.load(site('first', '/chat')); until(lambda: heard, 'the open line'); b.do('use("guard").Guard.shut(W.gBrowser.selectedTab, true)'); time.sleep(.5); b.page('document.body.click(); return 1'); time.sleep(.4)
step('and a line that is open already is cut', lambda: (heard == ['one', 'closed'], heard))

# ---- the start page may do everything, so nothing that is pasted there may run
r = b.do("""await load('chrome://bloat/content/start.html'); const D = W.gBrowser.selectedBrowser.contentDocument, out = [], was = W.openTrustedLinkIn; W.openTrustedLinkIn = u => { out.push(u); };
for (const t of ['javascript:document.title="ran"', 'data:text/html,<script>1</script>', 'chrome://bloat/content/settings.html', 'news.test/two', 'file:///C:/x.html']) { out.push('|'); D.getElementById('words').value = t; D.getElementById('ask').requestSubmit(); }
W.openTrustedLinkIn = was; return out.join('').split('|').slice(1);""")
step('what is pasted into the start page never runs', lambda: (not any(x.startswith(('javascript:', 'data:', 'chrome:')) for x in r[:3]) and r[3] == 'http://news.test/two' and r[4].startswith('file:///'), r))

# ---- names of this PC in other clothes
HOME_NET = 'localhost localhost. sub.localhost nas nas.local nas.internal fritz.box fritz.box. 127.0.0.1 127.1 2130706433 0x7f.1 0177.0.0.1 10.1.2.3 172.16.0.1 172.31.255.1 192.168.1.1 169.254.169.254 0.0.0.0 0.0.0.1 100.64.0.1 100.127.9.9 [::1] [::] [::ffff:127.0.0.1] [::ffff:192.168.1.1] [::ffff:c0a8:101] [::127.0.0.1] [64:ff9b::192.168.1.1] [fd12:3456::1] [fc00::1] [fe80::1] [febf::1]'.split()
OUTSIDE = 'example.org localhost.example 8.8.8.8 172.32.0.1 172.15.0.1 100.63.0.1 100.128.0.1 11.0.0.1 [2606:4700:4700::1111] [::ffff:8.8.8.8] [64:ff9b::8.8.8.8] 192.169.0.1 fritz.box.example'.split()
WHERE = 'const { isPrivate } = use("net"); return arguments[0].filter(h => isPrivate(Services.io.newURI("http://" + h + "/").host) !== arguments[1]);'
step('addresses of the home network, in every way they can be written', lambda: (lambda r: (r == [[], []], r))([b.do(WHERE, HOME_NET, True), b.do(WHERE, OUTSIDE, False)]))
step('the VPN lock stays shut when nobody can say whether there is one', lambda: (lambda r: (r == 'VPN lock', r))(b.do("const { Vpn } = use('vpn'), was = Vpn.up; Vpn.up = () => { throw new Error('x'); }; pref('bloat.privacy.vpn', true); try { return use('guard').Guard.vpn({ space: 0, host: 'example.org' })?.stop ?? null; } finally { Vpn.up = was; pref('bloat.privacy.vpn', false); }")))

# ---- the engine's own protection
step('the protection of the engine is as Mozilla made it', lambda: (lambda r: (r[0] and r[1] >= 6 and r[2] == [] , r))(b.do("""const P = Services.prefs, D = P.getDefaultBranch("");
return [Services.appinfo.fissionAutostart, P.getIntPref("security.sandbox.content.level"), ["security.sandbox.content.level", "fission.autostart", "xpinstall.signatures.required", "security.fileuri.strict_origin_policy", "browser.tabs.remote.separateFileUriProcess", "security.csp.enable", "security.mixed_content.block_active_content", "network.cookie.sameSite.schemeful", "security.external_protocol_requires_permission", "dom.block_download_insecure"].filter(n => P.prefHasUserValue(n))];""")))
b.quiet(); b.quit(); done()
