//! Keys and the mouse, as programs in a terminal want to be told of them.
use super::vt::{Mouse, Term};
use windows::Win32::{System::Console::{ENHANCED_KEY, LEFT_ALT_PRESSED, LEFT_CTRL_PRESSED, SHIFT_PRESSED}, UI::Input::KeyboardAndMouse::*};

#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub struct With { pub shift: bool, pub alt: bool, pub ctrl: bool }
impl With { fn number(&self) -> usize { 1 + self.shift as usize + 2 * self.alt as usize + 4 * self.ctrl as usize } }

/// The byte that Ctrl makes of a key
fn control(k: VIRTUAL_KEY) -> Option<u8> { Some(match k.0 { 0x41..=0x5A => k.0 as u8 - 0x40, 0x32 => 0, 0x33..=0x37 => (k.0 - 0x33 + 0x1B) as u8, 0xDB => 0x1B, 0xDC => 0x1C, 0xDD => 0x1D, 0xBD | 0xBF => 0x1F, _ => return None }) }
/// The letter that stands in the record of a key for Windows
fn letter(k: VIRTUAL_KEY, w: With, t: &Term) -> Option<u8> {
    Some(match k {
        // Who reads bytes cannot see Shift. Line feed is a new line for assistants and still Enter for shells, and who reads keys gets Shift + Enter in any case.
        // Not for programs with a screen of their own and without the mouse: in nano it is another command.
        VK_RETURN => if w.ctrl || w.shift && t.pastes && (!t.full() || t.mouse != Mouse::Off) { b'\n' } else { b'\r' },
        VK_TAB => b'\t', VK_ESCAPE => 0x1B, VK_BACK => if w.ctrl { 0x7F } else { 8 }, VK_SPACE if w.ctrl => b' ', VK_CANCEL => 3,
        VK_UP | VK_DOWN | VK_RIGHT | VK_LEFT | VK_HOME | VK_END | VK_INSERT | VK_DELETE | VK_PRIOR | VK_NEXT => 0,
        _ if (VK_F1.0..=VK_F24.0).contains(&k.0) => 0,
        _ if w.ctrl && w.alt => { control(k)?; 0 }
        _ if w.ctrl => control(k)?,
        _ => return None,
    })
}
/// Down and up again, as Windows itself has asked for it: win32-input-mode
fn exact(k: VIRTUAL_KEY, w: With, letter: u8) -> Vec<u8> {
    let far = matches!(k, VK_UP | VK_DOWN | VK_RIGHT | VK_LEFT | VK_HOME | VK_END | VK_INSERT | VK_DELETE | VK_PRIOR | VK_NEXT);
    let held = [(w.shift, SHIFT_PRESSED), (w.alt, LEFT_ALT_PRESSED), (w.ctrl, LEFT_CTRL_PRESSED), (far, ENHANCED_KEY)].iter().filter(|h| h.0).fold(0, |all, h| all | h.1);
    let place = unsafe { MapVirtualKeyW(k.0 as u32, MAPVK_VK_TO_VSC) };
    [1, 0].iter().map(|down| format!("\x1b[{};{place};{letter};{down};{held};1_", k.0)).collect::<String>().into_bytes()
}
/// The keyboard protocol of kitty, for keys that are the same byte as others or a part of something longer
fn kitty(k: VIRTUAL_KEY, w: With) -> Option<Vec<u8>> {
    let c = match k {
        VK_ESCAPE => 27, VK_RETURN => 13, VK_TAB => 9, VK_BACK => 127, _ if (0x41..=0x5A).contains(&k.0) => k.0 as u32 + 32,
        // What the key writes alone. The upper half says that it waits for another letter.
        _ => char::from_u32(unsafe { MapVirtualKeyW(k.0 as u32, MAPVK_VK_TO_CHAR) } & 0xFFFF)?.to_lowercase().next()? as u32,
    };
    let wants = k == VK_ESCAPE || w.ctrl || w.alt || w.shift && matches!(k, VK_RETURN | VK_TAB | VK_BACK);
    (c > 0 && wants).then(|| if w.number() > 1 { format!("\x1b[{c};{}u", w.number()) } else { format!("\x1b[{c}u") }.into_bytes())
}
/// `None`: the letter comes by itself
pub fn key(k: VIRTUAL_KEY, w: With, t: &Term) -> Option<Vec<u8>> {
    if t.kitty() && let Some(s) = kitty(k, w) { return Some(s); }
    if t.exact { return letter(k, w, t).map(|l| exact(k, w, l)); }
    let n = w.number();
    let arrow = |c: char| if n > 1 { format!("\x1b[1;{n}{c}") } else if t.arrows { format!("\x1bO{c}") } else { format!("\x1b[{c}") };
    let tilde = |v: u32| if n > 1 { format!("\x1b[{v};{n}~") } else { format!("\x1b[{v}~") };
    let first = |c: char| if n > 1 { format!("\x1b[1;{n}{c}") } else { format!("\x1bO{c}") };
    let alt = |s: &str| if w.alt { format!("\x1b{s}") } else { s.into() };
    let s = match k {
        VK_UP => arrow('A'), VK_DOWN => arrow('B'), VK_RIGHT => arrow('C'), VK_LEFT => arrow('D'), VK_HOME => arrow('H'), VK_END => arrow('F'),
        VK_INSERT => tilde(2), VK_DELETE => tilde(3), VK_PRIOR => tilde(5), VK_NEXT => tilde(6),
        VK_F1 => first('P'), VK_F2 => first('Q'), VK_F3 => first('R'), VK_F4 => first('S'),
        VK_F5 => tilde(15), VK_F6 => tilde(17), VK_F7 => tilde(18), VK_F8 => tilde(19), VK_F9 => tilde(20), VK_F10 => tilde(21), VK_F11 => tilde(23), VK_F12 => tilde(24),
        VK_TAB if w.shift => "\x1b[Z".into(), VK_TAB => alt("\t"), VK_RETURN => alt(if letter(k, w, t) == Some(b'\n') { "\n" } else { "\r" }), VK_ESCAPE => alt("\x1b"),
        VK_BACK => alt(if w.ctrl { "\x08" } else { "\x7f" }),
        VK_SPACE if w.ctrl => alt("\0"),
        // AltGr is Ctrl and Alt, and writes letters
        _ if w.ctrl && !w.alt => (control(k)? as char).to_string(),
        _ => return None,
    };
    Some(s.into_bytes())
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Press { Left, Middle, Right, None, Up, Down }
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Does { Goes, Comes, Moves }
/// `x`, `y`: cell on the screen. `None`: the program does not want to know.
pub fn mouse(p: Press, d: Does, w: With, (x, y): (usize, usize), t: &Term) -> Option<Vec<u8>> {
    let wants = match (t.mouse, d) { (Mouse::Off, _) => false, (Mouse::Clicks, Does::Moves) => false, (Mouse::Drags, Does::Moves) => p != Press::None, _ => true };
    if !wants { return None; }
    let n = match p { Press::Left => 0, Press::Middle => 1, Press::Right => 2, Press::None => 3, Press::Up => 64, Press::Down => 65 } + if d == Does::Moves { 32 } else { 0 } + 4 * w.shift as usize + 8 * w.alt as usize + 16 * w.ctrl as usize;
    if t.sgr { return Some(format!("\x1b[<{n};{};{}{}", x + 1, y + 1, if d == Does::Comes { 'm' } else { 'M' }).into_bytes()); }
    // The old way ends at 223
    let n = if d == Does::Comes { n | 3 } else { n };
    Some([b"\x1b[M".as_slice(), &[32 + n as u8, (33 + x).min(255) as u8, (33 + y).min(255) as u8]].concat())
}
/// Nothing in it may press a key or end the paste by itself. Every kind of line end is Enter.
fn plain(s: &str) -> String { s.replace("\r\n", "\r").replace('\n', "\r").chars().filter(|c| !c.is_control() || matches!(c, '\r' | '\t')).collect() }
/// Lines that a program would run at once, if it does not know a paste from typing
pub fn lines(s: &str) -> usize { plain(s).trim_end_matches('\r').split('\r').count() }
/// One line waits for Enter, also when its end was copied along
pub fn paste(s: &str, t: &Term) -> Vec<u8> {
    let mut s = plain(s);
    if t.pastes { return format!("\x1b[200~{s}\x1b[201~").into_bytes(); }
    if lines(&s) == 1 { s.truncate(s.trim_end_matches('\r').len()); }
    s.into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keys_as_programs_know_them() {
        let mut t = Term::new(80, 24, 10);
        let nano = { let mut t = Term::new(9, 9, 9); t.feed(b"\x1b[?1049h\x1b[?2004h"); t };
        let (no, c, s, a) = (With::default(), With { ctrl: true, ..Default::default() }, With { shift: true, ..Default::default() }, With { alt: true, ..Default::default() });
        let k = |k, w, t: &Term| key(k, w, t).map(|b| String::from_utf8(b).unwrap());
        for (vk, w, want) in [(VK_UP, no, "\x1b[A"), (VK_UP, c, "\x1b[1;5A"), (VK_DELETE, no, "\x1b[3~"), (VK_F5, s, "\x1b[15;2~"), (VK_F1, no, "\x1bOP"), (VK_TAB, s, "\x1b[Z"), (VK_BACK, no, "\x7f"), (VK_BACK, c, "\x08"), (VK_RETURN, a, "\x1b\r"), (VK_C, c, "\x03"), (VK_SPACE, c, "\0")] { assert_eq!(k(vk, w, &t).as_deref(), Some(want), "{vk:?} {w:?}"); }
        assert_eq!((k(VK_A, no, &t), k(VK_Q, With { ctrl: true, alt: true, shift: false }, &t)), (None, None));
        t.feed(b"\x1b[?1h");
        assert_eq!(k(VK_UP, no, &t).as_deref(), Some("\x1bOA"));
        assert_eq!(mouse(Press::Left, Does::Goes, no, (4, 2), &t), None);
        t.feed(b"\x1b[?1002h\x1b[?1006h");
        assert_eq!(mouse(Press::Left, Does::Comes, c, (4, 2), &t).unwrap(), b"\x1b[<16;5;3m");
        assert_eq!((mouse(Press::None, Does::Moves, no, (1, 1), &t), mouse(Press::Left, Does::Moves, no, (1, 1), &t).unwrap()), (None, b"\x1b[<32;2;2M".to_vec()));
        assert_eq!(paste("a\r\nb\x1b[201~\x03", &t), b"a\rb[201~");
        assert_eq!((paste("del x\r\n\n", &t), paste("a\rb\n", &t)), (b"del x".to_vec(), b"a\rb\r".to_vec()));
        assert_eq!(["a", "a\r\n\r\n", "a\rb", "a\n\nb", ""].map(lines), [1, 1, 2, 3, 1]);
        t.feed(b"\x1b[?2004h");
        assert_eq!(paste("a\nb", &t), b"\x1b[200~a\rb\x1b[201~");
        // Shift + Enter is a new line where one can write several
        assert_eq!((k(VK_RETURN, s, &t).as_deref(), k(VK_RETURN, s, &nano).as_deref(), k(VK_RETURN, With { shift: true, alt: true, ctrl: false }, &t).as_deref()), (Some("\n"), Some("\r"), Some("\x1b\n")));
        // As Windows wants it, down and up
        t.feed(b"\x1b[?9001h");
        for (vk, w, want) in [(VK_RETURN, s, "13;28;10;1;16"), (VK_UP, c, "38;72;0;1;264"), (VK_BACK, c, "8;14;127;1;8"), (VK_P, With { shift: true, ctrl: true, alt: false }, "80;25;16;1;24"), (VK_V, With { ctrl: true, alt: true, shift: false }, "86;47;0;1;10")] { assert_eq!(k(vk, w, &t), Some(format!("\x1b[{want};1_\x1b[{};1_", want.replacen(";1;", ";0;", 1))), "{vk:?} {w:?}"); }
        assert_eq!((k(VK_A, no, &t), k(VK_V, a, &t)), (None, None));
        // And as kitty has it, once a program asks for that
        t.feed(b"\x1b[>1u");
        for (vk, w, want) in [(VK_RETURN, s, "\x1b[13;2u"), (VK_ESCAPE, no, "\x1b[27u"), (VK_BACK, c, "\x1b[127;5u"), (VK_V, a, "\x1b[118;3u"), (VK_I, c, "\x1b[105;5u"), (VK_P, With { shift: true, ctrl: true, alt: false }, "\x1b[112;6u"), (VK_1, c, "\x1b[49;5u")] { assert_eq!(k(vk, w, &t).as_deref(), Some(want), "{vk:?} {w:?}"); }
        assert_eq!((k(VK_A, s, &t), k(VK_RETURN, no, &t).as_deref(), k(VK_UP, no, &t).as_deref()), (None, Some("\x1b[13;28;13;1;0;1_\x1b[13;28;13;0;0;1_"), Some("\x1b[38;72;0;1;256;1_\x1b[38;72;0;0;256;1_")));
    }
}
