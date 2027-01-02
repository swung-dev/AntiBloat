/** Problems end up in one small file instead of nowhere. Without addresses of pages. */
let many = 0;
const FILE = "bloat-problem.txt", clean = s => String(s).replace(/\b(https?|wss?|ftp|file):\/\/[^\s"')]*/gi, "$1:…").replace(/(chrome:\/\/bloat\/content\/\w+\.html)#[^\s:]*/g, "$1").slice(0, 3000);
export const wrong = (where, e) => { if (++many > 200) return; const f = PathUtils.join(PathUtils.profileDir, FILE); (async () => { if (many === 1 && ((await IOUtils.stat(f).catch(() => null))?.size ?? 0) > 1 << 18) await IOUtils.move(f, f + ".old"); await IOUtils.writeUTF8(f, `${new Date().toISOString()} ${clean(where)}: ${clean(e)}\n${clean(e?.stack ?? "")}\n`, { mode: "appendOrCreate" }); })().catch(() => {}); };
