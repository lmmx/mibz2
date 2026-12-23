//! Pass-1 critical-path screen (claim `hot-loop-chain-pass1`): the verbatim shipped slot8 first
//! pass against variants, on every Open block's real pass-1 inputs (dumped at a3dff72abe).
mod verbatim;
mod variants;
use std::time::Instant;

pub struct Block {
    pub n: u32,
    pub p: u32,
    pub cap_m: u32,
    pub cap_strips: usize,
    pub out_len: usize,
    pub records: Vec<u16>,
}

fn load(path: &str) -> Vec<Block> {
    let f = std::fs::read(path).unwrap();
    let mut o = 0;
    let mut v = Vec::new();
    let rd = |o: usize| u64::from_le_bytes(f[o..o + 8].try_into().unwrap());
    while o < f.len() {
        let h: Vec<u64> = (0..7).map(|i| rd(o + 8 * i)).collect();
        o += 56;
        let l = h[6] as usize;
        let records = (0..l)
            .map(|i| u16::from_le_bytes([f[o + 2 * i], f[o + 2 * i + 1]]))
            .collect();
        o += 2 * l;
        assert_eq!(h[5], 1, "dumped with avx2");
        v.push(Block {
            n: h[0] as u32,
            p: h[1] as u32,
            cap_m: h[2] as u32,
            cap_strips: h[3] as usize,
            out_len: h[4] as usize,
            records,
        });
    }
    v
}

/// Everything pass 1 leaves behind, for the exactness check
#[derive(PartialEq, Eq, Debug)]
pub struct Result1 {
    pub first: verbatim::First,
    pub ns: usize,
    pub heads: [u32; 256],
    pub in_out: u32,
    pub used_chunks: u32,
    pub over: bool,
    pub edges: Vec<u32>,
    pub next: Vec<u32>,
    pub ovf: Vec<u8>,
    pub cuts: Vec<[u32; 256]>,
}

pub struct Scratch {
    pub out: Vec<u8>,
    pub spill: verbatim::outq::Spill,
    pub edges: Vec<u32>,
}

pub type Arm = fn(&Block, &mut Scratch) -> (verbatim::First, usize, verbatim::outq::Heads, bool);

fn arm_a(b: &Block, s: &mut Scratch) -> (verbatim::First, usize, verbatim::outq::Heads, bool) {
    verbatim::construct_first_slot8(
        &mut s.spill,
        &mut s.edges,
        &b.records,
        b.p,
        verbatim::Cap { m: b.cap_m, strips: b.cap_strips },
        &mut s.out[..],
        true,
    )
}

fn arms() -> Vec<(&'static str, Arm)> {
    let mut v: Vec<(&'static str, Arm)> = vec![("A", arm_a)];
    v.extend(variants::ARMS.iter().cloned());
    v.extend(variants::ARMS_P.iter().cloned());
    v
}

fn run(b: &Block, s: &mut Scratch, arm: Arm, zero: bool) -> (Result1, Vec<u8>) {
    s.out.clear();
    s.out.resize(b.out_len, 0);
    if !zero {
        s.out.fill(0xA5);
    }
    let (first, ns, h, over) = arm(b, s);
    let cap3 = 3 * ns.min(b.cap_strips);
    let r = Result1 {
        first,
        ns,
        heads: h.heads,
        in_out: h.in_out,
        used_chunks: h.used_chunks,
        over,
        edges: s.edges[..cap3.min(s.edges.len())].to_vec(),
        next: s.spill.next[..(h.used_chunks as usize).min(s.spill.next.len())].to_vec(),
        ovf: s.spill.ovf.clone(),
        cuts: s.spill.cuts.clone(),
    };
    (r, s.out.clone())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let blocks = load(&args[1]);
    let rounds: usize = args.get(2).map_or(15, |s| s.parse().unwrap());
    let all = arms();
    let names: Vec<String> = args.get(3).map_or(all.iter().map(|a| a.0.to_string()).collect(), |s| {
        s.split(',').map(String::from).collect()
    });
    let sel: Vec<(&str, Arm)> = names
        .iter()
        .map(|n| *all.iter().find(|a| a.0 == n).unwrap_or_else(|| panic!("arm {n}")))
        .collect();
    let mut s = Scratch { out: Vec::new(), spill: Default::default(), edges: Vec::new() };
    let mut recs = 0usize;
    // exactness: every arm against A, both on a zeroed and on a dirty buffer, fresh scratch
    for (bi, b) in blocks.iter().enumerate() {
        recs += b.records.len();
        for zero in [true, false] {
            let mut s0 = Scratch { out: Vec::new(), spill: Default::default(), edges: Vec::new() };
            let (ra, oa) = run(b, &mut s0, arm_a, zero);
            for (name, arm) in all.iter().skip(1) {
                if name.starts_with('D') {
                    continue; // diagnostic arms are not exact by design
                }
                let mut s1 = Scratch { out: Vec::new(), spill: Default::default(), edges: Vec::new() };
                let (rv, ov) = run(b, &mut s1, *arm, zero);
                assert!(rv == ra, "{name}: pass-1 state differs on block {bi}");
                assert!(ov == oa, "{name}: queue bytes differ on block {bi}");
                // reused scratch (warm), as production
                let (rv2, ov2) = run(b, &mut s, *arm, zero);
                assert!(rv2 == ra && ov2 == oa, "{name}: warm scratch differs on block {bi}");
            }
        }
    }
    eprintln!(
        "exact: {} blocks, {} records, arms {:?} equal to A (First, ns, heads, over, edges, next, ovf, cuts, every out byte; zeroed and dirty buffers; fresh and warm scratch)",
        blocks.len(),
        recs,
        all.iter().map(|a| a.0).filter(|n| !n.starts_with('D')).collect::<Vec<_>>()
    );
    // timing: whole corpus per arm per round, arms interleaved and rotated each round; warm
    // scratch with the output buffer sized once (pass 1 alone, as in production after resize)
    let mut times: Vec<Vec<f64>> = vec![Vec::new(); sel.len()];
    for b in &blocks {
        s.out.resize(s.out.len().max(b.out_len), 0);
    }
    for r in 0..rounds {
        for j in 0..sel.len() {
            let k = (j + r) % sel.len();
            let arm = sel[k].1;
            let mut tot = 0.0;
            for b in &blocks {
                // production: out.resize(n + 16) on a reused Vec (no clear)
                unsafe { s.out.set_len(b.out_len) };
                let t = Instant::now();
                let res = arm(b, &mut s);
                tot += t.elapsed().as_secs_f64();
                std::hint::black_box(res);
            }
            times[k].push(tot);
        }
    }
    let med = |v: &Vec<f64>| {
        let mut s = v.clone();
        s.sort_by(|a, b| a.partial_cmp(b).unwrap());
        s[s.len() / 2]
    };
    println!("arm\tmedian_ms\tmin_ms\tmax_ms\tratio_median_vs_A\tns_per_record");
    let ma = med(&times[0]);
    for (k, (a, _)) in sel.iter().enumerate() {
        let m = med(&times[k]);
        let mn = times[k].iter().cloned().fold(f64::MAX, f64::min);
        let mx = times[k].iter().cloned().fold(0.0, f64::max);
        println!(
            "{a}\t{:.3}\t{:.3}\t{:.3}\t{:.4}\t{:.3}",
            m * 1e3,
            mn * 1e3,
            mx * 1e3,
            m / ma,
            m * 1e9 / recs as f64
        );
    }
    for (k, (a, _)) in sel.iter().enumerate().skip(1) {
        let mut r: Vec<f64> = (0..rounds).map(|i| times[k][i] / times[0][i]).collect();
        r.sort_by(|a, b| a.partial_cmp(b).unwrap());
        println!(
            "paired {a}/{}: min {:.4} median {:.4} max {:.4}",
            sel[0].0,
            r[0],
            r[rounds / 2],
            r[rounds - 1]
        );
    }
}
