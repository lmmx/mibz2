//! direct-route-wall-ledger driver (research). Copied into a tree's examples/ as ledger.rs
//! after overlay.py. One JSON line per timed sample on stdout.
//!
//! ledger FILE REPS ROUNDS WORKERS[,..] ARMS[,..]   (arms: plain, huge)
use mibz2::placed::contiguous::budget::ledger::{attempt, Usage};
use std::time::Instant;

fn fold(b: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    let mut it = b.chunks_exact(8);
    for c in &mut it {
        h = (h ^ u64::from_le_bytes(c.try_into().unwrap())).wrapping_mul(0x0100_0000_01b3);
    }
    for &x in it.remainder() {
        h = (h ^ x as u64).wrapping_mul(0x0100_0000_01b3);
    }
    h ^ b.len() as u64
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let one = std::fs::read(&a[1]).unwrap();
    let reps: usize = a[2].parse().unwrap();
    let rounds: usize = a[3].parse().unwrap();
    let workers: Vec<usize> = a[4].split(',').map(|x| x.parse().unwrap()).collect();
    let arms: Vec<String> = a[5].split(',').map(String::from).collect();
    let data = one.repeat(reps);
    let want = {
        let r = mibz2::decode(&data).unwrap();
        (r.len(), fold(&r))
    };
    eprintln!("reference {} bytes fold {:016x}", want.0, want.1);
    let mut cells = Vec::new();
    for &w in &workers {
        for arm in &arms {
            cells.push((w, arm.clone()));
        }
    }
    // one untimed warm-up of every cell
    for (w, arm) in &cells {
        let (out, _) = attempt(&data, *w, arm == "huge").expect("accepted");
        assert_eq!((out.len(), fold(&out)), want, "warm-up {w} {arm}");
    }
    for round in 0..rounds {
        let n = cells.len();
        for j in 0..n {
            // rotate and reverse alternately so each cell meets every position
            let idx = if round % 2 == 0 { (j + round) % n } else { (n - 1 - j + round) % n };
            let (w, arm) = &cells[idx];
            let u0 = Usage::process();
            let t = Instant::now();
            let (out, rep) = attempt(&data, *w, arm == "huge").expect("accepted");
            let api = t.elapsed().as_nanos() as u64;
            let u1 = Usage::process().minus(u0);
            let ok = (out.len(), fold(&out)) == want;
            let d0 = Usage::process();
            let td = Instant::now();
            drop(out);
            let free_ns = td.elapsed().as_nanos() as u64;
            let d1 = Usage::process().minus(d0);
            let ev: Vec<String> = rep
                .events
                .iter()
                .map(|e| {
                    let s: Vec<String> = e
                        .iter()
                        .map(|(k, i, a, b)| format!("[{k},{i},{a},{b}]"))
                        .collect();
                    format!("[{}]", s.join(","))
                })
                .collect();
            let us: Vec<String> = rep
                .usage
                .iter()
                .map(|u| format!("[{},{},{},{},{}]", u.user_us, u.sys_us, u.minflt, u.vcsw, u.ivcsw))
                .collect();
            println!(
                "{{\"round\":{round},\"pos\":{j},\"workers\":{w},\"arm\":\"{arm}\",\"ok\":{ok},\"api_ns\":{api},\
\"user_us\":{},\"sys_us\":{},\"minflt\":{},\"free_ns\":{free_ns},\"free_sys_us\":{},\"madvise_rc\":{},\
\"capacity\":{},\"blocks\":{},\"marks\":{:?},\"usage\":[{}],\"events\":[{}]}}",
                u1.user_us,
                u1.sys_us,
                u1.minflt,
                d1.sys_us,
                rep.madvise_rc,
                rep.capacity,
                rep.blocks,
                rep.marks,
                us.join(","),
                ev.join(",")
            );
            assert!(ok, "output mismatch {w} {arm}");
        }
    }
}
