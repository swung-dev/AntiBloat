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
    // Above the screen it is the same line in a smaller form
    let mut t = term(12, 2, "\x1b[31mred\x1b[0m  \x1b[44m on \x1b[0m   \r\n漢e\u{301} ü\x1b]8;;https://a.example\x07x\x1b]8;;\x07\r\n");
    let (a, b) = (t.line(0).unwrap().into_owned(), t.line(1).unwrap().into_owned());
    t.feed(b"\r\n\r\n\r\n");
    assert_eq!((t.line(0).unwrap().cells[..9] == a.cells[..9], t.line(0).unwrap().cells.len(), t.line(1).unwrap().into_owned(), t.address(1, 6).is_some()), (true, 9, b, true));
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
    let mut t = term(10, 2, "a漢e\u{301}👍🏽");
    assert_eq!((screen(&t)[0].as_str(), t.cursor()), ("a漢e\u{301}👍🏽", (9, 0)));
    let l = t.line(0).unwrap().into_owned().cells;
    assert!(l[1].pen.marks & WIDE != 0 && l[2].pen.marks & REST != 0 && l[5].pen.marks & WIDE != 0);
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
/// What each cell of a line has: its letter, and whether it is wide or belongs to the one before
fn cells(t: &Term, n: usize) -> Vec<(String, u16)> { let mut l: Vec<_> = t.line(n).unwrap().cells.iter().map(|c| { let mut s = String::new(); t.letter(c, &mut s); (s, c.pen.marks & (WIDE | REST)) }).collect(); while l.last().is_some_and(|c| c.0 == " " && c.1 == 0) { l.pop(); } l }
/// A letter has exactly the signs that stand behind it, and no half of a wide one is alone
fn whole(t: &Term, n: usize) {
    let l = cells(t, n);
    let mut at: Option<usize> = None;
    let mut s = String::new();
    for (x, (c, m)) in l.iter().enumerate() {
        if m & REST == 0 { if let Some(a) = at { assert_eq!(l[a].0, s, "{l:?}"); } at = Some(x); s = c.chars().take(1).collect(); }
        else if c == " " { assert!(x > 0 && wide(l[x - 1].0.chars().next().unwrap()) == 2, "half a letter at {x}: {l:?}"); }
        else if at.is_some() && s.chars().count() <= 12 { s += c; }
    }
    if let Some(a) = at { assert_eq!(l[a].0, s, "{l:?}"); }
}
/// Text and the cells it took in conhost 10.0.26100: each letter by itself, whatever it is joined with
const COUNTED: [(&str, usize); 44] = [
    // As a picture, as text, as a key
    ("⚠", 1), ("⚠\u{FE0F}", 2), ("⚖\u{FE0F}", 2), ("⚠\u{FE0E}", 2), ("⌚\u{FE0E}", 3), ("😀\u{FE0E}", 3), ("a\u{FE0F}", 2), ("1\u{FE0F}\u{20E3}", 3), ("#\u{FE0F}\u{20E3}", 3), ("1\u{20E3}", 2), ("✅", 2), ("✔\u{FE0F}", 2),
    // Flags, skins and families
    ("🇩🇪", 4), ("🇩", 2), ("🇩🇪🇫", 6), ("👍🏽", 4), ("👨\u{200D}👩\u{200D}👧", 8), ("🏳\u{FE0F}\u{200D}🌈", 5), ("❤\u{FE0F}\u{200D}🔥", 5), ("👩\u{200D}⚕\u{FE0F}", 5), ("🏴\u{E0067}\u{E0062}\u{E007F}", 5),
    // Signs on letters, and scripts that join them
    ("e\u{301}", 2), ("é", 1), ("a\u{301}\u{323}", 3), ("\u{1100}\u{1161}\u{11A8}", 4), ("각", 2), ("क\u{94D}ष\u{93F}", 4), ("ก\u{E33}", 2), ("ก\u{E34}\u{E48}", 3), ("か\u{3099}", 4), ("ب\u{64B}", 2),
    // Not to be seen, of the font itself, or as wide as one likes
    ("a\u{200B}b", 3), ("a\u{200D}b", 3), ("a\u{AD}b", 3), ("a\u{2060}b", 3), ("a\u{FEFF}b", 3), ("\u{E0B0}\u{F013}", 2), ("\u{F0001}", 1), ("±§°", 3), ("─█●→", 4), ("漢ｶ　", 5), ("䷀", 1),
    // Without a letter before them
    ("\u{301}", 1), ("\u{FE0F}x", 2),
];
#[test]
fn counts_like_conhost() {
    for (s, n) in COUNTED {
        let t = term(40, 1, s);
        assert_eq!(t.cursor(), (n, 0), "{s:?}");
        whole(&t, 0);
        if cells(&t, 0)[0].1 & REST == 0 { assert_eq!(t.plain(0).0, s); }
        // Wherever the pipe cuts it
        for cut in 0..=s.len() { let mut u = Term::new(40, 1, 1); u.feed(&s.as_bytes()[..cut]); u.feed(&s.as_bytes()[cut..]); assert_eq!((cells(&u, 0), u.cursor()), (cells(&t, 0), t.cursor()), "{s:?} cut at {cut}"); }
        let mut u = Term::new(40, 1, 1);
        for b in s.as_bytes() { u.feed(&[*b]); }
        assert_eq!(cells(&u, 0), cells(&t, 0), "{s:?} byte by byte");
    }
}
/// A frame whose lines fill the width, as Claude Code draws it: each ⚠️ pulled the lines below it one cell to the left
#[test]
fn a_frame_stays_whole() {
    let line = |s: &str, n: usize| format!("│{s}{}│", " ".repeat(18 - n));
    let all = [format!("╭{}╮", "─".repeat(18)), line(" ⚠\u{FE0F} Careful", 11), line(" ⚖\u{FE0F} Weigh it", 12), line(" 1\u{FE0F}\u{20E3} e\u{301} 👍🏽", 12), line(" plain", 6), format!("╰{}╯", "─".repeat(18))];
    for between in ["", "\r\n"] {
        let t = term(20, 6, &all.join(between));
        assert_eq!((screen(&t), t.cursor(), t.screen()), (all.to_vec(), (19, 5), 0));
        for y in 0..6 { let l = cells(&t, y); assert!(l.len() == 20 && "╭│╰".contains(&l[0].0) && "╮│╯".contains(&l[19].0), "{y}: {l:?}"); }
    }
}
#[test]
fn signs_are_written_over() {
    let row = |w: usize, s: &str| { let t = term(w, 2, s); whole(&t, 0); whole(&t, 1); t.plain(0).0.trim_end().to_string() };
    // The sign goes, then the letter below it, which comes back
    assert_eq!((row(9, "a⚠\u{FE0F}b\x1b[1;3HY").as_str(), row(9, "a⚠\u{FE0F}b\x1b[1;2HX").as_str(), row(9, "a⚠\u{FE0F}b\x1b[1;2HX\x1b[1;2H⚠").as_str()), ("a⚠Yb", "aX\u{FE0F}b", "a⚠\u{FE0F}b"));
    assert_eq!((pen(&term(9, 1, "⚠\u{FE0F}"), 0, 0).marks, pen(&term(9, 1, "⚠\u{FE0F}\x1b[1;2HY"), 0, 0).marks), (WIDE, 0));
    // conhost writes only what is new, so a sign may come alone and much later
    assert_eq!(row(9, "a⚠ b\x1b[2;1Hx\x1b[1;3H\u{FE0F}"), "a⚠\u{FE0F}b");
    assert_eq!((row(9, "a⚠\u{FE0F}b\x1b[1;3H\x1b[X").as_str(), row(9, "a⚠\u{FE0F}b\x1b[1;3H\x1b[K").as_str(), row(9, "a⚠\u{FE0F}b\x1b[1;2H\x1b[1K").as_str()), ("a⚠ b", "a⚠", "  \u{FE0F}b"));
    // Moved apart and together, and out at the edge
    assert_eq!((row(9, "a⚠\u{FE0F}b\x1b[1;3H\x1b[@").as_str(), row(9, "a⚠\u{FE0F}b\x1b[1;3H\x1b[P").as_str(), row(4, "ab⚠\u{FE0F}\x1b[1;1H\x1b[@").as_str()), ("a⚠ \u{FE0F}b", "a⚠b", " ab⚠"));
    assert_eq!((row(9, "a⚠\u{FE0F}b\x1b[1;2H\x1b[4h⚖\u{FE0F}").as_str(), row(4, "ab漢\x1b[1;1H\x1b[4hx").as_str()), ("a⚖\u{FE0F}⚠\u{FE0F}b", "xab"));
    // Half of a picture in a family takes that one along
    assert_eq!(row(9, "👨\u{200D}👩\u{200D}x\x1b[1;5Hy"), "👨\u{200D} y\u{200D}x");
    // At the edge the sign goes to the next line, and a wide letter leaves a gap
    let t = term(3, 2, "ab⚠\u{FE0F}");
    assert_eq!((screen(&t)[0].as_str(), t.cursor()), ("ab⚠", (1, 1)));
    assert_eq!(screen(&term(3, 2, "abc\x1b[1;3H漢")), ["ab", "漢"]);
    // Again: the last one, which is the sign
    assert_eq!((term(9, 1, "⚠\u{FE0F}\x1b[2b").cursor(), term(9, 1, "漢\x1b[2b").cursor()), ((4, 0), (6, 0)));
    // What went up keeps its signs after a new start
    assert_eq!(term(9, 1, "⚠\u{FE0F}\r\nb\x1bc").plain(0).0, "⚠\u{FE0F}");
    // Too many on one: the cells are counted, the signs left out
    let t = term(40, 1, &format!("a{}b", "\u{301}".repeat(30)));
    assert_eq!((t.cursor(), cells(&t, 0)[0].0.chars().count()), ((32, 0), 13));
}
/// Random text at random places, always the same for a number
fn scribbles(round: u64, w: usize) -> Vec<String> {
    let mut d = monkey::Dice(round * 77 + 5);
    (0..100).map(|_| {
        let mut s = format!("\x1b[{};{}H", 1 + d.roll(6), 1 + d.roll(w));
        for _ in 0..1 + d.roll(6) { match d.roll(9) { 0 => s += &format!("\x1b[{}X", 1 + d.roll(4)), 1 => s += d.one(&["\x1b[K", "\x1b[1K", "\x1b[31m", "\x1b[m", "\x08", " "]), n if n < 5 => s += d.one(&COUNTED).0, _ => s += d.one(&["\u{FE0F}", "\u{200D}", "\u{301}", "⚠", "👩", "🏽", "漢", "ab", " "]) } }
        s
    }).collect()
}
/// The letters that are counted one by one: where there are any, and a few of the others
fn letters() -> impl Iterator<Item = char> { (0xA0..0x33500).chain((0x33500..0xE0000).step_by(977)).chain(0xE0000..0xE0200).chain((0xE0200..0x110000).step_by(977)).filter_map(char::from_u32) }
/// Asks the conhost of this Windows: where its cursor stands after each letter of Unicode and after each text above, and whether what it writes for us becomes the screen that it has itself.
/// To be run on a new version of Windows. `TWO` in vt.rs is what the first part finds.
#[test]
#[ignore = "takes a minute, only when Windows is new"]
fn as_conhost_counts() {
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::System::Console::*;
    const AGAIN: &str = "HYPER_COUNTS";
    const SIZES: [usize; 7] = [80, 9, 14, 40, 7, 23, 11];
    if let Ok(v) = std::env::var(AGAIN) {
        // The program in the console: writes, and notes where the cursor is. A window program like this one has to ask for the console.
        unsafe { AttachConsole(ATTACH_PARENT_PROCESS).unwrap(); }
        let (round, to) = v.split_once('|').unwrap();
        let round: usize = round.parse().unwrap();
        let file = std::fs::OpenOptions::new().read(true).write(true).open("CONOUT$").unwrap();
        let o = HANDLE(file.as_raw_handle());
        let write = |s: &str| unsafe { WriteConsoleW(o, &s.encode_utf16().collect::<Vec<_>>(), None, None).unwrap() };
        let at = || unsafe { let mut i = CONSOLE_SCREEN_BUFFER_INFO::default(); GetConsoleScreenBufferInfo(o, &mut i).unwrap(); format!("{} {}\n", i.dwCursorPosition.X, i.dwCursorPosition.Y) };
        unsafe { SetConsoleMode(o, ENABLE_PROCESSED_OUTPUT | ENABLE_WRAP_AT_EOL_OUTPUT | ENABLE_VIRTUAL_TERMINAL_PROCESSING).unwrap(); }
        let mut said = String::new();
        if round == 0 {
            for s in letters().map(|c| c.to_string()).chain(COUNTED.iter().map(|c| c.0.to_string())) { unsafe { SetConsoleCursorPosition(o, COORD::default()).unwrap(); } write("a"); write(&s); said += &at(); }
        } else {
            write("\x1b[2J");
            // With time between them, so that it paints many small pieces
            for s in scribbles(round as u64, SIZES[round]) { write(&s); std::thread::sleep(Duration::from_millis(18)); said += &at(); }
        }
        std::fs::write(format!("{to}.part"), said).unwrap();
        std::fs::rename(format!("{to}.part"), to).unwrap();
        // Or the test would report its end on the screen that is compared
        std::process::exit(0);
    }
    let mut wrong = vec![];
    for (round, w) in SIZES.into_iter().enumerate() {
        let to = std::env::temp_dir().join(format!("hyper-counts-{}-{round}", std::process::id()));
        let me = format!("cmd.exe /d /c start \"\" /b /wait \"{}\" --exact term::tests::as_conhost_counts --ignored --nocapture", std::env::current_exe().unwrap().display());
        let p = Pty::new(&me, "", &[(AGAIN, &format!("{round}|{}", to.display()))], (w, 20), HWND::default(), 0, 0, 0).unwrap();
        let (mut theirs, mut ours) = (Term::new(w, 20, 100), Term::new(w, 20, 100));
        let (begun, mut quiet) = (Instant::now(), Instant::now());
        while !to.exists() || quiet.elapsed().as_millis() < 400 { let d = p.inbox.take(); if !d.is_empty() { quiet = Instant::now(); theirs.feed(&d); } assert!(begun.elapsed().as_secs() < 180, "conhost does not come to an end: {:?}", screen(&theirs)); std::thread::sleep(Duration::from_millis(5)); }
        let said = std::fs::read_to_string(&to).unwrap();
        let _ = std::fs::remove_file(&to);
        if round == 0 {
            let mut n = said.lines().map(|l| l.strip_suffix(" 0").and_then(|x| x.parse::<usize>().ok()).unwrap() - 1);
            for c in letters() { let k = n.next().unwrap(); if k != wide(c) { wrong.push(format!("U+{:04X}: {k}, not {}", c as u32, wide(c))); } }
            for (s, want) in COUNTED { let k = n.next().unwrap(); if k != want { wrong.push(format!("{s:?}: {k}, not {want}")); } }
            assert!(n.next().is_none());
            continue;
        }
        for (s, at) in scribbles(round as u64, w).iter().zip(said.lines()) { ours.feed(s.as_bytes()); let (x, y) = ours.cursor(); if format!("{x} {y}") != at { wrong.push(format!("{w} wide, cursor after {s:?}: {at}, not {x} {y}")); } }
        for y in 0..20 { whole(&theirs, theirs.screen() + y); let (a, b) = (cells(&theirs, theirs.screen() + y), cells(&ours, ours.screen() + y)); if a != b { wrong.push(format!("{w} wide, line {y}:\n  {a:?}, not\n  {b:?}")); } }
    }
    assert!(wrong.is_empty(), "{} differences\n{}", wrong.len(), wrong.iter().take(40).cloned().collect::<Vec<_>>().join("\n"));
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
    // Questions about keys, colours and pixels. Windows leaves these to us.
    t.answer.clear();
    (t.real, t.px) = ([0, 0xFFFFFF], (9, 20));
    t.feed(b"\x1b[?u\x1b[>5u\x1b[?u\x1b[?1049h\x1b[?u\x1b[?1049l\x1b[=1;3u\x1b[?u\x1b[<9u\x1b[?996n\x1b[16t\x1b[14t\x1b[?2031h\x1b[?9001h\x1b[?2031$p");
    assert_eq!(String::from_utf8(std::mem::take(&mut t.answer)).unwrap(), "\x1b[?0u\x1b[?1u\x1b[?0u\x1b[?0u\x1b[?997;2n\x1b[6;20;9t\x1b[4;80;90t\x1b[?2031;1$y");
    t.feed(b"\x1b[>1u\x1bc");
    assert!(!t.kitty() && !t.looks && t.exact, "a reset by the program is not one by Windows");
    // The prompt of a shell ends what a program has left behind
    t.feed(b"\x1b[>1u\x1b[?1003h\x1b[?2026h\x1b]9;9;C:\\\x07");
    assert!(!t.kitty() && !t.holds && t.mouse == Mouse::Off);
    // What it does not know is read over whole
    assert_eq!(screen(&term(10, 1, "\x1bPq#0;2;0;0;0~~\x1b\\a\x1b_Gx=1;\x1b\\b\x1b[>4;2mc\x1b[?9001hd\x1b]777;x\x07e"))[0], "abcde");
}
/// Claude Code and others say in one of these ways that they wait for somebody
#[test]
fn calls_for_somebody() {
    for (s, rings) in [("\x07", true), ("\x1b]9;Claude needs you\x07", true), ("\x1b]9;3 files; done\x07", true), ("\x1b]777;notify;Claude;waits\x07", true), ("\x1b]99;i=1:p=body;waits\x1b\\", true), ("\x1b]99;;waits\x1b\\", true),
        ("\x1b]9;4;1;50\x07", false), ("\x1b]9;9;C:\\\x07", false), ("\x1b]9;\x07", false), ("\x1b]99;i=1:p=?;\x1b\\", false), ("\x1b]99;i=1:d=0;half\x1b\\", false), ("\x1b]99;i=1:p=close;\x1b\\", false), ("\x1b]0;title\x07", false)] { assert_eq!(term(9, 1, s).rings, rings, "{s:?}"); }
    for (s, want) in [("file:///C:/a%20b/%C3%A4", Some(r"C:\a b\ä")), ("file://PC/c/Users/x", Some(r"c:\Users\x")), ("file://PC/home/me", None), ("file:///C:/100%", Some(r"C:\100%"))] { assert_eq!(term(9, 1, &format!("\x1b]7;{s}\x07")).folder.as_deref(), want, "{s}"); }
}
#[test]
fn addresses_words_and_finding() {
    let t = term(60, 3, "see (https://a.example/x_(1)?q=2). and\r\n\x1b]8;;https://b.example\x1b\\here\x1b]8;;\x1b\\ or \x1b]8;;file:///c:/x.exe\x1b\\no\x1b]8;;\x1b\\\r\nC:\\Users\\me name Name");
    assert_eq!(t.address(0, 8), Some(("https://a.example/x_(1)?q=2".into(), ((0, 5), (0, 32)))));
    assert_eq!((t.address(0, 1), t.address(0, 32)), (None, None));
    assert_eq!((t.address(1, 2), t.address(1, 9)), (Some(("https://b.example".into(), ((1, 0), (1, 4)))), None));
    assert_eq!((t.word(2, 4), t.word(2, 11), t.word(9, 0)), ((0, 11), (11, 12), (0, 0)));
    assert_eq!((t.find("NAME"), t.find(""), t.find("nothing")), (vec![((2, 12), (2, 16)), ((2, 17), (2, 21))], vec![], vec![]));
}
/// Broken by the window, not by who wrote it
#[test]
fn text_goes_on_in_the_next_line() {
    let t = term(20, 6, "go https://a.example/one/two/three/four now\r\n│https://b.example/x│ İstanbul 漢字");
    let want = Some(("https://a.example/one/two/three/four".to_string(), ((0, 3), (1, 19))));
    assert_eq!((t.address(0, 5), t.address(1, 0), t.address(1, 18), t.address(1, 19), t.address(2, 0)), (want.clone(), want.clone(), want, None, None));
    assert_eq!(t.address(3, 4).map(|a| a.0).as_deref(), Some("https://b.example/x"));
    assert_eq!((t.find("example/ONE/two"), t.find("i\u{307}stanbul"), t.find("字")), (vec![((0, 13), (1, 8))], vec![((4, 2), (4, 10))], vec![((4, 13), (4, 15))]));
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
/// What a program says about its folder is looked at and goes into command lines of ours, so it can only be a folder on a drive of this PC
#[test]
fn a_folder_carries_no_command() {
    let long = format!(r"C:\{}", "a".repeat(40_000));
    for s in [r#"C:\x" -e calc "y"#, r"\\server\share", r"\\?\C:\x", "C:\\a\u{85}b", r"C:\a|b", "relative", "C:", &long] { assert_eq!(term(9, 1, &format!("\x1b]9;9;{s}\x07")).folder, None, "{s:.40}"); }
    assert_eq!(term(9, 1, "\x1b]7;file:///C:/a%22%20-e%20calc\x07").folder, None);
    // What was true before is not true any more
    assert_eq!(term(9, 1, "\x1b]9;9;C:\\\x07\x1b]9;9;\\\\server\\share\x07").folder, None);
}
/// Cheap to write and dear to keep: neither time nor memory run away, and what is new is still shown
#[test]
fn many_links_and_signs() {
    let b = Instant::now();
    let mut t = Term::new(120, 30, 100);
    for n in 0..150_000 { t.feed(format!("\x1b]8;;https://a.example/{n}\x07x\x1b]8;;\x07").as_bytes()); }
    t.feed(b"\x1b[H\x1b]8;;https://last.example\x07here\x1b]8;;\x07");
    assert_eq!(t.address(t.screen(), 1).map(|a| a.0).as_deref(), Some("https://last.example"));
    let sign = |n: u32| char::from_u32(0x300 + n % 0x70).unwrap();
    for n in 0..150_000 { t.feed(format!("a{}{}{}", sign(n), sign(n / 0x70), sign(n / 0x70 / 0x70)).as_bytes()); }
    t.feed("\x1b[H\x1b[2Je\u{301}\u{302}\u{303}".as_bytes());
    assert_eq!(screen(&t)[0], "e\u{301}\u{302}\u{303}");
    assert!(b.elapsed().as_secs() < 25, "{:?}", b.elapsed());
    // A few bytes with a large number
    for s in ["I", "Z", "b", "S", "T", "L", "M", "X", "@", "P", "E", "J"] { let b = Instant::now(); t.feed(format!("x\x1b[44m\x1b[16777215{s}").repeat(1500).as_bytes()); assert!(b.elapsed().as_secs() < 8, "{s}: {:?}", b.elapsed()); }
    let b = Instant::now();
    term(200, 60, "").feed("x\x1b[16777215b".repeat(80_000).as_bytes());
    assert!(b.elapsed().as_secs() < 12, "a megabyte of it took 24 s once, now {:?}", b.elapsed());
}
/// A program that was stopped may have asked for marks around a paste. The shell does not know them and would run each line.
#[test]
fn a_prompt_ends_what_was_left_on() {
    let t = term(9, 1, "\x1b[?2004h\x1b[?25l\x1b]9;9;C:\\\x07");
    assert!(!t.pastes && t.shown);
    // CAN and SUB end everything that is half done
    assert_eq!((screen(&term(9, 1, "\x1bPq12\x18ab"))[0].as_str(), screen(&term(9, 1, "\x1b]0;x\x1aab"))[0].as_str()), ("ab", "ab"));
}
#[test]
fn pasting_asks_first() {
    monkey::apart("termpaste");
    monkey::furnish(true, "dark");
    let h = made(1.0).unwrap();
    with(h, |v| {
        let id = still(v, "x");
        v.tabs.push(Tab { tree: Tree::One(id), at: id, rings: false });
        for (s, asks) in [("one", false), ("one\r\n", false), ("one\ntwo", true), ("one\rtwo", true), ("one\n\ntwo\n", true), ("one\u{2028}two", false)] { v.paste(s.into()); assert_eq!(!ask::asked().is_empty(), asks, "{s:?}"); }
    });
    win::close(h);
}
/// While somebody is asked about a tab, another one can end by itself
#[test]
fn closes_what_was_asked_for() {
    monkey::apart("termclose");
    monkey::furnish(true, "dark");
    let h = made(1.0).unwrap();
    with(h, |v| {
        for n in ["one", "two", "three"] { let id = still(v, n); v.tabs.push(Tab { tree: Tree::One(id), at: id, rings: false }); }
        let left = |v: &Window| v.tabs.iter().map(|t| v.seen(t.at).unwrap().title()).collect::<Vec<_>>();
        let two = v.of(1);
        v.drop_pane(v.tabs[0].at);
        v.shut_now(two);
        assert_eq!(left(v), ["three"]);
    });
    win::close(h);
}
/// Whatever a program writes, it neither stops nor grows without an end
#[test]
fn nonsense_does_no_harm() {
    let mut d = monkey::Dice(4711);
    let parts = ["\x1b[", "\x1b]", "\x1bP", "\x1b\\", ";", ":", "?", ">", "999999999999", "0", "1", "2", "7", "38", "48", "m", "H", "J", "K", "r", "L", "M", "P", "@", "X", "S", "T", "h", "l", "b", "1049", "漢", "e\u{301}", "👍", "\r\n", "\t", "\x08", "abc", "\x1bM", "\x1bD", "\x1b7", "\x1b8", "\x1bc", "\x07", "8;;https://x.y", "4;1;#112233", "g", "\x1b(0", "\u{200D}", "⚠\u{FE0F}", "\u{FE0F}", "👩", "\x1b[4h", "\x1b[4l"];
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
        for n in t.first()..t.first() + t.long() { whole(&t, n); t.plain(n); t.word(n, 0); t.address(n, 0); }
    }
}
#[test]
fn the_command_line() {
    let w = |l: &[&str]| wish(&l.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    assert_eq!(w(&[]), Wish::default());
    assert_eq!(w(&["-d", "C:\\\"", "-p", "Git Bash"]), Wish { folder: Some(r"C:\".into()), shell: Some("Git Bash".into()), command: None });
    assert_eq!((w(&["-e", "ping", "-n", "3"]).command.as_deref(), w(&[r"C:\Windows"]).folder.as_deref()), (Some("ping -n 3"), Some(r"C:\Windows")));
    // Each word arrives as it was, and a whole line may be one word
    assert_eq!(w(&["-e", "claude", "-p", "two words", r#"a "b" c:\"#, "", r"d:\e f\"]).command.as_deref(), Some(r#"claude -p "two words" "a \"b\" c:\\" "" "d:\e f\\""#));
    assert_eq!(w(&["-e", "cmd /c dir"]).command.as_deref(), Some("cmd /c dir"));
    assert_eq!((pty::parts(r#""C:\a b\c.exe" -x"#), pty::parts("claude"), pty::parts(" git log -1")), ((r"C:\a b\c.exe", " -x"), ("claude", ""), ("git", " log -1")));
    // A shell must not read anything else out of it
    for s in ["vim x", "claude $(whoami)", "claude a;b", "claude \"a b\"", "claude a\rb"] { assert_eq!(shells::assistant(s), None, "{s}"); }
}
/// A folder of its own that goes with the test
struct Here(std::path::PathBuf);
impl Here { fn new(name: &str) -> Here { let d = std::env::temp_dir().join(format!("hTerm {name} {}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); Here(d) } fn put(&self, name: &str, s: &str) { std::fs::write(self.0.join(name), s).unwrap(); } }
impl Drop for Here { fn drop(&mut self) { /* The shells in it need a moment to end */ for _ in 0..100 { if std::fs::remove_dir_all(&self.0).is_ok() || !self.0.exists() { return; } std::thread::sleep(Duration::from_millis(30)); } } }
#[test]
fn finds_programs_as_a_shell_does() {
    let d = Here::new("find");
    let at = d.0.display().to_string();
    // As npm does it
    for n in ["tool", "tool.cmd", "tool.ps1", "only.ps1", "none"] { d.put(n, ""); }
    let l = pty::find(&["tool", "tool.ps1", "only", "none", "cmd", "CMD.EXE"], &at);
    assert_eq!((l[0].clone(), l[1].clone(), l[2].clone(), l[3].clone()), (Some(d.0.join("tool.cmd")), Some(d.0.join("tool.ps1")), Some(d.0.join("only.ps1")), None));
    assert!(l[4..].iter().all(|p| p.as_ref().is_some_and(|p| p.is_absolute() && p.display().to_string().to_lowercase().ends_with(r"system32\cmd.exe"))), "{l:?}");
    assert_eq!((pty::whole("tool -a \"b c\"", &at), pty::whole("none", &at)), (Some(format!("\"{at}\\tool.cmd\" -a \"b c\"")), None));
    assert_eq!((pty::whole("only", &at), pty::whole(r"C:\x\y.exe -z", &at)), (Some(format!("\"{}\" -NoLogo -File \"{at}\\only.ps1\"", sys::system("powershell.exe").display())), Some(r"C:\x\y.exe -z".into())));
}
/// The program at the other end of the tests below: says in hex what comes out of its console. "k" asks for the keys of kitty, "q" ends it.
fn echo(set: u32, mut read: impl FnMut(HANDLE) -> String) {
    use windows::Win32::System::Console::*;
    if std::env::var("TERM_PROGRAM").as_deref() != Ok("hTerm") { return; }
    std::thread::spawn(|| { std::thread::sleep(Duration::from_secs(150)); std::process::exit(9); });
    // This program has windows, so it does not get the console by itself
    unsafe { AttachConsole(ATTACH_PARENT_PROCESS) }.unwrap();
    let open = |n: &str| std::fs::OpenOptions::new().read(true).write(true).open(n).unwrap();
    let (i, o) = (open("CONIN$"), open("CONOUT$"));
    let i = HANDLE(std::os::windows::io::AsRawHandle::as_raw_handle(&i));
    unsafe { SetConsoleMode(i, CONSOLE_MODE(set)) }.unwrap();
    let say = |s: &str| std::io::Write::write_all(&mut &o, s.as_bytes()).unwrap();
    say("\x1b[?2004h\x1b[?1004hready ");
    loop { let s = read(i); match s.as_str() { "6b" => say("\x1b[>1u(kitty)"), "71" => std::process::exit(0), s => say(&format!("<{s}>")) } }
}
#[test]
#[ignore = "started by keys_arrive"]
fn echo_bytes() { echo(0x200, |i| { let (mut b, mut n) = ([0u8; 256], 0); unsafe { windows::Win32::Storage::FileSystem::ReadFile(i, Some(&mut b), Some(&mut n), None) }.unwrap(); b[..n as usize].iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(" ") }); }
#[test]
#[ignore = "started by keys_arrive"]
fn echo_keys() {
    use windows::Win32::System::Console::*;
    echo(8, |i| loop {
        let (mut r, mut n) = ([INPUT_RECORD::default()], 0);
        unsafe { ReadConsoleInputW(i, &mut r, &mut n) }.unwrap();
        let k = unsafe { r[0].Event.KeyEvent };
        // Ctrl and the others come by themselves as well
        if r[0].EventType as u32 == KEY_EVENT && k.bKeyDown.as_bool() && !(0x10..=0x12).contains(&k.wVirtualKeyCode) { let c = unsafe { k.uChar.UnicodeChar }; if k.dwControlKeyState == 0 && c > 0x60 { return format!("{c:02x}"); } return format!("{:02x} {c:02x} {:x}", k.wVirtualKeyCode, k.dwControlKeyState); }
    });
}
fn other_end(name: &str) -> String { format!("cmd.exe /d /c \"\"{}\" term::tests::{name} --ignored --exact\"", std::env::current_exe().unwrap().display()) }
/// The way of each key through the console of Windows, to programs that read bytes (Claude Code, vim, everything in WSL) and to those that read keys (Codex, PowerShell)
#[test]
fn keys_arrive() {
    let w = |s: &str| With { shift: s.contains('s'), alt: s.contains('a'), ctrl: s.contains('c') };
    let table = [(VK_RETURN, "", "0d", "0d 0d 0"), (VK_RETURN, "s", "0a", "0d 0a 10"), (VK_RETURN, "c", "0a", "0d 0a 8"), (VK_RETURN, "a", "1b 0d", "0d 0d 2"), (VK_BACK, "", "7f", "08 08 0"), (VK_BACK, "c", "08", "08 7f 8"), (VK_BACK, "a", "1b 7f", "08 08 2"), (VK_ESCAPE, "", "1b", "1b 1b 0"),
        (VK_TAB, "s", "1b 5b 5a", "09 09 10"), (VK_C, "c", "03", "43 03 8"), (VK_P, "cs", "10", "50 10 18"), (VK_V, "ca", "1b 16", "56 00 a"), (VK_UP, "", "1b 5b 41", "26 00 100"), (VK_LEFT, "c", "1b 5b 31 3b 35 44", "25 00 108"), (VK_DELETE, "", "1b 5b 33 7e", "2e 00 100"), (VK_F1, "", "1b 4f 50", "70 00 0"), (VK_OEM_MINUS, "cs", "1f", "bd 1f 18")];
    for (name, n) in [("echo_bytes", 0), ("echo_keys", 1)] {
        let p = Pty::new(&pty::whole(&other_end(name), "").unwrap(), "", &[("TERM_PROGRAM", "hTerm")], (200, 50), HWND::default(), SAID, ENDS, 1).unwrap();
        let t = std::cell::RefCell::new(Term::new(200, 50, 100));
        let b = std::cell::Cell::new(Instant::now());
        let says = |what: &str| { b.set(Instant::now()); until(what, || { let mut t = t.borrow_mut(); t.feed(&p.inbox.take()); let s = t.text((t.first(), 0), (t.screen() + 50, 0), false).replace("\r\n", ""); assert!(b.get().elapsed().as_secs() < 30, "{name}: {what} is not in {s}"); s.contains(what) }) };
        says("ready");
        if !t.borrow().exact { return println!("this Windows does not ask for whole keys"); }
        for (k, with, bytes, keys) in table { t.borrow_mut().feed(b"\x1b[2J\x1b[3J\x1b[H"); p.send(keys::key(k, w(with), &t.borrow()).unwrap()); says(&format!("<{}>", [bytes, keys][n])); }
        // Alt and a letter, as `char` sends it
        p.send("\x1bv");
        says(["<1b 76>", "<56 76 2>"][n]);
        if n == 1 { continue; }
        // Whole, in one piece and without Enter
        p.send(keys::paste("a\nb", &t.borrow()));
        says("<61 0d 62 1b 5b 32 30 31 7e>");
        p.send("k");
        says("(kitty)");
        until("kitty", || { t.borrow_mut().feed(&p.inbox.take()); t.borrow().kitty() });
        for (k, with, want) in [(VK_RETURN, "s", "1b 5b 31 33 3b 32 75"), (VK_RETURN, "", "0d"), (VK_ESCAPE, "", "1b 5b 32 37 75"), (VK_V, "a", "1b 5b 31 31 38 3b 33 75")] { p.send(keys::key(k, w(with), &t.borrow()).unwrap()); says(&format!("<{want}>")); }
    }
}

fn until(what: &str, mut f: impl FnMut() -> bool) { let t = Instant::now(); while !f() { monkey::pump(10); assert!(t.elapsed().as_secs() < 40, "{what} does not come"); } }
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
/// What somebody meets who starts programs in it
#[test]
fn programs_begin_and_end() {
    monkey::apart("termruns");
    monkey::furnish(true, "dark");
    let d = Here::new("runs");
    d.put("say it.cmd", "@echo first %1 second %2\r\n@exit /b 7\r\n");
    // Of the session that has started us. Ctrl + C may be off there as well.
    unsafe { std::env::set_var("CLAUDECODE", "1"); let _ = windows::Win32::System::Console::SetConsoleCtrlHandler(None, true); }
    let h = made(1.0).unwrap();
    let run = |s: &str| { let s = s.to_string(); let at = d.0.display().to_string(); with(h, move |v| { let c = cmd(v); v.open(c, Some(&at), Some(s)); }); };
    let ended = || { let mut e = None; with(h, |v| e = v.seen(v.at()).and_then(|p| p.ended)); e };
    run("no-such-program-at-all --x");
    assert!(text(h).contains("no-such-program-at-all was not found") && text(h).contains("Enter tries it again") && ended().is_some(), "{}", text(h));
    with(h, |v| { assert_eq!(v.seen(v.at()).unwrap().title(), "no-such-program-at-all"); v.key(VK_RETURN); });
    assert_eq!(text(h).matches("was not found").count(), 2);
    run(&wish(&["-e", "say it.cmd", "a b", "c"].map(String::from)).command.unwrap());
    until("the script", || text(h).contains("first \"a b\" second c") && text(h).contains("[say it has ended with 7. Enter starts it again"));
    // Without a trace of what it had switched on, and Enter is Enter again
    with(h, |v| { assert!(!v.seen(v.at()).unwrap().term.exact); v.key(VK_RETURN); });
    until("the second run", || text(h).matches("has ended with 7").count() == 2);
    run("cmd /d /k set");
    until("the variables", || text(h).contains("windir="));
    let s = text(h);
    assert!(s.contains("TERM=xterm-256color") && s.contains("TERM_PROGRAM=hTerm") && s.contains("COLORTERM=truecolor") && s.contains("COLORFGBG=15;0") && !s.contains("CLAUDECODE") && !s.contains("WT_SESSION"), "{s}");
    // Everything in the PATH of the user, also what came there after we began
    let path = s.replace("\r\n", "").to_lowercase();
    for p in sys::reg::string(sys::reg::Root::User, "Environment", "Path").unwrap_or_default().split(';').filter(|p| !p.is_empty()) { assert!(path.contains(&crate::tasks::expand(p).to_lowercase()), "{p}"); }
    run("ping -n 60 127.0.0.1");
    until("the first answer", || text(h).matches("127.0.0.1").count() > 1);
    // Nobody closes it without a question, also when there is no shell around it
    with(h, |v| assert_eq!(v.runs(&[v.at()]), ["ping"]));
    let mut n = 0;
    with(h, |v| { n = v.panes.len(); let d = keys::key(VK_C, With { ctrl: true, ..Default::default() }, &v.seen(v.at()).unwrap().term).unwrap(); v.send(d); });
    until("the end by Ctrl + C", || { let mut now = n; with(h, |v| now = v.panes.len()); now < n || ended().is_some() });
    // An assistant leaves its shell behind
    with(h, |v| { let c = cmd(v); v.assist("echo it^ runs", c, Some(r"C:\Windows"), false); });
    until("the assistant", || text(h).contains("\r\nit runs"));
    assert_eq!(ended(), None);
    // Another tab in front is as good as another window
    with(h, |v| { let c = cmd(v); v.open(c, None, Some(other_end("echo_bytes"))); });
    until("the program", || text(h).contains("ready"));
    with(h, |v| { let n = v.now; v.show(0); v.show(n); });
    until("both", || text(h).contains("<1b 5b 4f>") && text(h).contains("<1b 5b 49>"));
    with(h, |v| v.panes.clear());
    win::close(h);
}
/// A build log of 200,000 lines: the window goes on answering while it comes, also while somebody pulls at it, and the last line is there when the program ends with an error
#[test]
fn a_long_log() {
    monkey::apart("termlog");
    monkey::furnish(true, "dark");
    let d = Here::new("log");
    d.put("log.txt", &(1..=200_000).map(|n| format!("step {n} of the build, with a few words behind it\r\n")).collect::<String>());
    for pulls in [false, true] {
        let h = made(1.0).unwrap();
        with(h, |v| { let c = cmd(v); v.open(c, Some(&d.0.display().to_string()), Some("cmd.exe /d /c type log.txt & exit 3".into())); });
        win::timer(h, 77, 20);
        // Output must not hold up the rest: a timer comes in time, or, on a busy PC, at least after a few pieces
        let (b, mut last, mut late, mut n, mut pieces, mut most) = (Instant::now(), Instant::now(), Duration::ZERO, 0, 0, 0);
        loop {
            let mut m = MSG::default();
            if !unsafe { PeekMessageW(&mut m, None, 0, 0, PM_REMOVE) }.as_bool() { let mut e = None; with(h, |v| e = v.panes[0].ended); if e.is_some() { break; } std::thread::sleep(Duration::from_millis(1)); continue; }
            if m.message == WM_TIMER && m.wParam.0 == 77 {
                (late, last, n, most, pieces) = (late.max(last.elapsed()), Instant::now(), n + 1, most.max(pieces), 0);
                if pulls && n % 4 == 0 { unsafe { let _ = SetWindowPos(h, None, 0, 0, 600 + n * 37 % 700, 300 + n * 23 % 500, SWP_NOZORDER | SWP_NOMOVE | SWP_NOACTIVATE); } }
            }
            if m.message == SAID { pieces += 1; }
            unsafe { DispatchMessageW(&m); }
            assert!(b.elapsed().as_secs() < 240, "it does not come to an end");
        }
        let s = text(h);
        println!("pulls {pulls}: {:?}, a timer at most {late:?} late and after {most} pieces, {} lines kept", b.elapsed(), s.lines().count());
        assert!(n > 5 && (late.as_millis() < 300 || most < 40), "{late:?} and {most} pieces between two of {n} timers");
        assert!(s.contains("step 200000 of the build, with a few words behind it\r\n\r\n[cmd has ended with 3"), "{}", &s[s.len().saturating_sub(300)..]);
        if !pulls { let l: Vec<u32> = s.lines().filter_map(|l| l.strip_prefix("step ")?.split(' ').next()?.parse().ok()).collect(); assert!(l.len() > 9_900 && l.windows(2).all(|w| w[0] + 1 == w[1]), "{} lines, and some are missing", l.len()); }
        win::close(h);
    }
}
/// Whatever is on the screen can be drawn, marked, found and copied
#[test]
fn nonsense_is_drawn() {
    monkey::apart("termodd");
    monkey::furnish(true, "dark");
    let h = made(1.0).unwrap();
    with(h, |v| {
        let id = still(v, "x");
        v.tabs.push(Tab { tree: Tree::One(id), at: id, rings: false });
        let mut d = monkey::Dice(99);
        for round in 0..60 {
            let raw: Vec<u8> = (0..3000).map(|_| if d.roll(6) == 0 { *b"\x1b[]P;:?0123456789mHJKrLMSThlbX@\x07\x18".get(d.roll(37)).unwrap_or(&27) } else { d.roll(256) as u8 }).collect();
            let place = |d: &mut monkey::Dice, t: &Term| (t.first() + d.roll(t.long() + 3), d.roll(300));
            let p = &mut v.panes[0];
            p.term.feed(&raw);
            let (a, b) = (place(&mut d, &p.term), place(&mut d, &p.term));
            (p.marked, p.up) = (Some(Marked { a, b, block: round % 3 == 0 }), d.roll(40));
            let _ = (p.term.text(a, b, round % 2 == 0), p.term.address(a.0, a.1), p.term.word(b.0, b.1));
            v.finds = Some(Finds { what: Field::default(), l: v.panes[0].term.find("m"), at: d.roll(9), old: false });
            v.paint();
        }
    });
    win::close(h);
}
/// Windows breaks long lines again at another width and tells us only of those that are still on the screen
#[test]
fn narrow_keeps_every_line() {
    let run = pty::whole("cmd.exe /d /q /c \"(for /l %i in (1,1,40) do @echo line-%i- with some words that go on for quite a while so that it takes more than half of the width) & pause\"", "").unwrap();
    let p = Pty::new(&run, "", &[], (130, 20), HWND::default(), SAID, ENDS, 1).unwrap();
    let mut t = Term::new(130, 20, 1000);
    // Until nothing more comes
    let settle = |t: &mut Term| { let (mut some, mut quiet) = (false, 0); until("the picture", || { let d = p.inbox.take(); (some, quiet) = if d.is_empty() { (some, quiet + 1) } else { (true, 0) }; t.feed(&d); some && quiet > 25 }); };
    settle(&mut t);
    for (w, h) in [(130, 20), (60, 20), (130, 20), (70, 9), (100, 30)] {
        if (w, h) != (t.w, t.h) { resize(&mut t, w, h); p.resize(w, h); settle(&mut t); }
        let s = t.text((t.first(), 0), (t.screen() + h, 0), false);
        for n in 1..=40 { assert!(s.contains(&format!("line-{n}- with some words")), "{w} x {h}: line {n} is lost\n{s}"); }
    }
}
#[test]
fn little_steps_and_late_pictures() {
    monkey::apart("termsteps");
    monkey::furnish(true, "dark");
    let h = made(1.0).unwrap();
    with(h, |v| {
        let id = still(v, "x");
        v.tabs.push(Tab { tree: Tree::One(id), at: id, rings: false });
        v.paint();
        // A quarter of a step four times is one step
        for _ in 0..4 { v.hear(WM_MOUSEWHEEL, WPARAM(30 << 16), LPARAM(5000 << 16 | 5000)); }
        assert_eq!(v.panes[0].up, 3);
        v.panes[0].term.feed(b"\x1b[?2026h");
        v.painted = Instant::now() - Duration::from_millis(50);
        v.soon(120);
        assert!(v.waits, "for the end of the picture");
        v.soon(0);
        assert!(!v.waits, "it has come");
        // Where a picture is dear, there are fewer of them, but never for somebody who types
        (v.cost, v.typed) = (9.0, Instant::now() - Duration::from_secs(3));
        assert_eq!(v.gap(), 54);
        (v.painted, v.waits) = (Instant::now() - Duration::from_millis(30), false);
        v.soon(0);
        assert!(v.waits);
        v.typed = Instant::now();
        v.soon(0);
        assert!(!v.waits && v.gap() == 15);
        // One that never ends holds nobody up
        v.hear(WM_TIMER, WPARAM(PAINT), LPARAM(0));
        assert!(!v.panes[0].term.holds);
        assert!(v.hear(WM_SYSCOMMAND, WPARAM(SC_KEYMENU as usize), LPARAM(0)).is_some() && v.hear(WM_SYSCOMMAND, WPARAM(SC_KEYMENU as usize), LPARAM(32)).is_none());
        // What is installed stands below the shells
        v.act(Hit::More);
    });
    let l = menu::lines();
    for (name, _) in shells::assistants() { assert!(l.contains(&name.to_string()), "{name}: {l:?}"); }
    win::close(unsafe { FindWindowW(windows::core::w!("Hyper.Menu"), None) }.unwrap());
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
                for n in 0..14 { let id = still(v, monkey::ODD[n % 12]); v.tabs.push(Tab { tree: Tree::One(id), at: id, rings: n % 3 == 0 }); }
                for step in 0..4 {
                    v.now = [0, 7, 13, 5][step];
                    match step { 1 => v.find_begin(), 3 => { v.toast = Some(monkey::ODD[9].into()); } _ => {} }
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
    v.panes.push(Pane { id, shell, command: None, began: None, term, pty: None, up: 0, marked: None, ended: None, ends: None, left: Default::default(), seen: true });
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
            with(h, |v| while v.tabs.len() < 3 { let (a, b) = (still(v, "one"), still(v, "two")); v.tabs.push(Tab { tree: Tree::Two { beside: v.tabs.len() == 1, part: 0.4, a: Box::new(Tree::One(a)), b: Box::new(Tree::One(b)) }, at: a, rings: false }); v.show(0); });
            monkey::play(h, (w, hh), (seed * 100 + round) as u64 + 9, 80);
        }
        if unsafe { IsWindow(Some(h)) }.as_bool() { win::close(h); }
    }
}
/// Cells of a text without marks, as programs count them: a sign with U+FE0F behind it is a picture, two cells wide
fn counted(s: &str) -> usize { let (mut last, mut n) = (0, 0); for c in s.chars() { if c == '\u{FE0F}' { n += 2 - last; last = 2; } else if vt::wide(c) > 0 { last = vt::wide(c); n += last; } } n }
/// A screen as a coding agent draws it, for a width in cells. Made up from the first to the last word.
fn agent(w: usize, dark: bool) -> String {
    let [asks, old, new, name, rule] = if dark { ["55;55;55", "122;41;54", "34;92;43", "177;185;249", "136;136;136"] } else { ["240;240;240", "255;215;213", "214;240;219", "87;105;247", "153;153;153"] };
    let mut o = String::from("\x1b[?25l\x1b[H");
    let edge = "\x1b[38;2;215;119;87m";
    let title = " Orbit Agent v3.2 ";
    o += &format!("{edge}╭───{title}{}╮\x1b[0m\r\n", "─".repeat(w - 5 - counted(title)));
    for (ink, l) in [("1", "Good evening, Mira"), ("2", "~/planets/orbit · main · 3 files changed"), ("", "⚠️ Two packages are older than a year"), ("", "🔥 The tests ran 3x faster than last week"), ("2", "Tip: press ? to see every shortcut")] { o += &format!("{edge}│\x1b[0m  \x1b[{ink}m{l}\x1b[0m{}{edge}│\x1b[0m\r\n", " ".repeat(w - 4 - counted(l))); }
    o += &format!("{edge}╰{}╯\x1b[0m\r\n\r\n", "─".repeat(w - 2));
    let asked = "❯ Let the moon keep its distance, and tell me what changed";
    o += &format!("\x1b[48;2;{asks}m{asked}{}\x1b[0m\r\n\r\n", " ".repeat(w - counted(asked)));
    o += &format!("● The angle grew by a fixed step, so the moon drifted. It now follows \x1b[3mthe real speed\x1b[23m of \x1b[38;2;{name}morbit.rs\x1b[0m.\r\n\r\n");
    o += "\x1b[38;2;78;186;101m●\x1b[0m \x1b[1mUpdate\x1b[0m(src/moon.rs)\r\n  \x1b[2m⎿  Added \x1b[22;1m2\x1b[22;2m lines, removed \x1b[22;1m1\x1b[22;2m line\x1b[0m\r\n";
    for (n, mark, back, l) in [(41, ' ', "", "fn rises(&mut self, dt: f32) {"), (42, '-', old, "    self.angle += 1.0;"), (42, '+', new, "    self.angle += self.speed * dt;"), (43, '+', new, "    self.angle %= TAU;"), (44, ' ', "", "}")] {
        let l = format!("{n} {mark} {l}");
        let back = if back.is_empty() { String::new() } else { format!("48;2;{back}") };
        o += &format!("     \x1b[{back}m{l}{}\x1b[0m\r\n", " ".repeat(w - 7 - counted(&l)));
    }
    o += "\r\n┌────────────┬────────┬─────────┐   \x1b[32m✔\x1b[0m built  \x1b[31m✗\x1b[0m failed  \x1b[33m⚠\x1b[0m old  ⚙ busy  ☐ open  ☑ done  ◆ ◇ ★ ☀ ♥ → ⏺ ⏸\r\n│ Body       │   Mass │ Period  │   月は地球の周りを回る · 달은 지구를 돈다 · 🌍🚀👩‍🚀 ❤️ ✅ 1️⃣\r\n├────────────┼────────┼─────────┤   \x1b[4munderlined\x1b[0m \x1b[9mstruck\x1b[0m \x1b[3mslanted\x1b[0m \x1b[1;3mboth\x1b[0m \x1b[7m turned \x1b[0m \x1b[2;7m and dim \x1b[0m \x1b[4;36mhttps://orbit.example\x1b[0m\r\n│ Moon       │ 7.3e22 │ 27.3 d  │   \x1b[32m████████████▌\x1b[90m░░░░░░░\x1b[0m 62 %  \x1b[36m▁▂▃▄▅▆▇█▇▆▅▄▃▂▁\x1b[0m  \x1b[7m \u{E0A0} main \x1b[0m\u{E0B0}\u{E0B1} \u{F07C} \u{E7A8}\r\n└────────────┴────────┴─────────┘   ";
    for n in 0..16 { o += &format!("\x1b[{}m██", if n < 8 { 30 + n } else { 82 + n }); }
    o += "\x1b[0m\r\n\r\n\x1b[38;2;215;119;87m✻ Thinking…\x1b[0m \x1b[2m(12s · ↑ 1.2k tokens · esc to interrupt)\x1b[0m\r\n\r\n";
    let line = format!("\x1b[38;2;{rule}m{}\x1b[0m\r\n", "─".repeat(w));
    o + &line + "❯ \x1b[7mT\x1b[0m\x1b[2mry \"why does the tide rise twice a day\"\x1b[0m\r\n" + &line + "  \x1b[38;2;255;193;7m⏵⏵ auto mode on\x1b[0m \x1b[2m(shift+tab to cycle)\x1b[0m"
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
    for what in ["usual words", "not there"] { let b = Instant::now(); println!("{what}: {} found in {:?}", t.find(what).len(), b.elapsed()); }
    let h = made(1.0).unwrap();
    unsafe { let _ = SetWindowPos(h, None, 0, 0, 1200, 760, SWP_NOZORDER | SWP_NOMOVE | SWP_NOACTIVATE); }
    with(h, |v| {
        let id = still(v, "x");
        v.tabs.push(Tab { tree: Tree::One(id), at: id, rings: false });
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
        let (w, h) = (v.panes[0].term.w, v.panes[0].term.h);
        v.panes[0].term.feed(format!("\x1b[m\x1b[2J{}", agent(w, true)).as_bytes());
        v.paint();
        let b = Instant::now();
        for _ in 0..50 { v.paint(); }
        println!("a coding agent, the same again: {:.2} ms", b.elapsed().as_secs_f64() * 20.0);
        let b = Instant::now();
        for n in 0..50 { v.panes[0].term.feed(format!("\x1b[{h};1H\r\n\x1b[2m{n}\x1b[0m \x1b[32m✔\x1b[0m one more line · of the agent {}", n * 7).as_bytes()); v.paint(); }
        println!("a coding agent, that scrolls: {:.2} ms", b.elapsed().as_secs_f64() * 20.0);
        let b = Instant::now();
        for n in 0..50 { let mut s = String::from("\x1b[H"); for y in 0..h { for x in 0..w / 8 { s.push_str(&format!("\x1b[38;5;{}mword{:03} ", 17 + (x * 7 + y * 5 + n) % 200, (x * y + n) % 1000)); } if y + 1 < h { s.push_str("\r\n"); } } v.panes[0].term.feed(s.as_bytes()); v.paint(); }
        println!("a full screen of coloured words, all new: {:.2} ms", b.elapsed().as_secs_f64() * 20.0);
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
            for s in &v.shells { for px in [16, 20, 24] { shell::icon_now(&s.icon, px); } }
            let (a, b, c) = (still(v, "PowerShell"), still(v, "monitor"), still(v, "npm run dev"));
            for p in &mut v.panes { p.term.feed(b"\x1b[3J\x1b[2J\x1b[3J\x1b[H"); }
            let git = "\x1b[34mD:\\Projects\\planet\x1b[0m \x1b[90mmain\x1b[0m\r\n\x1b[32m>\x1b[0m git status\r\nOn branch main\r\nChanges not staged for commit:\r\n  \x1b[31mmodified:   src/orbit.rs\x1b[0m\r\n  \x1b[31mmodified:   README.md\x1b[0m\r\n\r\n\x1b[34mD:\\Projects\\planet\x1b[0m \x1b[90mmain\x1b[0m\r\n\x1b[32m>\x1b[0m cargo test\r\n\x1b[1;32m   Compiling\x1b[0m planet v0.4.0\r\n\x1b[1;32m    Finished\x1b[0m test profile in 3.41s\r\n\x1b[1;32m     Running\x1b[0m unittests src/lib.rs\r\n\r\ntest orbit::closes_after_a_year ... \x1b[32mok\x1b[0m\r\ntest orbit::keeps_its_distance ... \x1b[32mok\x1b[0m\r\ntest moon::rises ... \x1b[32mok\x1b[0m\r\n\r\ntest result: \x1b[32mok\x1b[0m. 3 passed; 0 failed\r\n\r\n\x1b[34mD:\\Projects\\planet\x1b[0m \x1b[90mmain\x1b[0m\r\n\x1b[32m>\x1b[0m ";
            v.pane(a).unwrap().term.feed(git.as_bytes());
            let mut top = String::from("\x1b[?25l\x1b[36m╭─ cpu ───────────────────────────╮\x1b[0m\r\n");
            for n in 0..6 { let k = [22, 9, 14, 5, 27, 11][n]; top.push_str(&format!("\x1b[36m│\x1b[0m {n} \x1b[3{}m{}\x1b[90m{}\x1b[0m \x1b[36m│\x1b[0m\r\n", if k > 20 { 1 } else if k > 12 { 3 } else { 2 }, "█".repeat(k), "░".repeat(29 - k))); }
            top.push_str("\x1b[36m╰─────────────────────────────────╯\x1b[0m\r\n\x1b[35m⡀⣀⣄⣤⣦⣶⣷⣿⣷⣶⣤⣀⡀⣀⣠⣴⣾⣿⣿⣶⣤⣄⣀⡀⢀⣀⣤⣶⣿⣿⣶⣤⣀\x1b[0m");
            v.pane(b).unwrap().term.feed(top.as_bytes());
            v.pane(c).unwrap().term.feed("\x1b[32m➜\x1b[0m  Local:   \x1b[36mhttp://localhost:5173/\x1b[0m\r\n\x1b[32m➜\x1b[0m  Network: \x1b[90muse --host to expose\x1b[0m\r\n\r\n\x1b[90m21:48:10\x1b[0m \x1b[33mpage reload\x1b[0m src/moon.ts".as_bytes());
            v.tabs = vec![Tab { tree: Tree::Two { beside: true, part: 0.56, a: Box::new(Tree::One(a)), b: Box::new(Tree::Two { beside: false, part: 0.52, a: Box::new(Tree::One(b)), b: Box::new(Tree::One(c)) }) }, at: a, rings: false }];
            for n in ["Ubuntu", "Command Prompt"] { let id = still(v, n); v.tabs.push(Tab { tree: Tree::One(id), at: id, rings: n == "Ubuntu" }); }
            for p in &mut v.panes { p.pty = None; }
            v.paint();
            v.surface.save(&format!("term-{theme}{colours}.bmp"));
            v.now = 1;
            v.find_begin();
            for c in "text 5".chars() { v.finds.as_mut().unwrap().what.char(c as u32); }
            v.look(true);
            v.paint();
            v.surface.save(&format!("term-find-{theme}{colours}.bmp"));
            v.finds = None;
            // Somebody reads further up, has marked something, and points at a tab
            let id = v.tabs[1].at;
            if let Some(p) = v.pane(id) { p.up = 9; p.term.progress = Some(60); p.marked = Some(Marked { a: (30, 5), b: (33, 20), block: false }); }
            (v.toast, v.hover) = (Some("A program has copied something".into()), Some(Hit::Shut(2)));
            v.paint();
            v.surface.save(&format!("term-marked-{theme}{colours}.bmp"));
            (v.toast, v.hover, v.now) = (None, Some(Hit::Edge(1)), 0);
            v.hover = None;
            // As a coding agent, on screens of several kinds
            v.tabs.truncate(1);
            let id = still(v, "✳ Let the moon keep its distance");
            v.tabs.insert(0, Tab { tree: Tree::One(id), at: id, rings: false });
            v.now = 0;
            for scale in [1.0, 1.25, 1.5] {
                v.surface.size((980.0 * scale) as i32, (680.0 * scale) as i32);
                (v.scale, v.w, v.h, v.cell) = (scale, 980.0, 680.0, grid(v.letters, scale));
                v.fit();
                let w = v.pane(id).unwrap().term.w;
                v.pane(id).unwrap().term.feed(format!("\x1b[m\x1b[2J{}", agent(w, theme == "dark")).as_bytes());
                v.paint();
                v.surface.save(&format!("term-agent-{theme}{colours}-{}.bmp", scale * 100.0));
            }
        });
        win::close(h);
    }
    let _ = Duration::ZERO;
}
