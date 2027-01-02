// strun MODE ITERS WORKERS(,) SEED FILE...   MODE: plain | foul | refuse | panic | dmg
use mibz2::placed::contiguous::{decode_direct_within as dec, st};
use std::sync::atomic::Ordering::Relaxed;
use std::hash::Hasher;
fn h(v: &[u8]) -> u64 { let mut h = std::collections::hash_map::DefaultHasher::new(); h.write(v); h.finish() }
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (mode, iters) = (a[1].as_str(), a[2].parse::<usize>().unwrap());
    let ws: Vec<usize> = a[3].split(',').map(|x| x.parse().unwrap()).collect();
    let seed: u64 = a[4].parse().unwrap(); st::SEED.store(seed, Relaxed);
    std::panic::set_hook(Box::new(|i| { let m = i.payload().downcast_ref::<&str>().copied().unwrap_or("?"); if m != "forced" { eprintln!("PANIC {i}") } }));
    let mut r = { let mut s = seed | 1; move || { s ^= s << 13; s ^= s >> 7; s ^= s << 17; s } };
    let mut bad = 0;
    for f in &a[5..] {
        let data = std::fs::read(f).unwrap(); let name = f.rsplit('/').next().unwrap();
        st::ON.store(0, Relaxed); for x in &st::FORCE { x.store(0, Relaxed) }
        let whole = mibz2::decode(&data).map(|v| h(&v)).map_err(|e| e.to_string());
        let (mut n, mut fell) = (0, 0); for x in st::CT.iter().chain(&st::HIT) { x.store(0, Relaxed) }
        for it in 0..iters { for &w in &ws {
            let (d, want) = if mode == "dmg" {
                let mut d = data.clone(); let k = (r() % d.len() as u64) as usize;
                match r() % 6 { 0 => d[k] ^= 1 << (r() % 8), 1 => d.truncate(k), 2 => { d.splice(k..k, [r() as u8; 3]).for_each(drop); } 3 => for j in 0..64 { if k + j < d.len() { d[k + j] = r() as u8 } }, 4 => { let q = d.len() - 1 - (r() % 40) as usize; d[q] ^= 1 << (r() % 8) }
                    // a false magic
                    _ => { let m = [0x31, 0x41, 0x59, 0x26, 0x53, 0x59]; if k + 6 < d.len() { d[k..k + 6].copy_from_slice(&m) } } }
                st::ON.store(0, Relaxed); for x in &st::FORCE { x.store(0, Relaxed) }
                let v = mibz2::decode(&d).map(|v| h(&v)).map_err(|e| e.to_string()); (Some(d), v)
            } else { (None, whole.clone()) };
            st::ON.store((mode != "plain") as u32, Relaxed);
            st::OUT.lock().unwrap_or_else(|e| e.into_inner()).clear();
            st::SLAB.store(if mode == "plain" || it % 3 == 0 { usize::MAX } else { [0, 300, 700, 900, 1500, 2500, 5000][(r() % 7) as usize] }, Relaxed);
            st::FORCE[7].store(if it % 5 == 4 { 200 } else { 0 }, Relaxed);
            let set = |v: [u32; 7]| for (x, y) in st::FORCE.iter().zip(v) { x.store(y, Relaxed) };
            match mode { "refuse" | "dmg" => match it % 4 { 0 => set([60, 60, 60, 60, 200, 0, 60]), 1 => set([0, 0, 0, 1024, 1024, 0, 0]), 2 => set([0, 300, 0, 300, 0, 0, 0]), _ => set([1024, 0, 0, 0, 512, 0, 0]) }, "panic" => set([30, 30, 30, 30, 200, 2, 60]), _ => {} }
            // (a small first reservation every other time: growth epochs)
            let reserve = if it % 2 == 1 { 1 << (16 + r() % 9) } else { usize::MAX };
            let before = st::CT[7].load(Relaxed);
            let d = d.as_ref().unwrap_or(&data);
            let got = dec(d, w, reserve, usize::MAX);
            n += 1; fell += matches!(got, Ok((_, true)) | Err(_)) as usize;
            let g = got.map(|v| h(&v.0)).map_err(|e| e.to_string());
            if mode != "panic" && st::CT[7].load(Relaxed) != before { bad += 1; println!("TWO HOLDERS {name} w {w} it {it}"); }
            if g != want { bad += 1; println!("DIFF {name} w {w} it {it} got {g:?} want {want:?}"); }
        } }
        let c = |x: &[std::sync::atomic::AtomicUsize]| x.iter().map(|x| x.load(Relaxed)).collect::<Vec<_>>();
        println!("{name}: {n} decodes, {fell} fell back; forced {:?}; shelf most y/q/s/l {:?}; blocks {}; twice {}; framed lends {} taped {} HELD BY TWO {}; most bytes {:?}", c(&st::HIT[..7]), c(&st::CT[..4]), st::CT[4].load(Relaxed), st::CT[5].load(Relaxed), st::CT[6].load(Relaxed), st::CT[12].load(Relaxed), st::CT[7].load(Relaxed), c(&st::CT[8..12]));
    }
    println!("bad {bad}"); std::process::exit((bad > 0) as i32)
}
