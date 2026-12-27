//! The registry. Always the 64-bit view.
use windows::{Win32::{Foundation::*, System::Registry::*}, core::HSTRING};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Root { User, Machine, Users }
impl Root { fn key(self) -> HKEY { match self { Root::User => HKEY_CURRENT_USER, Root::Machine => HKEY_LOCAL_MACHINE, Root::Users => HKEY_USERS } } }

/// A value exactly as Windows stores it, so that it can be put back exactly.
#[derive(Clone, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub struct Raw { pub kind: u32, pub data: Vec<u8> }
impl Raw {
    pub fn dword(n: u32) -> Raw { Raw { kind: REG_DWORD.0, data: n.to_le_bytes().to_vec() } }
    pub fn text(s: &str) -> Raw { Raw { kind: REG_SZ.0, data: s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect() } }
    pub fn as_dword(&self) -> Option<u32> { (self.kind == REG_DWORD.0).then(|| self.data.get(..4).map(|b| u32::from_le_bytes(b.try_into().unwrap()))).flatten() }
    pub fn as_text(&self) -> Option<String> {
        if self.kind != REG_SZ.0 && self.kind != REG_EXPAND_SZ.0 { return None; }
        let u: Vec<u16> = self.data.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
        Some(String::from_utf16_lossy(&u).trim_end_matches('\0').to_string())
    }
    /// Same meaning, even when one text has the closing zero and the other has not.
    pub fn same(&self, o: &Raw) -> bool { self == o || (self.as_text().is_some() && self.as_text() == o.as_text()) }
}

pub struct Key(pub HKEY);
impl Drop for Key { fn drop(&mut self) { unsafe { let _ = RegCloseKey(self.0); } } }

fn check(e: WIN32_ERROR) -> windows::core::Result<()> { e.ok() }

pub fn open(root: Root, path: &str, rights: REG_SAM_FLAGS) -> Option<Key> {
    let mut k = HKEY::default();
    unsafe { RegOpenKeyExW(root.key(), &HSTRING::from(path), None, rights | KEY_WOW64_64KEY, &mut k).is_ok().then_some(Key(k)) }
}
pub fn exists(root: Root, path: &str) -> bool { open(root, path, KEY_READ).is_some() }

pub fn read(root: Root, path: &str, name: &str) -> Option<Raw> {
    let k = open(root, path, KEY_READ)?;
    let (mut kind, mut size, name) = (REG_VALUE_TYPE(0), 0u32, HSTRING::from(name));
    unsafe {
        RegQueryValueExW(k.0, &name, None, Some(&mut kind), None, Some(&mut size)).ok().ok()?;
        let mut data = vec![0u8; size as usize];
        RegQueryValueExW(k.0, &name, None, Some(&mut kind), Some(data.as_mut_ptr()), Some(&mut size)).ok().ok()?;
        data.truncate(size as usize);
        Some(Raw { kind: kind.0, data })
    }
}

/// Makes the key when it is not there. Returns the topmost key that had to be made, so undo can take it away again.
pub fn write(root: Root, path: &str, name: &str, v: &Raw) -> windows::core::Result<Option<String>> {
    let mut made = None;
    if !exists(root, path) {
        let parts: Vec<&str> = path.split('\\').collect();
        made = (1..=parts.len()).map(|n| parts[..n].join("\\")).find(|p| !exists(root, p));
    }
    let mut k = HKEY::default();
    unsafe {
        check(RegCreateKeyExW(root.key(), &HSTRING::from(path), None, None, REG_OPTION_NON_VOLATILE, KEY_WRITE | KEY_WOW64_64KEY, None, &mut k, None))?;
        let k = Key(k);
        check(RegSetValueExW(k.0, &HSTRING::from(name), None, REG_VALUE_TYPE(v.kind), Some(&v.data)))?;
    }
    Ok(made)
}

/// A value that is not there is no error.
pub fn remove(root: Root, path: &str, name: &str) -> windows::core::Result<()> {
    let Some(k) = open(root, path, KEY_SET_VALUE) else { return if exists(root, path) { Err(ERROR_ACCESS_DENIED.into()) } else { Ok(()) } };
    let e = unsafe { RegDeleteValueW(k.0, &HSTRING::from(name)) };
    if e == ERROR_FILE_NOT_FOUND { Ok(()) } else { check(e) }
}

/// Takes away `path` and the keys above it down to `top`, but only while they are empty.
pub fn remove_empty(root: Root, path: &str, top: &str) {
    let mut p = path.to_string();
    while p.len() >= top.len() && !top.is_empty() {
        if !(values(root, &p).is_empty() && keys(root, &p).is_empty()) { return; }
        unsafe { if RegDeleteKeyExW(root.key(), &HSTRING::from(&p), KEY_WOW64_64KEY.0, None).is_err() { return; } }
        match p.rfind('\\') { Some(i) => p.truncate(i), None => return }
    }
}

/// A key with everything in it. Never one of the first two floors: those belong to everybody.
pub fn remove_tree(root: Root, path: &str) -> windows::core::Result<()> { if path.split('\\').filter(|p| !p.is_empty()).count() < 2 { return Err(ERROR_ACCESS_DENIED.into()); } check(unsafe { RegDeleteTreeW(root.key(), &HSTRING::from(path)) }) }
pub fn keys(root: Root, path: &str) -> Vec<String> {
    let Some(k) = open(root, path, KEY_READ) else { return vec![] };
    (0..).map_while(|i| unsafe {
        let (mut b, mut n) = ([0u16; 256], 256u32);
        RegEnumKeyExW(k.0, i, Some(windows::core::PWSTR(b.as_mut_ptr())), &mut n, None, None, None, None).is_ok().then(|| String::from_utf16_lossy(&b[..n as usize]))
    }).collect()
}
pub fn values(root: Root, path: &str) -> Vec<String> {
    let Some(k) = open(root, path, KEY_READ) else { return vec![] };
    (0..).map_while(|i| unsafe {
        let mut b = vec![0u16; 16384]; let mut n = b.len() as u32;
        RegEnumValueW(k.0, i, Some(windows::core::PWSTR(b.as_mut_ptr())), &mut n, None, None, None, None).is_ok().then(|| String::from_utf16_lossy(&b[..n as usize]))
    }).collect()
}
pub fn dword(root: Root, path: &str, name: &str) -> Option<u32> { read(root, path, name)?.as_dword() }
pub fn string(root: Root, path: &str, name: &str) -> Option<String> { read(root, path, name)?.as_text() }
pub fn user_dword(path: &str, name: &str) -> Option<u32> { dword(Root::User, path, name) }

#[cfg(test)]
mod tests {
    use super::*;
    const P: &str = r"Software\AntiBloat.Test\reg\deep";
    #[test]
    fn round_trip_leaves_nothing_behind() {
        let _ = remove(Root::User, P, "n");
        remove_empty(Root::User, P, r"Software\AntiBloat.Test\reg");
        let made = write(Root::User, P, "n", &Raw::dword(7)).unwrap();
        assert_eq!(dword(Root::User, P, "n"), Some(7));
        assert!(made.as_deref().unwrap().starts_with(r"Software\AntiBloat.Test"));
        write(Root::User, P, "s", &Raw::text("häß")).unwrap();
        assert_eq!(string(Root::User, P, "s").as_deref(), Some("häß"));
        remove(Root::User, P, "n").unwrap();
        remove_empty(Root::User, P, made.as_deref().unwrap());
        assert!(exists(Root::User, P), "still holds a value");
        remove(Root::User, P, "s").unwrap();
        remove(Root::User, P, "never there").unwrap();
        remove_empty(Root::User, P, r"Software\AntiBloat.Test\reg");
        assert!(!exists(Root::User, r"Software\AntiBloat.Test\reg"));
        assert!(exists(Root::User, "Software"));
    }
}
