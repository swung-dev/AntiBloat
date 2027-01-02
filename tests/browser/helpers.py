"""My page, my rules; typed text; what was read; commands in plain words; tidy, undo, split view, second account, peek, mouse gestures, notes, watched pages, focus, night, old computer, sync."""
from stage import *

site = Site(); b = Browser(prefs={'network.dns.localDomains': 'first.test,other.test', 'bloat.limits.on': False, 'bloat.privacy.home': False, 'privacy.trackingprotection.enabled': False})
A, O = site('first')[:-1], site('other')[:-1]
LOOKS = "return [getComputedStyle(document.getElementById('ad')).display, getComputedStyle(document.querySelector('h1')).color, document.title]"
b.load(A + '/art'); b.do("""use("rules").Rules.change("first.test", r => { r.hide.push("#ad"); r.mix.size = 125; r.css = "h1{color:rgb(1,2,3)}"; r.js = 'document.title="Mine"'; }); await sleep(400)""")
step('rules change an open page', lambda: (lambda r: (r[:2] == ['none', 'rgb(1, 2, 3)'], r))(b.page(LOOKS)))
b.load(A + '/art?2'); step('and count for new ones, with the script', lambda: (lambda r: (r == ['none', 'rgb(1, 2, 3)', 'Mine'], r))(b.page(LOOKS)))
b.load(O + '/art'); step('but not for other sites', lambda: (lambda r: (r[0] != 'none' and r[2] != 'Mine', r))(b.page(LOOKS)))

b.load(A + '/form'); b.type('#t', 'This is a long comment that nobody wants to lose'); b.type('#p', 'topsecretpassword'); b.type('#c', '4111111111111111'); time.sleep(2.2)
step('typed text is kept, passwords and cards are not', lambda: (lambda r: (len(r) == 1 and 'nobody wants to lose' in r[0], r))(b.do("return use('texts').Texts.list().map(t => t.text)")))
b.load(A + '/form?2'); b.page("document.getElementById('t').focus(); return 1"); b.do("await page().sendQuery('put', { text: use('texts').Texts.of('first.test')[0].text })"); step('and it comes back', lambda: 'nobody wants to lose' in b.page("return document.getElementById('t').value"))
b.do("pref('bloat.read.on', true); const { Read } = use('read'); Read.hear('https://bread.example/a', 'How bread rises', 'Yeast eats sugar and makes gas in small rooms of the dough. '.repeat(8)); Read.hear('https://x.example/b', 'Gardens', 'Roses need water and light and time. '.repeat(10)); Read.hear('http://192.168.0.1/', 'Router', 'secret words of the router page '.repeat(10))")
step('what was read is found, the router is not kept', lambda: (lambda r: (r == [['https://bread.example/a'], [], 2], r))(b.do("const { Read } = use('read'); return [Read.find('yeast sugar').map(x => x.url), Read.find('router').map(x => x.url), Read.count()]")))

r = b.do("const { Find } = use('commands'); return ['close duplicates', 'mute all', 'tidy tabs', 'focus 45 min', 'remind me in 20 minutes to call Anna', 'close all nothinghere tabs', 'save as pdf', 'how are you', 'unmute', 'Split view.', 'new space work'].map(q => Find.command(W, q)?.title ?? null)")
step('plain words', lambda: (r[0] and r[1] == 'Mute every tab' and r[3] == 'Focus for 45 minutes' and r[4] == 'Remind you in 20 minutes: call Anna' and r[5] is None and r[6] == 'Save the page as PDF' and r[7] is None and r[10] == "Open the Space 'work'", r))
step('one search finds tabs, pages and the web', lambda: (lambda r: ({'Open tab', 'You have read', 'Search the web'} <= set(r), r))(b.do("return (await use('commands').Find.all(W, 'bread')).map(x => x.kind)")))
b.load(A + '/two'); b.load(A + '/two'); n = b.do('return W.gBrowser.tabs.length'); r = b.do("const r = use('tabs').Tabs.tidy(W); await sleep(300); return [r, W.gBrowser.tabs.length]")
step('tidy', lambda: (r[0]['gone'] >= 1 and r[1] == n - r[0]['gone'] and r[0]['groups'] >= 1, r))
step('undo brings a bookmark back', lambda: (lambda r: (r == ['Gone', True, True], r))(b.do("const { Undo } = use('undo'), B = ChromeUtils.importESModule('resource://gre/modules/PlacesUtils.sys.mjs').PlacesUtils.bookmarks, x = await B.insert({ parentGuid: B.unfiledGuid, url: 'https://gone.example/', title: 'Gone' }); await B.remove(x); await sleep(300); const l = Undo.list(W), t = l[0].title; await Undo.last(W); await sleep(200); return [t, !!(await B.fetch({ url: 'https://gone.example/' })), l.some(x => x.kind === 'tab')]")))
step('split view and back', lambda: (lambda r: (r == [3, 3, 0], r))(b.do("const { Tabs } = use('tabs'), l = []; for (let i = 0; i < 3; i++) l.push(W.gBrowser.addTrustedTab(arguments[0] + i)); await sleep(600); W.gBrowser.selectedTab = l[0]; const many = () => W.document.querySelectorAll('.split-view-panel').length, n = Tabs.split(W, l); await sleep(500); const w = many(); Tabs.split(W); await sleep(400); return [n, w, many()]", O + '/two?s')))
step('second account', lambda: (lambda r: (r[0] and 'other.test' in r[1], r))(b.do("use('tabs').Tabs.second(W); await sleep(900); return [W.gBrowser.selectedTab.userContextId > 0, W.gBrowser.currentURI.spec]")))
step('peek', lambda: (lambda r: (r == ['How bread rises', True, False], r))(b.do("const { Peek } = use('peek'), p = Peek.open(W, arguments[0]); await sleep(1800); const o = [p.contentTitle, !!W.document.getElementById('bloat-peek')]; Peek.close(W); return [...o, !!W.document.getElementById('bloat-peek')]", O + '/art?peek')))
step('other browsers of this PC', lambda: isinstance(b.do("return use('others').Others.list().map(o => o.name)"), list))
step('mouse gestures are read', lambda: b.do("const { way } = use('gestures'); return [way([[0, 0], [-60, 2], [-120, 3]]), way([[0, 0], [0, 60], [60, 62]]), way([[0, 0], [3, 4], [8, 2]]), way([[0, 0], [1, -60], [2, 20]])]") == ['L', 'DR', '', 'UD'])

b.load(A + '/art'); R = "const { Watched, Notes, fresh } = use('remind');"
r = b.do(R + "Watched.add(arguments[0], 'Bread', '', 'x'); const x = Watched.all()[0]; x.looked = 0; await Watched.round(); return [x.changed, !!x.seen]", A + '/art'); site.pages['/art'] = site.pages['/art'].replace('One hour warm', 'Two hours warm')
step('a watched page that changes', lambda: (lambda q: (r == [0, True] and q == [True, 'C.'], (r, q)))(b.do(R + "const x = Watched.all()[0]; x.looked = 0; await Watched.round(); return [x.changed > 0, fresh('A. B.', 'A. C. B.')]")))
step('notes', lambda: b.do(R + "Notes.set(arguments[0] + '#x', 'Bread', 'Try rye'); use('tools').Tools.mark(W); return [Notes.of(arguments[0]), W.document.getElementById('bloat-tools').hasAttribute('note')]", A + '/art') == ['Try rye', True])
F = "const { Focus, Night } = use('focus');"; b.do(F + "Focus.change(f => { f.sites = ['other.test']; }); Focus.start(25)"); b.load(O + '/two'); time.sleep(.5)
step('focus closes a site', lambda: (lambda r: ('closed.html' in r[0] and 'other.test is closed' in r[1], r))(b.do("return [W.gBrowser.currentURI.spec, W.gBrowser.selectedBrowser.contentDocument?.body.innerText ?? '']"))); shot(b.h, 'focus')
b.do(F + "Focus.stop(); Focus.change(f => { f.limits['other.test'] = 1; f.used['other.test'] = 60; })"); b.load(O + '/two?2'); step('and a daily limit does', lambda: 'closed.html' in b.do('return W.gBrowser.currentURI.spec'))
b.do(F + 'Focus.change(f => { f.limits = {}; f.sites = []; })'); b.load(O + '/two?3'); step('and lets it in again', lambda: 'two?3' in b.do('return W.gBrowser.currentURI.spec'))
step('night and old computer mode, and back', lambda: (lambda r: (r == [[True, True, False], 700, 1500, False], r))(b.do(F + "const P = Services.prefs; pref('bloat.night.on', true); const o = [22, 3, 12].map(h => Night.now(new Date(2026, 0, 1, h))); pref('bloat.night.on', false); pref('bloat.limits.memory', 1500); pref('bloat.old', true); const a = P.getIntPref('bloat.limits.memory'); pref('bloat.old', false); return [o, a, P.getIntPref('bloat.limits.memory'), P.prefHasUserValue('dom.ipc.processCount')]")))
D = os.path.join(HOME, 'sync'); os.makedirs(D)
r = b.do("""const { Sync, lock, unlock } = use("sync"), { Notes } = use("remind"), s = await lock("a good long word", { at: Date.now() + 9e6, marks: [["https://m.example/", "M", ["toolbar", "Work", "Deep"]], ["javascript:1", "bad", ["menu"]]], notes: { "https://n.example/": { text: "from there", title: "N", at: 5 } }, dates: [], rules: {}, settings: { gestures: false, "limits.memory": 1, "asks.files": true, evil: 1 } });
await IOUtils.writeUTF8(PathUtils.join(arguments[0], "bloat-00000000.sync"), s); let bad = ""; try { await unlock("another word", s); } catch (e) { bad = e.name; }
await Sync.start(arguments[0], "a good long word"); const B = ChromeUtils.importESModule("resource://gre/modules/PlacesUtils.sys.mjs").PlacesUtils.bookmarks, P = Services.prefs;
return [bad, !!(await B.fetch({ url: "https://m.example/" })), Notes.of("https://n.example/"), P.getBoolPref("bloat.gestures"), P.getIntPref("bloat.limits.memory"), use("store").get("asks.files")];""", D)
mine = [x for x in os.listdir(D) if x != 'bloat-00000000.sync']
step('sync takes in what fits, and never what belongs to one PC', lambda: (r == ['OperationError', True, 'from there', False, 1500, False], r)); step('and writes a file nobody can read', lambda: (len(mine) == 1 and b'example' not in open(os.path.join(D, mine[0]), 'rb').read(), mine))
for p in ('find.html', 'kept.html#read', 'rules.html#first.test', 'slow.html', 'help.html', 'passwords.html'): step(f'the page {p} opens', lambda: (lambda t: (len(t) > 30, t))(b.do("W.switchToTabHavingURI('chrome://bloat/content/' + arguments[0], true); await sleep(arguments[1]); return W.gBrowser.selectedBrowser.contentDocument.body.innerText", p, 4200 if 'slow' in p else 1000))); shot(b.h, p.split('.')[0])
b.quiet(); b.quit(); done()
