/** Problems end up in one small file instead of nowhere. Without addresses of pages. */
let many = 0;
export const wrong = (where, e) => { if (++many > 200) return; const f = PathUtils.join(PathUtils.profileDir, "bloat-problem.txt"); IOUtils.writeUTF8(f, `${new Date().toISOString()} ${where}: ${e}\n${e?.stack ?? ""}\n`, { mode: "appendOrCreate" }).catch(() => {}); };
