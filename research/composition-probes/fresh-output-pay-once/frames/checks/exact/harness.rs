// run MODE ITERS WORKERS(,) SEED FILE...   MODE: plain | foul | dmg
use std::hash::Hasher;
use std::sync::atomic::Ordering::Relaxed;
fn h(v: &[u8]) -> u64 { let mut h = std::collections::hash_map::DefaultHasher::new(); h.write(v); h.finish() }
type R = Result<(u64, usize, bool), String>;
macro_rules! arm { ($m:ident) => { |d: &[u8], w: usize, r: usize| -> R { $m::placed::contiguous::decode_direct_within(d, w, r, usize::MAX).map(|v| (h(&v.0), v.0.len(), v.1)).map_err(|e| format!("{e:?}")) } } }
macro_rules! x { ($m:ident, $on:expr, $slab:expr, $sh:expr, $st:expr) => {{ use $m::placed::contiguous::xst; xst::ON.store($on, Relaxed); xst::SLAB.store($slab, Relaxed); xst::SHORT.store($sh, Relaxed); xst::STOP.store($st, Relaxed); }} }
fn put(d: &mut [u8], at: u64, v: u64, n: u32) { for i in 0..n { let b = at + i as u64; let k = (b / 8) as usize; if k >= d.len() { return } let m = 0x80u8 >> (b % 8); if v >> (n - 1 - i) & 1 == 1 { d[k] |= m } else { d[k] &= !m } } }
fn get(d: &[u8], at: u64, n: u32) -> u64 { (0..n).fold(0, |v, i| { let b = at + i as u64; v << 1 | (d.get((b / 8) as usize).copied().unwrap_or(0) >> (7 - b % 8) & 1) as u64 }) }
/// a change to the symbols, the primary row or the level, with the checksums made good
fn craft(d: &mut Vec<u8>, starts: &[u64], r: &mut impl FnMut() -> u64) -> bool {
    let k = (r() % starts.len() as u64) as usize; let at = starts[k];
    match r() % 8 { 0..=4 => put(d, at + 81, r() % [900_000u64, 100_000, 66_000, 3000][(r() % 4) as usize], 24), 5 | 6 => { let span = starts.get(k + 1).copied().unwrap_or(d.len() as u64 * 8 - 80).saturating_sub(at + 105).max(1); for _ in 0..1 + r() % 3 { let b = at + 105 + r() % span; let v = get(d, b, 1) ^ 1; put(d, b, v, 1) } } _ => d[3] = b'1' + (r() % 9) as u8 }
    for _ in 0..starts.len() + 3 { match stock::decode(d) {
        Ok(_) => return true,
        Err(e) => match (&e.kind, e.bit) { (stock::ErrorKind::BlockCrc { computed, .. }, Some(b)) => { let c = *computed as u64; let b = [b, b + 48, b.wrapping_sub(48)].into_iter().find(|&b| get(d, b, 48) == 0x314159265359); let Some(b) = b else { return false }; put(d, b + 48, c, 32) }
            (stock::ErrorKind::StreamCrc { computed, .. }, _) => { let c = *computed as u64; let Some(b) = (d.len() as u64 * 8 - 90..d.len() as u64 * 8 - 79).find(|&b| get(d, b, 48) == 0x177245385090) else { return false }; put(d, b + 48, c, 32) }
            _ => return false } } }
    false
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (mode, iters) = (a[1].as_str(), a[2].parse::<usize>().unwrap());
    let ws: Vec<usize> = a[3].split(',').map(|x| x.parse().unwrap()).collect();
    let mut s: u64 = a[4].parse::<u64>().unwrap() | 1; let mut r = move || { s ^= s << 13; s ^= s >> 7; s ^= s << 17; s };
    std::panic::set_hook(Box::new(|i| eprintln!("PANIC {i}")));
    let arms: [(&str, fn(&[u8], usize, usize) -> R); 7] = [("stock", arm!(stock)), ("v2", arm!(v2)), ("fp", arm!(fp)), ("b2", arm!(b2)), ("fpb", arm!(fpb)), ("lb", arm!(lb)), ("fpl", arm!(fpl))];
    let (mut bad, mut fell, mut n) = (0, 0, 0);
    for f in &a[5..] {
        let data = std::fs::read(f).unwrap(); let name = f.rsplit('/').next().unwrap();
        for m in [&fp::placed::contiguous::xst::CT, &fpb::placed::contiguous::xst::CT, &fpl::placed::contiguous::xst::CT] { for x in m { x.store(0, Relaxed) } }
        let starts: Vec<u64> = if mode == "craft" || (mode == "serial" ) { let mut v = vec![]; let mut x = 0u64; for (i, &b) in data.iter().enumerate() { for j in 0..8 { x = x << 1 | (b >> (7 - j) & 1) as u64; if x & 0xffff_ffff_ffff == 0x314159265359 { v.push(i as u64 * 8 + j + 1 - 48) } } } v } else { vec![] }; let mut kinds = std::collections::BTreeMap::new();
        let mut sm = 0; let mut nn = 0;
        for it in 0..iters { for &w in &ws {
            let mut d = data.clone();
            if mode == "craft" || (mode == "serial" && it % 3 == 1) { craft(&mut d, &starts, &mut r); }
            if mode == "dmg" || (mode == "serial" && it % 3 == 2) { let k = (r() % d.len() as u64) as usize;
                match r() % 6 { 0 => d[k] ^= 1 << (r() % 8), 1 => d.truncate(k), 2 => { d.splice(k..k, [r() as u8; 3]).for_each(drop); } 3 => for j in 0..64 { if k + j < d.len() { d[k + j] = r() as u8 } }, 4 => { let q = d.len().saturating_sub(1 + (r() % 40) as usize); d[q] ^= 1 << (r() % 8) }
                    _ => { let m = [0x31, 0x41, 0x59, 0x26, 0x53, 0x59]; if k + 6 < d.len() { d[k..k + 6].copy_from_slice(&m) } } } }
            let on = (mode != "plain") as usize;
            let slab = if mode == "plain" || it % 3 == 0 { usize::MAX } else { [0, 100, 300, 560, 700, 900, 1500, 2500, 5000][(r() % 9) as usize] };
            let sh = if on == 1 && it % 4 != 0 { 128 } else { 0 }; let st = if mode == "foul" && it % 2 == 1 { [1, 2, 9, 40, 200][(r() % 5) as usize] } else { 0 }; x!(fp, on, slab, sh, 0); x!(fpb, on, slab, sh, st); x!(fpl, on, slab, sh, st);
            let res = if it % 2 == 1 { 1usize << (16 + r() % 9) } else { usize::MAX };
            let want = arms[0].1(&d, w, res);
            let serial = stock::decode(&d).map(|v| h(&v)).map_err(|e| format!("{e:?}"));
            *kinds.entry(match &serial { Ok(_) => "ok".to_string(), Err(e) => e.split(&['{', ','][..]).nth(1).unwrap_or("?").trim().to_string() }).or_insert(0) += 1;
            if serial != want.clone().map(|x| x.0) { println!("STOCK!=SERIAL {name} w {w} it {it} {want:?} {serial:?}"); }
            if matches!(want, Ok((_, _, false))) { sm += 1 } nn += 1;
            for (an, g) in &arms[1..] { let got = g(&d, w, res); n += 1;
                let (x, y) = (got.clone().map(|x| x.0), want.clone().map(|x| x.0));
                if mode == "serial" { macro_rules! t { ($m:ident) => { if *an == stringify!($m) { for th in [0usize, 1, 3] { let g = if th == 0 { $m::decode(&d) } else { $m::decode_parallel(&d, th) }.map(|v| h(&v)).map_err(|e| format!("{e:?}")); n += 1; if g != serial { bad += 1; println!("SERIALDIFF {an} {name} threads {th} {g:?} {serial:?}"); } } } } } t!(v2); t!(fp); t!(b2); t!(fpb); t!(lb); t!(fpl); }
                if x != y { bad += 1; println!("DIFF {an} {name} w {w} it {it} slab {slab} res {res} got {got:?} want {want:?}"); let _ = std::fs::write(format!("/tmp/claude-0/s/453378708451/scratchpad/check/exact/bad-{an}-{bad}.bz2"), &d); }
                else if got != want { fell += 1; println!("FALLBACK {an} {name} w {w} it {it} slab {slab} res {res} got {got:?} want {want:?}"); } }
        } }
        let c = |x: &[std::sync::atomic::AtomicUsize]| x.iter().enumerate().filter(|(_, x)| x.load(Relaxed) > 0).map(|(i, x)| format!("{i}:{}", x.load(Relaxed))).collect::<Vec<_>>().join(" ");
        println!("{name}: {kinds:?} stock direct {sm}/{nn} | fp {} | fpb {} | fpl {}", c(&fp::placed::contiguous::xst::CT), c(&fpb::placed::contiguous::xst::CT), c(&fpl::placed::contiguous::xst::CT));
    }
    println!("decodes {n} bad {bad} fallback-differs {fell}");
}
