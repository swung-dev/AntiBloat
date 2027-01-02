//! The last seconds in memory: pictures as the graphics card packed them, and the sound as it was heard. A clip is cut out of it, a recording reads along.
use std::{collections::VecDeque, sync::Arc};

/// Time is counted in 100 ns since Windows started, as Windows does it for pictures and sound
pub const SECOND: i64 = 10_000_000;
/// Moments of sound in a second
pub const RATE: i64 = 48_000;
/// Sound is this inexact about its time. Up to here it follows on without a gap, or every wobble would be heard.
const LOOSE: i64 = RATE / 25;
/// A recording reads this far behind
pub const LEAST: i64 = 4 * SECOND;

pub struct Picture { pub at: i64, /** Needs no other picture */ pub key: bool, pub data: Vec<u8> }

/// The number of the moment of sound at a time
pub fn moment(at: i64) -> i64 { (at as i128 * RATE as i128 / SECOND as i128) as i64 }

/// Stereo, 16 bit
#[derive(Default)]
pub struct Track { first: i64, heard: VecDeque<i16> }
impl Track {
    fn end(&self) -> i64 { self.first + self.heard.len() as i64 / 2 }
    /// `at`: number of the first moment in `l`. Nothing is heard while nothing plays, so there can be gaps.
    pub fn put(&mut self, at: i64, l: &[i16]) {
        if self.heard.is_empty() { self.first = at; }
        let off = at - self.end();
        if off > LOOSE { self.heard.extend(std::iter::repeat_n(0, off as usize * 2)); }
        let twice = if off < -LOOSE { (-off) as usize * 2 } else { 0 };
        if twice < l.len() { self.heard.extend(&l[twice..]); }
    }
    /// Silence where nothing was heard
    pub fn read(&self, from: i64, to: i64) -> Vec<i16> {
        let mut l = vec![0; (to - from).max(0) as usize * 2];
        let (a, b) = (from.max(self.first), to.min(self.end()));
        if a < b { for (to, v) in l[(a - from) as usize * 2..].iter_mut().zip(self.heard.range((a - self.first) as usize * 2..(b - self.first) as usize * 2)) { *to = *v; } }
        l
    }
    fn forget(&mut self, before: i64) {
        let n = ((before - self.first).max(0) as usize * 2).min(self.heard.len());
        self.heard.drain(..n);
        self.first += n as i64 / 2;
    }
}

/// A piece of the last seconds
pub struct Cut { pub pictures: Vec<Arc<Picture>>, /** What the PC played, and the microphone */ pub sound: [Vec<i16>; 2] }

pub struct Store { pub pictures: VecDeque<Arc<Picture>>, bytes: usize, pub sound: [Track; 2], /** How long something is kept */ pub keep: i64, /** Bytes */ most: usize }
impl Store {
    pub fn new(seconds: u32, most: usize) -> Store { Store { pictures: VecDeque::new(), bytes: 0, sound: Default::default(), keep: (seconds as i64 * SECOND).max(LEAST), most } }
    pub fn push(&mut self, p: Picture) {
        // Nothing can be shown before the first whole picture
        if self.pictures.is_empty() && !p.key { return; }
        self.bytes += p.data.len();
        let old = p.at - self.keep;
        self.pictures.push_back(Arc::new(p));
        // Always up to the next whole picture, because the others build on it
        while let Some(next) = self.pictures.iter().skip(1).position(|p| p.key).map(|n| n + 1) {
            if self.pictures[next].at > old && self.bytes <= self.most { break; }
            for p in self.pictures.drain(..next) { self.bytes -= p.data.len(); }
        }
        let first = moment(self.pictures[0].at);
        for t in &mut self.sound { t.forget(first); }
    }
    /// How much of it is there, 0 to `keep`
    pub fn long(&self) -> i64 { self.pictures.front().zip(self.pictures.back()).map_or(0, |(a, b)| b.at - a.at) }
    #[cfg(test)]
    pub fn bytes(&self) -> usize { self.bytes }
    /// The time before `end`, a little more because it begins with a whole picture
    pub fn cut(&self, long: i64, end: i64) -> Option<Cut> {
        let last = self.pictures.iter().rposition(|p| p.at <= end)?;
        let from = self.pictures.iter().take(last + 1).rposition(|p| p.key && p.at <= end - long).unwrap_or(0);
        let (a, b) = (moment(self.pictures[from].at), moment(end));
        Some(Cut { pictures: self.pictures.range(from..=last).cloned().collect(), sound: [0, 1].map(|n| self.sound[n].read(a, b)) })
    }
}
/// Both at once, without running over
pub fn mix(a: &mut [i16], b: &[i16]) { for (a, b) in a.iter_mut().zip(b) { *a = a.saturating_add(*b); } }

#[cfg(test)]
mod tests {
    use super::*;
    /// 60 pictures a second, every 120th is whole
    fn full(seconds: i64, keep: u32, size: usize, most: usize) -> Store {
        let mut s = Store::new(keep, most);
        for n in 0..seconds * 60 {
            let at = n * SECOND / 60;
            for (k, t) in s.sound.iter_mut().enumerate() { let v = (n % 100) as i16 + k as i16 * 1000; t.put(moment(at), &vec![v; 1600]); }
            s.push(Picture { at, key: n % 120 == 0, data: vec![0; size] });
        }
        s
    }
    #[test]
    fn keeps_the_last_seconds_and_no_more() {
        let s = full(100, 30, 1000, usize::MAX);
        assert!(s.pictures[0].key && (30 * SECOND..33 * SECOND).contains(&s.long()), "{}", s.long());
        assert_eq!(s.bytes(), s.pictures.len() * 1000);
        assert!(s.sound.iter().all(|t| t.first == moment(s.pictures[0].at)));
        let s = full(100, 30, 1000, 600_000);
        assert!(s.pictures[0].key && s.bytes() <= 600_000 && s.long() > 7 * SECOND, "the memory has an end: {} {}", s.bytes(), s.long());
        assert_eq!(full(20, 0, 10, usize::MAX).long() / SECOND, 5, "enough for a recording to read along");
        let mut s = Store::new(30, usize::MAX);
        s.push(Picture { at: 5, key: false, data: vec![1] });
        assert!(s.pictures.is_empty() && s.cut(SECOND, 9).is_none(), "nothing before the first whole picture");
    }
    #[test]
    fn cuts_where_it_can_begin() {
        let s = full(100, 60, 1, usize::MAX);
        let end = 90 * SECOND;
        let c = s.cut(15 * SECOND, end).unwrap();
        assert!(c.pictures[0].key && (15 * SECOND..=17 * SECOND).contains(&(end - c.pictures[0].at)) && c.pictures.last().unwrap().at == end);
        assert_eq!(c.sound[0].len() as i64, 2 * (moment(end) - moment(c.pictures[0].at)));
        let n = (c.pictures[0].at * 60 / SECOND) as i16;
        assert_eq!((c.sound[0][0], c.sound[1][0]), (n % 100, n % 100 + 1000), "sound and picture begin together");
        // More than there is
        assert_eq!(s.cut(500 * SECOND, end).unwrap().pictures[0].at, s.pictures[0].at);
    }
    #[test]
    fn sound_stays_in_its_place() {
        let mut t = Track::default();
        t.put(1000, &[1; 200]);
        // A little late, a little early: it follows on
        t.put(1110, &[2; 200]);
        t.put(1190, &[3; 200]);
        assert_eq!((t.end(), t.read(1100, 1101)), (1300, vec![2, 2]));
        // Silence in between
        t.put(1300 + 5000, &[4; 200]);
        assert_eq!((t.read(1299, 1301), t.read(6299, 6301), t.end()), (vec![3, 3, 0, 0], vec![0, 0, 4, 4], 6400));
        // The same again is not heard twice
        t.put(1000, &[5; 200]);
        assert_eq!(t.end(), 6400);
        assert_eq!(t.read(6399, 6402), vec![4, 4, 0, 0, 0, 0]);
        assert_eq!(t.read(0, 3), vec![0; 6]);
        t.forget(6390);
        assert_eq!((t.first, t.read(6389, 6391)), (6390, vec![0, 0, 4, 4]));
        t.forget(9_000_000);
        t.put(9_100_000, &[6; 2]);
        assert_eq!((t.first, t.end()), (9_100_000, 9_100_001), "hours of silence take no memory");
        let mut a = [30_000, -30_000, 5];
        mix(&mut a, &[10_000, -10_000, 6]);
        assert_eq!(a, [i16::MAX, i16::MIN, 11]);
    }
}
