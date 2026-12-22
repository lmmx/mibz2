//! Staged only: `checks MUTANTS FILE...`. Every growing room, started at sizes that force growth,
//! against one-thread `decode`: the same bytes when it accepts, a refusal for every input `decode`
//! rejects, and acceptance of everything the fresh direct route accepts. After every mutant the
//! same room decodes the good file again: nothing stale may reach the output.
use mibz2::placed::contiguous::attempt_room;
use mibz2::room::{self, How, Kept, Map, Room};
use std::sync::atomic::Ordering::Relaxed;

/// `checks refuse SMALL BIG` under refuse_mremap.c: an extension the kernel refuses is a refusal, and
/// the room still serves what fits.
fn refused(small: &str, big: &str) {
    let (s, b) = (std::fs::read(small).unwrap(), std::fs::read(big).unwrap());
    let want = mibz2::decode(&s).unwrap();
    let mut m = Map::new();
    for _ in 0..2 {
        let n = attempt_room(&s, 4, &mut m, None, None).expect("fits");
        assert!(m.bytes()[..n] == want[..]);
        assert!(attempt_room(&b, 4, &mut m, None, None).is_none(), "mremap was not refused");
    }
    println!("refused mremap: the larger file is refused, the smaller still decodes: ok");
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a[0] == "refuse" {
        return refused(&a[1], &a[2]);
    }
    let mutants: usize = a[0].parse().unwrap();
    let mut x = 0x9e37_79b9_7f4a_7c15u64;
    let mut rnd = move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x as usize
    };
    for f in &a[1..] {
        let good = std::fs::read(f).unwrap();
        let raw = mibz2::decode(&good).unwrap();
        let fits = |v: &[u8]| {
            let mut r = Kept { v: Vec::new(), how: How::Refuse };
            attempt_room(v, 4, &mut r, None, None).is_some()
        };
        let base = fits(&good);
        let hows = [How::Resize, How::Copy, How::Replace];
        let (mut tried, mut accepted, mut more) = (0, 0, 0);
        for start in [1, 4096, raw.len() / 3, raw.len().saturating_sub(1), raw.len(), raw.len() + 5] {
            for w in [1, 3, 4, 10] {
                for how in hows {
                    let mut r = Kept { v: vec![0xAA; start.max(1)], how };
                    let n = attempt_room(&good, w, &mut r, None, None);
                    tried += 1;
                    if let Some(n) = n {
                        assert!(r.v[..n] == raw[..], "{f} {how:?} start {start} workers {w}");
                        accepted += 1;
                    } else {
                        assert!(!base, "{f} {how:?} start {start} workers {w}: refused what fresh accepts");
                    }
                }
            }
        }
        // the map, first as made and then warmed by its own earlier output
        let mut m = Map::new();
        for _ in 0..2 {
            let n = attempt_room(&good, 4, &mut m, None, None);
            assert!(n.is_some() || !base);
            if let Some(n) = n {
                assert!(m.bytes()[..n] == raw[..]);
            }
        }
        if raw.len() > 4096 {
            // map growth alone, page by page counts, with a prefix that must survive
            let mut m = Map::new();
            m.begin(1).unwrap();
            m.bytes()[..4096].copy_from_slice(&raw[..4096]);
            for n in [8192, 1 << 20, (1 << 20) + 1, 80 << 20] {
                m.grow(4096, n, n, 4).unwrap();
                assert!(m.bytes()[..4096] == raw[..4096] && m.bytes()[4096..].iter().all(|&b| b == 0));
            }
        }
        let grows = room::GROWS.load(Relaxed);
        let mut rejected = 0;
        let mut rooms: Vec<Box<dyn Room>> = vec![Box::new(Map::new())];
        rooms.extend(hows.map(|how| Box::new(Kept { v: vec![0x55; raw.len() / 3 + 1], how }) as Box<dyn Room>));
        for i in 0..mutants {
            let mut bad = good.clone();
            match i % 4 {
                0 => {
                    let at = rnd() % bad.len();
                    bad[at] ^= 1 << (rnd() % 8);
                }
                1 => bad.truncate(rnd() % good.len()),
                2 => {
                    let at = rnd() % bad.len();
                    let to = (at + rnd() % 64).min(bad.len());
                    bad[at..to].fill(rnd() as u8);
                }
                _ => bad.extend_from_slice(&good[..rnd() % good.len().min(5000)]),
            }
            let want = mibz2::decode(&bad);
            let r = &mut rooms[i / 4 % 4];
            match (attempt_room(&bad, 1 + i % 10, r.as_mut(), None, None), &want) {
                (Some(n), Ok(w)) => assert!(r.bytes()[..n] == w[..]),
                (Some(_), Err(e)) => panic!("{f} mutant {i}: accepted what decode rejects: {e}"),
                (None, w) => {
                    rejected += w.is_err() as usize;
                    assert!(w.is_err() || !fits(&bad), "{f} mutant {i}: refused what fresh accepts");
                }
            }
            if i % 3 == 0 {
                if let Some(n) = attempt_room(&good, 4, r.as_mut(), None, None) {
                    assert!(r.bytes()[..n] == raw[..], "{f} mutant {i}: stale bytes");
                    more += 1;
                }
            }
        }
        println!("{f}: {tried} forced starts, {accepted} accepted, {grows} growths so far; {mutants} mutants, {rejected} rejected by both, {more} good decodes after one: ok");
    }
}
