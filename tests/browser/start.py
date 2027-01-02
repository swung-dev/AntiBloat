"""The program itself: the window that offers the engine, `--web` with an engine that is there, a newer engine beside a running one. Nothing is asked for, unless NET=1: then Mozilla is asked once for the newest version."""
from stage import *

site = Site(); V = '153.9.0esr'
for l in open(os.path.join(ENGINE, 'application.ini')):
    if l.startswith('Version='): V = l[8:].strip() + 'esr'
def home(name, engine=True, updates='off', fresh=False):
    h = os.path.join(HOME, name); b = os.path.join(h, 'Hyper Desktop', 'Browser'); os.makedirs(b); os.environ.update(APPDATA=h, LOCALAPPDATA=h, HYPER_WEB=h)
    if engine: install(b, V); open(os.path.join(b, 'engine.txt'), 'w').write(V)
    open(os.path.join(b, 'updates.txt'), 'w').write(updates)
    for p in () if fresh else ('profile',): os.makedirs(os.path.join(b, p)); open(os.path.join(b, p, 'user.js'), 'w').write('user_pref("security.sandbox.gpu.level", 0); user_pref("network.dns.localDomains", "first.test"); user_pref("dom.security.https_only_mode", false);')
    return b
def install(b, v): shutil.copytree(ENGINE, os.path.join(b, 'engine', v), copy_function=os.link)
def start(args): return run(f'"{HYPER}" {args}')
def closed(): [close(h) for h in windows()]; return until(lambda: not windows(), seconds=15)

b = home('nothing', engine=False); p = start('--web'); h = until(lambda: windows('Hyper.Browser')[0], 'the small window'); time.sleep(.8); shot(h, 'download')
step('without an engine it offers to download it', lambda: h is not None and not os.path.exists(os.path.join(b, 'engine')))
u.PostMessageW(h, 0x100, 0x1B, 0); step('Esc closes it, and nothing was loaded', lambda: ended(p, 5) and not os.path.exists(os.path.join(b, 'engine')))

b = home('first', fresh=True); web = os.path.join(HOME, 'first', 'Hyper Desktop', 'Web'); os.makedirs(web); json.dump([{'url': 'https://example.com/', 'title': 'Old mark', 'folder': ''}], open(os.path.join(web, 'bookmarks.json'), 'w'))
start(f'--web "http://127.0.0.1:{site.port}/two"'); h = until(lambda: windows()[0], 'the browser', 40)
step('a new profile: the first page asks, the address waits beside it', lambda: bool(until(lambda: 'Before you start' in title(h) and [x for x in site.hits if x[1] == '/two'], seconds=20)))
step('data of the first hBrowser is handed over', lambda: bool(until(lambda: not os.path.exists(web) and not os.path.exists(os.path.join(b, 'old.json')), seconds=15))); closed(); time.sleep(2)

b = home('browser')
p = start(f'--web -P --private-is-not-a-word "javascript:alert(1)" "{site("first")}"'); h = until(lambda: windows()[0], 'the browser', 40)
step('the browser opens with the page', lambda: bool(until(lambda: any('Test site' in title(x) for x in windows()) or 'Before' in title(h), seconds=25)) and ended(p, 5))
step('the page was asked for once', lambda: (lambda n: (n == 1, n))(len([x for x in site.hits if x[1] == '/'])))
p = start(f'--web "{site("first", "/two")}"'); step('a second start hands over and ends', lambda: ended(p, 8) and bool(until(lambda: any('Second' in title(x) for x in windows()), seconds=10)) and len(windows()) == 1)
newer = V.replace('esr', '').rsplit('.', 1)[0] + '.99esr'; install(b, newer); open(os.path.join(b, 'engine.txt'), 'w').write(newer)
p = start(f'--web "{site("first", "/tall")}"'); step('a newer engine beside a running one: the page goes to the one that runs', lambda: bool(until(lambda: site.seen('first', '/tall'), seconds=10)) and len(windows()) == 1)
step('and both are still there', lambda: sorted(os.listdir(os.path.join(b, 'engine'))) == sorted([V, newer]))
step('it closes', lambda: bool(closed())); time.sleep(2.5); p = start('--web'); h = until(lambda: windows()[0], 'the newer one', 40)
step('the next start uses the newer one, and the old one is gone', lambda: (h is not None and os.listdir(os.path.join(b, 'engine')) == [newer], os.listdir(os.path.join(b, 'engine'))))
step('no newer version was asked for', lambda: not os.path.exists(os.path.join(b, 'asked.txt'))); closed(); time.sleep(2)

done()
