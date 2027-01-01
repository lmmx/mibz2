//! One pinned thread per CPU doing one kind of work until killed: `aggressor spin|cap|write CPU...`
//! (pinned with taskset by the harness; one process per CPU).
use std::hint::black_box;
fn main() {
    let kind = std::env::args().nth(1).unwrap();
    match kind.as_str() {
        "spin" => {
            let mut x = 1u64;
            loop {
                x = black_box(x.wrapping_mul(6364136223846793005).wrapping_add(1));
            }
        }
        // a random cycle through 8 MiB, one access a cache line
        "cap" => {
            let n = (8usize << 20) / 64;
            let mut next = vec![[0u64; 8]; n];
            let mut order: Vec<usize> = (0..n).collect();
            let mut s = 88172645463325252u64;
            for i in (1..n).rev() {
                s ^= s << 13;
                s ^= s >> 7;
                s ^= s << 17;
                order.swap(i, (s % (i as u64 + 1)) as usize);
            }
            for i in 0..n {
                next[order[i]][0] = order[(i + 1) % n] as u64;
            }
            // four chains, so that the aggressor is not limited to one miss at a time
            let mut p = [order[0], order[n / 4], order[n / 2], order[3 * n / 4]];
            loop {
                for q in &mut p {
                    *q = next[*q][0] as usize;
                }
                black_box(&p);
            }
        }
        "write" => {
            let mut b = vec![0u64; (64 << 20) / 8];
            let mut v = 0u64;
            loop {
                v += 1;
                b.fill(v);
                black_box(&mut b);
            }
        }
        _ => panic!("spin, cap or write"),
    }
}
