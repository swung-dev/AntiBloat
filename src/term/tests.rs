use super::{vt::{BOLD, *}, *};
use crate::monkey;
use std::time::Duration;

fn term(w: usize, h: usize, s: &str) -> Term { let mut t = Term::new(w, h, 100); t.feed(s.as_bytes()); t }
/// The screen as text, without what is empty at the right
fn screen(t: &Term) -> Vec<String> { (t.screen()..t.screen() + t.h).map(|n| t.plain(n).0.trim_end().to_string()).collect() }
fn pen(t: &Term, x: usize, y: usize) -> Pen { t.line(t.screen() + y).unwrap().cells[x].pen }

#[test]
fn writes_wraps_and_scrolls() {
    let t = term(5, 3, "abcdefg\r\nx");
    assert_eq!((screen(&t), t.cursor()), (vec!["abcde".to_string(), "fg".into(), "x".into()], (1, 2)));
    assert!(t.line(0).unwrap().wraps && !t.line(1).unwrap().wraps);
    // At the edge the cursor waits for the next letter
    let mut t = term(5, 3, "abcde");
    assert_eq!(t.cursor(), (4, 0));
    t.feed(b"\r\nf\r\ng\r\nh\r\ni");
    assert_eq!((screen(&t), t.screen(), t.plain(0).0, t.long()), (vec!["g".to_string(), "h".into(), "i".into()], 2, "abcde".into(), 5));
    // Copied as it was written, not as it was broken
    let t = term(5, 4, "abcdefgh\r\nnew  \r\nz");
    assert_eq!(t.text((0, 1), (3, 1), false), "bcdefgh\r\nnew\r\nz");
    assert_eq!((t.text((0, 1), (1, 3), true), t.text((2, 3), (0, 3), false)), ("bc\r\ngh".into(), "defgh\r\nnew".into()));
    // Only so many are kept, and a place stays the same place
    let mut t = Term::new(10, 2, 3);
    for n in 0..10 { t.feed(format!("{n}\r\n").as_bytes()); }
    assert_eq!((t.first(), t.screen(), t.plain(6).0, t.line(5).is_none(), t.long()), (6, 9, "6".into(), true, 5));
}
#[test]
fn moves_and_wipes() {
    assert_eq!(screen(&term(6, 3, "abcdef\x1b[1;3HX\x1b[2;2Hq\x1b[A\x1b[2DY")), ["YbXdef", " q", ""]);
    assert_eq!(screen(&term(6, 3, "aaaaaa\r\nbbbbbb\r\ncccccc\x1b[2;3H\x1b[J")), ["aaaaaa", "bb", ""]);
    assert_eq!(screen(&term(6, 3, "aaaaaa\r\nbbbbbb\r\ncccccc\x1b[2;3H\x1b[1J")), ["", "   bbb", "cccccc"]);
    assert_eq!(screen(&term(6, 2, "abcdef\x1b[1;2H\x1b[2P\x1b[2;1Hxyz\x1b[2;1H\x1b[2@")), ["adef", "  xyz"]);
    assert_eq!(screen(&term(6, 2, "abcdef\x1b[1;2H\x1b[3X\x1b[2;1Hab\x1b[3b")), ["a   ef", "abbbb"]);
    assert_eq!(screen(&term(4, 4, "1\r\n2\r\n3\r\n4\x1b[2;3r\x1b[2;1H\x1b[M\x1b[r\x1b[4;1H\x1b[L")), ["1", "3", "", ""]);
    // Only the region moves, and nothing of it goes to the lines above
    let t = term(4, 4, "1\r\n2\r\n3\r\n4\x1b[2;3r\x1b[3;1H\n5");
    assert_eq!((screen(&t), t.screen()), (vec!["1".to_string(), "3".into(), "5".into(), "4".into()], 0));
    assert_eq!(screen(&term(4, 3, "1\r\n2\r\n3\x1b[H\x1bM0")), ["0", "1", "2"]);
    assert_eq!(term(20, 2, "a\tb\x1b[3g\r\t").cursor().0, 19);
    // Cleared, but still there above
    let t = term(6, 3, "old\r\nmore\x1b[2J\x1b[Hnew");
    assert_eq!((screen(&t)[0].as_str(), t.plain(0).0, t.screen()), ("new", "old".into(), 2));
}
#[test]
fn colours_and_kinds() {
    let t = term(40, 1, "\x1b[1;31;44ma\x1b[22;39mb\x1b[38;5;200mc\x1b[38;2;1;2;3md\x1b[48:2::9:8:7me\x1b[4:3mf\x1b[4:0;7;97mg\x1b[mh\x1b[38;2;1mi\x1b[38;5m");
    let p = |x| pen(&t, x, 0);
    assert_eq!((p(0).ink, p(0).back, p(0).marks), (nth(1), nth(4), BOLD));
    assert_eq!((p(1).ink, p(1).marks, p(2).ink, p(3).ink), (OWN, 0, nth(200), rgb(0x010203)));
    assert_eq!((p(4).back, p(5).marks, p(6).marks, p(6).ink, p(7)), (rgb(0x090807), UNDER, TURNED, nth(15), Pen::default()));
}
#[test]
fn wide_and_joined_letters() {
    let mut t = term(6, 2, "a漢e\u{301}👍🏽");
    assert_eq!((screen(&t)[0].as_str(), t.cursor()), ("a漢e\u{301}👍🏽", (5, 0)));
    let l = &t.line(0).unwrap().cells;
    assert!(l[1].pen.marks & WIDE != 0 && l[2].pen.marks & REST != 0 && l[4].pen.marks & WIDE != 0);
    // Half of one is not left alone
    t.feed("\x1b[1;3Hx".as_bytes());
    assert_eq!(screen(&t)[0], "a xe\u{301}👍🏽");
    // No room for a wide one at the edge
    assert_eq!(screen(&term(3, 2, "ab漢")), ["ab", "漢"]);
    // Cut in the middle by the pipe, and broken
    let mut t = Term::new(9, 1, 1);
    for b in "ä漢👍".as_bytes() { t.feed(&[*b]); }
    t.feed(b"\xFFz");
    assert_eq!(screen(&t)[0], "ä漢👍\u{FFFD}z");
    assert_eq!(screen(&term(5, 1, "\x1b(0lqk\x1b(Bq"))[0], "┌─┐q");
}
#[test]
fn asks_answers_and_modes() {
    let mut t = term(10, 4, "\x1b[2;3H\x1b[6n\x1b[c\x1b[18t\x1b[?2004$p\x1b]11;?\x1b\\");
    assert_eq!(String::from_utf8(std::mem::take(&mut t.answer)).unwrap(), "\x1b[2;3R\x1b[?62;22;52c\x1b[8;4;10t\x1b[?2004;2$y\x1b]11;rgb:0000/0000/0000\x1b\\");
    t.feed(b"usual\x1b[?1049h\x1b[Hown\x1b[?2004h\x1b[?25l\x1b[5 q\x1b[?1h\x1b[?1003h\x1b[?1006h");
    assert!(t.full() && screen(&t)[0] == "own" && t.pastes && !t.shown && t.shape == Some((Shape::Bar, true)) && t.arrows && t.mouse == Mouse::All && t.sgr);
    for _ in 0..9 { t.feed(b"\r\nmore"); }
    t.feed(b"\x1b[?1049l");
    assert_eq!((t.full(), screen(&t)[1].as_str(), t.cursor(), t.screen()), (false, "  usual", (7, 1), 0));
    t.feed("\x1b]0;My title\x07\x1b]9;9;\"C:\\Some where\"\x1b\\\x1b]9;4;1;40\x07\x07\x1b]52;c;aGFsbG8=\x07\x1b]4;1;rgb:ff/80/00\x07".as_bytes());
    assert_eq!((t.title.as_str(), t.folder.as_deref(), t.progress, t.rings, t.copied.as_deref(), t.colours[1]), ("My title", Some("C:\\Some where"), Some(40), true, Some("hallo"), Some(0xFF8000)));
    // What it does not know is read over whole
    assert_eq!(screen(&term(10, 1, "\x1bPq#0;2;0;0;0~~\x1b\\a\x1b_Gx=1;\x1b\\b\x1b[>4;2mc\x1b[?9001hd\x1b]777;x\x07e"))[0], "abcde");
}
#[test]
fn addresses_words_and_finding() {
    let t = term(60, 3, "see (https://a.example/x_(1)?q=2). and\r\n\x1b]8;;https://b.example\x1b\\here\x1b]8;;\x1b\\ or \x1b]8;;file:///c:/x.exe\x1b\\no\x1b]8;;\x1b\\\r\nC:\\Users\\me name Name");
    assert_eq!(t.address(0, 8), Some(("https://a.example/x_(1)?q=2".into(), 5, 32)));
    assert_eq!((t.address(0, 1), t.address(0, 32)), (None, None));
    assert_eq!((t.address(1, 2), t.address(1, 9)), (Some(("https://b.example".into(), 0, 4)), None));
    assert_eq!((t.word(2, 4), t.word(2, 11), t.word(9, 0)), ((0, 11), (11, 12), (0, 0)));
    assert_eq!((t.find("NAME"), t.find(""), t.find("nothing")), (vec![(2, 12, 16), (2, 17, 21)], vec![], vec![]));
}
#[test]
fn another_size() {
    let mut t = term(10, 4, "1\r\n2\r\n3");
    t.resize(10, 2);
    assert_eq!((screen(&t), t.plain(0).0, t.cursor()), (vec!["2".to_string(), "3".into()], "1".into(), (1, 1)));
    t.resize(4, 5);
    assert_eq!((screen(&t).len(), t.cursor()), (5, (1, 1)));
    t.feed(b"\x1b[?1049h\x1b[5;4Hx");
    t.resize(2, 1);
    t.resize(30, 9);
    t.feed(b"\x1b[?1049ldone");
}
/// Whatever a program writes, it neither stops nor grows without an end
#[test]
fn nonsense_does_no_harm() {
    let mut d = monkey::Dice(4711);
    let parts = ["\x1b[", "\x1b]", "\x1bP", "\x1b\\", ";", ":", "?", ">", "999999999999", "0", "1", "2", "7", "38", "48", "m", "H", "J", "K", "r", "L", "M", "P", "@", "X", "S", "T", "h", "l", "b", "1049", "漢", "e\u{301}", "👍", "\r\n", "\t", "\x08", "abc", "\x1bM", "\x1bD", "\x1b7", "\x1b8", "\x1bc", "\x07", "8;;https://x.y", "4;1;#112233", "g", "\x1b(0", "\u{200D}"];
    for round in 0..60 {
        let mut t = Term::new(1 + d.roll(30), 1 + d.roll(12), 50);
        for _ in 0..1500 {
            let s = d.one(&parts);
            t.feed(s.as_bytes());
            if d.roll(40) == 0 { t.resize(1 + d.roll(40), 1 + d.roll(15)); }
            if d.roll(60) == 0 { t.feed(&[d.roll(256) as u8, d.roll(256) as u8]); }
        }
        let (x, y) = t.cursor();
        assert!(x < t.w && y < t.h && t.long() <= 50 + t.h && t.answer.len() < 5000, "{round}");
        for n in t.first()..t.first() + t.long() { let l = t.line(n).unwrap(); for (i, c) in l.cells.iter().enumerate() { assert!(c.pen.marks & REST == 0 || i > 0 && l.cells[i - 1].pen.marks & WIDE != 0, "{round}: half a letter"); } t.plain(n); t.word(n, 0); t.address(n, 0); }
    }
}
#[test]
fn the_command_line() {
    let w = |l: &[&str]| wish(&l.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    assert_eq!(w(&[]), Wish::default());
    assert_eq!(w(&["-d", "C:\\\"", "-p", "Git Bash"]), Wish { folder: Some(r"C:\".into()), shell: Some("Git Bash".into()), command: None });
    assert_eq!((w(&["-e", "ping", "-n", "3"]).command.as_deref(), w(&[r"C:\Windows"]).folder.as_deref()), (Some("ping -n 3"), Some(r"C:\Windows")));
}

fn until(what: &str, mut f: impl FnMut() -> bool) { let t = Instant::now(); while !f() { monkey::pump(10); assert!(t.elapsed().as_secs() < 15, "{what} does not come"); } }
fn text(h: HWND) -> String { let mut s = String::new(); with(h, |v| s = v.seen(v.at()).map_or(String::new(), |p| p.term.text((p.term.first(), 0), (p.term.screen() + p.term.h, 0), false))); s }
/// Without what the user of this PC has it do at the start
fn cmd(v: &Window) -> Shell { let mut s = v.shells.iter().find(|s| s.name == "Command Prompt").unwrap().clone(); s.command.push_str(" /d"); s }
/// A real Command Prompt in the window, on a desktop nobody sees
#[test]
fn a_shell_lives_in_it() {
    monkey::apart("term");
    unsafe { std::env::remove_var("PROMPT"); }
    monkey::furnish(true, "dark");
    let h = made(1.0).unwrap();
    with(h, |v| { let s = cmd(v); v.open(s, Some(r"C:\Windows"), None); });
    until("the prompt", || text(h).contains(r"C:\Windows>"));
    let mut folder = None;
    with(h, |v| folder = v.folder());
    assert_eq!(folder.as_deref(), Some(r"C:\Windows"), "so that a new tab begins there");
    with(h, |v| v.send(b"echo ab^cd %COLORTERM%\r".to_vec()));
    until("the answer", || text(h).contains("\r\nabcd truecolor"));
    // One that does not say it can be asked
    with(h, |v| { v.panes[0].term.folder = None; folder = v.folder(); });
    assert_eq!(folder.map(|f| f.to_lowercase()).as_deref(), Some(r"c:\windows"));
    // The program is told of the new size
    unsafe { let _ = SetWindowPos(h, None, 0, 0, 700, 500, SWP_NOZORDER | SWP_NOMOVE | SWP_NOACTIVATE); }
    with(h, |v| { v.fit(); v.send(b"mode con\r".to_vec()); });
    let mut wide = 0;
    with(h, |v| wide = v.panes[0].term.w);
    until("the size", || text(h).contains(&format!(" {wide}")));
    with(h, |v| { v.split(Some(true), None); assert!(v.panes.len() == 2 && v.lay().0.len() == 2); let s = cmd(v); v.open(s, None, Some("cmd.exe /c exit 3".into())); assert_eq!((v.tabs.len(), v.now), (2, 1)); });
    until("the end with a number", || text(h).contains("has ended with 3"));
    with(h, |v| { v.send(b"\x1b".to_vec()); assert_eq!((v.tabs.len(), v.now), (1, 0)); });
    with(h, |v| v.send(b"exit\r".to_vec()));
    until("one of the two gone", || { let mut n = 0; with(h, |v| n = v.panes.len()); n == 1 });
    win::close(h);
}
/// Every key and the mouse in a window without shells, and nothing lies on something else
#[test]
fn nothing_overlaps() {
    monkey::apart("termfull");
    let mut wrong = vec![];
    for theme in ["dark", "light"] {
        monkey::furnish(true, theme);
        for (w, hh) in [(420, 240), (760, 460), (1700, 950)] {
            let h = made(1.0).unwrap();
            unsafe { let _ = SetWindowPos(h, None, 0, 0, w, hh, SWP_NOZORDER | SWP_NOMOVE | SWP_NOACTIVATE); }
            with(h, |v| {
                for n in 0..14 { let id = still(v, monkey::ODD[n % 12]); v.tabs.push(Tab { tree: Tree::One(id), at: id, name: String::new(), rings: n % 3 == 0 }); }
                for step in 0..4 {
                    v.now = [0, 7, 13, 5][step];
                    match step { 1 => v.find_begin(), 2 => v.ask = Some((Ask::Paste(1, "one\ntwo\nthree".into()), "Paste 3 lines?".into(), "This program runs each of them at once".into(), "Paste")), 3 => { v.ask = None; v.toast = Some(monkey::ODD[9].into()); } _ => {} }
                    v.paint();
                    for s in monkey::smudges(|| v.paint()) { if !s.contains("some text") { wrong.push(format!("{theme} {w} {step}: {s}")); } }
                    for s in monkey::collisions(&v.hots, |a, b| matches!((a, b), (Hit::Tab(_), Hit::Shut(_)) | (Hit::Body(_), _) | (Hit::Other, _))) { wrong.push(format!("{theme} {w} {step}: {s}")); }
                    for (r, x) in &v.hots { if r.x < -1.0 || r.right() > v.w + 1.0 { wrong.push(format!("{theme} {w} {step}: {x:?} is outside")); } }
                    v.finds = None;
                }
            });
            win::close(h);
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.iter().take(20).cloned().collect::<Vec<_>>().join("\n"));
}
/// A pane without a program
fn still(v: &mut Window, title: &str) -> isize {
    let id = v.next;
    v.next += 1;
    let (w, h) = v.cells(v.body());
    let mut term = Term::new(w, h, 1000);
    for n in 0..60 { term.feed(format!("\x1b[3{}msome text {n} \x1b[7mturned\x1b[0m ┌─┬─┐ █▓▒░ 漢字 👍\r\n", n % 8).as_bytes()); }
    term.title = title.into();
    let shell = v.shell(None);
    v.panes.push(Pane { id, shell, command: None, term, pty: None, up: 0, marked: None, ended: None });
    id
}
#[test]
#[ignore = "clicks and types at random, only when asked for"]
fn window_holds() {
    monkey::apart("termhold");
    for (seed, (theme, w, hh)) in [("dark", 980, 600), ("light", 420, 240), ("dark", 1700, 950)].into_iter().enumerate() {
        monkey::furnish(true, theme);
        let h = made(1.0).unwrap();
        unsafe { let _ = SetWindowPos(h, None, 0, 0, w, hh, SWP_NOZORDER | SWP_NOMOVE | SWP_NOACTIVATE); }
        for round in 0..12 {
            if !unsafe { IsWindow(Some(h)) }.as_bool() { break; }
            with(h, |v| while v.tabs.len() < 3 { let (a, b) = (still(v, "one"), still(v, "two")); v.tabs.push(Tab { tree: Tree::Two { beside: v.tabs.len() == 1, part: 0.4, a: Box::new(Tree::One(a)), b: Box::new(Tree::One(b)) }, at: a, name: String::new(), rings: false }); v.show(0); });
            monkey::play(h, (w, hh), (seed * 100 + round) as u64 + 9, 80);
        }
        if unsafe { IsWindow(Some(h)) }.as_bool() { win::close(h); }
    }
}
/// How long much text takes, and one picture
#[test]
#[ignore = "measures"]
fn how_fast() {
    monkey::apart("termfast");
    monkey::furnish(true, "dark");
    let mut t = Term::new(120, 30, 10_000);
    let s: String = (0..20_000).map(|n| format!("\x1b[38;5;{}mline {n}\x1b[0m with some usual words in it and a number {}\r\n", n % 256, n * 7)).collect();
    let b = Instant::now();
    t.feed(s.as_bytes());
    println!("{:.0} MB a second", s.len() as f64 / 1e6 / b.elapsed().as_secs_f64());
    let h = made(1.0).unwrap();
    unsafe { let _ = SetWindowPos(h, None, 0, 0, 1200, 760, SWP_NOZORDER | SWP_NOMOVE | SWP_NOACTIVATE); }
    with(h, |v| {
        let id = still(v, "x");
        v.tabs.push(Tab { tree: Tree::One(id), at: id, name: String::new(), rings: false });
        v.paint();
        let b = Instant::now();
        for _ in 0..50 { v.paint(); }
        println!("the same picture again: {:.2} ms", b.elapsed().as_secs_f64() * 20.0);
        let b = Instant::now();
        for n in 0..50 { v.panes[0].term.feed(format!("a new line {n} with some words\r\n").as_bytes()); v.paint(); }
        println!("with a new line: {:.2} ms", b.elapsed().as_secs_f64() * 20.0);
        let b = Instant::now();
        for n in 0..50 { let mut s = String::from("\x1b[H"); for y in 0..40 { for x in 0..60 { s.push_str(&format!("\x1b[38;5;{}m{}", (x * y + n) % 256, ["█", "│", "a", "⣿"][(x + y + n) % 4])); } s.push_str("\r\n"); } v.panes[0].term.feed(s.as_bytes()); v.paint(); }
        println!("everything new and in colour: {:.2} ms", b.elapsed().as_secs_f64() * 20.0);
    });
    win::close(h);
}
/// Pictures for a look and for the readme
#[test]
#[ignore = "only draws"]
fn look() {
    monkey::apart("termlook");
    for (theme, colours) in [("dark", ""), ("light", ""), ("dark", "dracula")] {
        monkey::furnish(true, theme);
        config::change(|c| c.term.colours = colours.into());
        let h = made(1.0).unwrap();
        unsafe { let _ = SetWindowPos(h, None, 0, 0, 980, 560, SWP_NOZORDER | SWP_NOMOVE | SWP_NOACTIVATE); }
        with(h, |v| {
            for s in &v.shells { shell::icon_now(&s.icon, 15); }
            let (a, b, c) = (still(v, "PowerShell"), still(v, "monitor"), still(v, "npm run dev"));
            for p in &mut v.panes { p.term.feed(b"\x1b[3J\x1b[2J\x1b[3J\x1b[H"); }
            let git = "\x1b[34mD:\\Projects\\planet\x1b[0m \x1b[90mmain\x1b[0m\r\n\x1b[32m>\x1b[0m git status\r\nOn branch main\r\nChanges not staged for commit:\r\n  \x1b[31mmodified:   src/orbit.rs\x1b[0m\r\n  \x1b[31mmodified:   README.md\x1b[0m\r\n\r\n\x1b[34mD:\\Projects\\planet\x1b[0m \x1b[90mmain\x1b[0m\r\n\x1b[32m>\x1b[0m cargo test\r\n\x1b[1;32m   Compiling\x1b[0m planet v0.4.0\r\n\x1b[1;32m    Finished\x1b[0m test profile in 3.41s\r\n\x1b[1;32m     Running\x1b[0m unittests src/lib.rs\r\n\r\ntest orbit::closes_after_a_year ... \x1b[32mok\x1b[0m\r\ntest orbit::keeps_its_distance ... \x1b[32mok\x1b[0m\r\ntest moon::rises ... \x1b[32mok\x1b[0m\r\n\r\ntest result: \x1b[32mok\x1b[0m. 3 passed; 0 failed\r\n\r\n\x1b[34mD:\\Projects\\planet\x1b[0m \x1b[90mmain\x1b[0m\r\n\x1b[32m>\x1b[0m ";
            v.pane(a).unwrap().term.feed(git.as_bytes());
            let mut top = String::from("\x1b[?25l\x1b[36m╭─ cpu ───────────────────────────╮\x1b[0m\r\n");
            for n in 0..6 { let k = [22, 9, 14, 5, 27, 11][n]; top.push_str(&format!("\x1b[36m│\x1b[0m {n} \x1b[3{}m{}\x1b[90m{}\x1b[0m \x1b[36m│\x1b[0m\r\n", if k > 20 { 1 } else if k > 12 { 3 } else { 2 }, "█".repeat(k), "░".repeat(29 - k))); }
            top.push_str("\x1b[36m╰─────────────────────────────────╯\x1b[0m\r\n\x1b[35m⡀⣀⣄⣤⣦⣶⣷⣿⣷⣶⣤⣀⡀⣀⣠⣴⣾⣿⣿⣶⣤⣄⣀⡀⢀⣀⣤⣶⣿⣿⣶⣤⣀\x1b[0m");
            v.pane(b).unwrap().term.feed(top.as_bytes());
            v.pane(c).unwrap().term.feed("\x1b[32m➜\x1b[0m  Local:   \x1b[36mhttp://localhost:5173/\x1b[0m\r\n\x1b[32m➜\x1b[0m  Network: \x1b[90muse --host to expose\x1b[0m\r\n\r\n\x1b[90m21:48:10\x1b[0m \x1b[33mpage reload\x1b[0m src/moon.ts".as_bytes());
            v.tabs = vec![Tab { tree: Tree::Two { beside: true, part: 0.56, a: Box::new(Tree::One(a)), b: Box::new(Tree::Two { beside: false, part: 0.52, a: Box::new(Tree::One(b)), b: Box::new(Tree::One(c)) }) }, at: a, name: String::new(), rings: false }];
            for n in ["Ubuntu", "Command Prompt"] { let id = still(v, n); v.tabs.push(Tab { tree: Tree::One(id), at: id, name: String::new(), rings: n == "Ubuntu" }); }
            for p in &mut v.panes { p.pty = None; }
            v.paint();
            v.surface.save(&format!("term-{theme}{colours}.bmp"));
            v.now = 1;
            v.find_begin();
            for c in "text 5".chars() { v.finds.as_mut().unwrap().what.char(c as u32); }
            v.look(true);
            v.paint();
            v.surface.save(&format!("term-find-{theme}{colours}.bmp"));
        });
        win::close(h);
    }
    let _ = Duration::ZERO;
}
