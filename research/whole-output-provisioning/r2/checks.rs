//! Staged only. `checks mutate FILE FROM TO`: decode_parallel with the switch off and on, on
//! seeded mutants FROM..TO of FILE (its reservation must reach 16 MiB, so the switch acts):
//! the same bytes or the same error, each equal to one-thread `decode`'s.
//! `checks once FILE ASK`: one decode, its bytes' FNV and what the switch did.
use std::sync::atomic::Ordering::Relaxed;

fn fnv(b: &[u8]) -> u64 {
    b.iter().fold(0xcbf2_9ce4_8422_2325, |h, &x| (h ^ x as u64).wrapping_mul(0x100_0000_01b3))
}
fn both(d: &[u8], ask: bool) -> (Result<Vec<u8>, String>, bool) {
    mibz2::wop::ASKED.store(ask, Relaxed);
    let r = mibz2::decode_parallel(d, 4).map_err(|e| format!("{e:?}"));
    (r, mibz2::wop::DIRECT.load(Relaxed))
}
fn mutant(src: &[u8], seed: u64) -> Vec<u8> {
    let mut x = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
    let mut r = |n: usize| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x % n as u64) as usize
    };
    let mut v = src.to_vec();
    match seed % 6 {
        0 => v[r(src.len())] ^= 1 << r(8),
        1 => v.truncate(r(src.len())),
        2 => (0..8).for_each(|_| v[r(src.len())] = r(256) as u8),
        3 => {
            let (a, n) = (r(src.len() - 64), 1 + r(63));
            v.drain(a..a + n);
        }
        4 => {
            let a = r(src.len());
            v.splice(a..a, [0x31, 0x41, 0x59, 0x26, 0x53, 0x59]);
        }
        _ => {
            let n = 1 + r(200);
            v.extend((0..n).map(|_| r(256) as u8));
        }
    }
    v
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let src = std::fs::read(&a[2]).unwrap();
    if a[1] == "once" {
        let (r, direct) = both(&src, a[3] == "1");
        let w = |x: &std::sync::atomic::AtomicU64| x.load(Relaxed);
        println!(
            "{:?} direct={direct} calls={} bytes={} failed={} errno={}",
            r.map(|v| (v.len(), format!("{:016x}", fnv(&v)))),
            w(&mibz2::wop::CALLS), w(&mibz2::wop::BYTES), w(&mibz2::wop::FAILED),
            mibz2::wop::ERRNO.load(Relaxed)
        );
        return;
    }
    let (from, to) = (a[3].parse::<u64>().unwrap(), a[4].parse::<u64>().unwrap());
    let (mut ok, mut bad, mut acted, mut direct_ok) = (0, 0, 0, 0);
    for seed in from..to {
        let m = mutant(&src, seed);
        let (plain, d0) = both(&m, false);
        let before = mibz2::wop::CALLS.load(Relaxed);
        let (asked, d1) = both(&m, true);
        acted += (mibz2::wop::CALLS.load(Relaxed) > before) as u32;
        let reference = mibz2::decode(&m).map_err(|e| format!("{e:?}"));
        assert!(plain == asked && d0 == d1, "seed {seed}: arms differ");
        assert!(asked == reference, "seed {seed}: differs from decode");
        if asked.is_ok() { ok += 1 } else { bad += 1 }
        direct_ok += d1 as u32;
    }
    assert_eq!(mibz2::wop::FAILED.load(Relaxed), 0);
    println!("{from}..{to}: {ok} decode, {bad} refuse, switch acted on {acted}, direct accepted {direct_ok}; all agree");
}
