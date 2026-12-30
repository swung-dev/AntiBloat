use super::*;
use crate::monkey;
use std::time::Instant;
use work::{hex, pulled};

fn window(art: Art) -> HWND { let mut c = (*cfg()).clone(); c.paint = Painter::default(); config::wear(c); let h = made(art, None, 1.0).unwrap(); unsafe { let _ = SetWindowPos(h, None, 0, 0, 1180, 760, SWP_NOZORDER | SWP_NOMOVE | SWP_NOACTIVATE); } h }
/// Draws from one point of the picture to another
fn drag(h: HWND, a: (f32, f32), b: (f32, f32)) {
    let mut p = [0; 3];
    with(h, |v| p = [a, ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0), b].map(|q| { let o = v.off(q); (o.1.round() as isize) << 16 | o.0.round() as isize }));
    for (m, l) in [(WM_LBUTTONDOWN, p[0]), (WM_MOUSEMOVE, p[1]), (WM_MOUSEMOVE, p[2]), (WM_LBUTTONUP, p[2])] { unsafe { SendMessageW(h, m, Some(WPARAM(1)), Some(LPARAM(l))); } }
}
fn key(h: HWND, k: VIRTUAL_KEY) { unsafe { SendMessageW(h, WM_KEYDOWN, Some(WPARAM(k.0 as usize)), Some(LPARAM(0))); } }
fn at(v: &Window, x: usize, y: usize) -> u32 { v.art.all[y * v.art.w + x] }

#[test]
fn draws_and_takes_back() {
    monkey::apart("paint");
    monkey::furnish(true, "dark");
    monkey::no_keys();
    let h = window(blank(200, 100, true));
    let red = 0xFFFF0000;
    with(h, |v| { v.zoom_to(3.0, (400.0, 400.0)); v.mid = (100.0, 50.0); v.set_colour(red); v.o.hard = 100; });
    drag(h, (20.0, 50.0), (180.0, 50.0));
    with(h, |v| { assert_eq!((at(v, 100, 50), at(v, 100, 80), v.art.steps().0), (red, 0xFFFFFFFF, Some("Brush"))); v.act(Hit::Back); assert!(at(v, 100, 50) == 0xFFFFFFFF); v.act(Hit::Again); assert_eq!(at(v, 100, 50), red); });
    // Inside a selection only
    with(h, |v| v.wield_for_test(Tool::Box));
    drag(h, (50.0, 0.0), (100.0, 100.0));
    with(h, |v| { assert_eq!(v.art.selected(), Area::new(50, 0, 50, 100)); v.set_colour(0xFF0000FF); });
    key(h, VK_BACK);
    with(h, |v| { assert_eq!((at(v, 49, 10), at(v, 50, 10), at(v, 99, 99), at(v, 100, 10)), (0xFFFFFFFF, 0xFF0000FF, 0xFF0000FF, 0xFFFFFFFF)); v.wield_for_test(Tool::Move); });
    // What is selected moves, and one step brings it back. The handles are where the piece is.
    let lit = |v: &mut Window, p: (f32, f32)| { let o = v.off(p); let w = v.surface.w as usize; v.surface.dots()[o.1 as usize * w + o.0 as usize] & 0xFFFFFF };
    drag(h, (75.0, 50.0), (125.0, 50.0));
    with(h, |v| { assert!(v.float.is_some()); assert_eq!((at(v, 60, 10), at(v, 110, 10)), (0, 0xFF0000FF)); v.paint(); assert_eq!((lit(v, (150.0, 50.0)), lit(v, (140.0, 40.0))), (0xFFFFFF, 0x0000FF)); });
    key(h, VK_RETURN);
    with(h, |v| { assert!(v.float.is_none() && at(v, 110, 10) == 0xFF0000FF); v.act(Hit::Back); assert_eq!((at(v, 60, 10), at(v, 110, 10)), (0xFF0000FF, 0xFFFFFFFF)); assert_eq!(v.art.selected(), Area::new(50, 0, 50, 100), "the selection is back as well"); });
    key(h, VK_ESCAPE);
    with(h, |v| { assert!(v.art.mask.is_none()); v.wield_for_test(Tool::Shape); v.o.fill = 1; v.set_colour(0xFF00FF00); });
    drag(h, (10.0, 10.0), (40.0, 40.0));
    with(h, |v| { assert_eq!((at(v, 25, 25), at(v, 45, 25)), (0xFF00FF00, 0xFFFFFFFF)); v.wield_for_test(Tool::Crop); });
    drag(h, (10.0, 10.0), (60.0, 40.0));
    key(h, VK_RETURN);
    with(h, |v| { assert_eq!((v.art.w, v.art.h, at(v, 0, 0)), (50, 30, 0xFF00FF00)); v.act(Hit::Back); assert_eq!((v.art.w, v.art.h), (200, 100)); });
    win::close(h);
}
#[test]
fn text_paste_effects_and_layers() {
    monkey::apart("painttext");
    monkey::furnish(true, "dark");
    monkey::no_keys();
    let h = window(blank(300, 200, true));
    with(h, |v| { v.zoom_to(2.0, (400.0, 400.0)); v.mid = (150.0, 100.0); v.wield_for_test(Tool::Text); });
    drag(h, (40.0, 90.0), (40.0, 90.0));
    for c in "Hi \u{1F600}!".encode_utf16() { unsafe { SendMessageW(h, WM_CHAR, Some(WPARAM(c as usize)), Some(LPARAM(0))); } }
    for k in [VK_LEFT, VK_LEFT, VK_BACK, VK_END, VK_RETURN, VK_UP, VK_DOWN] { key(h, k); }
    with(h, |v| { let w = v.words.as_ref().unwrap(); assert_eq!((w.s.as_str(), w.at), ("Hi\u{1F600}!\n", 6)); assert!(v.art.all.contains(&0xFF000000)); });
    key(h, VK_ESCAPE);
    with(h, |v| { assert!(v.words.is_none() && v.art.steps().0 == Some("Text")); v.act(Hit::Back); assert!(v.art.all.iter().all(|p| *p == 0xFFFFFFFF)); });
    // Copied and pasted it is a layer of its own
    with(h, |v| {
        v.set_colour(0xFFAA5500);
        let m = (0..300 * 200).map(|n| if n % 300 < 30 && n / 300 < 20 { 255 } else { 0 }).collect();
        v.art.select(Some(m));
        v.wield_for_test(Tool::Brush);
    });
    key(h, VK_BACK);
    with(h, |v| {
        v.copy(false, false);
        v.paste();
        assert_eq!((v.art.layers.len(), v.float.as_ref().map(|f| (f.w, f.h))), (2, Some((30, 20))));
        v.finish();
        assert_eq!((v.art.at, at(v, 150, 100)), (1, 0xFFAA5500));
        v.act(Hit::Eye(1));
        assert_eq!(at(v, 150, 100), 0xFFFFFFFF);
        v.act(Hit::Eye(1));
        // An effect, and out of it again
        let n = EFFECTS.iter().position(|e| e.name.starts_with("Invert") || e.name.starts_with("Turn the colours")).unwrap_or(0);
        v.cook(n);
        v.act(Hit::No);
        assert_eq!(at(v, 150, 100), 0xFFAA5500);
        v.act(Hit::Down);
        assert_eq!((v.art.layers.len(), at(v, 150, 100)), (1, 0xFFAA5500));
        for (i, e) in EFFECTS.iter().enumerate() { v.cook(i); v.act(Hit::Yes); assert!(v.cook.is_none() && v.art.all.len() == 300 * 200, "{}", e.name); }
        // Sizes
        v.ask_for_test();
        v.sheet.as_mut().unwrap().f[0].put("150");
    });
    key(h, VK_END);
    unsafe { SendMessageW(h, WM_KEYDOWN, Some(WPARAM(VK_BACK.0 as usize)), Some(LPARAM(0))); SendMessageW(h, WM_CHAR, Some(WPARAM('0' as usize)), Some(LPARAM(0))); }
    with(h, |v| { assert_eq!(&*v.sheet.as_ref().unwrap().f[1].to_string(), "100"); v.act(Hit::Yes); assert_eq!((v.art.w, v.art.h), (150, 100)); });
    // Changes are not lost without a question
    unsafe { SendMessageW(h, WM_CLOSE, None, None); }
    with(h, |v| { assert!(matches!(v.sheet, Some(Sheet { what: What::Lose(0), .. }))); v.act(Hit::Skip); });
    monkey::pump(60);
    assert!(!unsafe { IsWindow(Some(h)) }.as_bool());
}
#[test]
fn files_open_and_save() {
    monkey::apart("paintfile");
    monkey::furnish(true, "dark");
    let d = std::env::temp_dir().join(format!("antibloat-paintwin-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let h = window(blank(40, 30, true));
    with(h, |v| {
        v.wield_for_test(Tool::Brush);
        v.act(Hit::New);
        v.write_to(d.join("a.ora"));
        assert!(!v.art.changed() && d.join("a.ora").exists());
        v.write_to(d.join("a.png"));
        assert!(v.toast.as_ref().unwrap().contains("one layer"));
        v.take(d.join("a.ora"));
        assert_eq!((v.art.layers.len(), v.art.changed()), (2, false));
        v.dropped(vec![d.join("a.png"), d.join("a.txt")]);
        v.finish();
        assert_eq!((v.art.layers.len(), v.art.layer().name.as_str()), (3, "a"));
        std::fs::write(d.join("bad.psd"), "8BPSnothing").unwrap();
        v.take(d.join("bad.psd"));
        assert!(v.art.layers.len() == 3 && v.toast.is_some(), "what was open stays");
    });
    win::close(h);
    std::fs::remove_dir_all(d).unwrap();
}
#[test]
fn small_things() {
    assert_eq!((hex("#ff6b1a"), hex("f00"), hex("12345"), hex("gg0000")), (Some(0xFFFF6B1A), Some(0xFFFF0000), None, None));
    let f = Float::new(vec![0; 200], 20, 10, 10.0, 10.0);
    let g = pulled(Grip::Side(1.0, 1.0), (30.0, 20.0), &f, (50.0, 21.0), false);
    assert_eq!((g.size, g.out((-1.0, -1.0))), ((40.0, 20.0), (10.0, 10.0)));
    let g = pulled(Grip::Side(1.0, 0.0), (30.0, 15.0), &f, (0.0, 99.0), false);
    assert_eq!((g.size, g.out((-1.0, 0.0))), ((-10.0, 10.0), (10.0, 15.0)), "pulled over the other side it is turned over");
    assert_eq!(pulled(Grip::Inside, (0.0, 0.0), &f, (5.4, 1.0), true).at, (25.0, 15.0));
    let mut keys: Vec<char> = TOOLS.iter().map(|t| t.2).collect();
    keys.sort();
    keys.dedup();
    assert!(keys.len() == TOOLS.len() && !keys.contains(&'X'));
    assert!(edits(Path::new("A.PSD")) && edits(Path::new("b.jpeg")) && !edits(Path::new("c.mp4")) && ours(Path::new("x.ora")) && !ours(Path::new("x.png")));
}
#[test]
fn nothing_overlaps() {
    monkey::apart("paintover");
    let mut wrong = vec![];
    for theme in ["dark", "light"] {
        monkey::furnish(true, theme);
        for (w, hh) in [(720, 480), (1180, 760), (1900, 1000)] {
            let h = window(blank(900, 500, true));
            unsafe { let _ = SetWindowPos(h, None, 0, 0, w, hh, SWP_NOZORDER | SWP_NOMOVE | SWP_NOACTIVATE); }
            with(h, |v| {
                for n in 0..14 { v.art.add(monkey::ODD[n % 12].into(), vec![(n as u32 * 40) << 24 | 0x336699; 900 * 500]); }
                for step in 0..TOOLS.len() + 6 {
                    if let Some(t) = TOOLS.get(step) { v.wield_for_test(t.0); } else {
                        v.leave();
                        v.sheet = None;
                        match step - TOOLS.len() { 0 => v.cook(EFFECTS.iter().enumerate().max_by_key(|e| e.1.knobs.len()).unwrap().0), 1 => v.sheet = Some(Sheet::sized(What::New, 900, 500)), 2 => v.sheet = Some(Sheet::sized(What::Size, 900, 500)), 3 => v.sheet = Some(Sheet::sized(What::Canvas, 900, 500)), 4 => v.sheet = Some(Sheet::new(What::Lose(0), "", "")), _ => v.sheet = Some(Sheet::new(What::Hex, "FF6B1A", "")) }
                    }
                    v.paint();
                    for s in monkey::smudges(|| v.paint()) { wrong.push(format!("{theme} {w} {step}: {s}")); }
                    for s in monkey::collisions(&v.hots, |a, b| matches!((a, b), (Hit::Layer(_), Hit::Eye(_)) | (Hit::View | Hit::Other, _) | (_, Hit::View) | (Hit::Colour(_), Hit::Colour(_)))) { wrong.push(format!("{theme} {w} {step}: {s}")); }
                    for (r, x) in &v.hots { if r.x < -1.0 || r.right() > v.w + 1.0 || r.bottom() > v.h + 1.0 { wrong.push(format!("{theme} {w} {step}: {x:?} is outside")); } }
                }
            });
            win::close(h);
        }
    }
    wrong.sort();
    wrong.dedup();
    assert!(wrong.is_empty(), "{} of them\n{}", wrong.len(), wrong.iter().take(24).cloned().collect::<Vec<_>>().join("\n"));
}
#[test]
#[ignore = "clicks and types at random, only when asked for"]
fn window_holds() {
    monkey::apart("painthold");
    for (seed, (theme, w, hh)) in [("dark", 1180, 760), ("light", 720, 480)].into_iter().enumerate() {
        monkey::furnish(true, theme);
        let h = window(blank(160, 90, true));
        for round in 0..30 { if !unsafe { IsWindow(Some(h)) }.as_bool() { break; } monkey::play(h, (w, hh), (seed * 100 + round) as u64 + 5, 80); }
        if unsafe { IsWindow(Some(h)) }.as_bool() { win::close(h); }
    }
}
#[test]
#[ignore = "only measures"]
fn how_fast() {
    monkey::apart("paintfast");
    monkey::furnish(true, "dark");
    let h = window(blank(3840, 2160, true));
    with(h, |v| {
        for _ in 0..3 { v.art.add("x".into(), vec![0x40336699; 3840 * 2160]); }
        let t = Instant::now(); for _ in 0..20 { v.paint(); } println!("whole window {:?}", t.elapsed() / 20);
        let t = Instant::now(); for _ in 0..20 { v.paint_quick(); } println!("only the picture {:?}", t.elapsed() / 20);
        v.o.size = 200;
        v.art.begin();
        v.tool = Tool::Brush;
        let mut s = Stroke::new(3840, 2160, 200.0, 0.5, false);
        let t = Instant::now();
        for n in 0..60 { let r = s.to((200.0 + n as f32 * 30.0, 900.0 + (n as f32 * 0.4).sin() * 200.0)); v.art.change(r, |q, x, y| art::over(q, tools::part(0xFF0000FF, s.cover[y * 3840 + x] as u32), 256, Mode::Normal)); }
        println!("a piece of a stroke {:?}", t.elapsed() / 60);
        let t = Instant::now(); v.art.done("x"); println!("its end {:?}", t.elapsed());
    });
    win::close(h);
}
#[test]
#[ignore = "only draws"]
fn look() {
    monkey::apart("paintlook");
    for theme in ["dark", "light"] {
        monkey::furnish(true, theme);
        let (w, hh) = (1280, 720);
        let h = window(blank(w, hh, true));
        with(h, |v| {
            shell::icon_now("own:paint", 18);
            let sky: Vec<u32> = (0..w * hh).map(|n| { let y = (n / w) as f32 / hh as f32; art::between(0xFF1D2B64, 0xFFF8A35B, (y * 255.0) as u32) }).collect();
            v.art = Art::new(w, hh, sky);
            v.art.layers[0].name = "Sky".into();
            let mut layer = |name: &str, f: &dyn Fn(&Canvas)| { let r = v.art.whole(); let px = tools::drawn(&mut v.over, r, |c| f(c)); v.art.add(name.into(), px); };
            layer("Sun", &|c| c.oval(rect(820.0, 330.0, 190.0, 190.0), Color(0xFFE9B0, 1.0), None));
            layer("Hills", &|c| { let l: Vec<(f32, f32)> = (0..=64).map(|i| (i as f32 * 20.0, 520.0 - (i as f32 * 0.17).sin() * 70.0 - (i as f32 * 0.41).sin() * 22.0)).chain([(1280.0, 720.0), (0.0, 720.0)]).collect(); c.poly(&l, true, Color(0x2A1B3D, 1.0), None); });
            layer("Light", &|c| c.oval(rect(720.0, 230.0, 390.0, 390.0), Color(0xFFB347, 0.35), None));
            v.art.layers[3].mode = Mode::Screen;
            let whole = v.art.whole();
            v.art.compose(whole);
            v.set_colour(0xFFFF6B1A);
            v.fit();
            v.wield_for_test(Tool::Brush);
            v.pointer = (420.0, 330.0);
            v.hover = Some(Hit::View);
            v.o.size = 60;
            v.paint();
            v.surface.save(&format!("paint-{theme}.bmp"));
            let n = EFFECTS.iter().position(|e| e.knobs.len() == 3).unwrap();
            v.cook(n);
            v.surface.save(&format!("paint-effect-{theme}.bmp"));
            v.leave();
            v.wield_for_test(Tool::Text);
            v.art.begin();
            v.o.letters = 90;
            v.words = Some(Words { s: "Evening".into(), at: 7, place: (120.0, 150.0), last: Area::default() });
            v.write();
            v.surface.save(&format!("paint-text-{theme}.bmp"));
            v.leave();
            v.sheet = Some(Sheet::sized(What::Canvas, 1280, 720));
            v.paint();
            v.surface.save(&format!("paint-sheet-{theme}.bmp"));
        });
        win::close(h);
    }
}
