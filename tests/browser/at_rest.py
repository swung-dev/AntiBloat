"""What lies on the disk when the browser is closed: cookies, open tabs, passwords, notes, typed text, and nothing of private windows. Every file of the profile is searched, not only the ones that should hold it."""
from stage import *

def login(h): h.send_response(200); [h.send_header(*x) for x in (('Content-Type', 'text/html'), ('Set-Cookie', 'PHPSESSID=secretkept; Path=/; Max-Age=9999'), ('Set-Cookie', 'visit=secretsession; Path=/'), ('Set-Cookie', 'theme=dark; Path=/; Max-Age=9999'))]; h.end_headers(); h.wfile.write(b'<!doctype html><title>Login</title><textarea id=t name=comment></textarea>')
site = Site({'/login': login, '/hidden': '<!doctype html><title>secrettitle</title><textarea id=t></textarea><script>document.cookie="p=secretprivate;max-age=9999"</script>'})
b = Browser(prefs={'bloat.limits.on': False, 'bloat.privacy.forget': True, 'network.dns.localDomains': 'first.test,secretsite.test,secretback.test'})

b.load(site('first', '/login')); b.page('return 1')
step('scripts cannot read the cookie that signs in, and it is still sent', lambda: (lambda r: ('PHPSESSID' not in r[0] and 'theme=dark' in r[0] and 'PHPSESSID=secretkept' in r[1], r))([b.page('return document.cookie'), (b.load(site('first', '/two?again')), site.seen('first', 'again')[-1][3].get('Cookie'))[1]]))
b.load(site('first', '/login?2')); b.type('#t', 'secretletter that is not sent yet'); time.sleep(2)
r = b.do("""for (const [o, u, p] of [["https://a.example", "anna", "secrethallo123"], ["https://b.example", "anna", "secrethallo123"], ["https://c.example", "anna", "T7#kd92!mxQp4vLz"]]) { const l = Cc["@mozilla.org/login-manager/loginInfo;1"].createInstance(Ci.nsILoginInfo); l.init(o, o, null, u, p, "", ""); await Services.logins.addLoginAsync(l); }
const t = Cc["@mozilla.org/security/internalkeytoken;1"].createInstance(Ci.nsIPKCS11Token); return [t.hasPassword, t.isLoggedIn, (await use("logins").Logins.health()).map(x => [x.site, x.weak, x.twice].join())];""")
step('passwords are locked, and their health is right', lambda: (r == [True, True, ['a.example,true,true', 'b.example,true,true', 'c.example,false,false']], r))
b.do('const { Notes, Dates } = use("remind"); Notes.set("https://n.example/", "N", "secretnote"); Dates.add(Date.now() + 9e8, "secretdate")')
b.do("pref('bloat.read.on', true); use('read').Read.hear('https://bread.example/a', 'Bread', 'secretwords of a page '.repeat(20))")
# a private window: visited sites, titles, typed text, "Sign in with" that would be remembered
b.do("""const w = W.OpenBrowserWindow({ private: true }); await new Promise(r => w.addEventListener("load", r, { once: true })); for (let n = 0; n < 100 && !w.gBrowserInit?.delayedStartupFinished; n++) await sleep(50);
await load(arguments[0], {}, w); await load(arguments[1], {}, w); await sleep(500);
const { Forget } = use("forget"); W.testSeen = [[...Forget.seen.keys()], Forget.list()];
await w.gBrowser.selectedBrowser.browsingContext.currentWindowGlobal.getActor("HyperPage").sendQuery("put", { text: "secretprivatetext in a private window" }); await sleep(2500); w.close(); await sleep(800);""", site('secretsite', '/hidden'), site('secretsite', '/hidden?login=1&redirect_uri=https%3A%2F%2Fsecretback.test%2F'))
step('a site in a private window is not written down', lambda: (lambda r: (not any('secret' in x for l in r for x in l), r))(b.do('return W.testSeen')))
b.do("use('forget').Forget.save(); await sleep(1000)")
b.quiet(); step('the browser ends', b.quit); time.sleep(1.5)

def everywhere(word):
    """Files that hold it, in plain letters of either kind"""
    a, w, l = word.encode(), word.encode('utf-16le'), []
    for p, _, f in os.walk(b.profile):
        for x in f:
            if x == 'user.js': continue
            try: d = open(os.path.join(p, x), 'rb').read()
            except OSError: continue
            if x == 'prefs.js': d = b'\n'.join(y for y in d.split(b'\n') if b'localDomains' not in y)
            if a in d or w in d: l.append(os.path.relpath(os.path.join(p, x), b.profile))
    return l
for word, what in (('secretkept', 'a cookie'), ('secretsession', 'a cookie of the session'), ('secretletter', 'typed text'), ('secrethallo', 'a password'), ('secretnote', 'a note'), ('secretdate', 'a reminder'), ('secretwords', 'words that were read'), ('secretsite', 'a site of a private window'), ('secrettitle', 'its title'), ('secretprivate', 'its cookie or text'), ('secretback', 'where its sign-in goes back to')):
    step(f'closed: {what} is nowhere in plain letters', lambda: (lambda l: (not l, l))(everywhere(word)))
b.start(); time.sleep(1.5)
step('opened again: signed in as before', lambda: (lambda r: ('PHPSESSID=secretkept' in r and 'visit=secretsession' in r, r))(b.do('return Services.cookies.cookies.map(c => c.name + "=" + c.value)')))
step('the tabs of last time are there', lambda: (lambda r: (any('/login?2' in x for x in r), r))(b.do('return [...W.gBrowser.tabs].map(t => ChromeUtils.importESModule("resource:///modules/sessionstore/SessionStore.sys.mjs").SessionStore.getTabState(t)).flatMap(s => JSON.parse(s).entries.map(e => e.url))')))
step('passwords open by themselves', lambda: b.do('return (await Services.logins.getAllLogins()).length') == 3)
step('notes, dates and what was read are there', lambda: (lambda r: (r == ['secretnote', 1, 1], r))(b.do('const { Notes, Dates } = use("remind"); return [Notes.of("https://n.example/"), Dates.all().length, use("read").Read.count()]')))
def crashes():
    d = os.path.join(HOME, 'engine data', 'Crash Reports', 'pending'); os.makedirs(d)
    for n, who in (('11111111-1111-1111-1111-111111111111', b.profile), ('22222222-2222-2222-2222-222222222222', r'C:\\somebody else')):
        open(os.path.join(d, n + '.extra'), 'w').write(json.dumps({'ProfileDirectory': who})); open(os.path.join(d, n + '.dmp'), 'w').write('memory')
    b.do('''const f = Cc["@mozilla.org/file/local;1"].createInstance(Ci.nsIFile), D = Services.dirsvc.QueryInterface(Ci.nsIProperties), was = D.get("UAppData", Ci.nsIFile); f.initWithPath(arguments[0]); D.undefine("UAppData"); D.set("UAppData", f); try { use("crash").Crash.begin(); await sleep(1200); } finally { D.undefine("UAppData"); D.set("UAppData", was); }''', os.path.join(HOME, 'engine data'))
    return sorted(os.listdir(d))
step('what a crash of the browser has written down goes at the next start, that of others stays', lambda: (lambda l: (l == ['22222222-2222-2222-2222-222222222222.dmp', '22222222-2222-2222-2222-222222222222.extra'], l))(crashes()))
b.do('pref("bloat.safe.cookies", false); pref("bloat.safe.logins", false); await sleep(500)'); b.quit(); time.sleep(1.5); l = os.listdir(b.profile)
step('switched off: open files, and no lock is left', lambda: ('cookies.sqlite' in l and 'sessionstore.jsonlz4' in l and not [x for x in l if x.endswith('.lock') and x != 'parent.lock'], [x for x in l if 'lock' in x or 'cookie' in x]))
done()
