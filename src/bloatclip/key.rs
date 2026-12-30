//! Keys that work everywhere, as text and as Windows wants them.
use windows::Win32::{Foundation::HWND, UI::Input::KeyboardAndMouse::*};

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Key { /** Ctrl, Alt, Shift, Win */ pub with: u32, pub vk: u16 }
const WITH: [(HOT_KEY_MODIFIERS, &str); 4] = [(MOD_CONTROL, "Ctrl"), (MOD_ALT, "Alt"), (MOD_SHIFT, "Shift"), (MOD_WIN, "Win")];
/// Our name, and the one of OBS without its beginning
const NAMES: [(VIRTUAL_KEY, &str, &str); 14] = [
    (VK_INSERT, "Insert", "INSERT"), (VK_DELETE, "Delete", "DELETE"), (VK_HOME, "Home", "HOME"), (VK_END, "End", "END"), (VK_PRIOR, "Page Up", "PAGEUP"), (VK_NEXT, "Page Down", "PAGEDOWN"), (VK_PAUSE, "Pause", "PAUSE"), (VK_SCROLL, "Scroll Lock", "SCROLLLOCK"),
    (VK_ADD, "Num +", "NUMPLUS"), (VK_SUBTRACT, "Num -", "NUMMINUS"), (VK_MULTIPLY, "Num *", "NUMASTERISK"), (VK_DIVIDE, "Num /", "NUMSLASH"), (VK_DECIMAL, "Num .", "NUMPERIOD"), (VK_SPACE, "Space", "SPACE"),
];
/// F keys, letters, digits and the number pad are counted through
fn counted(vk: u16, pad: &str) -> Option<String> { match vk { 0x70..=0x87 => Some(format!("F{}", vk - 0x6F)), 0x30..=0x39 | 0x41..=0x5A => char::from_u32(vk as u32).map(String::from), 0x60..=0x69 => Some(format!("{pad}{}", vk - 0x60)), _ => None } }
fn named(s: &str, pad: &str) -> Option<u16> { (0x30..=0x87).find(|v| counted(*v, pad).is_some_and(|n| n.eq_ignore_ascii_case(s))) }

impl Key {
    pub fn parse(s: &str) -> Option<Key> {
        let mut k = Key { with: 0, vk: 0 };
        for p in s.split(" + ").map(str::trim) {
            if let Some(w) = WITH.iter().find(|w| w.1.eq_ignore_ascii_case(p)) { k.with |= w.0.0; } else { k.vk = named(p, "Num ").or_else(|| NAMES.iter().find(|n| n.1.eq_ignore_ascii_case(p)).map(|n| n.0.0))?; }
        }
        k.may().then_some(k)
    }
    pub fn text(&self) -> String {
        let mut l: Vec<String> = WITH.iter().filter(|w| self.with & w.0.0 != 0).map(|w| w.1.to_string()).collect();
        l.extend(counted(self.vk, "Num ").or_else(|| NAMES.iter().find(|n| n.0.0 == self.vk).map(|n| n.1.into())));
        l.join(" + ")
    }
    /// What nobody writes with. A letter alone would be gone from every text.
    pub fn may(&self) -> bool {
        let there = counted(self.vk, "").is_some() || NAMES.iter().any(|n| n.0.0 == self.vk);
        let writes = matches!(self.vk, 0x30..=0x5A | 0x20) || matches!(VIRTUAL_KEY(self.vk), VK_DELETE | VK_HOME | VK_END | VK_PRIOR | VK_NEXT);
        there && (!writes || self.with & (MOD_CONTROL | MOD_ALT | MOD_WIN).0 != 0)
    }
    /// `{"key":"OBS_KEY_F8","control":true}`
    pub fn of_obs(v: &serde_json::Value) -> Option<Key> {
        let s = v.get("key")?.as_str()?.strip_prefix("OBS_KEY_")?;
        let with = [("control", MOD_CONTROL), ("alt", MOD_ALT), ("shift", MOD_SHIFT), ("command", MOD_WIN)].iter().filter(|m| v.get(m.0).and_then(|x| x.as_bool()) == Some(true)).fold(0, |a, m| a | m.1.0);
        let k = Key { with, vk: named(s, "NUM").or_else(|| NAMES.iter().find(|n| n.2 == s).map(|n| n.0.0))? };
        k.may().then_some(k)
    }
    /// What is held down now
    pub fn pressed(vk: VIRTUAL_KEY) -> Key { let on = |k: VIRTUAL_KEY, m: HOT_KEY_MODIFIERS| if crate::ui::win::held(k) { m.0 } else { 0 }; Key { with: on(VK_CONTROL, MOD_CONTROL) | on(VK_MENU, MOD_ALT) | on(VK_SHIFT, MOD_SHIFT) | on(VK_LWIN, MOD_WIN) | on(VK_RWIN, MOD_WIN), vk: vk.0 } }
    /// Under `id` and the numbers after it. In a game somebody often holds Shift or Ctrl to walk or crouch, so a key without those works with them as well.
    pub fn claim(&self, h: HWND, id: i32) -> bool {
        Key::release(h, id);
        if crate::DRY { return true; }
        let take = |n: i32, with: u32| unsafe { RegisterHotKey(Some(h), id + n, HOT_KEY_MODIFIERS(with) | MOD_NOREPEAT, self.vk as u32) }.is_ok();
        let good = take(0, self.with);
        if good && self.with == 0 { for (n, w) in [MOD_SHIFT, MOD_CONTROL, MOD_SHIFT | MOD_CONTROL].into_iter().enumerate() { take(n as i32 + 1, w.0); } }
        good
    }
    pub fn release(h: HWND, id: i32) { if crate::DRY { return; } for n in 0..4 { unsafe { let _ = UnregisterHotKey(Some(h), id + n); } } }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn written_and_read() {
        for s in ["F8", "Alt + F9", "Ctrl + Alt + Shift + Win + F24", "Ctrl + 5", "Alt + Z", "Num 7", "Num +", "Pause", "Ctrl + Page Down", "Insert"] { assert_eq!(Key::parse(s).map(|k| k.text()).as_deref(), Some(s)); }
        assert_eq!(Key::parse("alt + f9"), Some(Key { with: MOD_ALT.0, vk: VK_F9.0 }));
        for s in ["", "A", "Shift + A", "7", "Space", "Home", "Ctrl", "Ctrl + ", "F25", "nonsense", "Ctrl + nonsense"] { assert_eq!(Key::parse(s), None, "{s}"); }
        let obs = |s: &str| Key::of_obs(&serde_json::from_str(s).unwrap()).map(|k| k.text());
        assert_eq!(obs(r#"{"key":"OBS_KEY_F8"}"#).as_deref(), Some("F8"));
        assert_eq!(obs(r#"{"control":true,"key":"OBS_KEY_NUM3","shift":true}"#).as_deref(), Some("Ctrl + Shift + Num 3"));
        assert_eq!(obs(r#"{"alt":true,"key":"OBS_KEY_PAGEUP"}"#).as_deref(), Some("Alt + Page Up"));
        for s in [r#"{"key":"OBS_KEY_MOUSE4"}"#, r#"{"key":"OBS_KEY_K"}"#, r#"{"key":7}"#, "[]", "{}"] { assert_eq!(obs(s), None, "{s}"); }
    }
}
