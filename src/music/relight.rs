//! Many colours are written straight into Spotify's styles. Each becomes one with a name, so that a look can change
//! it, and stays what it was for a look that doesn't.

/// What a colour is for, by what it colours and how it looks.
fn job(what: &str, colour: u32) -> Option<&'static str> {
    let [r, g, b] = [16, 8, 0].map(|shift| colour >> shift & 255);
    let is_grey = r.max(g).max(b) - r.min(g).min(b) < 10;
    if !is_grey {
        // Spotify's greens, from the darkest to the lightest one.
        return (g > 140 && r < 90 && b < 150 && g > b + 40).then_some("accent");
    }
    match what {
        "background-color" | "background" => match r {
            0..=9 => Some("page"),
            10..=26 => Some("card"),
            27..=44 => Some("lift"),
            45..=99 => Some("press"),
            201.. => Some("ink"),
            _ => None,
        },
        "border-color" | "border-top-color" | "border-bottom-color" => (r < 100).then_some("line"),
        _ => match r {
            236.. => Some("ink"),
            90..=235 => Some("quiet"),
            // Dark signs stand on something light, which turns with the letters.
            0..=26 => Some("under"),
            _ => None,
        },
    }
}

const COLOURED: [&str; 7] = ["background-color", "background", "color", "fill", "border-color", "border-top-color", "border-bottom-color"];

/// Only whole colours; what one can see through works on any ground.
fn read(value: &str) -> Option<u32> {
    let digits = match value {
        "white" => "ffffff",
        "black" => "000000",
        _ => value.strip_prefix('#')?,
    };
    let full: String = if digits.len() == 3 { digits.chars().flat_map(|digit| [digit, digit]).collect() } else { digits.into() };
    (full.len() == 6).then(|| u32::from_str_radix(&full, 16).ok()).flatten()
}

/// `css` with names in place of fixed colours.
pub fn relight(css: &str) -> String {
    let mut out = String::with_capacity(css.len() + css.len() / 8);
    let mut rest = css;
    // A declaration stands between one of these signs and the next. Texts and addresses may hold them too.
    while let Some(end) = next(rest) {
        let (part, after) = rest.split_at(end);
        out.push_str(&declaration(part, after.starts_with('{')));
        let sign = after.chars().next().map_or(0, char::len_utf8);
        out.push_str(&after[..sign]);
        rest = &after[sign..];
    }
    out + rest
}

fn next(css: &str) -> Option<usize> {
    let (mut quote, mut depth, mut skipped) = (None, 0, 0);
    let bytes = css.as_bytes();
    for (at, sign) in css.bytes().enumerate() {
        if at < skipped {
            continue;
        }
        match (quote, sign) {
            (_, b'\\') => skipped = at + 2,
            (Some(open), _) => if sign == open { quote = None },
            (None, b'/') if bytes.get(at + 1) == Some(&b'*') => skipped = css[at..].find("*/").map_or(css.len(), |end| at + end + 2),
            (None, b'"' | b'\'') => quote = Some(sign),
            (None, b'(') => depth += 1,
            (None, b')') => depth -= 1,
            (None, b'{' | b'}' | b';') if depth <= 0 => return Some(at),
            _ => {}
        }
    }
    None
}

fn declaration(part: &str, is_selector: bool) -> String {
    let Some((name, value)) = part.split_once(':').filter(|_| !is_selector) else { return part.into() };
    let (plain, mark) = value.split_once('!').map_or((value, String::new()), |(value, mark)| (value, format!("!{mark}")));
    let (name, plain) = (name.trim(), plain.trim());
    if let Some(job) = COLOURED.contains(&name).then(|| job(name, read(plain)?)).flatten() {
        return format!("{name}:var(--k-{job},{plain}){mark}");
    }
    let change: fn(u32, f32) -> Option<String> = match name {
        _ if COLOURED.contains(&name) && plain.len() < 10 => glint,
        "box-shadow" => shade,
        // The noise lies over the colour at the top of a page, and that runs into the panel.
        _ if name.starts_with("background") && ["--background-noise", "#121212"].iter().any(|sign| plain.contains(sign)) => fade,
        "--carousel-start-chevron-gradient" | "--carousel-end-chevron-gradient" | "--radial-color-to" => fade,
        _ => return part.into(),
    };
    if plain.contains("url(") { part.into() } else { format!("{name}:{}{mark}", each(plain, change)) }
}

/// White that one can see through lightens a dark ground. On a light one it has to darken.
fn glint(colour: u32, seen: f32) -> Option<String> {
    (colour == 0xFFFFFF && seen < 1.0).then(|| format!("color-mix(in srgb,var(--k-ink,#fff) {:.0}%,transparent)", seen * 100.0))
}

/// A black shadow, as deep as the look wants it.
fn shade(colour: u32, seen: f32) -> Option<String> {
    (colour == 0 && seen > 0.0).then(|| format!("rgb(0 0 0/calc({seen:.2}*var(--k-shade,1)))"))
}

/// A part of a fade: black runs into the panel, whatever that is made of.
fn fade(colour: u32, seen: f32) -> Option<String> {
    let known = [0x000000, 0x121212].contains(&colour) && seen > 0.0;
    known.then(|| if seen == 1.0 { format!("var(--k-card,#{colour:06x})") } else { format!("color-mix(in srgb,var(--k-card,#{colour:06x}) {:.0}%,transparent)", seen * 100.0) })
}

/// `value` with every colour in it changed by `change`, which gets the colour and how much of it is seen.
fn each(value: &str, change: fn(u32, f32) -> Option<String>) -> String {
    let mut parts = value.split('#');
    let mut out = parts.next().unwrap_or_default().to_string();
    for part in parts {
        let end = part.find(|sign: char| !sign.is_ascii_hexdigit()).unwrap_or(part.len());
        let (digits, rest) = part.split_at(end);
        let full: String = if digits.len() < 6 { digits.chars().flat_map(|digit| [digit, digit]).collect() } else { digits.into() };
        let number = u32::from_str_radix(&full, 16).unwrap_or_default();
        let new = match full.len() {
            6 => change(number, 1.0),
            8 => change(number >> 8, (number & 255) as f32 / 255.0),
            _ => None,
        };
        // Spotify leaves out the space between a colour and its place, which only works behind a plain colour.
        let gap = if new.is_some() && rest.starts_with(|sign: char| sign.is_ascii_digit() || sign == '-' || sign == '.') { " " } else { "" };
        out.push_str(&new.unwrap_or_else(|| format!("#{digits}")));
        out.push_str(gap);
        out.push_str(rest);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_colours_get_names() {
        let css = r#".a:hover{color:#fff;background-color:#121212!important}.b{fill:#1db954;border-color:#282828;content:"color:#fff;}"}@media (min-width:9px){.c{background:#000}}"#;
        assert_eq!(relight(css), r#".a:hover{color:var(--k-ink,#fff);background-color:var(--k-card,#121212)!important}.b{fill:var(--k-accent,#1db954);border-color:var(--k-line,#282828);content:"color:#fff;}"}@media (min-width:9px){.c{background:var(--k-page,#000)}}"#);
    }

    #[test]
    fn fades_and_shadows_follow() {
        for (css, wanted) in [
            ("a{background-image:linear-gradient(#0009 0%,var(--background-base)100%),var(--background-noise)}", "a{background-image:linear-gradient(color-mix(in srgb,var(--k-card,#000000) 60%,transparent) 0%,var(--background-base)100%),var(--background-noise)}"),
            ("a{background:linear-gradient(#12121200,#121212)!important}", "a{background:linear-gradient(#12121200,var(--k-card,#121212))!important}"),
            ("a{--carousel-end-chevron-gradient:#121212b3}", "a{--carousel-end-chevron-gradient:color-mix(in srgb,var(--k-card,#121212) 70%,transparent)}"),
            ("a{box-shadow:0 8px 24px #00000080,0 0 0 1px #fff3}", "a{box-shadow:0 8px 24px rgb(0 0 0/calc(0.50*var(--k-shade,1))),0 0 0 1px #fff3}"),
            ("a{color:#ffffffb3!important;background-color:#ffffff1a}", "a{color:color-mix(in srgb,var(--k-ink,#fff) 70%,transparent)!important;background-color:color-mix(in srgb,var(--k-ink,#fff) 10%,transparent)}"),
            ("a{background-image:linear-gradient(#0009 0%,#0000)}", "a{background-image:linear-gradient(#0009 0%,#0000)}"),
        ] {
            assert_eq!(relight(css), wanted);
        }
    }

    #[test]
    fn everything_else_stays() {
        for css in ["", "a", "a{", "a:b{c}", ".x{color:#0000001a;background:url(data:image/svg+xml;utf8,#fff);--own:#fff;color:red}", ".x{background:#000 url(a)}", "}{;:", "/* don't; */", r#".x{content:"\";color:#fff"}"#, "a{color:#e91429}"] {
            assert_eq!(relight(css), css);
        }
        assert_eq!((read("white"), read("#abc"), read("#12"), read("#zzzzzz")), (Some(0xFFFFFF), Some(0xAABBCC), None, None));
    }
}
