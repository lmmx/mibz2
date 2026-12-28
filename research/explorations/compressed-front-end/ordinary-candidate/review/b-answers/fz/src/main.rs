mod make;
mod routes;
use make::*;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

fn hits() -> Vec<u64> { text::runs::HITS.iter().map(|x| x.load(Relaxed)).collect() }

/// The inner functions, both trees, one state for all of a thread's blocks
fn inner(seed: u64, cases: u64) -> u64 {
    let mut bad = 0;
    let mut r = Rng::new(seed);
    let (mut s, mut t) = (stock::runs::probe::P::default(), text::runs::probe::P::default());
    let least = 27_000usize;
    for case in 0..cases {
        let big = r.yes(0.12);
        let m = match r.to(6) {
            0 => r.pick(&[26_300, 26_400, 26_500, 26_550, 26_600, 26_620, 26_624, 26_625, 26_650, 26_700, 26_800]) + r.us(0, 40),
            1 => 2048 * r.us(13, 30) + r.us(0, 6) - 3,
            2 => 2048 * r.us(13, 30) + r.us(0, 400) - 200,
            _ => if big { r.us(least, 675_000) } else { r.us(least, 90_000) },
        };
        let rows = match r.to(6) { 0 => 100_000 * r.us(1, 9), 1 | 2 => 900_000, 3 => 4_000_000, _ => 100_000 * r.us(5, 12) };
        let l = like(&mut r, m, rows);
        let mut b = block(&mut r, &l);
        let mut note = String::new();
        if r.yes(0.08) {
            // a run of too many digits somewhere
            let at = match r.to(4) { 0 => 0, 1 => b.syms.len(), _ => r.us(0, b.syms.len()) };
            let n = r.pick(&[17, 19, 20, 21, 22, 23, 30, 31, 32, 33, 40, 64, 100, 3000]); let v = r.to(3);
            for _ in 0..n { b.syms.insert(at, if v == 2 { r.to(2) as u16 } else { v as u16 }); }
            note = format!("{n} digits at {at}");
        }
        let runs = b.runs();
        let n: u64 = runs.as_ref().map_or(900_000, |x| x.iter().map(|x| x.1).sum());
        let max = match r.to(if n > 900_000 { 7 } else { 12 }) {
            0 => n, 1 => n - 1, 2 => n + 1, 3 => n + r.to(300), 4 => n.saturating_sub(r.to(300)), 5 => r.to(n) + 1,
            6 => (1 << 22) - 2, 7 => (1 << 22) - 1, _ => n.div_ceil(100_000).clamp(1, 9) * 100_000,
        } as usize;
        let (bytes, mut wide) = b.compact();
        if r.yes(0.01) && !wide.is_empty() { let i = r.us(0, wide.len() - 1); match r.to(3) { 0 => { wide.remove(i); } 1 => wide[i] = wide[i].saturating_sub(1), _ => { let x = wide[i]; wide.insert(i, x); } } note += " side list changed"; }
        let odd = note.contains("side");
        let cap = if r.yes(0.9) { 900_100 } else { bytes.len() + r.us(0, 120_000) };
        let junk = if r.yes(0.5) { Some(r.next() as u8) } else { None };
        let (seq, eob) = (b.seq(), b.eob());
        let scalar = r.yes(0.01);
        let say = |what: &str| println!("DIFFERENT {what}: seed {seed} case {case} {l:?} symbols {} rows {n} bound {max} capacity {cap} {note}", bytes.len());
        // (a caller that asks which error it is, or the pool's; the pool's on odd blocks says less)
        let which = odd || r.yes(0.6);
        let a = s.front(&bytes, &wide, &seq, eob, max, cap, junk, scalar, true);
        let c = t.front(&bytes, &wide, &seq, eob, max, cap, junk, scalar, which);
        let mut fine = true;
        if which || a.res.is_ok() || c.res.is_ok() {
            fine = a.res == c.res && a.recs == c.recs && a.counts == c.counts && (a.len, a.trusted, a.injective) == (c.len, c.trusted, c.injective);
        } else { fine &= !c.trusted && c.len == 0 && !c.injective; }
        if !fine { bad += 1; say("front"); println!("  {:?} {:?} {} {} | {:?} {:?} {} {}", a.res, a.len, a.trusted, a.injective, c.res, c.len, c.trusted, c.injective); continue; }
        // against the plain reading
        if !odd {
            match (&runs, &a.res) {
                (Some(x), Ok(k)) => { let (rec, cnt, len) = records(x); if rec != a.recs || cnt != a.counts || len != *k || len > max { bad += 1; say("plain"); } }
                (Some(_), Err(e)) => if n as usize <= max || e != "BlockTooLong" { bad += 1; say("plain, error"); },
                (None, Ok(_)) => { bad += 1; say("plain, too long a run"); }
                _ => {}
            }
        }
        let Ok(len) = a.res else { continue };
        if len < 1 << 24 {
            let (x, y) = (s.fill(len), t.fill(len));
            if x != y { bad += 1; say("fill"); }
            // (and for another number of rows than there are)
            if r.yes(0.02) { let q = len + r.us(0, 2) - 1; if s.fill(q) != t.fill(q) { bad += 1; say("fill, another number"); } }
        }
        if r.yes(0.1) {
            // (the row anywhere, and at the ends of a run)
            let runs = runs.as_ref().unwrap(); let k = r.us(0, runs.len() - 1); let at = runs[..k].iter().map(|x| x.1).sum::<u64>() as u32; let w = runs[k].1 as u32;
            let ps = [0, len as u32 - 1, r.to(len as u64) as u32, at, at + w - 1, at + w / 2, (at + 1).min(len as u32 - 1)];
            if let Some(x) = t.asks(len, &ps) { bad += 1; say(&x); }
        }
        if len <= 900_000 && r.yes(0.35) {
            let p = match r.to(4) { 0 => 0, 1 => len - 1, _ => r.us(0, len - 1) } as u32;
            for how in [0, 1, 2, 3, 4] {
                if r.yes(0.4) { let (x, y) = (s.invert(len, p, how), t.invert(len, p, how)); if x != y { bad += 1; say(&format!("invert {how} p {p}: {} {}", x.0, y.0)); } }
            }
        }
    }
    bad
}

/// Blocks at the caps of the open kernel
fn caps(seed: u64, cases: u64) -> u64 {
    let mut bad = 0;
    let mut r = Rng::new(seed ^ 0xCA);
    let (mut s, mut t) = (stock::runs::probe::P::default(), text::runs::probe::P::default());
    for case in 0..cases {
        let n = match r.to(4) { 0 => 900_000 - r.us(0, 3), 1 => r.us(5_000, 100_000), _ => r.us(100_000, 900_000) };
        let (l, p) = dense(&mut r, n);
        let b = of_column(&l); let (bytes, wide) = b.compact(); let (seq, eob) = (b.seq(), b.eob());
        let a = s.front(&bytes, &wide, &seq, eob, 900_000, 900_100, None, false, true);
        let c = t.front(&bytes, &wide, &seq, eob, 900_000, 900_100, None, false, true);
        if a.recs != c.recs || a.res != c.res { bad += 1; println!("DIFFERENT caps front: seed {seed} case {case}"); }
        if a.res != Ok(n) { println!("not as made {:?} {n}", a.res); bad += 1; continue; }
        if let Some(x) = t.asks(n, &[p, 0, n as u32 - 1, r.us(0, n - 1) as u32, n as u32]) { bad += 1; println!("DIFFERENT caps: seed {seed} case {case} {x}"); }
        for how in [0, 1, 2, 3] { if r.yes(0.6) { let (x, y) = (s.invert(n, p, how), t.invert(n, p, how)); if x != y { bad += 1; println!("DIFFERENT caps: seed {seed} case {case} invert {how} n {n} p {p}: {} {}", x.0, y.0); } } }
    }
    bad
}

/// The run finder
fn finder(seed: u64, cases: u64) -> u64 {
    let mut bad = 0;
    let mut r = Rng::new(seed ^ 0xF1);
    let (mut s, mut t) = (stock::runs::probe::P::default(), text::runs::probe::P::default());
    for case in 0..cases {
        let n = match r.to(5) { 0 => r.us(0, 300), 1 => 62 * r.us(1, 200) + r.us(0, 12), 2 => 62 * 64 * r.us(1, 8) + r.us(0, 80), 3 => r.us(1000, 60_000), _ => r.us(100, 9000) };
        let mut d: Vec<u8> = Vec::with_capacity(n + 300);
        let how = r.to(6);
        let letters = r.pick(&[1, 1, 2, 2, 3, 4, 20, 256]) as u64;
        let mut phase = 0;
        while d.len() < n {
            match how {
                0 => d.push(r.to(letters) as u8),
                // runs of 1 to 9 or 4 to 259 equal bytes, and their counts; at a border, or anywhere
                1 | 2 => { let c = r.to(letters.max(2)) as u8; let w = if how == 1 { r.us(1, 9) } else { r.us(1, 259) }; d.resize(d.len() + w, c); }
                3 => { while d.len() % 62 != phase { d.push(d.len() as u8); } phase = r.us(0, 61); let c = r.next() as u8; let w = r.pick(&[3, 4, 5, 6, 7, 8, 9, 10, 62, 63, 124, 259]); d.resize(d.len() + w, c); let e = if r.yes(0.3) { c } else { r.next() as u8 }; d.push(e); }
                4 => { let quiet = r.us(0, 6000); for _ in 0..quiet { let x = (d.len() * 7) as u8; d.push(x); } let k = r.us(1, 1500); for _ in 0..k { let c = r.to(3) as u8; let w = r.us(1, 6); d.resize(d.len() + w, c); } }
                _ => { let c = r.to(letters) as u8; d.resize(d.len() + 4, c); let e = if r.yes(0.5) { c } else { r.to(256) as u8 }; d.push(e); if r.yes(0.2) { d.push(!c); } }
            }
        }
        if r.yes(0.7) { d.truncate(n); }
        let same = if r.yes(0.2) { let room = r.us(0, 9000); s.find_runs_in(&d, room) == t.find_runs_in(&d, room) } else { s.find_runs(&d) == t.find_runs(&d) };
        if !same { bad += 1; println!("DIFFERENT finder: seed {seed} case {case} {how} {n}"); }
    }
    bad
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let num = |i: usize| a.get(i).map_or(0, |x| x.parse::<u64>().unwrap());
    let bad = AtomicU64::new(0);
    match a[0].as_str() {
        // inner SEED CASES THREADS
        "inner" | "runs" | "caps" => {
            let f = match a[0].as_str() { "inner" => inner, "caps" => caps, _ => finder };
            std::thread::scope(|s| for i in 0..num(3).max(1) { let (bad, num) = (&bad, &num); s.spawn(move || {
                let x = std::panic::catch_unwind(|| f(num(1) + 1000 * i, num(2)));
                match x { Ok(x) => { bad.fetch_add(x, Relaxed); } Err(_) => { println!("PANIC in seed {}", num(1) + 1000 * i); bad.fetch_add(1, Relaxed); } }
            }); });
            println!("{} seed {}: {} cases, {} bad; front taken {}, too long {}, left {}, by rows {}, count yes {}, no {}, none {}, stopped in a pass {}", a[0], num(1), num(2) * num(3).max(1), bad.load(Relaxed), hits()[0], hits()[1], hits()[2], hits()[3], hits()[4], hits()[5], hits()[6], hits()[7]);
        }
        _ => routes::go(&a, &bad),
    }
    std::process::exit(i32::from(bad.load(Relaxed) > 0));
}
