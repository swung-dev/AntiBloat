"""Forgetting sites, the three levels of privacy, and the start page."""
from stage import *

site = Site(); b = Browser(prefs={'network.dns.localDomains': 'news.test,shop.test,mail.test,auth.test'})
F = 'const { Forget, level } = use("forget"), { get, set } = use("store");'
CLOSE = "W.gBrowser.selectedTab = W.gBrowser.addTrustedTab('about:blank'); for (const t of [...W.gBrowser.tabs]) if (!t.selected) W.gBrowser.removeTab(t, { animate: false, skipPermitUnload: true }); await sleep(300);"
LOOK = 'return await Forget.look(Date.now(), 0)'
def kept(s): return b.do("const c = Services.cookies.cookies.filter(c => c.host.endsWith(arguments[0])).length, q = await new Promise(r => Services.qms.getUsage(x => r(x.result.filter(o => o.origin.includes(arguments[0])).length))); return [c, q]", s)

b.load(site('news', '/keeps')); step('off: nothing is forgotten', lambda: b.do(F + CLOSE + LOOK) == [])
b.do(F + 'level(1)'); step('Strict sets everything it says', lambda: (lambda r: (r == [True, True, 1, False, False], r))(b.do(F + "return [get('privacy.forget'), get('privacy.embeds'), get('id.level'), Services.prefs.getBoolPref('browser.cache.disk.enable'), Services.prefs.getBoolPref('beacon.enabled')]")))
b.load(site('news', '/keeps')); step('while it is open it stays', lambda: (lambda r: (r[0] == [] and r[1][0] == 1, r))([b.do(F + LOOK), kept('news.test')]))
b.do(CLOSE); step('left: cookie and storage are gone', lambda: (lambda r: ('news.test' in r[0] and r[1] == [0, 0], r))([b.do(F + LOOK), kept('news.test')]))
b.load(site('shop', '/keeps')); b.do(CLOSE); step('and not before its minute is over', lambda: (lambda r: (r[0] == [] and r[1][0] == 1, r))([b.do(F + 'return await Forget.look()'), kept('shop.test')]))
b.load(site('mail', '/form')); b.type('#p', 'hello123'); time.sleep(.5)
step('a site with a typed password is kept by itself', lambda: (lambda r: ('mail.test' in r[0] and 'mail.test' not in r[1], r))([b.do(F + 'return Forget.list()'), b.do(F + CLOSE + LOOK)]))
b.load(site('auth', '/two?client_id=1&redirect_uri=http%3A%2F%2Fshop.test%2Fback&x=oauth')); step('and so is one after "Sign in with"', lambda: 'shop.test' in b.do(F + 'return Forget.list()'))
step('what the engine leaves open is closed', lambda: (lambda r: (r == [2, 0, 2, False, True, 1, False, False, False], r))(b.do("const P = Services.prefs, i = n => P.getIntPref(n), t = n => P.getBoolPref(n); return [i('network.http.referer.XOriginTrimmingPolicy'), i('security.OCSP.enabled'), i('security.pki.crlite_mode'), t('security.tls.enable_0rtt_data'), t('network.file.disable_unc_paths'), i('privacy.bounceTrackingProtection.mode'), t('network.proxy.allow_bypass'), t('network.proxy.failover_direct'), t('toolkit.winRegisterApplicationRestart')]")))
b.do(F + 'level(0)'); step('Everyday puts it back', lambda: b.do(F + "return [get('privacy.forget'), Services.prefs.getBoolPref('browser.cache.disk.enable')]") == [False, True])

b.do("const { PlacesUtils } = ChromeUtils.importESModule('resource://gre/modules/PlacesUtils.sys.mjs'); for (const [u, n] of [['https://news.example/', 9], ['https://code.example/', 8], ['https://a-very-long-name-of-a-site.example/', 6]]) await PlacesUtils.history.insert({ url: u, visits: Array.from({ length: n }, (_, i) => ({ date: new Date(Date.now() - i * 36e5) })) }); await PlacesUtils.promiseDBConnection(); await sleep(900); W.gBrowser.selectedTab = W.gBrowser.addTrustedTab(W.BROWSER_NEW_TAB_URL); await sleep(1800)"); shot(b.h, 'start')
step('the start page shows what is visited most', lambda: (lambda r: ('news.example' in r and 'code.example' in r, r))(b.do("return [...W.gBrowser.selectedBrowser.contentDocument.querySelectorAll('#tiles a span')].map(a => a.textContent)")))
step('words are searched, an address opens', lambda: (lambda r: (r[0].startswith('http') and 'needle' in r[0] and r[1].startswith('http://news.test'), r))(b.do("const o = [], was = W.openTrustedLinkIn, d = W.gBrowser.selectedBrowser.contentDocument; W.openTrustedLinkIn = u => { o.push(u); }; for (const t of ['two needle words', 'news.test/read']) { d.getElementById('words').value = t; d.getElementById('ask').requestSubmit(); } W.openTrustedLinkIn = was; return o")))
b.quiet(); b.quit(); done()
