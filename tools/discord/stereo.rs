//! Stereo for the own voice. Discord's part for voice sends every microphone through filters for echo, noise and volume, and those know one channel: whatever Discord is asked for, left and right come out the same.
//! Before them it looks whether they have nothing to do: `test al, al; je on; cmp [rsi+x], 9; jg past`. Here that question becomes another one: `cmp r12, 2; jae past`. `r12` is the number of channels that are recorded. So two channels pass the filters by and one goes through them as always, and stereo can be switched while a call runs. Two channels and a high rate are asked for with Discord's own options.
//! Measured with two tones into the real part and a voice server on this PC: they arrive more than 90 dB apart. Without the change both sides carry the left one.

/// 84 C0 74 0D 83 BE ?? ?? 00 00 09 0F 8F ?? ?? 00 00
const PLACE: [Option<u8>; 17] = [Some(0x84), Some(0xC0), Some(0x74), Some(0x0D), Some(0x83), Some(0xBE), None, None, Some(0), Some(0), Some(0x09), Some(0x0F), Some(0x8F), None, None, Some(0), Some(0)];
/// Shortly after it the form of the sound is written down: `mov [rsp+50h], ebp; mov [rsp+58h], r12`, samples a second and channels. That is how `r12` is known to be the channels.
const FORM: [u8; 9] = [0x89, 0x6C, 0x24, 0x50, 0x4C, 0x89, 0x64, 0x24, 0x58];
const NEAR: usize = 128;

/// Where the filters begin. It has to be there exactly once, or this is another version than the ones that are known.
fn place(b: &[u8]) -> Option<usize> {
    let mut l = b.windows(PLACE.len()).enumerate().filter(|(_, w)| w.iter().zip(PLACE).all(|(b, p)| p.is_none_or(|p| p == *b))).map(|w| w.0);
    let at = l.next().filter(|_| l.next().is_none())?;
    b.get(at..at + NEAR)?.windows(FORM.len()).any(|w| w == FORM).then_some(at)
}
/// Leads two channels past the filters. `false`: not a version this fits to, and nothing was changed.
pub fn wide(b: &mut [u8]) -> bool {
    let Some(at) = place(b) else { return false };
    let far = i32::from_le_bytes([b[at + 13], b[at + 14], b[at + 15], b[at + 16]]);
    // The jump ends seven bytes earlier than the old one and leads to the same place. The rest is one instruction that does nothing.
    let new = [&[0x49, 0x83, 0xFC, 0x02, 0x0F, 0x83][..], &(far + 7).to_le_bytes(), &[0x0F, 0x1F, 0x80, 0, 0, 0, 0]].concat();
    b[at..at + new.len()].copy_from_slice(&new);
    true
}
/// Discord's own script beside it, for the changed file. `None`: it loads its part in another way than before.
pub fn script(s: &str) -> Option<String> { const OWN: &str = "./discord_voice.node"; (s.matches(OWN).count() == 1).then(|| s.replace(OWN, "./stereo.node")) }

#[cfg(test)]
mod tests {
    use super::*;
    const SAMPLE: [u8; 17] = [0x84, 0xC0, 0x74, 0x0D, 0x83, 0xBE, 0x80, 0x02, 0, 0, 0x09, 0x0F, 0x8F, 0x39, 0x01, 0, 0];
    fn code() -> Vec<u8> { [&[0xCC; 9][..], &SAMPLE, &[0x90; 40], &FORM, &[0xCC; 200]].concat() }
    #[test]
    fn two_channels_jump_to_the_same_place() {
        let mut b = code();
        let was = b.clone();
        assert!(wide(&mut b));
        assert!(b[..9] == was[..9] && b[26..] == was[26..], "nothing around it is changed");
        assert_eq!(b[9..15], [0x49, 0x83, 0xFC, 0x02, 0x0F, 0x83]);
        // From the end of each jump
        assert_eq!(9 + 10 + i32::from_le_bytes(b[15..19].try_into().unwrap()), 9 + 17 + 0x139);
        // Done is done
        assert!(!wide(&mut b));
    }
    #[test]
    fn another_version_stays_as_it_is() {
        // Nothing of it, half of it, twice, and with the channels somewhere else
        for b in [vec![], vec![0xCC; 300], code()[..25].to_vec(), [code(), code()].concat(), [&SAMPLE[..], &[0x90; 300]].concat(), [&SAMPLE[..], &[0x90; 200], &FORM].concat()] { let mut c = b.clone(); assert!(!wide(&mut c) && c == b); }
    }
    #[test]
    fn the_script_loads_the_changed_part() {
        assert_eq!(script("require('./discord_voice.node');").as_deref(), Some("require('./stereo.node');"));
        assert!(script("").is_none() && script("'./discord_voice.node' './discord_voice.node'").is_none());
    }
    /// `VOICE`: files of Discord, parted by `;`. With `OUT` the changed one is written there.
    #[test]
    #[ignore = "needs discord_voice.node"]
    fn fits_the_real_part() {
        for f in std::env::var("VOICE").unwrap().split(';') { let mut b = std::fs::read(f).unwrap(); let ok = wide(&mut b); println!("{ok} {f}"); assert!(ok); if let Some(o) = std::env::var_os("OUT") { std::fs::write(o, b).unwrap(); } }
    }
}
