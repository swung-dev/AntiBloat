// The one place every request passes. Each protection looks at it here, so they cannot get in each other's way.
import { wrong } from "resource://bloat/problems.sys.mjs";
const T = Ci.nsIContentPolicy;
export const site = u => { try { return Services.eTLD.getSchemelessSite(u) || u.host; } catch { try { return u.host; } catch { return ""; } } };
export const siteOf = s => { try { return site(Services.io.newURI(s)); } catch { return ""; } };
/** "example" of example.co.uk: google.com and google.de are the same company */
const label = s => s.split(".")[0];
export const related = (a, b) => a === b || label(a).length > 3 && label(a) === label(b);
export const isPrivate = h => /^(localhost|.*\.local|.*\.localhost|.*\.lan|.*\.home\.arpa|fritz\.box|[^.:]+)$/i.test(h) || /^(127|10)\.|^192\.168\.|^169\.254\.|^172\.(1[6-9]|2\d|3[01])\.|^0\.0\.0\.0$/.test(h) || /^\[?(::1|f[cd][0-9a-f]{2}:|fe[89ab][0-9a-f]:)/i.test(h);
class Request {
  constructor(ch) { this.ch = ch; this.info = ch.loadInfo; }
  get uri() { return this.ch.URI; }
  get host() { try { return this.uri.host; } catch { return ""; } }
  get site() { return this.s ??= site(this.uri); }
  get kind() { return this.info.externalContentPolicyType; }
  /** A page itself, not a part of it */
  get page() { return this.kind === T.TYPE_DOCUMENT; }
  get top() { return (this.info.frameBrowsingContext ?? this.info.browsingContext ?? this.info.workerAssociatedBrowsingContext)?.top ?? null; }
  get browser() { return this.top?.embedderElement ?? null; }
  get tab() { const b = this.browser; return b ? (b.documentGlobal ?? b.ownerGlobal ?? b.ownerDocument?.defaultView)?.gBrowser?.getTabForBrowser?.(b) ?? null : null; }
  /** The site in the address bar */
  get first() { return this.f ??= this.page ? this.site : site(this.top?.currentWindowGlobal?.documentURI ?? this.uri); }
  get foreign() { return !related(this.first, this.site); }
  /** The browser itself asks, or an extension */
  get own() { return !this.top && !!this.info.loadingPrincipal?.isSystemPrincipal; }
  get space() { return this.info.originAttributes.userContextId; }
  /** What is sent along, at most 64 KB of it */
  get body() {
    try {
      const s = this.ch.QueryInterface(Ci.nsIUploadChannel).uploadStream;
      if (!s) return "";
      const seek = s.QueryInterface(Ci.nsISeekableStream), at = seek.tell(), r = Cc["@mozilla.org/binaryinputstream;1"].createInstance(Ci.nsIBinaryInputStream);
      seek.seek(0, 0);
      r.setInputStream(s);
      const n = Math.min(s.available(), 65536), t = n ? r.readBytes(n) : "";
      seek.seek(0, at);
      return t;
    } catch { return ""; }
  }
}
export const Net = {
  /** Sites where the user has switched our rules off. Rules with `always` go on: they are not about the site. */ trusts: () => false,
  free(r) { try { return !!r.first && this.trusts(r.first); } catch { return false; } },
  /** Each gets a request and may answer { stop: why } or { to: address } */ rules: [], /** Each hears what became of it */ ears: [],
  begin() { Services.obs.addObserver(this, "http-on-modify-request"); },
  observe(ch) {
    if (!(ch instanceof Ci.nsIHttpChannel)) return;
    const r = new Request(ch);
    let what = null;
    const free = this.free(r);
    for (const f of this.rules) { if (free && !f.always) continue; try { what = f(r); } catch (e) { wrong("request", e); } if (what) break; }
    if (what?.stop) ch.cancel(Cr.NS_ERROR_ABORT);
    else if (what?.to) try { ch.redirectTo(Services.io.newURI(what.to)); } catch (e) { wrong("redirect", e); }
    for (const f of this.ears) try { f(r, what); } catch (e) { wrong("record", e); }
  },
};
