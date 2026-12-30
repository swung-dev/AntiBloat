use super::*;
use crate::monkey;

fn set() { let mut c = (*cfg()).clone(); c.web = Choice::default(); config::wear(c); shared(|s| *s = Shared::default()); }
fn full(private: bool, tabs: usize) -> HWND {
    set();
    shared(|s| {
        s.marks = (0..14).map(|n| Mark { url: format!("https://site{n}.example/a"), title: monkey::ODD[n % 12].into(), folder: if n > 9 { "Work/Old things".into() } else { String::new() } }).collect();
        for n in 0..40 { s.past.visit(&format!("https://www.{}.example/page/{n}", ["news", "github", "a-very-long-name-of-a-site-that-goes-on", "t"][n % 4]), monkey::ODD[n % 12]); }
        s.names = Rc::new((0..90_000).map(|n| n.to_string()).collect());
        for (n, (state, why, got, total)) in [(0, 0, 4_000_000, 9_000_000), (0, 0, 500, -1), (2, 0, 1_300_000_000, 1_300_000_000), (1, 9, 10, 20), (1, 26, 10, 20)].into_iter().enumerate() { s.loads.push(Load { id: 900 + n as u32, op: None, name: format!("{} {}.zip", monkey::ODD[9], n), path: r"C:\x\y.zip".into(), url: "https://files.example/x".into(), got, total, state, why, rests: n == 1 }); }
    });
    let h = made(private, 1.0).unwrap();
    with(h, |v| { v.tabs.clear(); for n in 0..tabs { v.tabs.push(Tab { url: format!("https://login.www{n}.example.co.uk/some/path?query={n}"), title: monkey::ODD[n % 12].into(), own: None, sound: n % 3 == 0, loads: n % 4 == 1, back: true, ..Tab::new(fresh()) }); } v.at = tabs / 2; });
    h
}
#[test]
fn nothing_overlaps() {
    monkey::apart("web");
    let mut wrong = vec![];
    for theme in ["dark", "light"] {
        monkey::furnish(true, theme);
        for (w, hh, tabs) in [(520, 380, 3), (1200, 800, 7), (1200, 800, 60), (1900, 1000, 1)] { for private in [false, true] {
            let h = full(private, tabs);
            unsafe { let _ = SetWindowPos(h, None, 0, 0, w, hh, SWP_NOZORDER | SWP_NOMOVE | SWP_NOACTIVATE); }
            with(h, |v| for step in 0..11 {
                let at = v.at;
                v.tabs[at].asks.clear();
                v.typing = "";
                v.find = None;
                match step {
                    0 => {} 1 => v.tabs[at].asks.push(Ask { text: "a-very-long-name-of-a-site-that-goes-on.example wants to use your microphone and more".into(), yes: "Allow", no: "Never", what: What::Popup(String::new()) }),
                    2 => { v.find = Some(Search { field: Field::default(), find: None, at: 3, many: 1200 }); if let Some(f) = &mut v.find { f.field.put("needle in a very long haystack of words"); } v.typing = "find"; }
                    3 => { v.address.put(monkey::ODD[9]); v.typing = "address"; } 4 => v.note = Some("Ads and trackers are blocked now".into()),
                    n => { v.note = None; v.from = vec![]; v.tabs[at].own = Some([Own::Home, Own::Settings, Own::Past, Own::Marks, Own::Loads, Own::Error(3)][n - 5].clone()); }
                }
                v.paint();
                for s in monkey::smudges(|| v.paint()) { wrong.push(format!("{theme} {w} {tabs} {private} {step}: {s}")); }
                for s in monkey::collisions(&v.hots, |a, b| matches!((a, b), (Hit::Tab(_), Hit::TabClose(_) | Hit::TabSound(_)) | (Hit::Field, Hit::Lock | Hit::Star | Hit::Shield)) || matches!((a, b), (Hit::Own(..), Hit::Own(..)))) { wrong.push(format!("{theme} {w} {tabs} {private} {step}: {s}")); }
                for (r, x) in &v.hots { if r.x < -1.0 || r.right() > v.w + 1.0 || r.bottom() > v.h + 1.0 { wrong.push(format!("{theme} {w} {tabs} {step}: {x:?} is outside")); } }
            });
            win::close(h);
        } }
    }
    wrong.sort();
    wrong.dedup();
    assert!(wrong.is_empty(), "{} of them\n{}", wrong.len(), wrong.iter().take(24).cloned().collect::<Vec<_>>().join("\n"));
}
#[test]
fn tabs_open_close_and_come_back() {
    monkey::apart("webtabs");
    monkey::furnish(true, "dark");
    monkey::no_keys();
    let h = full(false, 4);
    with(h, |v| {
        v.show(1);
        let id = v.tabs[2].id;
        v.close_tab(1);
        assert_eq!((v.tabs.len(), v.at, v.tab().id), (3, 1, id), "the next one comes to the front");
        v.do_cmd(Cmd::Reopen);
        assert!(v.tabs.len() == 4 && v.at == 1 && v.tab().url.contains("www1.") && v.tabs[2].id == id, "where it was");
        v.do_cmd(Cmd::Go(usize::MAX));
        assert_eq!(v.at, 3);
        v.do_cmd(Cmd::Next);
        assert_eq!(v.at, 0);
        v.do_cmd(Cmd::New);
        assert!(v.tab().own == Some(Own::Home) && v.typing == "address");
        v.do_cmd(Cmd::Past);
        assert!(v.tabs.len() == 5 && v.tab().own == Some(Own::Past), "in the empty tab");
        v.do_cmd(Cmd::Past);
        assert_eq!(v.tabs.len(), 5, "not twice");
        // The engine is not there in a test, and says so instead of hanging
        v.open_url("https://a.example/");
    });
    monkey::pump(60);
    with(h, |v| { assert!(matches!(v.tab().own, Some(Own::Missing(_)))); let n = v.tabs.len(); for _ in 0..n { v.close_tab(0); } assert!(v.sure); });
    monkey::pump(60);
    assert!(!unsafe { IsWindow(Some(h)) }.as_bool(), "the last tab takes the window with it");
}
#[test]
fn typing_and_choosing() {
    monkey::apart("webtype");
    monkey::furnish(true, "dark");
    monkey::no_keys();
    let h = full(false, 1);
    shared(|s| for _ in 0..3 { s.past.visit("https://github.com/", "GitHub"); });
    with(h, |v| v.do_cmd(Cmd::New));
    for c in "gith".chars() { unsafe { SendMessageW(h, WM_CHAR, Some(WPARAM(c as usize)), Some(LPARAM(0))); } }
    with(h, |v| { assert_eq!((v.address.to_string().as_str(), v.typed.as_str(), v.hints[0].url.as_str()), ("github.com", "gith", "https://github.com")); assert!(!v.list.is_invalid()); });
    unsafe { SendMessageW(h, WM_KEYDOWN, Some(WPARAM(VK_BACK.0 as usize)), Some(LPARAM(0))); }
    with(h, |v| assert_eq!(v.address.to_string(), "gith", "the end that was added goes first"));
    unsafe { SendMessageW(h, WM_KEYDOWN, Some(WPARAM(VK_DOWN.0 as usize)), Some(LPARAM(0))); SendMessageW(h, WM_KEYDOWN, Some(WPARAM(VK_RETURN.0 as usize)), Some(LPARAM(0))); }
    with(h, |v| { assert!(v.tab().url.contains("github") && v.list.is_invalid() && v.typing.is_empty(), "{}", v.tab().url); });
    // Less protection needs two presses
    with(h, |v| { v.own(Own::Settings); v.does(Do::Toggle("smart")); assert!(cfg().web.smart && v.brings); v.does(Do::Toggle("smart")); assert!(!cfg().web.smart); v.does(Do::Toggle("smart")); assert!(cfg().web.smart); });
    win::close(h);
}
#[test]
fn small_things() {
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    assert_eq!((keys(VK_T, true, false, false), keys(VK_T, true, true, false), keys(VK_T, false, false, false), keys(VK_LEFT, false, false, true), keys(VK_3, true, false, false), keys(VK_E, true, false, true)), (Some(Cmd::New), Some(Cmd::Reopen), None, Some(Cmd::Back), Some(Cmd::Go(2)), None));
    assert!(never(3) && never(5) && !never(1) && !never(2));
    for ok in ["discord", "steam", "mailto", "spotify", "zoommtg"] { assert!(harmless(ok), "{ok}"); }
    for bad in ["ms-msdt", "ms-officecmd", "search-ms", "file", "javascript", "", "a b", "shell", "c", "d"] { assert!(!harmless(bad), "{bad}"); }
    // Typed, a link, a link after something was typed, a window of a page, the first page of a tab
    for (open, shown, goes, popped, then) in [("https://a/", "https://bank", "https://bank/", false, "https://bank"), ("https://a/", "https://a/", "https://bank/", false, "https://a/"), ("https://a/", "https://bank", "https://a/2", false, "https://a/"), ("about:blank", "about:blank", "https://bank/", true, "about:blank"), ("", "", "https://b/", false, "https://b/")] { assert_eq!(stands(open, shown, goes, popped), then); }
    let s = |tight, game, back, typed, rests| Stands { tight, game, back, typed, rests };
    let at = |long, x| stage(long, 180, 1800, x);
    assert_eq!([at(5, s(false, false, false, false, false)), at(30, s(false, false, false, false, false)), at(181, s(false, false, false, false, false)), at(1801, s(false, false, false, false, true))], [Stage::Stays, Stage::Rests, Stage::Sleeps, Stage::Goes]);
    assert_eq!([at(1801, s(false, false, true, false, true)), at(7201, s(false, false, true, false, true)), at(9999, s(true, false, false, true, true)), at(481, s(true, false, false, false, true)), at(0, s(false, true, false, false, false))], [Stage::Sleeps, Stage::Goes, Stage::Sleeps, Stage::Goes, Stage::Sleeps], "back, back for long, typed, little memory, a game");
    assert_eq!((state_of("\"0 420\""), state_of("\"1 0\""), state_of("null"), state_of("")), ((false, 420), (true, 0), (true, 0), (true, 0)));
    assert!(!takes_links("no-program-has-this-one") && !takes_links("exefile"));
    assert_eq!(handed("app:a\" --run \"x|y%20é"), "app:a%22%20--run%20%22x%7Cy%20%C3%A9");
}
#[test]
#[ignore = "clicks and types at random, only when asked for"]
fn window_holds() {
    monkey::apart("webhold");
    for (seed, (theme, w, hh)) in [("dark", 1200, 800), ("light", 520, 380)].into_iter().enumerate() {
        monkey::furnish(true, theme);
        for round in 0..14 {
            let h = full(round % 5 == 4, 1 + round * 2);
            unsafe { let _ = SetWindowPos(h, None, 0, 0, w, hh, SWP_NOZORDER | SWP_NOMOVE | SWP_NOACTIVATE); }
            monkey::play(h, (w, hh), (seed * 100 + round) as u64 + 5, 80);
            for h in shared(|s| s.windows.clone()) { win::close(HWND(h as _)); }
        }
    }
}
#[test]
#[ignore = "only draws"]
fn look() {
    monkey::apart("weblook");
    for theme in ["dark", "light"] {
        monkey::furnish(true, theme);
        set();
        shared(|s| {
            s.marks = [("Mail", "https://mail.example/"), ("News", "https://news.example/"), ("Recipes", "https://cooking.example/"), ("Weather", "https://sky.example/")].iter().map(|m| Mark { url: m.1.into(), title: m.0.into(), folder: String::new() }).collect();
            for (n, u) in ["https://www.music.example/", "https://forum.example/", "https://photos.example/", "https://maps.example/", "https://shop.example/", "https://video.example/", "https://code.example/", "https://wiki.example/"].iter().enumerate() { for _ in 0..9 - n { s.past.visit(u, ["Music", "Forum", "Photos", "Maps", "Shop", "Videos", "Code", "Wiki"][n]); } }
            s.names = Rc::new((0..102_000).map(|n| n.to_string()).collect());
        });
        let h = made(false, 1.0).unwrap();
        with(h, |v| {
            v.tabs = ["Mail", "Pancakes in ten minutes", "New tab"].iter().enumerate().map(|(n, t)| Tab { url: ["https://mail.example/", "https://www.cooking.example/pancakes", ""][n].into(), title: t.to_string(), own: (n == 2).then_some(Own::Home), sound: n == 1, back: true, ..Tab::new(fresh()) }).collect();
            v.at = 2;
            v.paint();
            v.surface.save(&format!("web-home-{theme}.bmp"));
            for (o, n) in [(Own::Settings, "settings"), (Own::Past, "history"), (Own::Error(13), "error")] { v.tabs[2].own = Some(o); v.paint(); v.surface.save(&format!("web-{n}-{theme}.bmp")); }
        });
        win::close(h);
    }
}
