//! Keys and the mouse, as programs in a terminal want to be told of them.
use super::vt::{Mouse, Term};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub struct With { pub shift: bool, pub alt: bool, pub ctrl: bool }
impl With { fn number(&self) -> usize { 1 + self.shift as usize + 2 * self.alt as usize + 4 * self.ctrl as usize } }

/// `None`: the letter comes by itself
pub fn key(k: VIRTUAL_KEY, w: With, t: &Term) -> Option<Vec<u8>> {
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
        VK_TAB if w.shift => "\x1b[Z".into(), VK_TAB => alt("\t"), VK_RETURN => alt(if w.ctrl { "\n" } else { "\r" }), VK_ESCAPE => alt("\x1b"),
        VK_BACK => alt(if w.ctrl { "\x08" } else { "\x7f" }),
        VK_SPACE if w.ctrl => alt("\0"),
        // AltGr is Ctrl and Alt, and writes letters
        _ if w.ctrl && !w.alt => match k.0 { c @ 0x41..=0x5A => ((c - 0x40) as u8 as char).to_string(), 0x32 => "\0".into(), 0x33..=0x37 => ((k.0 - 0x33 + 0x1B) as u8 as char).to_string(), 0xDB => "\x1b".into(), 0xDC => "\x1c".into(), 0xDD => "\x1d".into(), 0xBD | 0xBF => "\x1f".into(), _ => return None },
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
/// Nothing in a pasted text may press Enter or end the paste by itself
pub fn paste(s: &str, t: &Term) -> Vec<u8> {
    let s: String = s.replace("\r\n", "\r").replace('\n', "\r").chars().filter(|c| !c.is_control() || matches!(c, '\r' | '\t')).collect();
    if t.pastes { format!("\x1b[200~{s}\x1b[201~").into_bytes() } else { s.into_bytes() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keys_as_programs_know_them() {
        let mut t = Term::new(80, 24, 10);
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
        t.feed(b"\x1b[?2004h");
        assert_eq!(paste("a\nb", &t), b"\x1b[200~a\rb\x1b[201~");
    }
}
