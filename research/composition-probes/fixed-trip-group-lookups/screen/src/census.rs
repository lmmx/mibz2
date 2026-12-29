//! Step 1 of ../CONTRACT.md: exact lookups of production's `decode_run` and of a fixed
//! schedule (exactly k codes a lookup, root of B bits), per table, from code lengths.
use crate::a::huff::{Huff, CNT_SH, GROUP};

/// lookups `decode_run` makes on `l` (one whole run's code lengths; 99 = slow-path symbol)
fn production(l: &[u32], cap: usize) -> (u64, u64, u64) {
    let (mut i, mut looks, mut tail, mut slow) = (0, 0u64, 0u64, 0u64);
    let n = l.len();
    let take = |i: usize| -> usize {
        let (mut c, mut bits) = (0, 0);
        while c < cap && i + c < n && bits + l[i + c] <= 10 {
            bits += l[i + c];
            c += 1;
        }
        c
    };
    let steps = if cap > 1 { 4 } else { 5 };
    let most = steps * if cap > 1 { 3 } else { 1 };
    let mut one = |i: &mut usize, single: bool| {
        let c = take(*i);
        slow += (c == 0) as u64;
        *i += if single { 1 } else { c.max(1) };
    };
    while n - i >= most {
        for _ in 0..steps {
            one(&mut i, false);
            looks += 1;
        }
    }
    while n - i >= 3 {
        one(&mut i, false);
        looks += 1;
        tail += 1;
    }
    while i < n {
        one(&mut i, true);
        looks += 1;
        tail += 1;
    }
    (looks, tail, slow)
}

/// (lookups, overflow steps) of one group at exactly `k` codes a lookup, `bits` a root
fn fixed(l: &[u32], k: usize, bits: u32) -> (u64, u64) {
    let (mut looks, mut over) = (0, 0);
    for step in l.chunks(k) {
        looks += 1;
        if step.iter().sum::<u32>() > bits {
            over += 1;
            let mut have = 0;
            for (j, &x) in step.iter().enumerate() {
                if j > 0 && have + x > bits {
                    looks += 1;
                    have = 0;
                }
                have += x;
            }
        }
    }
    (looks, over)
}

pub fn block(name: &str, bi: usize, runs: &[(u8, u16)], tables: &[Huff], syms: &[u8], pos256: &[u32]) {
    let slow: std::collections::HashSet<usize> = pos256.iter().map(|&p| p as usize).collect();
    let mut acc = vec![[0u64; 26]; 6];
    let mut at = 0;
    for &(g, m) in runs {
        let t = &tables[g as usize];
        let n = (m as usize * GROUP).min(syms.len() - at);
        let l: Vec<u32> = (at..at + n)
            .map(|i| match slow.contains(&i) {
                true => 99,
                false => match t.sym_len[syms[i] as usize] as u32 {
                    x if x > 10 => 99,
                    x => x,
                },
            })
            .collect();
        at += n;
        let cap = t.lut.iter().map(|e| (e >> CNT_SH) as usize).max().unwrap().max(1);
        let a = &mut acc[g as usize];
        let p = production(&l, cap);
        a[0] += 1;
        a[1] += l.len() as u64;
        a[2] += p.0;
        a[3] += p.1;
        a[4] += p.2;
        a[5] += m as u64;
        a[6] = cap as u64;
        // expected overflow of an exact pair under the code's own 2^-l model, in 1/1024
        a[7] = t.lut.iter().filter(|&&e| (e >> CNT_SH) < 2).count() as u64;
        for grp in l.chunks(GROUP) {
            for (ki, k) in (1..=3).enumerate() {
                for (b, bits) in (10..=12).enumerate() {
                    let f = fixed(grp, k, bits);
                    a[8 + 2 * (3 * ki + b)] += f.0;
                    a[9 + 2 * (3 * ki + b)] += f.1;
                }
            }
        }
    }
    for (g, a) in acc.iter().enumerate().filter(|(_, a)| a[0] > 0) {
        println!("{name}\t{bi}\t{g}\t{}", a.map(|x| x.to_string()).join("\t"));
    }
}
