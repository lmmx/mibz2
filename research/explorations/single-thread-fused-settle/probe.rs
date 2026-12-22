//! `time FILE ROUNDS`, `exact FILE EXPECTED`, `mutate FILE COUNT SEED`
use mibz2::{decode, FUSED_1T};
use std::sync::atomic::Ordering::Relaxed;
use std::time::Instant;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = std::fs::read(&a[2]).unwrap();
    let name = a[2].rsplit('/').next().unwrap();
    match a[1].as_str() {
        "exact" => {
            let want = std::fs::read(&a[3]).unwrap();
            for on in [false, true] {
                FUSED_1T.store(on, Relaxed);
                assert!(decode(&data).unwrap() == want, "{name} fused={on}");
            }
            println!("exact\t{name}\t{} bytes, both paths", want.len());
        }
        "mutate" => {
            let (count, mut x): (usize, u64) = (a[3].parse().unwrap(), a[4].parse().unwrap());
            let mut next = || {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                x as usize
            };
            let mut kinds = std::collections::BTreeMap::<String, usize>::new();
            for i in 0..count {
                let mut d = data.clone();
                match i % 4 {
                    // header, CRC and origin pointer
                    0 => d[4 + next() % 14] ^= 1 << (next() % 8),
                    1 => d.truncate(next() % data.len()),
                    _ => {
                        let at = next() % data.len();
                        d[at] ^= 1 << (next() % 8);
                    }
                }
                FUSED_1T.store(false, Relaxed);
                let base = decode(&d);
                FUSED_1T.store(true, Relaxed);
                let fused = decode(&d);
                assert!(base == fused, "{name} mutant {i}: {:?} / {:?}", base.err(), fused.err());
                let kind = match base {
                    Ok(_) => "Ok".to_string(),
                    Err(e) => format!("{:?}", e.kind).split([' ', '(', '{']).next().unwrap().to_string(),
                };
                *kinds.entry(kind).or_default() += 1;
            }
            println!("mutants\t{name}\t{count} agree\t{kinds:?}");
        }
        _ => {
            let rounds: usize = a[3].parse().unwrap();
            let (mut base, mut fused) = (vec![], vec![]);
            for r in 0..=rounds {
                let mut ms = [0f64; 2];
                for j in 0..2 {
                    let on = (r + j) % 2 == 1;
                    FUSED_1T.store(on, Relaxed);
                    let t = Instant::now();
                    let out = std::hint::black_box(decode(&data).unwrap());
                    ms[usize::from(on)] = t.elapsed().as_secs_f64() * 1e3;
                    drop(out);
                }
                if r > 0 {
                    base.push(ms[0]);
                    fused.push(ms[1]);
                }
            }
            let mut q: Vec<f64> = fused.iter().zip(&base).map(|(f, b)| f / b).collect();
            let wins = q.iter().filter(|&&x| x < 1.0).count();
            let med = |v: &mut Vec<f64>| {
                v.sort_by(f64::total_cmp);
                v[v.len() / 2]
            };
            let m = med(&mut q);
            println!("time\t{name}\tshipped {:.1} ms\tfused {:.1} ms\tpaired {m:.4} [{:.4}, {:.4}]\twins {wins}/{rounds}",
                med(&mut base), med(&mut fused), q[0], q[q.len() - 1]);
        }
    }
}
