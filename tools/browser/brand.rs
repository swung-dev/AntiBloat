//! The programs of hBrowser and hCord. They are made on the PC of the user from the starter of Mozilla and from the program of Discord: our name, our details and our icon. For Mozilla the licence (MPL 2.0) and the rules for its names ask for that.
//! The signature of the maker only fits to the unchanged file, so it comes off. It was checked before, see `load` of both. The files beside them keep theirs.
use std::{io::{Error, Result}, path::Path};
use windows::{Win32::{Foundation::HMODULE, System::LibraryLoader::*}, core::{BOOL, HSTRING, PCWSTR}};

pub const NAME: &str = "hBrowser.exe";
/// From which file which one is made, and what Windows shows about it
pub struct Brand { pub from: &'static str, pub to: &'static str, pub name: &'static str, pub rights: &'static str }
pub const WEB: Brand = Brand { from: "firefox.exe", to: NAME, name: "hBrowser", rights: "Built on Gecko by Mozilla and its contributors, MPL 2.0. Not made or endorsed by Mozilla." };
const ICON: u16 = 3;
const GROUP: u16 = 14;
const VERSION: u16 = 16;
const ENGLISH: u16 = 1033;
fn id(n: u16) -> PCWSTR { PCWSTR(n as usize as _) }
fn u32_at(b: &[u8], at: usize) -> Option<usize> { b.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize) }

/// Without its signature, which always stands at the end
fn unsigned(mut b: Vec<u8>) -> Option<Vec<u8>> {
    let pe = u32_at(&b, 0x3c)?;
    if b.get(pe..pe + 4)? != b"PE\0\0" || b.get(pe + 24..pe + 26)? != [0x0b, 0x02] { return None; }
    let dir = pe + 24 + 112 + 8 * 4;
    let (at, size) = (u32_at(&b, dir)?, u32_at(&b, dir + 4)?);
    if at > 0 { if at + size != b.len() { return None; } b[dir..dir + 8].fill(0); b.truncate(at); }
    Some(b)
}
/// The details Windows shows. Each block: length, length of the value, kind, name, value, blocks inside.
fn details(b: &Brand, v: &str) -> Vec<u8> {
    fn block(name: &str, text: bool, value: &[u8], inside: &[Vec<u8>]) -> Vec<u8> {
        let full = |b: &mut Vec<u8>| while !b.len().is_multiple_of(4) { b.push(0); };
        let mut b = vec![0, 0];
        b.extend((if text { value.len() / 2 } else { value.len() } as u16).to_le_bytes());
        b.extend((text as u16).to_le_bytes());
        b.extend(name.encode_utf16().chain([0]).flat_map(u16::to_le_bytes));
        full(&mut b);
        b.extend(value);
        for i in inside { full(&mut b); b.extend(i); }
        let n = b.len() as u16;
        b[..2].copy_from_slice(&n.to_le_bytes());
        b
    }
    let n: Vec<u32> = v.trim_end_matches("esr").split('.').map(|p| p.parse().unwrap_or(0)).chain([0; 4]).take(4).collect();
    let (high, low) = (n[0] << 16 | n[1], n[2] << 16 | n[3]);
    let fixed: Vec<u8> = [0xFEEF_04BD, 0x1_0000, high, low, high, low, 0x3F, 0, 0x4_0004, 1, 0, 0, 0].iter().flat_map(|n: &u32| n.to_le_bytes()).collect();
    let words = [("CompanyName", "swung-dev"), ("FileDescription", b.name), ("FileVersion", v), ("InternalName", b.name), ("LegalCopyright", b.rights), ("OriginalFilename", b.to), ("ProductName", b.name), ("ProductVersion", v)];
    let table = block("040904b0", true, &[], &words.map(|(k, t)| block(k, true, &t.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect::<Vec<u8>>(), &[])));
    block("VS_VERSION_INFO", false, &fixed, &[block("StringFileInfo", true, &[], &[table]), block("VarFileInfo", true, &[], &[block("Translation", false, &[9, 4, 0xB0, 4], &[])])])
}
/// Pictures of an .ico file, and the list that belongs to them. Numbers from 101 on.
fn pictures(ico: &[u8]) -> (Vec<(u16, &[u8])>, Vec<u8>) {
    let many = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    let (mut l, mut group) = (vec![], ico[..6].to_vec());
    for n in 0..many {
        let e = &ico[6 + 16 * n..22 + 16 * n];
        let (size, at) = (u32_at(e, 8).unwrap_or(0), u32_at(e, 12).unwrap_or(0));
        let number = 101 + n as u16;
        group.extend(&e[..12]);
        group.extend(number.to_le_bytes());
        l.push((number, &ico[at..at + size]));
    }
    (l, group)
}
/// Numbers of the resources of one kind
fn numbers(m: HMODULE, kind: u16) -> Vec<u16> {
    unsafe extern "system" fn each(_: HMODULE, _: PCWSTR, n: PCWSTR, l: isize) -> BOOL { if (n.0 as usize) < 0x1_0000 { unsafe { (*(l as *mut Vec<u16>)).push(n.0 as usize as u16); } } true.into() }
    let mut l: Vec<u16> = vec![];
    unsafe { let _ = EnumResourceNamesW(Some(m), id(kind), Some(each), &mut l as *mut _ as isize); }
    l
}
/// Makes the program beside the one of the maker, if it is not there yet
pub fn make(b: &Brand, d: &Path, v: &str, ico: &[u8]) -> Result<()> {
    let (from, to, half) = (d.join(b.from), d.join(b.to), d.join(format!("{}.new", b.name)));
    if to.is_file() { return Ok(()); }
    std::fs::write(&half, unsigned(std::fs::read(&from)?).ok_or_else(|| Error::other("the starter of the engine looks different than expected"))?)?;
    let r = (|| unsafe {
        let m = LoadLibraryExW(&HSTRING::from(from.as_path()), None, LOAD_LIBRARY_AS_DATAFILE)?;
        let (icons, groups) = (numbers(m, ICON), numbers(m, GROUP));
        let _ = windows::Win32::Foundation::FreeLibrary(m);
        let u = BeginUpdateResourceW(&HSTRING::from(half.as_path()), false)?;
        let put = |kind: u16, n: u16, b: &[u8]| UpdateResourceW(u, id(kind), id(n), ENGLISH, (!b.is_empty()).then_some(b.as_ptr() as _), b.len() as u32);
        let (l, group) = pictures(ico);
        for n in icons { put(ICON, n, &[]).ok(); }
        for (n, b) in l { put(ICON, n, b)?; }
        for n in groups { put(GROUP, n, &group)?; }
        put(VERSION, 1, &details(b, v))?;
        EndUpdateResourceW(u, false)
    })();
    if let Err(e) = r { let _ = std::fs::remove_file(&half); return Err(Error::other(e.to_string())); }
    std::fs::rename(half, to)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn details_are_built_like_windows_wants_them() {
        let b = details(&WEB, "153.9.0esr");
        assert_eq!(u16::from_le_bytes([b[0], b[1]]) as usize, b.len());
        let t: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        let s = String::from_utf16_lossy(&t);
        assert!(s.contains("FileDescription\0") && s.contains("hBrowser\0") && s.contains("MPL 2.0") && !s.contains("Firefox"));
    }
    #[test]
    fn a_signature_comes_off_and_nothing_else() {
        let mut b = std::fs::read(std::env::current_exe().unwrap()).unwrap();
        let clean = unsigned(b.clone()).unwrap();
        let pe = u32_at(&b, 0x3c).unwrap() + 24 + 112 + 32;
        let at = clean.len() as u32;
        b.truncate(clean.len());
        b.extend([7; 64]);
        b[pe..pe + 4].copy_from_slice(&at.to_le_bytes());
        b[pe + 4..pe + 8].copy_from_slice(&64u32.to_le_bytes());
        assert!(unsigned(b.clone()).unwrap() == clean);
        // Something behind the signature: not a file we know
        b.push(0);
        assert!(unsigned(b).is_none() && unsigned(vec![0; 100]).is_none());
    }
    #[test]
    fn every_picture_of_the_icon_comes_along() {
        let ico = include_bytes!("inside/web.ico");
        let (l, group) = pictures(ico);
        assert!(l.len() == ico[4] as usize && group.len() == 6 + 14 * l.len() && l.iter().all(|p| p.1.len() > 40));
    }
}
