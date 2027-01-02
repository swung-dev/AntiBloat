use std::{env, path::PathBuf};

fn main() {
    // Libraries named in the program come from Windows' own folder. Without this Windows looks beside the program first, and everybody can write into Downloads.
    println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
    // Loaded when they are used first, see shared/sys/parts.rs. Not every Windows has the first three, and no tool needs all of the others: without them each one starts sooner and takes less memory. Not those that the standard library names as well (ws2_32, dbghelp, userenv): with two lists of the same functions calls end up in the wrong place.
    for l in ["mfplat", "mfreadwrite", "iphlpapi", "uiautomationcore", "d3d11", "dxgi", "dxva2", "mmdevapi", "pdh", "powrprof", "sfc", "wevtapi", "winhttp", "winmm", "wintrust", "wtsapi32", "crypt32", "version"] { println!("cargo:rustc-link-arg-bins=/DELAYLOAD:{l}.dll"); }
    println!("cargo:rustc-link-arg-bins=delayimp.lib");
    // The same source gives the same file, without the time of the build in it
    println!("cargo:rustc-link-arg-bins=/Brepro");
    for (from, to) in [("tools/browser/inside", "inside.rs"), ("tools/discord/inside", "discord.rs")] { println!("cargo:rerun-if-changed={from}"); inside(from, &PathBuf::from(env::var("OUT_DIR").unwrap()).join(to)); }
    println!("cargo:rerun-if-changed=assets");
    embed_resource::compile_for("assets/hyper.rc", ["HyperDesktop"], embed_resource::NONE).manifest_required().unwrap();
    shaders(&PathBuf::from(env::var("OUT_DIR").unwrap()));
}

/// The part of ours in the engine of hBrowser, and the one in the program of Discord: every file with its name
fn inside(from: &str, to: &std::path::Path) {
    fn all(d: &std::path::Path, l: &mut Vec<PathBuf>) { for e in std::fs::read_dir(d).unwrap().flatten() { if e.path().is_dir() { all(&e.path(), l) } else { l.push(e.path()) } } }
    let (root, mut l) = (PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join(from), vec![]);
    all(&root, &mut l);
    l.sort();
    let s: String = l.iter().map(|p| format!("({:?}, include_bytes!({:?})), ", p.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/"), p.to_string_lossy())).collect();
    std::fs::write(to, format!("pub const INSIDE: &[(&str, &[u8])] = &[{s}];")).unwrap();
}
#[link(name = "d3dcompiler_47", kind = "raw-dylib")]
unsafe extern "system" { fn D3DCompile(text: *const u8, long: usize, name: *const u8, defines: *const u8, include: *const u8, entry: *const u8, target: *const u8, flags: u32, more: u32, code: *mut *mut Blob, errors: *mut *mut Blob) -> i32; }
#[repr(C)]
struct Blob { calls: *const Calls }
#[repr(C)]
struct Calls { query: usize, add: usize, release: unsafe extern "system" fn(*mut Blob) -> u32, data: unsafe extern "system" fn(*mut Blob) -> *const u8, size: unsafe extern "system" fn(*mut Blob) -> usize }
unsafe fn bytes(b: *mut Blob) -> Vec<u8> {
    if b.is_null() { return vec![]; }
    unsafe { let c = &*(*b).calls; let v = std::slice::from_raw_parts((c.data)(b), (c.size)(b)).to_vec(); (c.release)(b); v }
}
/// Compiles assets/wall.hlsl, so that the program needs no compiler
fn shaders(to: &std::path::Path) {
    let text = std::fs::read("assets/wall.hlsl").unwrap();
    let mut entries = vec![("vs".to_string(), "vs_5_0")];
    let s = String::from_utf8(text.clone()).unwrap();
    entries.extend(s.lines().filter(|l| l.starts_with("MOTIF(")).flat_map(|l| l.split_whitespace()).map(|m| (format!("ps_{}", m.trim_start_matches("MOTIF(").trim_end_matches(')')), "ps_5_0")));
    for m in s.lines().filter(|l| l.starts_with("BAKED(")).flat_map(|l| l.split_whitespace()) { let m = m.trim_start_matches("BAKED(").trim_end_matches(')'); entries.extend(["ps_", "ps_bake_", "ps_mix_"].map(|p| (format!("{p}{m}"), "ps_5_0"))); }
    entries.push(("ps_still".into(), "ps_5_0"));
    std::thread::scope(|scope| for (e, target) in &entries {
        let text = &text;
        scope.spawn(move || unsafe {
            let (mut code, mut errors) = (std::ptr::null_mut(), std::ptr::null_mut());
            let z = std::ptr::null();
            // Optimization level 3 or 1
            let level = if env::var("PROFILE").is_ok_and(|p| p == "release") { 1 << 15 } else { 0 };
            let r = D3DCompile(text.as_ptr(), text.len(), c"wall.hlsl".as_ptr() as _, z, z, format!("{e}\0").as_ptr(), format!("{target}\0").as_ptr(), level, 0, &mut code, &mut errors);
            let said = String::from_utf8_lossy(&bytes(errors)).to_string();
            assert!(r >= 0, "wall.hlsl, {e}: {said}");
            std::fs::write(to.join(format!("{e}.cso")), bytes(code)).unwrap();
        });
    });
}
