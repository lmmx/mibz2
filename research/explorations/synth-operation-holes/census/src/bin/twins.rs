#![forbid(unsafe_code)]
//! Twin copies: a copy whose length the decoder reads from its own bands. Ranks x and x + 1 inside one
//! band spell the same word and step to ranks x' and x' + 1, so two strands on adjacent ranks spell the
//! same text for as long as each of their steps stays inside a band. At visit j (rank x), a strand on
//! x - 1 or x + 1 whose text is already written can be copied: k visits for one lookup, k twin tests
//! and one link read where the copy ends, against k link reads and k spellings.
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use synth_holes_census::strips;

fn main() {
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "corpora/wikidata.bz2".into());
    let tsv = std::fs::read_to_string("research/cost-map/results/block-costs.tsv").unwrap();
    let open: Vec<bool> = tsv
        .lines()
        .skip(1)
        .map(|r| r.split('\t').nth(1) == Some("1"))
        .collect();
    let data = std::fs::read(path).unwrap();
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let (mut syms, mut l, mut counts, mut idx) = (Vec::new(), Vec::new(), [0u32; 256], 0usize);
    // per mode (0: source visits earlier in the text, 2: source visits stepped earlier by the shipped
    // twelve lanes): link reads, spelled visits, copies, bytes copied, twin-bit tests
    let mut r = [[0u64; 5]; 2];
    let (mut blocks, mut n_all, mut visits, mut breaks) = (0u64, 0u64, 0u64, 0u64);
    let mut hist_k = [0u64; 12];
    let mut hist_d = [0u64; 24];
    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        mtf::mtf(&b, &mut l, &mut counts, k).unwrap();
        if open.get(idx) == Some(&true) {
            blocks += 1;
            let n = l.len();
            n_all += n as u64;
            let p = b.orig_ptr as usize;
            // LF, then row of each text position: T[n-1-s] = L[LF^s(p)]
            let mut c = [0usize; 257];
            for &x in &l {
                c[x as usize + 1] += 1;
            }
            for a in 0..256 {
                c[a + 1] += c[a];
            }
            let mut lf = vec![0u32; n];
            for (i, &x) in l.iter().enumerate() {
                lf[i] = c[x as usize] as u32;
                c[x as usize] += 1;
            }
            let (mut row_at, mut pos) = (vec![0u32; n], vec![0u32; n]);
            let mut i = p;
            for s in 0..n {
                let t = n - 1 - s;
                row_at[t] = i as u32;
                pos[i] = t as u32;
                i = lf[i] as usize;
            }
            assert_eq!(i, p, "one cycle");
            let mut kept = vec![true; n];
            for s in strips(&l, b.orig_ptr) {
                kept[s.from as usize..(s.from + s.w) as usize].fill(false);
            }
            let starts: Vec<u32> = (0..n as u32)
                .filter(|&t| kept[row_at[t as usize] as usize])
                .collect();
            let mv = starts.len();
            visits += mv as u64;
            let mut rank = vec![u32::MAX; n];
            let mut kk = 0u32;
            for x in 0..n {
                if kept[x] {
                    rank[x] = kk;
                    kk += 1;
                }
            }
            // visit j: rank rv[j], word T[starts[j]..starts[j + 1]] (cyclic), next rank rv[j + 1]
            let rv: Vec<u32> = starts
                .iter()
                .map(|&t| rank[row_at[t as usize] as usize])
                .collect();
            let mut vis = vec![0u32; mv];
            for (j, &x) in rv.iter().enumerate() {
                vis[x as usize] = j as u32;
            }
            let end = |j: usize| {
                if j + 1 < mv {
                    starts[j + 1] as usize
                } else {
                    n + starts[0] as usize
                }
            };
            // T[t] = L[row_at[t]]
            let byte = |t: usize| l[row_at[t % n] as usize];
            let word = |j: usize| -> (usize, usize) { (starts[j] as usize, end(j)) };
            let same = |a: usize, b: usize| {
                let ((a0, a1), (b0, b1)) = (word(a), word(b));
                a1 - a0 == b1 - b0 && (0..a1 - a0).all(|i| byte(a0 + i) == byte(b0 + i))
            };
            // twin[x]: ranks x and x + 1 spell the same word and step to consecutive ranks, the inside of
            // a band; a pair of strands on them spells the same text for as long as each step is twin
            let mut twin = vec![false; mv];
            for x in 0..mv - 1 {
                let (a, b2) = (vis[x] as usize, vis[x + 1] as usize);
                let (na, nb) = (rv[(a + 1) % mv], rv[(b2 + 1) % mv]);
                twin[x] = nb == na + 1 && same(a, b2);
            }
            breaks += twin.iter().filter(|&&t| !t).count() as u64;
            // lane timing, as the shipped chase: anchors at rank root + i m/12 start segments
            let root = rv[0] as usize;
            let mut lane_of = vec![u8::MAX; mv];
            for i in 0..12 {
                lane_of[vis[(root + i * mv / 12) % mv] as usize] = i as u8;
            }
            let mut time = vec![0u64; mv];
            let (mut lane, mut local) = (0u8, 0u64);
            for j in 0..mv {
                if lane_of[j] != u8::MAX {
                    (lane, local) = (lane_of[j], 0);
                }
                time[j] = local * 12 + u64::from(lane);
                local += 1;
            }
            for (mode, r) in r.iter_mut().enumerate() {
                let mut j = 0;
                while j < mv {
                    let x = rv[j] as usize;
                    let mut best = (0usize, 0usize);
                    for side in [0usize, 1] {
                        let y = if side == 0 { x.wrapping_sub(1) } else { x + 1 };
                        if y >= mv {
                            continue;
                        }
                        let js = vis[y] as usize;
                        if js >= j || (mode == 1 && time[js] >= time[j]) {
                            continue;
                        }
                        let mut k = 0;
                        while j + k < mv && js + k < mv {
                            let (a, b2) = (rv[j + k] as usize, rv[js + k] as usize);
                            r[4] += 1;
                            if a.abs_diff(b2) != 1 || !twin[a.min(b2)] {
                                break;
                            }
                            k += 1;
                        }
                        if k > best.0 {
                            best = (k, starts[j] as usize - starts[js] as usize);
                        }
                    }
                    if best.0 >= 2 {
                        let k = best.0;
                        r[0] += 1; // one link read where the copy ends
                        r[2] += 1;
                        let (t0, len) = (starts[j] as usize, end(j + k - 1) - starts[j] as usize);
                        // the copy is exact: the source, best.1 bytes back, spells the same text
                        assert!(
                            (0..len).all(|i| byte(t0 + i) == byte(t0 - best.1 + i)),
                            "inexact twin copy"
                        );
                        r[3] += len as u64;
                        if mode == 0 {
                            hist_k[(k.ilog2() as usize).min(11)] += 1;
                            hist_d[(best.1.max(1).ilog2() as usize).min(23)] += 1;
                        }
                        j += k;
                    } else {
                        r[0] += 1;
                        r[1] += 1;
                        j += 1;
                    }
                }
            }
        }
        idx += 1;
        syms = b.syms;
    }
    println!("blocks {blocks} bytes {n_all} visits {visits} ({:.2} bytes a visit); twin breaks {breaks} (bands are 827,858)", n_all as f64 / visits as f64);
    for (mode, r) in [
        "source earlier in the text",
        "source stepped earlier by twelve lanes",
    ]
    .iter()
    .zip(r)
    {
        println!("{mode}: link reads {} ({:.4}) spelled {} ({:.4}) copies {} bytes copied {} ({:.4}) twin tests {}",
                 r[0], r[0] as f64 / visits as f64, r[1], r[1] as f64 / visits as f64, r[2], r[3], r[3] as f64 / n_all as f64, r[4]);
    }
    println!("copy length, log2 visits: {hist_k:?}");
    println!("copy distance, log2 bytes: {hist_d:?}");
}
