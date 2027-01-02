"""Start, memory and processor with ten tabs that nobody uses, measured for SECONDS (60). Numbers, no judgement: other programs share the PC."""
from stage import *
SECONDS_AT_REST = float(os.environ.get('REST', 60)); LIMITS = os.environ.get('LIMITS') == '1'
site = Site(); names = [f'tab{n}' for n in range(10)]
OFF = {'network.dns.localDomains': ','.join(n + '.test' for n in names), 'network.proxy.type': 1, 'network.proxy.http': '127.0.0.1', 'network.proxy.http_port': site.port, 'network.proxy.ssl': '127.0.0.1', 'network.proxy.ssl_port': 9, 'network.proxy.allow_hijacking_localhost': True, 'bloat.asks.done': True, 'bloat.limits.on': LIMITS}
b = Browser(prefs=OFF); first = b.seconds
ALL = "const i = await ChromeUtils.requestProcInfo(); return [i, ...i.children].map(p => [p.type ?? 'browser', p.pid, p.cpuTime / 1e6])"
MEMORY = "const { Limits } = use('limits'); await Limits.measure(); return Limits.parts.map(p => [p.kind, p.memory / 1048576])"
time.sleep(8); empty = b.do(MEMORY)
for n in names: b.load(site(n, '/art'))
b.do("W.gBrowser.selectedTab = W.gBrowser.tabs[0]"); time.sleep(20)
a, t = b.do(ALL), time.time(); time.sleep(SECONDS_AT_REST); z, d = b.do(ALL), time.time() - t
was = {p: c for _, p, c in a}; use = sorted(((c - was.get(p, 0)) / d / 10, n) for n, p, c in z)[::-1]
full = b.do(MEMORY); b.quit(); t = time.perf_counter(); b.start(); again = b.seconds; b.quit()
print(f"window after {first:.2f} s the first time, {again:.2f} s with its profile and 10 tabs to bring back")
print(f"memory {sum(m for _, m in empty):.0f} MB empty, {sum(m for _, m in full):.0f} MB with 10 tabs in {len(full)} processes: " + ', '.join(f'{n} {m:.0f}' for n, m in sorted(full, key=lambda x: -x[1])[:6]))
print(f"processor at rest {sum(c for c, _ in use):.2f} % of one core, {sum(c for c, _ in use) / os.cpu_count():.3f} % of the PC: " + ', '.join(f'{n} {c:.2f}' for c, n in use[:4]))
done()
