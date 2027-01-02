"""Saves a page as a table, a text, a book, a PDF; covers private things in screenshots; finds tricks of shops."""
from stage import *
import xml.dom.minidom, zipfile

site = Site({'/odd': '<!doctype html><title>&lt;img src=x onerror=alert(1)&gt; CON</title><article><h1>&lt;b&gt;Odd&lt;/b&gt;</h1><p>Text with &lt;script&gt;alert(1)&lt;/script&gt; and [link](javascript:1) and <a href="javascript:alert(1)">a bad link</a>.</p></article>'}); b = Browser(prefs={'network.dns.localDomains': 'first.test', 'bloat.limits.on': False, 'bloat.privacy.home': False})
A = site('first')[:-1]; DL = os.path.join(HOME, 'saved'); os.makedirs(DL); b.do("pref('browser.download.folderList', 2); pref('browser.download.dir', arguments[0])", DL)
made = lambda f: b.do(f"return await use('grab').Grab.{f}(W)")
b.load(A + '/art'); p = made('tables'); z = zipfile.ZipFile(p); s = z.read('xl/worksheets/sheet1.xml').decode()
step('tables as Excel, a formula stays text', lambda: ('<v>1234.5</v>' in s and '>=1+1<' in s and '<f>' not in s and '>007<' in s and 'Rye &amp; salt' in s and z.testzip() is None, s[:600]))
t = open(made('text'), encoding='utf-8').read(); step('as Markdown', lambda: (t.startswith('# How bread rises') and '## Time' in t and '- A **night** cold' in t and '[the second part](http' in t, t[-420:]))
z2 = zipfile.ZipFile(made('book')); [xml.dom.minidom.parseString(z2.read(n)) for n in z2.namelist() if n.endswith(('ml', 'opf'))]
step('as a book', lambda: (z2.namelist()[0] == 'mimetype' and z2.read('mimetype') == b'application/epub+zip' and z2.infolist()[0].compress_type == 0 and b'&lt;now&gt;' in z2.read('page.xhtml') and b'<script' not in z2.read('page.xhtml'), z2.namelist()))
d = open(made('pdf'), 'rb').read(); step('as PDF', lambda: (d[:5] == b'%PDF-' and len(d) > 5000, len(d)))
b.load(A + '/odd'); q = made('text'); t2 = open(q, encoding='utf-8').read()
step('a page cannot bring code into a text', lambda: (not __import__('re').search(r'(?<!\\)<(?!http)', t2) and 'javascript:alert' not in t2, t2)); step('nor a strange name of a file', lambda: (os.path.dirname(q) == DL and not set(os.path.basename(q)) & set('<>:"/|?*'), q))
b.load(A + '/art'); r = b.do("const a = page(); return [await a.sendQuery('cover', true), await a.sendQuery('size')]"); shot(b.h, 'covered'); b.do("page().sendAsyncMessage('cover', false)"); step('address, phone and card are covered', lambda: (r[0] == 3, r))
b.load(A + '/shop'); r2 = b.do("return await page().sendQuery('tricks')"); step('tricks of a shop', lambda: (len(r2) >= 6 and any('clock' in x['why'] for x in r2) and any('ticked' in x['why'] for x in r2), [x['why'][:40] for x in r2])); shot(b.h, 'tricks')
step('how long it is free', lambda: b.do("return await page().sendQuery('grab', 'trial')") == 14)
b.load(A + '/art'); step('nothing on an honest page', lambda: b.do("return (await page().sendQuery('tricks')).map(x => x.what)") == [])
b.do("await use('tools').Tools.qr(W); await sleep(600)"); step('a code for the phone', lambda: b.do("const i = W.document.querySelector('#bloat-panel img'); return i?.naturalWidth > 50") is True)
b.quiet(); b.quit(); done()
