// Throwaway census crate (not built by the workspace). To rebuild: a new crate with
//   [dependencies] mibz2 = { path = "<checkout>", default-features = false }
// and this file as src/main.rs; run `enc-census FILE.bz2 > FILE.tsv`.
// Per-block header census: one TSV line a block.
// stream level start_bit bits n_groups n_selectors max_len min_len used_syms
fn bit(d: &[u8], p: u64) -> u32 {
    ((d[(p >> 3) as usize] >> (7 - (p & 7))) & 1) as u32
}
fn bits(d: &[u8], p: &mut u64, n: u32) -> u32 {
    let mut v = 0;
    for _ in 0..n {
        v = (v << 1) | bit(d, *p);
        *p += 1;
    }
    v
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let d = std::fs::read(&a[1]).unwrap();
    println!("stream\tlevel\tstart_bit\tbits\tn_groups\tn_sel\tmax_len\tmin_len\tused");
    for s in mibz2::scan(&d) {
        let s = s.unwrap();
        let mut p = s.start_bit + 48 + 32 + 1 + 24;
        let used16 = bits(&d, &mut p, 16);
        let mut used = 0;
        for i in 0..16 {
            if used16 & (1 << (15 - i)) != 0 {
                used += bits(&d, &mut p, 16).count_ones();
            }
        }
        let alpha = used + 2;
        let ng = bits(&d, &mut p, 3);
        let ns = bits(&d, &mut p, 15);
        for _ in 0..ns {
            while bits(&d, &mut p, 1) == 1 {}
        }
        let (mut mx, mut mn) = (0u32, 99u32);
        for _ in 0..ng {
            let mut l = bits(&d, &mut p, 5) as i32;
            for _ in 0..alpha {
                while bits(&d, &mut p, 1) == 1 {
                    if bits(&d, &mut p, 1) == 0 {
                        l += 1
                    } else {
                        l -= 1
                    }
                }
                mx = mx.max(l as u32);
                mn = mn.min(l as u32);
            }
        }
        println!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            s.stream,
            s.level,
            s.start_bit,
            s.end_bit - s.start_bit,
            ng,
            ns,
            mx,
            mn,
            used
        );
    }
}
