use super::{*, file::tests::folder};
use crate::monkey::{apart, furnish, pump};
use std::{cell::RefCell, fs};

type Shared = Rc<RefCell<Notepad>>;
fn until(what: &str, f: impl Fn() -> bool) { let t = Instant::now(); while !f() { assert!(t.elapsed().as_secs() < 20, "never: {what}"); pump(5); } }
fn begin(name: &str, paths: &[PathBuf]) -> (HWND, Shared) {
    let l: Vec<String> = paths.iter().map(|p| p.to_string_lossy().to_string()).collect();
    let (h, v) = window(&l, 1.0, false).unwrap();
    until(name, || v.borrow().can_write());
    (h, v)
}
fn all(v: &Shared) -> String { let v = v.borrow(); let t = v.sheet().text(); t.slice(0..t.len()) }
/// `with`: modifiers
fn press(h: HWND, with: &[VIRTUAL_KEY], k: VIRTUAL_KEY) { unsafe { let mut s = [0u8; 256]; for k in with { s[k.0 as usize] = 0x80; } let _ = SetKeyboardState(&s); SendMessageW(h, WM_KEYDOWN, Some(WPARAM(k.0 as usize)), None); let _ = SetKeyboardState(&[0u8; 256]); } }
fn write(h: HWND, s: &str) { for c in s.encode_utf16() { unsafe { SendMessageW(h, WM_CHAR, Some(WPARAM(c as usize)), None); } } }
fn mouse(h: HWND, m: u32, (x, y): (f32, f32)) { unsafe { let mut s = [0u8; 256]; if m != WM_LBUTTONUP { s[VK_LBUTTON.0 as usize] = 0x80; } let _ = SetKeyboardState(&s); SendMessageW(h, m, None, Some(LPARAM((x as i16 as u16 as isize) | (y as i16 as u16 as isize) << 16))); let _ = SetKeyboardState(&[0u8; 256]); } }
const CTRL: &[VIRTUAL_KEY] = &[VK_CONTROL];

#[test]
fn writes_saves_and_goes_on_later() {
    apart("notepadwrites");
    furnish(true, "dark");
    keep::clear();
    let d = folder("notepad-writes");
    let (a, b) = (d.join("a.txt"), d.join("b.rs"));
    fs::write(&a, "one\r\ntwo\r\n").unwrap();
    fs::write(&b, "fn b() {}\n").unwrap();
    let (h, v) = begin("both files", &[a.clone(), b.clone()]);
    assert_eq!((v.borrow().sheets.len(), v.borrow().at, all(&v)), (2, 1, "fn b() {}\n".into()));
    press(h, CTRL, VK_1);
    until("the first file", || v.borrow().can_write());
    press(h, CTRL, VK_END);
    // Windows blocked saving: the line has a button
    { let mut x = v.borrow_mut(); x.say_blocked(); let l = crate::monkey::smudges(|| x.paint()); assert!(l.is_empty() && x.hots.iter().filter(|h| h.1 == Hit::Allow).count() == 1, "{l:?}"); x.act(Hit::Allow); assert!(x.toast.is_none()); }
    write(h, "drei ü👍");
    press(h, &[], VK_RETURN);
    assert!(v.borrow().sheet().doc.dirty() && fs::read_to_string(&a).unwrap() == "one\r\ntwo\r\n");
    press(h, CTRL, VK_S);
    until("saved", || !v.borrow().sheet().doc.dirty());
    assert_eq!(fs::read_to_string(&a).unwrap(), "one\r\ntwo\r\ndrei ü👍\r\n");
    press(h, CTRL, VK_A); press(h, CTRL, VK_X); assert!(all(&v).is_empty());
    press(h, CTRL, VK_V); press(h, CTRL, VK_V); assert_eq!(all(&v).matches("drei").count(), 2);
    for _ in 0..3 { press(h, CTRL, VK_Z); }
    assert!(all(&v).starts_with("one\r\ntwo") && !v.borrow().sheet().doc.dirty());
    press(h, CTRL, VK_END); write(h, "x");
    press(h, CTRL, VK_N);
    write(h, "just a thought");
    unsafe { SendMessageW(h, WM_CLOSE, None, None); }
    assert!(!unsafe { IsWindow(Some(h)) }.as_bool(), "closes without a question");
    drop(v);
    let (h, v) = window(&[], 1.0, false).unwrap();
    until("the text of last time", || v.borrow().can_write());
    assert_eq!((v.borrow().sheets.len(), v.borrow().at, all(&v)), (3, 2, "just a thought".into()));
    press(h, CTRL, VK_1);
    assert!(all(&v).ends_with("👍\r\nx") && v.borrow().sheet().doc.dirty() && !fs::read_to_string(&a).unwrap().contains('x'), "{:?}", all(&v));
    press(h, CTRL, VK_S);
    until("saved", || !v.borrow().sheet().doc.dirty());
    assert!(fs::read_to_string(&a).unwrap().ends_with('x'));
    press(h, CTRL, VK_3); press(h, CTRL, VK_W);
    assert!(v.borrow().ask.is_some() && v.borrow().sheets.len() == 3);
    question(h); assert!(v.borrow().ask.is_none() && v.borrow().sheets.len() == 3, "cancelled");
    press(h, CTRL, VK_W); ask::answer(Some(1)); question(h); assert_eq!(v.borrow().sheets.len(), 2);
    assert_eq!(ask::asked(), ["Save the changes to Untitled?"; 2]);
    config::set_for_test("notepad_keep", "off");
    until("the other file", || v.borrow().can_write());
    write(h, "y");
    unsafe { SendMessageW(h, WM_CLOSE, None, None); }
    assert!(unsafe { IsWindow(Some(h)) }.as_bool() && v.borrow().ask.is_some_and(|a| a.1));
    ask::answer(Some(0)); question(h);
    until("saved and closed", || !unsafe { IsWindow(Some(h)) }.as_bool());
    assert_eq!(keep::read(&keep::home()).tabs.len(), 0);
    keep::clear();
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn searches_and_replaces() {
    apart("notepadfinds");
    furnish(false, "light");
    keep::clear();
    let d = folder("notepad-finds");
    let p = d.join("a.txt");
    fs::write(&p, "Alpha beta alpha\nALPHA x12 x345\n").unwrap();
    let (h, v) = begin("the file", &[p]);
    let marked = || { let v = v.borrow(); let d = &v.sheet().doc; d.text.slice(d.sel().r()) };
    let ready = || until("hits", || !v.borrow().waits);
    press(h, CTRL, VK_F);
    write(h, "alpha");
    ready();
    assert_eq!((v.borrow().hits.len(), v.borrow().which()), (3, Some(1)));
    press(h, &[], VK_RETURN); assert_eq!((marked().as_str(), v.borrow().which()), ("alpha", Some(2)));
    press(h, &[], VK_F3); press(h, &[], VK_F3); assert_eq!(v.borrow().which(), Some(1), "round the end");
    press(h, &[VK_SHIFT], VK_F3); assert_eq!(marked(), "ALPHA");
    v.borrow_mut().act(Hit::Case); ready(); assert_eq!(v.borrow().hits.len(), 1);
    v.borrow_mut().act(Hit::Case); v.borrow_mut().act(Hit::Pattern);
    v.borrow_mut().what.put(r"x(\d+)"); v.borrow_mut().with.put("<$1>");
    v.borrow_mut().strip = Some(Strip::Replace);
    v.borrow_mut().replace(false); ready();
    assert!(all(&v).contains("x12"), "the first press only shows it");
    assert_eq!(marked(), "x12");
    v.borrow_mut().replace(false); ready();
    assert!(all(&v).contains("<12> x345"), "{}", all(&v));
    v.borrow_mut().replace(true);
    assert!(all(&v).contains("<12> <345>"));
    press(h, CTRL, VK_Z); assert!(all(&v).contains("<12> x345"));
    v.borrow_mut().what.put("(");
    v.borrow_mut().seek(); v.borrow_mut().paint();
    assert!(v.borrow().wrong.is_some());
    press(h, &[], VK_ESCAPE); assert!(v.borrow().strip.is_none());
    press(h, CTRL, VK_G); v.borrow_mut().line.put("2:3"); press(h, &[], VK_RETURN);
    assert_eq!(v.borrow().sheet().doc.sel().at, 19);
    win::close(h);
    keep::clear();
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn points_and_pulls() {
    apart("notepadmouse");
    furnish(true, "dark");
    keep::clear();
    let d = folder("notepad-mouse");
    let p = d.join("a.rs");
    fs::write(&p, "one two three\nfour\nfive six\n".repeat(200)).unwrap();
    let (h, v) = begin("the file", &[p]);
    let g = v.borrow().geo();
    let at = |line: usize, col: usize| (g.body.x + g.adv * (col as f32 + 0.1), g.body.y + g.high * (line as f32 + 0.5));
    let sel = || { let v = v.borrow(); let s = v.sheet().doc.sel(); (s.from, s.at) };
    mouse(h, WM_LBUTTONDOWN, at(0, 4)); mouse(h, WM_MOUSEMOVE, at(1, 2)); mouse(h, WM_LBUTTONUP, at(1, 2));
    assert_eq!(sel(), (4, 16));
    mouse(h, WM_LBUTTONDOWN, at(0, 5)); mouse(h, WM_LBUTTONUP, at(0, 5)); mouse(h, WM_LBUTTONDBLCLK, at(0, 5));
    assert_eq!(sel(), (4, 7), "the word");
    mouse(h, WM_MOUSEMOVE, at(0, 9)); assert_eq!(sel(), (4, 13)); mouse(h, WM_MOUSEMOVE, at(0, 1)); assert_eq!(sel(), (7, 0)); mouse(h, WM_LBUTTONUP, at(0, 1));
    mouse(h, WM_LBUTTONDOWN, at(0, 5)); mouse(h, WM_LBUTTONUP, at(0, 5)); assert_eq!(sel(), (0, 14), "the line");
    mouse(h, WM_LBUTTONDOWN, (10.0, at(2, 0).1)); mouse(h, WM_LBUTTONUP, (10.0, at(2, 0).1)); assert_eq!(sel(), (19, 28), "beside the text the line as well");
    mouse(h, WM_LBUTTONDOWN, at(0, 0)); mouse(h, WM_MOUSEMOVE, (100.0, 900.0));
    for _ in 0..20 { v.borrow_mut().pull_on(); }
    mouse(h, WM_LBUTTONUP, (100.0, 900.0));
    assert!(v.borrow().sheet().top > 20 && sel().1 > 500);
    unsafe { SendMessageW(h, WM_MOUSEWHEEL, Some(WPARAM((-120i16 as u16 as usize) << 16)), None); }
    let (x, top, low) = { let v = v.borrow(); (v.w - 5.0, g.body.y + 5.0, g.body.bottom() - 5.0) };
    mouse(h, WM_LBUTTONDOWN, (x, top)); mouse(h, WM_MOUSEMOVE, (x, low + 50.0));
    { let v = v.borrow(); assert_eq!((v.sheet().top, v.sheet().off), v.sheet().end(&g)); }
    mouse(h, WM_MOUSEMOVE, (x, 0.0)); mouse(h, WM_LBUTTONUP, (x, 0.0));
    assert_eq!(v.borrow().sheet().top, 0);
    for size in [(1200, 800), (480, 300)] {
        unsafe { let _ = SetWindowPos(h, None, 0, 0, size.0, size.1, SWP_NOZORDER | SWP_NOMOVE | SWP_NOACTIVATE); }
        for s in [Strip::Go, Strip::Replace, Strip::Find] {
            v.borrow_mut().strip_open(s);
            pump(20);
            let l = v.borrow().hots.clone();
            for (r, x) in l { assert!(r.x >= -0.1 && r.right() <= v.borrow().w + 0.1, "{size:?} {x:?} {r:?}"); if !matches!(x, Hit::Close | Hit::Min | Hit::Max) { v.borrow_mut().act(x); pump(2); if let Ok(m) = unsafe { FindWindowW(w!("Hyper.Menu"), None) } { win::close(m); } } }
        }
    }
    win::close(h);
    keep::clear();
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn somebody_else_writes() {
    apart("notepadother");
    furnish(true, "dark");
    keep::clear();
    let d = folder("notepad-other");
    let p = d.join("a.txt");
    fs::write(&p, "first").unwrap();
    let (h, v) = begin("the file", std::slice::from_ref(&p));
    fs::write(&p, "second one").unwrap();
    v.borrow().look();
    until("the new text", || all(&v) == "second one");
    assert!(!v.borrow().sheet().doc.dirty());
    write(h, "mine ");
    fs::write(&p, "third").unwrap();
    v.borrow().look();
    until("a word about it", || v.borrow().sheet().news == Some(News::Changed));
    assert_eq!(all(&v), "mine second one", "nothing of the user is lost");
    press(h, CTRL, VK_S); pump(100);
    assert_eq!(fs::read_to_string(&p).unwrap(), "third", "and nothing is written over");
    v.borrow_mut().act(Hit::Mine);
    press(h, CTRL, VK_S);
    until("saved", || !v.borrow().sheet().doc.dirty());
    assert_eq!(fs::read_to_string(&p).unwrap(), "mine second one");
    write(h, "x"); fs::write(&p, "fourth").unwrap(); v.borrow().look();
    until("a word about it", || v.borrow().sheet().news == Some(News::Changed));
    v.borrow_mut().act(Hit::Reload);
    until("theirs", || all(&v) == "fourth");
    press(h, CTRL, VK_Z); assert!(all(&v).contains("mine"), "the way back is still there");
    fs::remove_file(&p).unwrap(); v.borrow().look();
    until("gone", || v.borrow().sheet().news == Some(News::Gone));
    press(h, CTRL, VK_S);
    until("there again", || p.exists() && !v.borrow().sheet().saving);
    win::close(h);
    keep::clear();
    fs::remove_dir_all(d).unwrap();
}

/// A second window that never closed: its text is there next time, and nothing stays of its folder
#[test]
fn a_second_window_loses_nothing() {
    apart("notepadsecond");
    furnish(true, "dark");
    keep::clear();
    let d = folder("notepad-second");
    let p = d.join("a.txt");
    fs::write(&p, "one").unwrap();
    let (h, v) = window(&[p.to_string_lossy().to_string()], 1.0, true).unwrap();
    until("the file", || v.borrow().can_write());
    write(h, "mine ");
    let own = v.borrow().home.clone().unwrap();
    assert!(own != keep::home() && own.starts_with(keep::home()) && keep::left().is_empty(), "it is in use");
    unsafe { SendMessageW(h, WM_TIMER, Some(WPARAM(KEEP)), None); }
    until("the text in its folder", || own.join("tabs.json").exists());
    // Somebody signs out: written at once, and Windows may go on
    write(h, "too ");
    assert_eq!(unsafe { SendMessageW(h, WM_QUERYENDSESSION, None, None) }.0, 1);
    // The process ends here without closing the window
    win::close(h);
    drop(v);
    assert_eq!(keep::left(), std::slice::from_ref(&own));
    let (h, v) = window(&[], 1.0, false).unwrap();
    assert!(all(&v) == "mine too one" && v.borrow().sheet().doc.dirty() && v.borrow().sheet().path.as_ref() == Some(&p) && !own.exists());
    // Its place is kept as well: saving works without asking
    press(h, CTRL, VK_S);
    until("saved", || !v.borrow().sheet().doc.dirty());
    assert_eq!(fs::read_to_string(&p).unwrap(), "mine too one");
    win::close(h);
    // One that is closed asks, and takes its folder with it
    let (h, v) = window(&[p.to_string_lossy().to_string()], 1.0, true).unwrap();
    until("the file", || v.borrow().can_write());
    let own = v.borrow().home.clone().unwrap();
    write(h, "x");
    unsafe { SendMessageW(h, WM_CLOSE, None, None); }
    assert!(v.borrow().ask.is_some());
    ask::answer(Some(1)); question(h); pump(30);
    assert!(!unsafe { IsWindow(Some(h)) }.as_bool() && !own.exists());
    keep::clear();
    fs::remove_dir_all(d).unwrap();
}
#[test]
fn nothing_is_written_over_without_a_question() {
    apart("notepadover");
    furnish(true, "dark");
    keep::clear();
    let d = folder("notepad-over");
    // A file that was not there when the tab was opened
    let p = d.join("new.txt");
    let (h, v) = begin("an empty tab", std::slice::from_ref(&p));
    write(h, "mine");
    fs::write(&p, "theirs").unwrap();
    press(h, CTRL, VK_S); pump(50);
    assert!(v.borrow().sheet().news == Some(News::Changed) && fs::read_to_string(&p).unwrap() == "theirs");
    v.borrow_mut().act(Hit::Mine);
    press(h, CTRL, VK_S);
    until("saved", || !v.borrow().sheet().doc.dirty());
    assert_eq!(fs::read_to_string(&p).unwrap(), "mine");
    // Under another name, and that fails: the tab stays with its file
    write(h, " more");
    let id = v.borrow().sheet().id;
    v.borrow_mut().save_as(id, &d.join("gone").join("b.txt"));
    until("an answer", || !v.borrow().sheet().saving);
    assert!(v.borrow().sheet().path.as_ref() == Some(&p) && v.borrow().sheet().doc.dirty() && v.borrow().toast.as_ref().unwrap().contains("folder"));
    press(h, CTRL, VK_S);
    // Pressed again while it still writes: the last letter is in the file as well
    if v.borrow().sheet().saving { write(h, "!"); press(h, CTRL, VK_S); }
    until("saved", || !v.borrow().sheet().doc.dirty());
    assert!(fs::read_to_string(&p).unwrap() == all(&v) && all(&v).starts_with("mine more"));
    // Bytes that are no text: it says so before they are gone
    let odd = d.join("odd.txt");
    let bytes = [&[0xFF, 0xFE][..], &[0x41, 0, 0x3D, 0xD8, 0x42, 0]].concat();
    fs::write(&odd, &bytes).unwrap();
    v.borrow_mut().open(&odd);
    until("the odd one", || v.borrow().can_write());
    write(h, "x");
    press(h, CTRL, VK_S); pump(50);
    assert!(v.borrow().sheet().news == Some(News::Broken) && fs::read(&odd).unwrap() == bytes);
    { let mut x = v.borrow_mut(); let l = crate::monkey::smudges(|| x.paint()); assert!(l.is_empty() && x.hots.iter().filter(|h| matches!(h.1, Hit::Mine | Hit::Elsewhere)).count() == 2, "{l:?}"); x.act(Hit::Mine); }
    until("saved", || !v.borrow().sheet().doc.dirty());
    assert_ne!(fs::read(&odd).unwrap(), bytes);
    // Read again while another program holds it: the old text never replaces the new one unasked
    fs::write(&p, "changed").unwrap();
    let held = { use std::os::windows::fs::OpenOptionsExt; fs::File::options().read(true).share_mode(0).open(&p).unwrap() };
    v.borrow_mut().show(0);
    until("a word about it", || v.borrow().sheet().news == Some(News::Changed));
    drop(held);
    write(h, "y"); press(h, CTRL, VK_S); pump(50);
    assert_eq!(fs::read_to_string(&p).unwrap(), "changed");
    win::close(h);
    keep::clear();
    fs::remove_dir_all(d).unwrap();
}
#[test]
fn long_texts_are_kept_less_often() { assert_eq!([0, 100 << 10, 2_400_000, usize::MAX].map(rest), [2500, 3300, 20_000, 20_000]); }
#[test]
fn keeping_can_be_switched_off() {
    apart("notepadkeep");
    furnish(true, "dark");
    keep::clear();
    let (h, v) = window(&[], 1.0, false).unwrap();
    write(h, "a secret");
    let kept = || fs::read_dir(keep::home()).into_iter().flatten().flatten().filter(|f| fs::read_to_string(f.path()).is_ok_and(|s| s.contains("secret"))).count();
    unsafe { SendMessageW(h, WM_TIMER, Some(WPARAM(KEEP)), None); }
    until("the text", || kept() == 1);
    v.borrow_mut().keep_turn();
    assert!(!cfg().on("notepad_keep") && kept() == 0 && all(&v) == "a secret");
    write(h, "s"); unsafe { SendMessageW(h, WM_TIMER, Some(WPARAM(KEEP)), None); } pump(50);
    assert_eq!(kept(), 0);
    // Too long to be kept every few seconds, but not when somebody signs out
    v.borrow_mut().write(|d| d.insert(&"x".repeat(keep::MOST)));
    assert!(v.borrow().session(false).1.is_empty() && v.borrow().session(true).1.len() == 1);
    v.borrow_mut().keep_turn();
    assert!(cfg().on("notepad_keep"));
    win::close(h);
    keep::clear();
}

#[test]
fn colours_can_be_read() {
    use code::Ink::*;
    let part = |v: u32| { let v = v as f32 / 255.0; if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } };
    let bright = |c: Color| 0.2126 * part(c.0 >> 16 & 255) + 0.7152 * part(c.0 >> 8 & 255) + 0.0722 * part(c.0 & 255);
    for linux in [true, false] { for name in ["dark", "light"] {
        furnish(linux, name);
        let t = theme();
        for i in [Plain, Comment, Str, Escape, Number, Word, Type, Const, Call, Sign, Attr, Tag, Prop, Head, Link, Added, Removed] {
            let (a, b) = (bright(paint::ink(&t, i)), bright(t.back));
            let r = (a.max(b) + 0.05) / (a.min(b) + 0.05);
            assert!(r >= 4.5, "{name} {i:?}: {r:.2}");
        }
    } }
}
#[test]
fn knows_whose_files_are_whose() {
    assert!(theirs("Microsoft.WindowsNotepad_8wekyb3d8bbwe!App") && theirs(r"C:\Windows\notepad.exe") && !theirs(r"C:\Program Files\Notepad++\notepad++.exe") && !theirs("own:notepad"));
    let d = folder("notepad-whose");
    for (n, b) in [("plain", &b"text"[..]), ("binary", b"a\0b"), ("x.exe", b"MZ"), ("x.cmd", b"echo")] { fs::write(d.join(n), b).unwrap(); }
    assert!(mine(&d.join("plain")) && !mine(&d.join("binary")) && !mine(&d.join("x.exe")));
    assert!(!mine(&d.join("x.cmd")) && known(&d.join("x.cmd")));
    fs::remove_dir_all(d).unwrap();
}

/// 34 files in narrow windows: no overlapping texts or click areas
#[test]
fn nothing_overlaps() {
    apart("notepadfull");
    let d = folder("notepad-full");
    let l: Vec<PathBuf> = (0..34).map(|n| { let p = d.join(format!("A file with quite a long name, number {n}.rs")); fs::write(&p, "fn main() { let x = 1; } // a line that is longer than the window is wide, so that it has to end somewhere at the right or go on below\n".repeat(60)).unwrap(); p }).collect();
    let mut wrong = vec![];
    for (linux, theme, w, h, many) in [(true, "dark", 480, 300, 34), (false, "light", 760, 480, 34), (true, "dark", 1300, 800, 34), (true, "light", 760, 480, 2)] {
        furnish(linux, theme);
        keep::clear();
        let (me, v) = begin("the last file", &l[..many]);
        unsafe { let _ = SetWindowPos(me, None, 0, 0, w, h, SWP_NOZORDER | SWP_NOMOVE | SWP_NOACTIVATE); }
        for s in [None, Some(Strip::Find), Some(Strip::Replace), Some(Strip::Go)] {
            let mut n = v.borrow_mut();
            if let Some(s) = s { n.strip_open(s); }
            for c in crate::monkey::smudges(|| n.paint()) { wrong.push(format!("{w}x{h} {many} {}: {c}", s.is_some())); }
            for (r, x) in &n.hots { if r.x < -0.6 || r.right() > n.w + 0.6 || r.bottom() > n.h + 0.6 { wrong.push(format!("{w}x{h} {many}: {x:?} is outside, {r:?}")); } }
            for c in crate::monkey::collisions(&n.hots, |a, b| matches!((a, b), (Hit::Tab(_), Hit::TabClose(_)))) { wrong.push(format!("{w}x{h} {many}: {c}")); }
            assert_eq!(n.hots.iter().any(|h| h.1 == Hit::AllTabs), many == 34 && w < 3000, "the menu of the others");
            if s.is_some() { n.surface.save(&format!("notepadfull-{w}-{many}.bmp")); }
        }
        win::close(me);
    }
    keep::clear();
    assert!(wrong.is_empty(), "{} places: {}", wrong.len(), wrong.iter().take(50).cloned().collect::<Vec<_>>().join("\n"));
}
#[test]
#[ignore = "clicks and types at random, only when asked for"]
fn notepad_holds() {
    let code = include_str!("text.rs");
    let one = move |seed: usize, linux: bool, theme: &str, w: i32, hh: i32| {
        apart(&format!("notepadhold{seed}"));
        keep::clear();
        let d = folder(&format!("notepad-hold{seed}"));
        let files = [("a.rs", code.to_string()), ("b.md", "# Title\n```js\nlet a = `${1}`\n```\n**x** שלום 中文 👩‍💻\n".repeat(30)), ("c.txt", crate::monkey::ODD.join(" ").repeat(200)), ("d.json", format!("{{\"a\": [{}1]}}", "\"text\", 1.5, ".repeat(20_000))), ("e", String::new())];
        furnish(linux, theme);
        config::set_for_test("notepad_keep", if seed.is_multiple_of(2) { "on" } else { "off" });
        for (n, (name, s)) in files.iter().enumerate() {
            fs::write(d.join(name), s).unwrap();
            let (h, v) = begin("a file", &[d.join(name)]);
            unsafe { let _ = SetWindowPos(h, None, 0, 0, w, hh, SWP_NOZORDER | SWP_NOACTIVATE); }
            drop(v);
            crate::monkey::play(h, (w, hh), (seed * 10 + n) as u64 + 301, 500);
            win::close(h);
            pump(5);
            keep::clear();
        }
        fs::remove_dir_all(d).unwrap();
    };
    // The desktop's name is also used for the session folder
    let l: Vec<_> = [(true, "dark", 900, 600), (false, "light", 480, 300), (true, "light", 1900, 1000), (false, "dark", 700, 420)].into_iter().enumerate().map(|(n, (l, t, w, h))| std::thread::Builder::new().name(format!("hold{n}")).spawn(move || one(n, l, t, w, h)).unwrap()).collect();
    for t in l { t.join().unwrap(); }
}
/// Timings with a generated file of AB_MEGABYTES (300)
#[test]
#[ignore = "writes a very large file"]
fn a_very_large_file() {
    apart("notepadlarge");
    furnish(true, "dark");
    keep::clear();
    let d = folder("notepad-large");
    let p = d.join("large.log");
    let mb: usize = std::env::var("AB_MEGABYTES").ok().and_then(|s| s.parse().ok()).unwrap_or(300);
    { use std::io::Write; let mut f = std::io::BufWriter::new(fs::File::create(&p).unwrap()); let mut n = 0u64; let mut all = 0; while all < mb << 20 { let s = format!("2026-12-26 09:{:02}:{:02} INFO  worker {n} has done its work in {} ms\r\n", n / 60 % 60, n % 60, n % 977); all += s.len(); n += 1; f.write_all(s.as_bytes()).unwrap(); } }
    let t = Instant::now();
    let took = |what: &str, most: u128, t: Instant| { let ms = t.elapsed().as_micros() as f64 / 1000.0; println!("{what}: {ms:.1} ms"); if !cfg!(debug_assertions) { assert!(ms < most as f64, "{what}"); } };
    let (h, v) = window(&[p.to_string_lossy().to_string()], 1.0, false).unwrap();
    until("the file", || v.borrow().can_write());
    took("open", 8000, t);
    println!("{} lines", v.borrow().sheet().text().lines());
    let t = Instant::now(); press(h, CTRL, VK_END); took("to the end", 60, t);
    let t = Instant::now(); { let mut x = v.borrow_mut(); let g = x.geo(); x.sheet_mut().go_part(0.5, &g); } v.borrow_mut().paint(); took("to the middle", 60, t);
    let at = { let v = v.borrow(); let s = v.sheet(); s.text().start(s.top + 3) };
    v.borrow_mut().sheet_mut().doc.one(at, at);
    let t = Instant::now(); write(h, "0123456789"); took("ten letters in the middle", 300, t);
    let t = Instant::now(); press(h, CTRL, VK_F); write(h, "worker 77 "); until("hits", || !v.borrow().waits); took("search", 8000, t);
    assert_eq!(v.borrow().hits.len(), 1);
    press(h, &[], VK_ESCAPE);
    pump(300);
    { let v = v.borrow(); let t = Instant::now(); let c = v.sheet().text().clone(); took("a copy for the thread", 60, t); let t = Instant::now(); drop(c); took("letting go of it", 60, t); let t = Instant::now(); let _ = file::stamp(&p); took("asking for the stamp", 60, t); }
    let t = Instant::now(); v.borrow_mut().paint(); took("a picture", 60, t);
    let t = Instant::now(); press(h, CTRL, VK_S); took("until one can go on while it saves", 60, t);
    until("saved", || !v.borrow().sheet().saving); took("save", 15000, t);
    assert!(!v.borrow().sheet().doc.dirty());
    let mut m = windows::Win32::System::ProcessStatus::PROCESS_MEMORY_COUNTERS::default();
    unsafe { let _ = windows::Win32::System::ProcessStatus::GetProcessMemoryInfo(windows::Win32::System::Threading::GetCurrentProcess(), &mut m, size_of_val(&m) as u32); }
    println!("memory: {} MB", m.PagefileUsage >> 20);
    let p = d.join("one.json");
    fs::write(&p, format!("[{}1]", "{\"name\":\"some text\",\"value\":1.5},".repeat(150_000))).unwrap();
    v.borrow_mut().open(&p);
    until("the long line", || v.borrow().can_write());
    for wraps in [false, true] {
        config::change(|c| c.notepad.code_wraps = wraps);
        let t = Instant::now(); press(h, CTRL, VK_END); took("long line, to the end", 60, t);
        let at = v.borrow().sheet().text().len() / 2; v.borrow_mut().sheet_mut().doc.one(at, at); v.borrow_mut().see(true);
        let t = Instant::now(); write(h, "0123456789"); took("long line, ten letters", 600, t);
        let t = Instant::now(); for _ in 0..10 { press(h, &[], VK_DOWN); } took("long line, ten times down", 300, t);
    }
    win::close(h);
    keep::clear();
    fs::remove_dir_all(d).unwrap();
}
/// Saves pictures to AB_PICTURES
#[test]
#[ignore = "only draws, for a look"]
fn look() {
    apart("notepadlook");
    let theme = std::env::var("AB_THEME").unwrap_or("dark".into());
    furnish(true, &theme);
    keep::clear();
    let d = folder("notepad-look");
    let code = include_str!("example.txt");
    let files = [("server.rs", code.to_string()), ("notes.txt", "Shopping\n\n- Coffee\n- Oranges\n\nCall the bank about the card, and ask whether the new one comes by post or has to be fetched. They open at nine and close at five, on Fridays already at two.\n".into()), ("index.html", "<!doctype html>\n<html lang=\"en\">\n  <head>\n    <title>Hello &amp; welcome</title>\n    <style>\n      body { margin: 0 auto; color: #223344; }\n      .card:hover { transform: scale(1.02); }\n    </style>\n    <script>\n      const greet = (name) => `Hello ${name.trim()}`; // says hello\n    </script>\n  </head>\n  <body class=\"card\">\n    <!-- the page -->\n    <h1 id=\"top\">Hello</h1>\n  </body>\n</html>\n".into()), ("odd.txt", "Tab\tand\0null, שלום עולם, العربية, 中文字体, 👩‍💻👍🏽 e\u{301}, ภาษาไทย\n".repeat(4))];
    for (n, s) in &files { fs::write(d.join(n), s).unwrap(); }
    let l: Vec<PathBuf> = files.iter().map(|f| d.join(f.0)).collect();
    let (h, v) = begin("the files", &l);
    let save = |n: &str| { pump(60); let mut x = v.borrow_mut(); x.active = true; x.paint(); x.lit = true; x.show_carets(x.surface.dc()); x.surface.save(&format!("notepad-{n}.bmp")); };
    save("odd");
    press(h, CTRL, VK_1); until("code", || v.borrow().can_write());
    { let at = code.find("\") => {").map_or(300, |p| p + 6); v.borrow_mut().sheet_mut().doc.one(at, at); }
    save("code");
    v.borrow_mut().what.put("request"); v.borrow_mut().strip = Some(Strip::Replace); v.borrow_mut().seek(); until("hits", || !v.borrow().waits); v.borrow_mut().step(true); v.borrow_mut().typing = Some(Hit::What); save("find");
    v.borrow_mut().strip_shut();
    { let mut x = v.borrow_mut(); let s = x.sheet_mut(); let p: Vec<usize> = code.match_indices("let ").take(5).map(|m| m.0).collect(); s.doc.set(p.into_iter().map(|p| Sel::new(p, p + 3)).collect()); }
    save("carets");
    press(h, CTRL, VK_3); until("page", || v.borrow().can_write()); save("page");
    press(h, CTRL, VK_2); until("text", || v.borrow().can_write()); write(h, "x"); save("text");
    v.borrow_mut().sheet_mut().news = Some(News::Changed); save("news");
    { let mut x = v.borrow_mut(); x.say_blocked(); let l = crate::monkey::smudges(|| x.paint()); assert!(l.is_empty() && x.hots.iter().filter(|h| h.1 == Hit::Allow).count() == 1, "{l:?}"); } save("blocked"); { let mut x = v.borrow_mut(); x.act(Hit::Allow); assert!(x.toast.is_none()); }
    let e = |n: &str| crate::monkey::menu(&format!("notepad-{n}"));
    v.borrow().menu_file(); e("file"); v.borrow().menu_edit(POINT { x: 300, y: 100 }, true); e("edit"); v.borrow().menu_view(); e("view"); v.borrow().menu_foot(Hit::Lang); e("lang"); v.borrow().menu_foot(Hit::Enc); e("enc");
    win::close(h);
    keep::clear();
    fs::remove_dir_all(d).unwrap();
}
#[test]
fn emoji_are_drawn_once() {
    apart("notepademoji");
    furnish(true, "dark");
    keep::clear();
    let d = folder("notepad-emoji");
    let p = d.join("a.txt");
    fs::write(&p, "words 👍 and 👨‍👩‍👧‍👦 more\n".repeat(60)).unwrap();
    let (h, v) = begin("the file", &[p]);
    // Several rounds, other programs may be busy
    let faster = (0..6).any(|_| {
        crate::ui::draw::forget_texts();
        let t = Instant::now(); v.borrow_mut().paint(); let first = t.elapsed();
        let again = (0..5).map(|_| { let t = Instant::now(); v.borrow_mut().paint(); t.elapsed() }).min().unwrap();
        println!("{first:?}, then {again:?}");
        again < first / 2
    });
    assert!(faster);
    let v2 = v.borrow();
    let colours = v2.surface.pixels().chunks_exact(4).filter(|p| p[2] > 180 && p[0] < 120).count();
    assert!(colours > 500, "the hands are yellow: {colours}");
    drop(v2);
    win::close(h);
    keep::clear();
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn more_tools() {
    apart("notepadmore");
    furnish(true, std::env::var("AB_THEME").as_deref().unwrap_or("dark"));
    keep::clear();
    let d = folder("notepad-more");
    fs::create_dir_all(d.join("src")).unwrap();
    let code: String = (0..160).map(|n| format!("/// Adds {n} to a number.\nfn add_{n}(x: u32) -> u32 {{\n    let y = \"text\"; // {n}\n    x + {n}\n}}\n\n")).collect();
    fs::write(d.join("src/lib.rs"), &code).unwrap();
    fs::write(d.join("src/main.rs"), "fn main() {\n    println!(\"needle\");\n}\n").unwrap();
    fs::write(d.join("README.md"), "# A page\n\nSome **bold** words, *slanted* ones, `code` and [a link](https://example.com).\n\n## What it does\n\n- one thing\n- [x] another one that is done and that is long enough to go on in a second line of the page\n  - and a part of it\n1. first\n2. second\n\n> Said by somebody\n\n```rust\nfn main() { println!(\"hello\"); }\n```\n\n| Name | Size |\n|---|---|\n| One | 12 MB |\n| Two | 3 MB |\n\n---\n\nThe end, with the word needle in it.\n").unwrap();
    let (h, v) = window(&[d.join("src/lib.rs").to_string_lossy().to_string()], 1.0, false).unwrap();
    until("the file", || v.borrow().can_write());
    { let mut n = v.borrow_mut(); (n.w, n.h, n.scale) = (1100.0, 700.0, 1.0); n.surface.size(1100, 700); }
    let shot = |name: &str| { let mut n = v.borrow_mut(); n.paint(); n.surface.save(&format!("note-{name}.bmp")); };
    { let mut n = v.borrow_mut(); n.ask_for(palette::Kind::Commands); for c in "map".chars() { n.char(c as u32); } assert_eq!(n.palette.as_ref().unwrap().rows[0].name, "Map of the text"); }
    { let mut n = v.borrow_mut(); assert!(n.key(VK_RETURN)); assert!(n.palette.is_none() && cfg().notepad.map && n.typing.is_none()); }
    { let mut n = v.borrow_mut(); n.tree_at(&d); let t = n.tree.as_mut().unwrap(); t.turn(0); assert_eq!(t.list.iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), ["src", "lib.rs", "main.rs", "README.md"]); }
    shot("side");
    { let mut n = v.borrow_mut(); let g = n.geo(); assert!(g.body.x > tree::WIDE && g.body.right() < 1100.0 - 92.0); let to = n.map_part(g.body.bottom()); n.sheet_mut().go_part(to, &g); assert!(n.sheet().top > 0); n.paint(); }
    { let mut n = v.borrow_mut(); n.ask_for(palette::Kind::Files); }
    until("the files", || v.borrow().palette.as_ref().is_some_and(|p| p.files.len() == 3));
    { let mut n = v.borrow_mut(); n.palette_shut(); n.ask_for(palette::Kind::Inside); for c in "needle".chars() { n.char(c as u32); } }
    until("the words", || v.borrow().palette.as_ref().is_some_and(|p| p.rows.len() == 2));
    shot("inside");
    { let mut n = v.borrow_mut(); let at = n.palette.as_ref().unwrap().rows.iter().position(|r| r.more.starts_with("src")).unwrap(); n.palette_go(at); }
    until("the place", || { let n = v.borrow(); n.can_write() && n.goes.is_none() && n.sheet().title == "main.rs" });
    { let n = v.borrow(); let d = &n.sheet().doc; assert_eq!((d.text.line_of(d.sel().at), d.sel().at - d.text.start(1)), (1, 14)); }
    { let mut n = v.borrow_mut(); n.page_turn(); assert!(n.page.is_none()); n.open(&d.join("README.md")); }
    until("the readme", || v.borrow().can_write());
    { let mut n = v.borrow_mut(); n.page_turn(); assert!(n.page.is_some() && n.page_wide() > 300.0); n.write(|d| { d.one(0, 0); d.insert("Words before.\n\n"); }); }
    shot("page");
    { let mut n = v.borrow_mut(); n.write(|d| { let e = d.text.len(); d.one(e, e); d.insert("One more line\n"); }); n.compare_saved(); assert_eq!(n.compare.as_ref().unwrap().hunks.len(), 2); }
    shot("compare");
    { let mut n = v.borrow_mut(); n.compare_take(0); assert_eq!(n.compare.as_ref().unwrap().hunks.len(), 1); n.compare_take(0); assert!(n.compare.is_none(), "nothing is different any more"); }
    { let n = v.borrow(); assert_eq!(n.sheet().text().slice(0..n.sheet().text().len()), fs::read_to_string(d.join("README.md")).unwrap()); }
    { let mut n = v.borrow_mut(); n.blank(); n.write(|d| d.insert("b\nA\nb\nc  \n")); n.lines(|l| l.sort_by_key(|s| s.to_lowercase())); }
    let all = || { let n = v.borrow(); let t = n.sheet().text(); t.slice(0..t.len()).replace("\r\n", "\n") };
    assert_eq!(all(), "A\nb\nb\nc  \n");
    { let mut n = v.borrow_mut(); for name in ["Remove duplicate lines", "Remove spaces at the ends of lines", "Reverse the lines"] { let c = palette::COMMANDS.iter().find(|c| c.0 == name).unwrap(); c.2(&mut n); } }
    assert_eq!(all(), "c\nb\nA\n");
    { let mut n = v.borrow_mut(); n.keep(|c| c.pattern = true); n.strip_open(Strip::Replace); n.what.put(r"^b\nA$"); n.with.put("x"); n.seek(); n.replace(true); }
    assert_eq!(all(), "c\nx\n");
    win::close(h);
    fs::remove_dir_all(d).unwrap();
}
