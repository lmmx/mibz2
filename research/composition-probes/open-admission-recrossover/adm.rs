//! adm FILE WORKERS ROUNDS OUT.tsv ARM...   with ARM = name:m_abs:m_mille:outright:band[:reuse[:hits]]
//! Rotated rounds of whole direct decodes in one process; per block the median plan and finish
//! time per arm, and per arm every call's wall time. Every output is hashed against arm 0's.
use std::collections::BTreeMap;
use std::io::Write;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Instant;

fn hash(b: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for c in b.chunks(8) {
        let mut w = [0u8; 8];
        w[..c.len()].copy_from_slice(c);
        h = (h ^ u64::from_le_bytes(w)).wrapping_mul(0x0100_0000_01b3).rotate_left(23);
    }
    h
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[1]).unwrap();
    let (workers, rounds): (usize, usize) = (a[2].parse().unwrap(), a[3].parse().unwrap());
    let arms: Vec<(String, u32, u32, usize, usize, bool, usize)> = a[5..]
        .iter()
        .map(|s| {
            let p: Vec<&str> = s.split(':').collect();
            (p[0].into(), p[1].parse().unwrap(), p[2].parse().unwrap(), p[3].parse().unwrap(), p[4].parse().unwrap(), p.get(5) == Some(&"1"),
                p.get(6).map_or(4096, |h| h.parse().unwrap()))
        })
        .collect();
    // retained rows and records of every run-route block, from one untimed decode
    mibz2::adm::CENSUS.store(true, std::sync::atomic::Ordering::Relaxed);
    let mut want = Some(hash(&mibz2::adm::direct(&data, workers).expect("direct route")));
    mibz2::adm::CENSUS.store(false, std::sync::atomic::Ordering::Relaxed);
    let mut rows = BTreeMap::new();
    for &(crc, n, r, m, s) in mibz2::adm::ROWS.lock().unwrap().iter() {
        rows.insert(crc, (n, r, m, s));
    }
    // (crc, arm) -> plan ns, finish ns, open?
    let mut t: BTreeMap<(u32, usize), (Vec<u64>, Vec<u64>, bool, usize)> = BTreeMap::new();
    for r in 0..=rounds {
        for j in 0..arms.len() {
            let i = if r % 2 == 0 { (r / 2 + j) % arms.len() } else { (r / 2 + arms.len() - 1 - j) % arms.len() };
            let m = &arms[i];
            mibz2::adm::set(m.1, m.2, m.3, m.4);
            mibz2::adm::REUSE.store(m.5, Relaxed);
            mibz2::adm::HITS.store(m.6, Relaxed);
            mibz2::adm::BUILT.store(0, Relaxed);
            mibz2::adm::JOBS.lock().unwrap().clear();
            let t0 = Instant::now();
            let out = mibz2::adm::direct(&data, workers).expect("direct route");
            let ms = t0.elapsed().as_secs_f64() * 1e3;
            let h = hash(&out);
            assert_eq!(*want.get_or_insert(h), h, "{} differs", m.0);
            drop(out);
            if r == 0 {
                let why: Vec<usize> = mibz2::adm::REASONS.iter().map(|x| x.swap(0, Relaxed)).collect();
                println!("built\t{}\t{}\trefusals {why:?}", m.0, mibz2::adm::BUILT.load(Relaxed));
                continue; // warm-up round, checked but not timed
            }
            println!("call\t{r}\t{}\t{ms:.3}", m.0);
            for &(crc, kind, ns, len) in mibz2::adm::JOBS.lock().unwrap().iter() {
                let e = t.entry((crc, i)).or_default();
                if kind == 2 { e.1.push(ns) } else { e.0.push(ns); e.2 = kind == 0; e.3 = len }
            }
        }
    }
    let mut f = std::fs::File::create(&a[4]).unwrap();
    writeln!(f, "crc\tarm\topen\tlen\tplan_us\tfinish_us\tn\trecords\tm\tstrips").unwrap();
    for ((crc, i), (mut p, mut q, open, len)) in t {
        let z = rows.get(&crc).copied().unwrap_or_default();
        p.sort_unstable();
        q.sort_unstable();
        writeln!(f, "{crc:08x}\t{}\t{}\t{len}\t{:.1}\t{:.1}\t{}\t{}\t{}\t{}", arms[i].0, u8::from(open),
            p[p.len() / 2] as f64 / 1e3, q[q.len() / 2] as f64 / 1e3, z.0, z.1, z.2, z.3).unwrap();
    }
}
