"""What the browser asks the internet for by itself. Everything goes through a door on this PC that writes down the address and stays shut, so nothing gets out.

A fresh profile runs for a while, then every daily job of the engine is started by hand. By default nothing may be asked for."""
from stage import *
import re, socketserver
SECONDS = float(os.environ.get('REST', 60))

class Door(socketserver.ThreadingTCPServer):
    allow_reuse_address = daemon_threads = True
    def __init__(s): s.asked = []; super().__init__(('127.0.0.1', 0), Knock); threading.Thread(target=s.serve_forever, daemon=True).start()
    def handle_error(*_): pass
class Knock(socketserver.StreamRequestHandler):
    def handle(s):
        l = s.rfile.readline(4096).decode('latin1').split(' ')
        if len(l) > 1: s.server.asked.append(l[1])
        s.wfile.write(b'HTTP/1.1 502 Shut\r\nContent-Length: 0\r\nConnection: close\r\n\r\n')
JOBS = """const { setTimeout } = ChromeUtils.importESModule("resource://gre/modules/Timer.sys.mjs"), ran = [];
for (const { data: entry, value } of Services.catMan.enumerateCategory("update-timer")) { const [contract, method, id] = value.split(","); try { Cc[contract][method](Ci.nsITimerCallback).notify(null); ran.push(id); } catch (e) { ran.push(id + " " + e.name); } }
try { ChromeUtils.importESModule("resource://gre/modules/GMPInstallManager.sys.mjs").GMPInstallManager && new (ChromeUtils.importESModule("resource://gre/modules/GMPInstallManager.sys.mjs").GMPInstallManager)().simpleCheckAndInstall().catch(() => {}); ran.push("gmp"); } catch (e) { ran.push("gmp " + e); }
try { const l = Cc["@mozilla.org/url-classifier/listmanager;1"].getService(Ci.nsIUrlListManager); l.checkForUpdates(Services.urlFormatter.formatURLPref("browser.safebrowsing.provider.google4.updateURL")); ran.push("safe browsing"); } catch (e) { ran.push("safe browsing " + e); }
for (const t of ["idle-daily", "idle"]) Services.obs.notifyObservers(null, t);
await new Promise(r => setTimeout(r, 9000)); return ran;"""
SOCKETS = """const D = Cc["@mozilla.org/network/dashboard;1"].getService(Ci.nsIDashboard); const names = await new Promise(r => D.requestDNSInfo(r)), sockets = await new Promise(r => D.requestSockets(r));
return { names: names.entries.map(e => e.hostname), sockets: sockets.sockets.map(s => s.host + ":" + s.port) };"""
HERE_ONLY = re.compile(r'^(localhost|127\.|\[?::1|.*\.test$|$)')
def look(name, prefs=None, before=None):
    door = Door(); n = door.server_address[1]
    b = Browser(name, prefs={'network.proxy.type': 1, 'network.proxy.http': '127.0.0.1', 'network.proxy.http_port': n, 'network.proxy.ssl': '127.0.0.1', 'network.proxy.ssl_port': n, 'network.proxy.no_proxies_on': '', 'network.proxy.allow_hijacking_localhost': True, 'network.trr.mode': None, **(prefs or {})})
    if before: b.do(before)
    time.sleep(SECONDS); start = len(door.asked)
    ran = b.do(JOBS, seconds=60); time.sleep(6)
    own = b.do('return use("guard").Guard.own.map(r => r.host + r.path);')
    s = b.do(SOCKETS); direct = [x for x in s['names'] + s['sockets'] if not HERE_ONLY.match(x)]
    def hosts(l): c = {}; [c.__setitem__(h, c.get(h, 0) + 1) for h in (re.sub(r'^https?://|:\d+$|/.*$', '', x) for x in l)]; return c
    r = {'by itself': hosts(door.asked[:start]), 'daily jobs': hosts(door.asked[start:]), 'past the door': direct}
    print('  ', name, json.dumps(r)); print('   jobs', ran); print('   own', sorted(set(own))[:40])
    b.quit()
    return r
if __name__ == '__main__':
    r = look('browser'); ok('the browser asks for nothing by itself', not any(r.values()), r)
    YES = {'lists': r'(settings\.services|\.cdn)\.mozilla\.(com|net)$', 'harmful': r'safebrowsing\.google(apis)?\.com$', 'blocker': r'^addons\.mozilla\.org$', 'addons': r'addons\.mozilla\.org$'}
    r = look('yes', prefs={'bloat.asks.done': True, **{'bloat.asks.' + n: True for n in YES}}); hosts = {h for k in ('by itself', 'daily jobs') for h in r[k]}
    ok('with the first four on: each of them asks, and nobody else', all(any(re.search(e, h) for h in hosts) for e in list(YES.values())[:3]) and all(any(re.search(e, h) for e in YES.values()) for h in hosts) and not r['past the door'], r)
    done()
