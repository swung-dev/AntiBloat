"""The first page, every switch of the settings, one who had the browser before it asked, and words from outside."""
from stage import *

b = Browser(prefs={'network.trr.mode': None})
ASKED = "const { get } = use('store'), P = Services.prefs; return [Object.keys(use('asks').ASKS).filter(n => get('asks.' + n)), get('asks.done'), P.getIntPref('network.trr.mode'), ['browser.safebrowsing.malware.enabled', 'browser.safebrowsing.downloads.remote.enabled', 'extensions.update.enabled', 'media.eme.enabled', 'extensions.systemAddon.update.enabled'].map(p => P.getBoolPref(p))]"
time.sleep(1.5); shot(b.h, 'first')
step('the first start asks, and nothing is on', lambda: (lambda r: (r == ['chrome://bloat/content/first.html', [[], False, 5, [False] * 5]], r))([b.do('return W.gBrowser.currentURI.spec'), b.do(ASKED)]))
step('a private question of the engine is not asked twice', lambda: b.do("return W.gBrowser.tabs.length") <= 2)
b.do("const D = W.gBrowser.selectedBrowser.contentDocument; D.querySelectorAll('.switch')[5].click(); await sleep(200); D.querySelectorAll('.row button')[1].click(); await sleep(600)")
step('begin with my choice: only that one', lambda: (lambda r: (r == [['names'], True, 2, [False] * 5], r))(b.do(ASKED)))
step('and the page is gone', lambda: 'first.html' not in b.do("return [...W.gBrowser.tabs].map(t => t.linkedBrowser.currentURI.spec).join()"))
b.do("pref('media.eme.enabled', true); await sleep(300)"); step('the question of the engine for protected films counts here too', lambda: 'films' in b.do(ASKED)[0]); b.do("use('store').set('asks.films', false); use('store').set('asks.names', false); await sleep(200)")
step('and off again', lambda: b.do(ASKED)[:3] == [[], True, 5])

r = b.do("""const o = []; W.openTrustedLinkIn("chrome://bloat/content/settings.html", "tab"); await sleep(1200); const c = W.gBrowser.selectedBrowser.contentWindow, d = c.document; let many = 0; const yes = async () => { await sleep(20); d.querySelector('.b-ask button')?.click(); await sleep(20); };
{ for (const a of [...d.querySelectorAll("nav a")]) { c.location.hash = a.hash; await sleep(120); const n = d.querySelectorAll("#page .switch").length; for (let i = 0; i < n; i++) { const s = d.querySelectorAll("#page .switch")[i], name = s.getAttribute("aria-label"), at = s.checked; if (a.hash === "#asks" && !/engine/.test(name)) { continue; } s.click(); await yes(); c.location.hash = "#x"; await sleep(20); c.location.hash = a.hash; await sleep(40); const again = [...d.querySelectorAll("#page .switch")].find(x => x.getAttribute("aria-label") === name); if (!again || again.checked === at) o.push(name); else { again.click(); await yes(); } many++; } if (!d.querySelector("#page h1")) o.push("empty " + a.hash); if ([...d.querySelectorAll("#page :is(input, select)")].some(x => !x.getAttribute("aria-label"))) o.push("no name " + a.hash); } } return [many, o];""", seconds=90)
step('every switch holds, and every field has a name', lambda: (r[0] > 20 and not r[1], r))
for p in ('asks', 'limits', 'privacy', 'security'): b.do("W.switchToTabHavingURI('chrome://bloat/content/settings.html#' + arguments[0], true, { ignoreFragment: 'whenComparingAndReplace' }); await sleep(700)", p); shot(b.h, 'settings-' + p)
step('the choice about newer engines lies where Hyper looks', lambda: (lambda l: (l == ['off', 'on'], l))([(b.do(f"use('asks').Asks.setNewer({v})"), open(os.path.join(b.home, 'updates.txt')).read())[1] for v in ('false', 'true')]))
step('it never puts itself into the start of Windows', lambda: b.do("return ['enabled', 'defaultEnabled'].map(n => 'browser.startup.windowsLaunchOnLogin.' + n).every(n => !Services.prefs.getBoolPref(n) && Services.prefs.prefIsLocked(n))"))
step('how old the engine is', lambda: b.do("return use('asks').Asks.age(Date.UTC(2027, 0, 16), '20261202012535')") == 45)

r = b.do("const s = use('ask').sure, D = W.document, out = [], key = k => { const u = W.windowUtils; const t = Cc['@mozilla.org/text-input-processor;1'].createInstance(Ci.nsITextInputProcessor); t.beginInputTransactionForTests(W); const e = new W.KeyboardEvent('', { key: k }); t.keydown(e); t.keyup(e); }; for (const act of [() => D.querySelector('.b-ask button').click(), () => D.querySelectorAll('.b-ask button')[1].click(), () => key('Escape'), () => key('Enter')]) { const p = s(D, 'Delete it?', 'It is gone.', 'Delete'); await sleep(150); act(); out.push(await Promise.race([p, sleep(1500).then(() => 'open')])); D.querySelector('.b-ask')?.close(); } return out")
step('a question: the verb says yes, Cancel, Esc and Enter say no', lambda: (r == [True, False, False, False], r))
b.do("use('ask').sure(W.document, 'Erase everything about shop.example?', 'You are signed out there. Bookmarks, passwords and notes stay.', 'Erase'); await sleep(300)"); shot(b.h, 'question'); b.do("W.document.querySelector('.b-ask').close()")
t = time.time(); b.word('panic'); until(lambda: not u.IsWindowVisible(b.h), 'hidden'); step('panic from outside', lambda: not u.IsWindowVisible(b.h)); print(f'   {time.time() - t:.2f} s'); b.do("pref('bloat.panic.lock', false)")
b.word('nonsense'); time.sleep(1); step('an unknown word does nothing', lambda: not u.IsWindowVisible(b.h))
b.word(''); time.sleep(1.2); step('opened again it is back, as one window', lambda: (bool(u.IsWindowVisible(b.h)) and len(windows()) == 1, len(windows())))
OPEN = "return !!W.gDialogBox?.isOpen && !!W.gDialogBox.dialog?._frame?.contentDocument?.documentURI.includes('sanitize')"
b.word('clear'); step('clear from outside asks what should go', lambda: bool(until(lambda: b.do(OPEN), 'the question', 10))); shot(b.h, 'clear'); b.do("W.gDialogBox.dialog.close()")
b.write('look.json', json.dumps(dict(LOOK, back='#123456'))); b.word('look'); step('new colours come at once', lambda: bool(until(lambda: b.do("return W.getComputedStyle(W.document.documentElement).getPropertyValue('--b-back').trim()") == '#123456', seconds=8)))
b.write('look.json', json.dumps(dict(LOOK, back='red;} :root{--x:1'))); b.word('look'); time.sleep(1); step('and only colours come in', lambda: b.do("return W.getComputedStyle(W.document.documentElement).getPropertyValue('--b-back').trim()") == '#0e0e0e')
b.quiet(); b.quit()

b = Browser('before', prefs={'network.trr.mode': None, 'bloat.shield.given': True, 'network.proxy.type': 1, 'network.proxy.http': '127.0.0.1', 'network.proxy.http_port': 9, 'network.proxy.ssl': '127.0.0.1', 'network.proxy.ssl_port': 9}); time.sleep(1)
step('who had it before keeps what it did, and is not asked', lambda: (lambda r: (len(r[0][0]) >= 6 and r[0][1] and r[0][2] == 2 and r[0][3][:4] == [True] * 4 and 'first.html' not in r[1], r))([b.do(ASKED), b.do("return [...W.gBrowser.tabs].map(t => t.linkedBrowser.currentURI.spec).join()")]))
TOLD = "return !!W.gNotificationBox.getNotificationWithValue('bloat-asks')"
step('but is told once, with a way to choose', lambda: until(lambda: b.do(TOLD), seconds=6) is True); shot(b.h, 'told'); b.quit(); b.prefs.pop('bloat.shield.given'); b.start(); time.sleep(3); step('and not again', lambda: b.do(TOLD) is False)
b.quit(); b.start('-bloat clear'); step('clear starts the browser if it does not run', lambda: bool(until(lambda: b.do(OPEN), 'the question', 10)) and len(windows()) == 1)
b.quit(); done()
