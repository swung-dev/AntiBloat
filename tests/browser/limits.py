"""Tabs are unloaded as the limits say, never one that would lose something, and the processor can be limited."""
from stage import *

site = Site({'/busy': '<!doctype html><title>Busy</title><script>for(let n=0;n<4;n++)new Worker(URL.createObjectURL(new Blob(["for(;;);"])))</script>'}); b = Browser(prefs={'network.dns.localDomains': 'first.test,shop.test,mail.test,news.test,other.test', 'bloat.asks.done': True})
L = "const { Limits } = use('limits'), loaded = () => Limits.tabs().filter(Limits.loaded).map(t => t.linkedBrowser.currentURI.spec.replace(/.*\\/\\/|\\.test.*/g, ''));"
b.do("pref('bloat.limits.memory', 0); pref('bloat.limits.idle', 0); pref('bloat.limits.tabs', 0)")
b.load(site('mail', '/form')); b.type('#t', 'half a letter'); time.sleep(.4)
for h in ('shop', 'news', 'other', 'first'): b.load(site(h, '/two'))
r = b.do(L + 'const was = loaded(); pref("bloat.limits.tabs", 3); await Limits.look(); await sleep(600); return [was, loaded()]')
step('three stay, the one in front and the half-written one among them', lambda: (len(r[0]) >= 5 and len(r[1]) <= 3 and 'mail' in r[1] and 'first' in r[1], r))
step('it comes back when it is looked at, with its text', lambda: (lambda x: (x == [True, 'half a letter'], x))([b.do(L + "const t = [...W.gBrowser.tabs].find(t => /shop/.test(t.linkedBrowser.currentURI.spec)); W.gBrowser.selectedTab = t; await sleep(1500); return Limits.loaded(t)"), b.do("const t = [...W.gBrowser.tabs].find(t => /mail/.test(t.linkedBrowser.currentURI.spec)); W.gBrowser.selectedTab = t; await sleep(500)") or b.page("return document.getElementById('t').value")]))
r = b.do(L + "pref('bloat.limits.tabs', 0); await IOUtils.writeUTF8(PathUtils.join(use('store').home(), 'rest'), ''); await Limits.look(); await sleep(600); const x = loaded(); await IOUtils.remove(PathUtils.join(use('store').home(), 'rest')); return x")
step('while a game runs only what must stays', lambda: (len(r) <= 2 and 'mail' in r, r))
# Four windows of work at once would need a third of a PC with 12 threads. Told in parts of the whole PC, as the setting is.
b.load(site('first', '/busy')); time.sleep(.5)
BURN = "const c = async () => { const i = await ChromeUtils.requestProcInfo(); return i.children.reduce((a, x) => a + x.cpuTime, i.cpuTime); }, a = await c(), t = W.performance.now(); await sleep(2500); return (await c() - a) / 1e6 / (W.performance.now() - t)"
def burn(v): b.do(f"pref('bloat.limits.cpu', {v})"); time.sleep(.6); return b.do(BURN) / os.cpu_count() * 100
x, y, z = burn(0), burn(10), burn(0); step('the limit of 10 % for the processor holds and goes away', lambda: (x > 14 and y < 12 and z > 14, [round(q, 1) for q in (x, y, z)]))
print('  ', b.do(L + "await Limits.measure(); return Limits.parts.map(p => p.kind + ' ' + Math.round(p.memory / 1048576) + ' MB').join(', ')"))
b.quiet(); close(b.h); step('it ends with its window', lambda: ended(b.process, 15)); done()
