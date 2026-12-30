use super::*;
use crate::monkey;

fn full(page: Page) -> HWND {
    for (n, k) in [(monkey::ODD[9], 3), ("Second", 4)] { look::keep(n, &Look::of(READY[k].1)); }
    let h = made(1.0).unwrap();
    with(h, |v| {
        v.news = Some(News { state: State::Ours, current: true, version: "1.3.14.3042".into(), runs: true, problem: Some("The plugins do not work with this version of Spotify yet".into()) });
        v.look = Look::of(&[("behind", "my own"), ("picture", r"C:\pictures\a very long name of a picture that goes on and on.png"), ("rounding", "20"), ("accent", "FF8800"), ("font", "Georgia")]);
        v.go(page);
        // The names of fonts are those of this PC, so the test has some of its own
        v.fonts = monkey::ODD.iter().map(|s| s.to_string()).collect();
        if page == Page::Plugins { v.plugins = plugins::tests::some(); }
    });
    h
}
fn clean() { let _ = std::fs::remove_dir_all(look::home()); }
#[test]
fn nothing_overlaps() {
    monkey::apart("music");
    let mut wrong = vec![];
    for theme in ["dark", "light"] {
        monkey::furnish(true, theme);
        for (w, hh) in [(900, 560), (1080, 700), (1700, 1000)] { for (n, page) in PAGES.iter().map(|p| p.0).chain([Page::Fonts]).enumerate() {
            let h = full(page);
            unsafe { let _ = SetWindowPos(h, None, 0, 0, w, hh, SWP_NOZORDER | SWP_NOMOVE | SWP_NOACTIVATE); }
            with(h, |v| for step in 0..6 {
                match step {
                    1 => v.scroll.jump(300.0),
                    2 => { v.scroll.jump(0.0); v.look = Look::default(); v.news = None; }
                    3 => { v.news = Some(News { state: State::Others, current: false, version: String::new(), runs: true, problem: None }); if page == Page::Of(Group::Colours) { v.act(Hit::Colour("panels")); }
                        if page == Page::Looks { v.act(Hit::Keep); } }
                    4 => { v.look = Look::of(&[("behind", "two colours")]); v.busy = true; v.plugins = vec![]; }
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
        std::fs::write(&p, r#"{"tone":"light","gap":"0","evil":"x","picture":"C:\\Users","own styles":"C:\\a.css"}"#).unwrap();
        v.take("", &p);
        assert!(v.look == Look::of(&[("tone", "light"), ("gap", "0")]) && v.page == Page::Looks && v.kept.iter().any(|k| k.0 == "Theirs"));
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
            v.news = Some(News { state: State::Ours, current: true, version: "1.3.14.3042".into(), runs: true, problem: None });
            for (p, n, k) in [(Page::Looks, "looks", 2), (Page::Of(Group::Background), "background", 3), (Page::Of(Group::Colours), "colours", 4), (Page::Plugins, "plugins", 6)] { v.look = Look::of(READY[k].1); v.go(p); if p == Page::Plugins { v.plugins = plugins::tests::some(); }
                if n == "colours" { v.act(Hit::Colour("accent")); } v.paint(); v.surface.save(&format!("music-{n}-{theme}.bmp")); }
        });
        win::close(h);
    }
}
