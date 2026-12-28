//! Whole files by every public way to decode, both trees
use crate::make::*;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

macro_rules! tree {
    ($m:ident) => {
        pub mod $m {
            use $m::{bwt, parallel, placed, pooled, BzReader, Kernels};
            use std::io::{BufRead, Read};
            fn say(bytes: &[u8], end: String) -> String { use std::hash::Hasher; let mut h = std::hash::DefaultHasher::new(); h.write(bytes); format!("{} {:016x} {end}", bytes.len(), h.finish()) }
            fn whole(r: Result<Vec<u8>, $m::Error>) -> String { match r { Ok(v) => say(&v, "sound".into()), Err(e) => say(&[], format!("{e:?}")) } }
            fn read<R: Read>(mut r: BzReader<R>, how: u32) -> String {
                let mut v = Vec::new();
                let end = match how % 4 {
                    0 | 1 => r.read_to_end(&mut v).map(|_| ()),
                    2 => loop { let n = match r.fill_buf() { Ok(b) => { v.extend_from_slice(b); b.len() } Err(e) => break Err(e) }; if n == 0 { break Ok(()); } r.consume(n); },
                    _ => { let mut b = vec![0; 7001]; loop { match r.read(&mut b) { Ok(0) => break Ok(()), Ok(n) => v.extend_from_slice(&b[..n]), Err(e) => break Err(e) } } }
                };
                say(&v, end.map_or_else(|e| format!("{e:?}"), |()| "sound".into()))
            }
            pub const MANY: usize = 27;
            pub fn go(d: &[u8], route: usize, t: usize, how: u32) -> String {
                let k = Kernels::detect();
                let own = || std::io::Cursor::new(d.to_vec());
                match route {
                    0 => whole($m::decode(d)),
                    1 => { let r = placed::contiguous::decode_whole(d, t, t); let f = r.as_ref().map_or(false, |x| x.1); format!("{} again {f}", whole(r.map(|x| x.0))) }
                    2 => whole($m::decode_with::<bwt::Segmented>(d, k)),
                    3 => whole($m::decode_with::<bwt::OpenCells>(d, k)),
                    4 => whole($m::decode_with::<bwt::ForcedOpenCells>(d, k)),
                    5 => whole($m::decode_with::<bwt::Cells>(d, k)),
                    6 => whole($m::decode_with::<bwt::Cooperative<2>>(d, k)),
                    7 => whole($m::decode_with::<bwt::OpenCells>(d, Kernels::scalar())),
                    8 => whole($m::decode_parallel(d, t)),
                    9 => whole(parallel::with_machine(parallel::Machine::of(t, 2, 20 << 20), || parallel::with_general_from(t.max(2), || $m::decode_parallel(d, t)))),
                    10 => { let r = placed::contiguous::decode_limited(d, 2, t, 1 << 20); let f = r.as_ref().map_or(false, |x| x.1); format!("{} again {f}", whole(r.map(|x| x.0))) }
                    11 => { let mut to = vec![0; 1 << 24]; match placed::contiguous::try_decode_into(d, &mut to, t) { Some(n) => say(&to[..n], "sound".into()), None => "none".into() } }
                    12 => whole(placed::decode_placed(d, t, 4 << 20)),
                    13 => { let mut v = vec![]; let r = pooled::par_fused::decode_into(d, t, |b| v.extend_from_slice(b)); say(&v, r.map_or_else(|e| format!("{e:?}"), |()| "sound".into())) }
                    14 => { let mut v = vec![]; let r = pooled::decode_pooled_into(d, t, |b| v.extend_from_slice(b)); say(&v, r.map_or_else(|e| format!("{e:?}"), |()| "sound".into())) }
                    15 => read(BzReader::new(d), how),
                    16 => read(BzReader::parallel(own(), t), how),
                    17 => read(BzReader::parallel_in_memory_as(d.to_vec(), t, Some(t)), how),
                    18 => read(BzReader::parallel_in_memory_as(d.to_vec(), t, None), how),
                    19 => read(BzReader::parallel_workers(own(), t, 2 * t, k, true), how),
                    20 => read(BzReader::parallel_workers(own(), t, 2 * t, k, false), how),
                    21 => read(BzReader::parallel_pipelined(own(), 1 + t / 4, t.clamp(2, 4), 2 * t, k), how),
                    22 => read(BzReader::parallel_planned(own(), parallel::Plan::Teams { teams: 1 + t / 4, k: 2 }, 2 * t, k), how),
                    23 => read(BzReader::parallel_service(own(), 1, 2, t.min(4), 2 * t, k), how),
                    24 => read(BzReader::parallel_workers_with::<bwt::Segmented>(own(), t, 2 * t, k), how),
                    25 => read(BzReader::parallel_workers_with::<bwt::ForcedOpenCells>(own(), t, 2 * t, k), how),
                    _ => {
                        // the first stream's blocks as a caller's range
                        let Some(l) = d.get(3).filter(|x| (b'1'..=b'9').contains(x)) else { return "no level".into() };
                        let mut out = Vec::new();
                        let r = $m::decode_blocks(d, 32, d.len() as u64 * 8, u32::from(l - b'0'), k, &mut out);
                        say(&out, format!("{:?}", r.map(|r| (r.blocks, r.end, r.stream_end, r.stored_combined))))
                    }
                }
            }
        }
    };
}
tree!(stock);
tree!(text);

/// Bytes as they are before RLE1 is undone, with runs of four and their counts
fn plain(r: &mut Rng, n: usize) -> Vec<u8> {
    let mut t: Vec<u8> = Vec::with_capacity(n + 300);
    let how = r.to(6); let base = r.next() as u8; let few = r.pick(&[1u64, 2, 3, 6, 26, 90, 256]);
    let words: Vec<Vec<u8>> = (0..r.us(1, 4000)).map(|_| (0..r.us(1, 14)).map(|_| base.wrapping_add(r.to(few) as u8)).collect()).collect();
    let chance = r.pick(&[0.0, 0.001, 0.02, 0.3]);
    let mut at = 0usize;
    while t.len() < n {
        match how {
            0..=2 => { let k = (r.f() * r.f() * r.f() * words.len() as f64) as usize; t.extend_from_slice(&words[k]); }
            3 => t.push(base.wrapping_add((r.f() * r.f() * r.f() * r.f() * few as f64) as u8)),
            4 => { at = (at * 7 + 1) % 1009; t.push((at % few as usize) as u8 ^ base); if r.yes(0.05) { at = r.us(0, 1008); } }
            // binaries: words of four bytes, many zeros
            _ => { let x = r.to(few) as u32 * 0x0101; t.extend_from_slice(&[x as u8, (x >> 8) as u8, if r.yes(0.2) { r.next() as u8 } else { 0 }, if r.yes(0.7) { 0 } else { r.next() as u8 }]); }
        }
        if r.yes(chance) {
            // a run, sometimes from the middle of one, with any count; often two on end, or one across a window of 62 or a tile
            if r.yes(0.3) { while t.len() % 62 != 58 { t.push(t.len() as u8 | 1); } }
            for _ in 0..r.us(1, 3) { let c = r.pick(&[0, 32, base, 255]); t.extend_from_slice(&[c; 4]); t.push(match r.to(4) { 0 => c, 1 => 0, 2 => 255, _ => r.next() as u8 }); }
        }
    }
    t.truncate(n);
    t
}

pub struct Made { pub file: Vec<u8>, pub want: Option<Vec<u8>>, pub note: String }

pub fn file(r: &mut Rng) -> Made {
    let mut o = Bits::default(); let mut want = Some(vec![]); let mut note = String::new();
    for _ in 0..r.pick(&[1, 1, 1, 2]) {
        let level = r.pick(&[1, 1, 1, 1, 2, 3, 9]);
        o.put(0x425A_6830 + level as u64, 32);
        let bound = level * 100_000;
        let mut all = 0u32;
        for _ in 0..r.pick(&[1, 1, 2, 3, 5, 8]) {
            if level > 3 && all != 0 && r.yes(0.5) { break; }
            let (mut b, mut p, kind);
            match r.to(8) {
                0..=2 => {
                    let n = match r.to(4) { 0 => r.us(1, 40_000), 1 => bound.min(300_000), _ => r.us(40_000, bound.min(300_000)) };
                    let t = plain(r, n); let (l, q) = bwt(&t); (b, p, kind) = (of_column(&l), q, "text");
                }
                3 if r.yes(0.5) => { let n = bound - r.us(0, bound / 50); let (l, q) = dense(r, n); (b, p, kind) = (of_column(&l), q, "open"); }
                3 => {
                    // short runs and long ones by share: near what the open kernel takes
                    let n = bound - r.us(0, bound / 50); let c = r.us(3, 60); let mut l = vec![]; let thin = r.pick(&[0.2, 0.25, 0.27, 0.3, 0.4, 0.05]); let long = r.pick(&[17, 20, 40, 90, 300]); let w = r.us(1, 16);
                    let (mut m, mut last) = (0usize, 0);
                    while l.len() < n { let mut x = r.us(0, c - 1); if x == last { x = (x + 1) % c; } last = x; let w = if (m as f64) < thin * (l.len() + 40) as f64 { let w = r.us(1, w); m += w; w } else { r.us(17, long + 1) }; l.resize(l.len() + w, x as u8 * 4); }
                    l.truncate(n); (b, p, kind) = (of_column(&l), r.us(0, n - 1) as u32, "open");
                }
                4 => { let k = r.us(1, 60); let used = r.us(2, 9); let l = Like { used, first: 1, last: 0, ..like(r, k, 1000) }; let l = Like { fixed: 1, ..l }; b = block(r, &l); p = 0; kind = "tiny"; }
                _ => { let m = r.us(20_000, bound * 3 / 4); let mut l = like(r, m, bound); if r.yes(0.7) { l.long /= 10.0; } b = block(r, &l); p = 0; kind = "symbols"; }
            }
            if r.yes(0.02) { let i = r.us(0, b.syms.len()); for _ in 0..r.pick(&[20, 21, 22, 40]) { b.syms.insert(i, 0); } }
            let runs = b.runs();
            let mut n: u64 = runs.as_ref().map_or(0, |x| x.iter().map(|x| x.1).sum());
            // (mostly not over the bound)
            if n as usize > bound && r.yes(0.9) { while b.runs().is_some_and(|x| x.iter().map(|x| x.1).sum::<u64>() as usize > bound) { let k = b.syms.len(); b.syms.truncate(k - (k / 200).max(1)); } n = b.runs().map_or(0, |x| x.iter().map(|x| x.1).sum()); }
            // to the bound, or one past it
            if kind == "symbols" && runs.is_some() && (n as usize) < bound && r.yes(0.3) && b.syms.last().is_some_and(|&x| x > 1) { digits(&mut b.syms, bound as u64 - n + r.pick(&[0, 0, 0, 1])); }
            let runs = b.runs();
            n = runs.as_ref().map_or(0, |x| x.iter().map(|x| x.1).sum());
            if kind != "text" && kind != "open" { p = match r.to(5) { 0 => 0, 1 => (n.max(1) - 1) as u32, _ => r.to(n) as u32 }; }
            if r.yes(0.01) { p = n as u32 + r.to(2) as u32; }
            let good = runs.filter(|_| n as usize <= bound && u64::from(p) < n).map(|x| invert(&x, p)).and_then(|t| unrle(&t));
            let sum = good.as_ref().map_or(1, |g| crc(g)) ^ u32::from(r.yes(0.01)) * 4;
            let ok = good.as_ref().is_some_and(|g| crc(g) == sum);
            note += &format!("{level}{kind}:{}s{n}r{}u{} ", b.syms.len(), b.used.len(), if ok { "" } else { "!" });
            if ok { if let Some(w) = &mut want { w.extend_from_slice(&good.unwrap()); } } else { want = None; }
            put_block(&mut o, r, &b, p, sum);
            all = all.rotate_left(1) ^ sum;
        }
        let end = all ^ u32::from(r.yes(0.01));
        if end != all { want = None; note += "stream sum!"; }
        o.put(0x1772_4538_5090, 48); o.put(u64::from(end), 32); o.end();
    }
    Made { file: o.b, want, note }
}

/// Some of the routes for a file; what differs
fn compare(d: &[u8], r: &mut Rng, how_many: usize, want: Option<Option<&[u8]>>, name: &dyn Fn() -> String, answers: &AtomicU64) -> u64 {
    let mut bad = 0;
    let mut list: Vec<(usize, usize)> = vec![(0, 1), (1, 1)];
    if how_many == 0 { list = (0..stock::MANY).flat_map(|x| [1, 2, 4, 10].map(|t| (x, t))).collect(); }
    for _ in 0..how_many { list.push((r.us(1, stock::MANY - 1), r.pick(&[1, 2, 4, 10]))); }
    for (route, t) in list {
        let how = r.next() as u32;
        let (a, b) = (stock::go(d, route, t, how), text::go(d, route, t, how));
        answers.fetch_add(1, Relaxed);
        if a != b { bad += 1; println!("DIFFERENT route {route} threads {t} {}\n  shipped {a}\n  this    {b}", name()); }
        if let (Some(w), 0) = (want, route) {
            let fine = match w { Some(w) => a.starts_with(&format!("{} ", w.len())) && a.ends_with("sound"), None => !a.ends_with("sound") };
            if !fine { bad += 1; println!("NOT AS MADE {}: {a}", name()); }
        }
    }
    bad
}

pub fn go(a: &[String], bad: &AtomicU64) {
    let num = |i: usize| a.get(i).map_or(0, |x| x.parse::<u64>().unwrap());
    let answers = AtomicU64::new(0); let sound = AtomicU64::new(0);
    let quiet = std::env::var("NAMES").is_err();
    match a[0].as_str() {
        // made SEED FILES ROUTES THREADS [DIR]
        "made" => std::thread::scope(|s| for i in 0..num(4).max(1) { let (num, answers, sound) = (&num, &answers, &sound); s.spawn(move || {
            for case in 0..num(2) {
                let seed = (num(1) + i) * 1_000_000 + case; let mut r = Rng::new(seed);
                let m = file(&mut r);
                sound.fetch_add(u64::from(m.want.is_some()), Relaxed);
                if !quiet { println!("{seed}: {} {}", m.file.len(), m.note); }
                if let Some(dir) = a.get(5) { std::fs::write(format!("{dir}/m-{seed}.bz2"), &m.file).unwrap(); }
                let mut n = compare(&m.file, &mut r, num(3) as usize, Some(m.want.as_deref()), &|| format!("made {seed} {}", m.note), answers);
                // and damaged: a bit, a byte or a piece
                for _ in 0..2 { let mut d = m.file.clone(); for _ in 0..r.us(1, 2) { let x = r.us(4, d.len() - 1); match r.to(6) { 0 => d[x] = r.next() as u8, 1 => { d.truncate(x); break; }
                    // behind the end: bytes, a block's first six in them, a piece of the file, or its first block's start again
                    2 => { match r.to(4) { 0 => d.push(r.next() as u8), 1 => { for _ in 0..r.us(1, 9) { d.push(r.next() as u8); } d.extend_from_slice(&[0x31, 0x41, 0x59, 0x26, 0x53, 0x59]); d.extend_from_slice(&[0; 40]); } 2 => { let y = x.min(d.len() - 1); let z = d[y..].to_vec(); d.extend_from_slice(&z); } _ => { let z = d[..x].to_vec(); d.extend_from_slice(&z); } } break; }
                    _ => d[x] ^= 1 << r.to(8) } } n += compare(&d, &mut r, 1, None, &|| format!("made {seed} damaged {}", m.note), answers); }
                bad.fetch_add(n, Relaxed);
            }
        }); }),
        // hurt SEED COPIES ROUTES FILES..: damaged copies; COPIES 0: the files as they are, by every route
        "hurt" => for f in &a[4..] {
            let d = std::fs::read(f).unwrap(); let mut r = Rng::new(num(1) ^ d.len() as u64); let name = f.rsplit('/').next().unwrap();
            let mut n = 0;
            if num(2) == 0 { n += compare(&d, &mut r, num(3) as usize, None, &|| name.into(), &answers); }
            for c in 0..if d.len() < 20 { 0 } else { num(2) } { let mut e = d.clone(); let x = r.us(4, e.len() - 1); let kind = r.to(6); match kind { 0 => e[x] = r.next() as u8, 1 => e.truncate(x), 2 => { let y = r.us(4, e.len() - 1); let k = r.us(1, 4000).min(e.len() - x.max(y)); e.copy_within(y..y + k, x); } _ => e[x] ^= 1 << r.to(8) } n += compare(&e, &mut r, num(3) as usize, None, &|| format!("{name} copy {c} kind {kind} at {x}"), &answers); }
            bad.fetch_add(n, Relaxed);
        },
        _ => panic!("what?"),
    }
    let h: Vec<u64> = ::text::runs::HITS.iter().map(|x| x.load(Relaxed)).collect();
    println!("{} seed {}: {} answers ({} files sound), {} bad; front taken {}, too long {}, left {}, by rows {}, count yes {}, no {}, none {}, stopped in a pass {}", a[0], num(1), answers.load(Relaxed), sound.load(Relaxed), bad.load(Relaxed), h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
}
