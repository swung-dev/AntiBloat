// The one place every request passes. Each protection looks at it here, so they cannot get in each other's way.
import { wrong } from "resource://bloat/problems.sys.mjs";
const T = Ci.nsIContentPolicy;
export const site = u => { try { return Services.eTLD.getSchemelessSite(u) || u.host; } catch { try { return u.host; } catch { return ""; } } };
export const siteOf = s => { try { return site(Services.io.newURI(s)); } catch { return ""; } };
/** "example" of example.co.uk: google.com and google.de are the same company */
const label = s => s.split(".")[0];
export const related = (a, b) => a === b || label(a).length > 3 && label(a) === label(b);
/** This PC and what stands beside it. An IPv4 address can be wrapped into an IPv6 one in several ways: "::ffff:7f00:1" is 127.0.0.1. Other ways to write a number are gone here, the engine has already read it. */
export const isPrivate = h => { const s = h.replace(/\.$/, "").replace(/^\[|\]$/g, ""), m = /^(?:::(?:ffff:(?:0:)?)?|64:ff9b::)([0-9a-f]{1,4}):([0-9a-f]{1,4})$/i.exec(s); return inside(m ? [m[1], m[2]].map(x => parseInt(x, 16)).map(n => (n >> 8) + "." + (n & 255)).join(".") : s); };
const inside = h => /^(localhost|.*\.local|.*\.localhost|.*\.lan|.*\.home\.arpa|.*\.internal|fritz\.box|[^.:]+)$/i.test(h) || /^(0|10|127)\.|^192\.168\.|^169\.254\.|^172\.(1[6-9]|2\d|3[01])\.|^100\.(6[4-9]|[7-9]\d|1[01]\d|12[0-7])\./.test(h) || /^(::1?$|f[cd][0-9a-f]{2}:|fe[89a-f][0-9a-f]:)/i.test(h);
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
  /** From a private window */
  get hidden() { return this.info.originAttributes.privateBrowsingId > 0; }
  get space() { return this.info.originAttributes.userContextId; }
  /** What is sent along, at most 64 KB of it */
  get body() {
    try {
      const s = this.ch.QueryInterface(Ci.nsIUploadChannel).uploadStream;
      if (!s) return "";
      const seek = s.QueryInterface(Ci.nsISeekableStream), at = seek.tell(), r = Cc["@mozilla.org/binaryinputstream;1"].createInstance(Ci.nsIBinaryInputStream);
      // Whatever happens, it is sent from where it was
      try { seek.seek(0, 0); r.setInputStream(s); const n = Math.min(s.available(), 65536); return n ? r.readBytes(n) : ""; } finally { seek.seek(0, at); }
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
