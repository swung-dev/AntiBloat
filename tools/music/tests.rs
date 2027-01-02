use super::*;
use crate::monkey;

fn full(page: Page) -> HWND {
    for (n, k) in [(monkey::ODD[9], 3), ("Second", 4)] { look::keep(n, &Look::of(READY[k].1)); }
    let h = made(1.0).unwrap();
    painted(h);
    with(h, |v| {
        v.news = Some(News { state: State::Ours, current: true, wanted: true, version: "1.3.14.3042".into(), runs: true, problem: Some("The plugins do not work with this version of Spotify yet".into()) });
        v.look = Look::of(&[("behind", "my own"), ("picture", r"C:\pictures\a very long name of a picture that goes on and on.png"), ("rounding", "20"), ("accent", "FF8800"), ("font", "Georgia")]);
        v.go(page);
        // The names of fonts are those of this PC, so the test has some of its own
        v.fonts = monkey::ODD.iter().map(|s| s.to_string()).collect();
        if page == Page::Plugins { v.plugins = plugins::tests::some(); }
    });
    h
}
/// The small pictures come one after the other
fn painted(h: HWND) { while { let mut more = false; with(h, |v| { more = v.preview.next(); v.paint(); }); more } {} }
fn clean() { let _ = std::fs::remove_dir_all(look::home()); }
#[test]
fn nothing_overlaps() {
    monkey::apart("music");
    let mut wrong = vec![];
    for theme in ["dark", "light"] {
        monkey::furnish(true, theme);
        for (w, hh) in [(850, 470), (900, 560), (1080, 700), (1700, 1000)] { for (n, page) in PAGES.iter().map(|p| p.0).chain([Page::Fonts]).enumerate() {
            let h = full(page);
            unsafe { let _ = SetWindowPos(h, None, 0, 0, w, hh, SWP_NOZORDER | SWP_NOMOVE | SWP_NOACTIVATE); }
            with(h, |v| for step in 0..6 {
                match step {
                    1 => v.scroll.jump(300.0),
                    2 => { v.scroll.jump(0.0); v.look = Look::default(); v.news = None; }
                    3 => { v.news = Some(News { state: State::Others, current: false, wanted: false, version: String::new(), runs: true, problem: None }); if page == Page::Of(Group::Colours) { v.act(Hit::Colour("panels")); }
                        if page == Page::Looks { v.act(Hit::Keep); } }
                    4 => { v.look = Look::of(&[("behind", "two colours")]); v.busy = true; v.plugins = vec![]; v.ready = false; v.news = Some(News { state: State::Plain, current: false, wanted: true, version: "1.3.14.3042".into(), runs: true, problem: Some("Spotify's files could not be changed. Close Spotify and try once more".into()) }); }
                    5 => { v.busy = false; v.scroll.jump(1e6); }
                    _ => {}
                }
                v.paint();
                if v.scroll.now() > v.most() { v.scroll.jump(v.most()); v.paint(); }
                for s in monkey::smudges(|| v.paint()) { wrong.push(format!("{theme} {w} {n} {step}: {s}")); }
                for s in monkey::collisions(&v.hots, |a, b| matches!((a, b), (Hit::WearOwn(_), Hit::DropOwn(_)))) { wrong.push(format!("{theme} {w} {n} {step}: {s}")); }
                for (r, x) in &v.hots { if r.x < -1.0 || r.right() > v.w + 1.0 || r.bottom() > v.h + 1.0 { wrong.push(format!("{theme} {w} {n} {step}: {x:?} is outside")); } }
            });
            win::close(h);
        } }
    }
    clean();
    wrong.sort();
    wrong.dedup();
    assert!(wrong.is_empty(), "{} of them\n{}", wrong.len(), wrong.iter().take(24).cloned().collect::<Vec<_>>().join("\n"));
}
/// On a slow PC the window is there before its eight small pictures are, and then it is not painted without end
#[test]
fn the_window_comes_first() {
    monkey::apart("musicfirst");
    monkey::furnish(true, "dark");
    let h = made(1.0).unwrap();
    with(h, |v| { assert!(v.preview.waits(), "no picture was made before the window is there"); });
    monkey::pump(1500);
    with(h, |v| { assert!(!v.preview.waits()); v.paint(); assert!(!v.preview.waits(), "nothing is asked for twice"); });
    win::close(h);
    clean();
}
#[test]
fn asks_before_a_look_is_deleted() {
    monkey::apart("musicask");
    monkey::furnish(true, "dark");
    let h = full(Page::Looks);
    with(h, |v| {
        let n = v.kept.len();
        crate::ui::ask::answer(None);
        v.act(Hit::DropOwn(0));
        assert_eq!(v.kept.len(), n);
        crate::ui::ask::answer(Some(0));
        v.act(Hit::DropOwn(0));
        assert_eq!(v.kept.len(), n - 1);
    });
    win::close(h);
    clean();
}
#[test]
fn colours_there_and_back() {
    for c in [0x000000, 0xFFFFFF, 0xFF8800, 0x123456, 0x00FF7F, 0x808080, 0xC90076] { let (h, s, v) = to_hsv(c); assert_eq!(hsv(h, s, v), c, "{c:06X}"); }
}
#[test]
fn changes_and_keeps() {
    monkey::apart("musicset");
    monkey::furnish(true, "dark");
    monkey::no_keys();
    let h = full(Page::Of(Group::Colours));
    with(h, |v| {
        v.wear(Look::default());
        v.act(Hit::Colour("accent"));
        v.typing = Some((Hit::Hex, { let mut f = Field::default(); f.put("#ff0000"); f }));
        v.typed(true);
        assert!(v.look.get("accent") == "FF0000" && v.picker.as_ref().unwrap().full == 1.0);
        v.act(Hit::Usual("accent"));
        assert!(!v.look.own("accent"));
        let r = v.hots.iter().find(|h| h.1 == Hit::Colour("page")).unwrap().0;
        assert!(r.w > 20.0);
        v.go(Page::Of(Group::Panels));
        let r = v.hots.iter().find(|h| h.1 == Hit::Slide("gap")).unwrap().0;
        v.slide(Hit::Slide("gap"), (r.right(), r.y));
        assert_eq!(v.look.get("gap"), "24");
        v.act(Hit::Switch("soft lyrics"));
        assert_eq!(v.look.get("soft lyrics"), "no");
        // A look of somebody else comes with its name
        let p = look::home().join("Theirs.json");
        std::fs::write(&p, r#"{"tone":"light","gap":"0","evil":"x","picture":"C:\\Users","own styles":"C:\\a.css","hide offers":"yes"}"#).unwrap();
        v.take("", &p);
        assert!(v.look == Look::of(&[("tone", "light"), ("gap", "0")]) && v.page == Page::Looks && v.kept.iter().any(|k| k.0 == "Theirs"));
        // Once more: the first one is not written over
        std::fs::write(&p, r#"{"gap":"3"}"#).unwrap();
        v.take("", &p);
        assert!(["Theirs", "Theirs 2"].iter().all(|n| v.kept.iter().any(|k| k.0 == *n)));
        v.wear(Look::of(&[("tone", "light"), ("gap", "0")]));
        v.take("", Path::new(r"C:\x\film.mp4"));
        assert!(v.look.get("behind") == "my own" && v.look.get("solid") == "60" && v.page == Page::Of(Group::Background));
        v.take("own styles", Path::new(r"C:\x\film.mp4"));
        v.take("", Path::new(r"C:\x\program.exe"));
        assert!(v.look.get("picture").ends_with("film.mp4") && !v.look.own("own styles"));
        v.save();
    });
    assert_eq!(look::load().get("gap"), "0");
    win::close(h);
    clean();
}
/// Everything can be reached and pressed without a mouse, also what is further down
#[test]
fn works_by_keyboard() {
    monkey::apart("musickeys");
    monkey::furnish(true, "dark");
    monkey::no_keys();
    let h = full(Page::Of(Group::Panels));
    let key = |k: VIRTUAL_KEY| unsafe { SendMessageW(h, WM_KEYDOWN, Some(WPARAM(k.0 as usize)), Some(LPARAM(0))); };
    with(h, |v| v.wear(Look::default()));
    let mut seen = vec![];
    for _ in 0..80 { key(VK_TAB); with(h, |v| { let f = v.focus.unwrap(); assert!(v.hots.iter().any(|q| q.1 == f), "{f:?} is out of sight"); if !seen.contains(&f) { seen.push(f); } }); }
    for wanted in [Hit::Slide("solid"), Hit::Choice("covers"), Hit::Go(7), Hit::Main, Hit::TakeOut] { assert!(seen.contains(&wanted), "{wanted:?} is not among {seen:?}"); }
    with(h, |v| v.focus = Some(Hit::Slide("gap")));
    for k in [VK_RIGHT, VK_RIGHT, VK_LEFT] { key(k); }
    with(h, |v| { assert_eq!(v.look.get("gap"), "9"); v.focus = Some(Hit::Go(5)); });
    key(VK_RETURN);
    with(h, |v| { assert_eq!(v.page, Page::Of(Group::Motion)); v.focus = Some(Hit::Switch("turning cover")); });
    key(VK_SPACE);
    with(h, |v| assert!(v.look.is("turning cover")));
    win::close(h);
    clean();
}
#[test]
#[ignore = "clicks and types at random, only when asked for"]
fn window_holds() {
    monkey::apart("musichold");
    for (seed, (theme, w, hh)) in [("dark", 1080, 700), ("light", 900, 560)].into_iter().enumerate() {
        monkey::furnish(true, theme);
        for round in 0..12 { let h = full(PAGES[round % 8].0); unsafe { let _ = SetWindowPos(h, None, 0, 0, w, hh, SWP_NOZORDER | SWP_NOMOVE | SWP_NOACTIVATE); } monkey::play(h, (w, hh), (seed * 100 + round) as u64 + 11, 80); win::close(h); }
    }
    clean();
}
#[test]
#[ignore = "only draws"]
fn look_at_it() {
    monkey::apart("musiclook");
    for theme in ["dark", "light"] {
        monkey::furnish(true, theme);
        clean();
        let h = made(1.0).unwrap();
        with(h, |v| {
            v.news = Some(News { state: State::Ours, current: true, wanted: true, version: "1.3.14.3042".into(), runs: true, problem: None });
            for (p, n, k) in [(Page::Looks, "looks", 2), (Page::Of(Group::Background), "background", 3), (Page::Of(Group::Colours), "colours", 4), (Page::Plugins, "plugins", 6)] { v.look = Look::of(READY[k].1); v.go(p); if p == Page::Plugins { v.plugins = plugins::tests::some(); }
                if n == "colours" { v.act(Hit::Colour("accent")); } v.paint(); while v.preview.next() { v.paint(); } v.surface.save(&format!("music-{n}-{theme}.bmp")); }
        });
        win::close(h);
    }
}
