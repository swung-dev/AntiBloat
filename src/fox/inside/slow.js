import { el, fill, card, button, use } from "chrome://bloat/content/kit.js";
const { Limits } = use("limits");
const page = document.getElementById("page"), NAMES = { browser: "The browser itself", gpu: "Graphics", extension: "Extensions, like uBlock Origin", rdd: "Films", utility: "Sound and helpers", socket: "Network", preallocated: "Ready for the next page", privilegedabout: "Own pages", web: "Pages", file: "Files" };
const read = async () => { const p = await ChromeUtils.requestProcInfo(); return new Map([p, ...p.children].map(x => [x.pid, { cpu: x.cpuTime, type: x.type ?? "browser", origin: x.origin ?? "" }])); };
let live = true;
const tabs = o => { const s = o.replace(/^\w+=/, "").replace(/\^.*/, ""); return [...Services.wm.getEnumerator("navigator:browser")].flatMap(w => [...w.gBrowser.tabs].map(t => [w, t])).filter(([, t]) => { try { return s && t.linkedBrowser.browsingContext?.getAllBrowsingContextsInSubtree().some(c => c.currentWindowGlobal?.documentPrincipal.siteOrigin.replace(/\^.*/, "") === s); } catch { return false; } }); };
const show = async () => {
  while (live) {
    const a = await read(), t = performance.now();
    await new Promise(r => setTimeout(r, 1600));
    await Limits.look();
    const b = await read(), ms = performance.now() - t, mem = new Map(Limits.parts.map(p => [p.pid, p.memory]));
    const l = [...b].map(([pid, x]) => ({ pid, ...x, busy: a.has(pid) ? Math.max(0, (x.cpu - a.get(pid).cpu) / 1e6 / ms * 100) : 0, memory: mem.get(pid) ?? 0 })).sort((x, y) => y.busy - x.busy || y.memory - x.memory), sum = l.reduce((s, x) => s + x.busy, 0), first = l.find(x => x.type !== "browser" && x.busy > 25);
    fill(page, el("h1", { textContent: "What's slowing me down?" }), el("p", { textContent: first ? `Most of it is ${name(first)}.` : sum > 40 ? "The browser itself is busy. That passes when pages have loaded." : "Nothing in the browser. If the PC is slow, look into the Task Manager." }),
      el("div", { className: "sum" }, el("div", {}, el("b", { textContent: sum.toFixed(0) + " %" }), el("span", { textContent: "of one processor core" })), el("div", {}, el("b", { textContent: `${Math.round(Limits.used / 1048576)} MB` }), el("span", { textContent: "memory" }))),
      ...l.slice(0, 14).map(x => { const own = tabs(x.origin); return card(name(x), `${x.busy.toFixed(1)} % · ${Math.round(x.memory / 1048576)} MB${own.length ? " · " + own.map(([, t]) => t.label).slice(0, 2).join(", ") : ""}`, own.length && own.every(([, t]) => !t.selected) ? button("Unload", async () => { for (const [, t] of own) if (Limits.loaded(t)) await Limits.unload(t); }) : null, own.length ? button("Close", () => { for (const [w, t] of own) w.gBrowser.removeTab(t); }) : null); }));
  }
};
const name = x => x.origin && /^web/.test(x.type) ? x.origin.replace(/^\w+=/, "").replace(/^\w+:\/\//, "").replace(/\^.*/, "") : NAMES[x.type] ?? x.type;
addEventListener("pagehide", () => { live = false; });
show();
