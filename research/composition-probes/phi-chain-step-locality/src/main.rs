//! Φ-copy chain step locality (registration.md): time one step on the compact run-start
//! successor array against one `LF` step on the `n`-entry inverse-BWT array, on held-out
//! Wikidata blocks, warm maps, one pinned thread.
//!
//! Usage: phi-chain-step-locality time WIKIDATA.bz2 OUT.tsv
//!
//! Admission (`open_core.rs`, `load_admitted`, `records_of`) and `lf_and_interval` are the
//! phi-literal-chain-units census's, byte for byte.
#![forbid(unsafe_code)]
#![allow(dead_code, clippy::needless_range_loop, clippy::too_many_arguments)]

#[allow(dead_code)]
mod open1;
#[allow(dead_code)]
mod open2;
mod open_core;

use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};
use open1::{walk_perm, LanesArena, Open1Kernel};
use open2::LabelledPerm;
use open_core::{maximal, open_cap, Cap, First, Pass, Queues, Spill, INLINE, PROD_LIMIT};
use std::hint::black_box;
use std::io::Write;
use std::time::Instant;

const TRAIN_SPLIT_BLOCKS: usize = 117;
const ROUNDS: usize = 9;
const PAIRED_ROUNDS: usize = 15;
const SENT: u32 = 0x00FF_FFFF;

fn records_of(l: &[u8]) -> Vec<u16> {
    let mut recs: Vec<u16> = Vec::with_capacity(l.len() / 4 + 16);
    for &b in l {
        if let Some(rec) = recs.last_mut() {
            if (*rec >> 8) as u8 == b && (*rec & 255) < 127 {
                *rec += 1;
                continue;
            }
        }
        recs.push((u16::from(b) << 8) | 1);
    }
    recs
}

/// Admitted (Open-regime) primary blocks: `(L, orig_ptr)`, same admission as the receipts' loader.
fn load_admitted(path: &str) -> (usize, Vec<(Vec<u8>, u32)>) {
    let data = std::fs::read(path).expect("read bz2 file");
    let k = Kernels::detect();
    let mut sc = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let mut ll = Vec::new();
    let mut counts = [0u32; 256];
    let mut out = Vec::new();
    let mut total = 0usize;
    let mut probe_edges = Vec::new();
    let mut probe_spill = Spill::default();
    let mut probe_out = Vec::new();
    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        mtf::mtf(&b, &mut ll, &mut counts, k).unwrap();
        total += 1;
        let n = ll.len();
        let p = b.orig_ptr;
        let records = records_of(&ll);
        let admitted = if let Some(cap) = open_cap(records.len(), n, p, false) {
            if cap == Cap::NONE {
                true
            } else {
                probe_out.resize(n + INLINE, 0);
                let mut pass = Pass {
                    queues: Queues::new(&mut probe_out[..], &mut probe_spill, cap.m),
                    edges: &mut probe_edges,
                    ns: 0,
                    cap_strips: cap.strips,
                    f: First::default(),
                };
                maximal(&records, |c, pos, width| {
                    pass.take::<false>(c, pos, width, p, PROD_LIMIT);
                });
                pass.f.m <= cap.m && pass.ns <= cap.strips
            }
        } else {
            false
        };
        if admitted {
            out.push((ll.clone(), p));
        }
        syms = b.syms;
    }
    (total, out)
}

/// LF of an extended-BWT column, and the top-3-gram interval (ties to smallest lo).
fn lf_and_interval(l: &[u8]) -> (Vec<u32>, usize, usize) {
    let n = l.len();
    let mut counts = [0usize; 256];
    for &b in l {
        counts[b as usize] += 1;
    }
    let mut c = [0usize; 256];
    let mut acc = 0;
    for b in 0..256 {
        c[b] = acc;
        acc += counts[b];
    }
    let mut lf = vec![0u32; n];
    let mut fl = vec![0u32; n];
    let mut f = vec![0u8; n];
    let mut cur = c;
    for (i, &b) in l.iter().enumerate() {
        let j = cur[b as usize];
        cur[b as usize] += 1;
        lf[i] = j as u32;
        fl[j] = i as u32;
        f[j] = b;
    }
    let key = |i: usize| -> u32 {
        let a = f[i];
        let i1 = fl[i] as usize;
        let b = f[i1];
        let c2 = f[fl[i1] as usize];
        (u32::from(a) << 16) | (u32::from(b) << 8) | u32::from(c2)
    };
    let (mut lo, mut hi) = (0usize, 0usize);
    let mut s = 0usize;
    let mut ks = key(0);
    for i in 1..=n {
        let ki = if i < n { key(i) } else { u32::MAX };
        if i == n || ki != ks {
            if i - s > hi - lo {
                lo = s;
                hi = i;
            }
            s = i;
            ks = ki;
        }
    }
    (lf, lo, hi)
}

/// One held-out block's timed structures.
struct Block {
    n: usize,
    r: usize,
    /// reference: `tt[i] = LF i << 8 | L[i]`
    tt: Vec<u32>,
    /// lane segment starts of the `LF` walk from `orig_ptr`, per k in {1,4,8}
    seg1: Vec<(u32, u32, u32)>,
    seg4: Vec<(u32, u32, u32)>,
    seg8: Vec<(u32, u32, u32)>,
    /// compact: `sc[j] = j' << 8 | L[z_j]`, `j' = SENT` when no link
    sc: Vec<u32>,
    /// chain starts in row order: (run number, output offset)
    starts: Vec<(u32, u32)>,
    links: usize,
    nodes: usize,
    /// expected outputs (exactness)
    want_r: Vec<u8>,
    want_c: Vec<u8>,
    want_o: Vec<u8>,
    /// census-structure diagnostics
    in_i_runstarts: usize,
    singletons: usize,
    l_max: usize,
    /// rescue Q: OpenCells' retained map (research copy), and its visit count
    perm: LabelledPerm,
}

fn build(l: &[u8], p: u32) -> Block {
    let n = l.len();
    let (lf, lo, hi) = lf_and_interval(l);
    // reference array
    let tt: Vec<u32> = (0..n).map(|i| (lf[i] << 8) | u32::from(l[i])).collect();
    // independent inverse BWT through FL (forward), reversed = the LF walk's output
    let mut fl = vec![0u32; n];
    for i in 0..n {
        fl[lf[i] as usize] = i as u32;
    }
    let mut fwd = Vec::with_capacity(n);
    let mut q = p as usize;
    for _ in 0..n {
        q = fl[q] as usize;
        fwd.push(l[q]);
    }
    let want_r: Vec<u8> = fwd.iter().rev().copied().collect();
    let want_o = fwd;
    // walk positions from orig_ptr (untimed), for lane segment starts
    let mut walkpos = Vec::with_capacity(n);
    let mut q = p as usize;
    for _ in 0..n {
        walkpos.push(q as u32);
        q = lf[q] as usize;
    }
    assert_eq!(q, p as usize, "LF from orig_ptr is not one n-cycle");
    let segs = |k: usize| -> Vec<(u32, u32, u32)> {
        (0..k)
            .map(|t| {
                let a = t * n / k;
                let b = (t + 1) * n / k;
                (walkpos[a], a as u32, (b - a) as u32)
            })
            .collect()
    };
    // run starts and run numbers
    let mut run_of = vec![u32::MAX; n];
    let mut zs = Vec::new();
    for z in 0..n {
        if z == 0 || l[z] != l[z - 1] {
            run_of[z] = zs.len() as u32;
            zs.push(z);
        }
    }
    let r = zs.len();
    let in_i = |x: usize| x >= lo && x < hi;
    let mut sc = vec![0u32; r];
    let mut has_in = vec![false; r];
    let mut links = 0usize;
    for (j, &z) in zs.iter().enumerate() {
        let t = lf[z] as usize;
        let nxt = if run_of[t] != u32::MAX && !in_i(t) {
            links += 1;
            has_in[run_of[t] as usize] = true;
            run_of[t]
        } else {
            SENT
        };
        sc[j] = (nxt << 8) | u32::from(l[z]);
    }
    // chain starts (amendment 1): outgoing link, no incoming link; row order
    let mut starts = Vec::new();
    let mut want_c = Vec::new();
    let mut nodes = 0usize;
    let mut singletons = 0usize;
    let mut l_max = 0usize;
    let mut seen = vec![false; r];
    for j in 0..r {
        let out_link = (sc[j] >> 8) != SENT;
        if has_in[j] {
            continue;
        }
        if !out_link {
            singletons += 1;
            continue;
        }
        starts.push((j as u32, want_c.len() as u32));
        // naive walk on the full arrays
        let mut z = zs[j];
        let mut len = 0usize;
        loop {
            assert!(!seen[run_of[z] as usize], "link visited twice");
            seen[run_of[z] as usize] = true;
            want_c.push(l[z]);
            nodes += 1;
            let t = lf[z] as usize;
            if run_of[t] != u32::MAX && !in_i(t) {
                len += 1;
                z = t;
            } else {
                break;
            }
        }
        l_max = l_max.max(len);
    }
    let visited_links: usize = nodes - starts.len();
    assert_eq!(
        visited_links, links,
        "a link lies on a cycle or is unreachable"
    );
    let in_i_runstarts = zs.iter().filter(|&&z| in_i(z)).count();
    let mut perm = LabelledPerm::default();
    Open1Kernel::default().construct(&records_of(l), n as u32, p, 16, &mut perm);
    Block {
        perm,
        n,
        r,
        tt,
        seg1: segs(1),
        seg4: segs(4),
        seg8: segs(8),
        sc,
        starts,
        links,
        nodes,
        want_r,
        want_c,
        want_o,
        in_i_runstarts,
        singletons,
        l_max,
    }
}

/// `R_k`: k lanes over `tt`, each emitting its walk segment at its own offset.
#[inline(never)]
fn walk_r<const K: usize>(tt: &[u32], segs: &[(u32, u32, u32)], out: &mut [u8]) {
    let mut pos = [0u32; K];
    let mut off = [0usize; K];
    let mut len = [0usize; K];
    for t in 0..K {
        pos[t] = segs[t].0;
        off[t] = segs[t].1 as usize;
        len[t] = segs[t].2 as usize;
    }
    let common = len.iter().copied().min().unwrap();
    for s in 0..common {
        for t in 0..K {
            let v = tt[pos[t] as usize];
            out[off[t] + s] = v as u8;
            pos[t] = v >> 8;
        }
    }
    for t in 0..K {
        for s in common..len[t] {
            let v = tt[pos[t] as usize];
            out[off[t] + s] = v as u8;
            pos[t] = v >> 8;
        }
    }
}

/// `C_k`: k lanes, each taking the next chain start and following `sc` to its sentinel.
#[inline(never)]
fn walk_c<const K: usize>(sc: &[u32], starts: &[(u32, u32)], out: &mut [u8]) {
    let mut cur = [0u32; K];
    let mut at = [0usize; K];
    let mut live = [false; K];
    let mut next = 0usize;
    for t in 0..K {
        if next < starts.len() {
            cur[t] = starts[next].0;
            at[t] = starts[next].1 as usize;
            live[t] = true;
            next += 1;
        }
    }
    let mut nlive = live.iter().filter(|&&b| b).count();
    while nlive == K {
        for t in 0..K {
            let v = sc[cur[t] as usize];
            out[at[t]] = v as u8;
            at[t] += 1;
            let nx = v >> 8;
            if nx != SENT {
                cur[t] = nx;
            } else if next < starts.len() {
                cur[t] = starts[next].0;
                at[t] = starts[next].1 as usize;
                next += 1;
            } else {
                live[t] = false;
                nlive -= 1;
            }
        }
    }
    // drain the remaining live lanes
    for t in 0..K {
        while live[t] {
            let v = sc[cur[t] as usize];
            out[at[t]] = v as u8;
            at[t] += 1;
            let nx = v >> 8;
            if nx != SENT {
                cur[t] = nx;
            } else if next < starts.len() {
                cur[t] = starts[next].0;
                at[t] = starts[next].1 as usize;
                next += 1;
            } else {
                live[t] = false;
            }
        }
    }
}

fn warm(a: &[u32]) -> u32 {
    a.iter().fold(0u32, |x, &v| x.wrapping_add(v))
}

const ARMS: [&str; 6] = ["R1", "R4", "R8", "C1", "C4", "C8"];

fn run_arm(arm: usize, b: &Block, out: &mut [u8]) -> u128 {
    let is_r = arm < 3;
    black_box(warm(if is_r { &b.tt } else { &b.sc }));
    let t0 = Instant::now();
    match arm {
        0 => walk_r::<1>(black_box(&b.tt), &b.seg1, out),
        1 => walk_r::<4>(black_box(&b.tt), &b.seg4, out),
        2 => walk_r::<8>(black_box(&b.tt), &b.seg8, out),
        3 => walk_c::<1>(black_box(&b.sc), &b.starts, out),
        4 => walk_c::<4>(black_box(&b.sc), &b.starts, out),
        _ => walk_c::<8>(black_box(&b.sc), &b.starts, out),
    }
    let dt = t0.elapsed().as_nanos();
    black_box(&out[..]);
    dt
}

fn warm_u32(a: &[u32]) {
    black_box(warm(a));
}

/// Rescue Q (registration.md): `O_4` against `C_k`, block-paired, 15 rounds.
fn rescue_q(built: &mut [Block], links: usize, out_path: &str) {
    const QR: usize = 15;
    let nmax = built.iter().map(|b| b.n).max().unwrap();
    let mut out = vec![0u8; nmax];
    let mut ov: Vec<u8> = Vec::with_capacity(nmax + 64);
    let mut arena = LanesArena::default();
    let visits: usize = built.iter().map(|b| b.perm.m as usize).sum();
    // gate 0 for O_4
    for b in built.iter_mut() {
        walk_perm(&mut b.perm, b.n, &mut arena, &mut ov);
        assert_eq!(&ov[..], &b.want_o[..], "O_4 inexact");
    }
    // arms: 0 = O4, 1 = C1, 2 = C4, 3 = C8
    let mut per = vec![vec![vec![0u128; QR]; 4]; built.len()];
    let mut tot = vec![vec![0u128; QR]; 4];
    for round in 0..QR {
        for (bi, b) in built.iter_mut().enumerate() {
            for s in 0..4 {
                let arm = (s + round + bi) % 4;
                let dt = if arm == 0 {
                    warm_u32(&b.perm.edges);
                    let t0 = Instant::now();
                    walk_perm(&mut b.perm, b.n, &mut arena, &mut ov);
                    let dt = t0.elapsed().as_nanos();
                    black_box(&ov[..]);
                    dt
                } else {
                    run_arm(2 + arm, b, &mut out)
                };
                per[bi][arm][round] = dt;
                tot[arm][round] += dt;
            }
        }
    }
    let med = |xs: &[u128]| -> f64 {
        let mut v = xs.to_vec();
        v.sort_unstable();
        v[v.len() / 2] as f64
    };
    let mut f = std::fs::File::create(out_path).unwrap();
    writeln!(f, "block\tn\tm\tlinks\tO4_ns\tC1_ns\tC4_ns\tC8_ns\tkappaO4").unwrap();
    for (bi, b) in built.iter().enumerate() {
        let m: Vec<f64> = (0..4).map(|a| med(&per[bi][a])).collect();
        writeln!(
            f,
            "{}\t{}\t{}\t{}\t{:.0}\t{:.0}\t{:.0}\t{:.0}\t{:.4}",
            TRAIN_SPLIT_BLOCKS + bi,
            b.n,
            b.perm.m,
            b.links,
            m[0],
            m[1],
            m[2],
            m[3],
            (m[2] / b.links as f64) / (m[0] / b.perm.m as f64)
        )
        .unwrap();
    }
    println!("rounds (ns, per arm):");
    for (a, name) in ["O4", "C1", "C4", "C8"].iter().enumerate() {
        let v: Vec<String> = tot[a].iter().map(|x| x.to_string()).collect();
        println!("{name}\t{}", v.join("\t"));
    }
    let o_visit = med(&tot[0]) / visits as f64;
    println!(
        "visits {visits} ({:.4} n) links {links} O4 ns/visit {o_visit:.3} spread O4 {:.3}",
        visits as f64 / built.iter().map(|b| b.n).sum::<usize>() as f64,
        *tot[0].iter().max().unwrap() as f64 / *tot[0].iter().min().unwrap() as f64
    );
    for k in 0..3 {
        let rk: Vec<f64> = (0..QR)
            .map(|q| (tot[1 + k][q] as f64 / links as f64) / (tot[0][q] as f64 / visits as f64))
            .collect();
        let mut srt = rk.clone();
        srt.sort_by(|a, b| a.partial_cmp(b).unwrap());
        println!(
            "k={} C ns/link {:.3} round-kappaO median {:.4} min {:.4} max {:.4} spread {:.3} rounds {}",
            [1, 4, 8][k],
            med(&tot[1 + k]) / links as f64,
            srt[QR / 2],
            srt[0],
            srt[QR - 1],
            srt[QR - 1] / srt[0],
            rk.iter().map(|x| format!("{x:.4}")).collect::<Vec<_>>().join(",")
        );
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    assert!(
        args.len() == 4 && args[1] == "time",
        "usage: time WIKIDATA.bz2 OUT.tsv"
    );
    let (total, blocks) = load_admitted(&args[2]);
    let held = &blocks[TRAIN_SPLIT_BLOCKS.min(blocks.len())..];
    let mut built: Vec<Block> = held.iter().map(|(l, p)| build(l, *p)).collect();
    let nmax = built.iter().map(|b| b.n).max().unwrap();
    let mut out = vec![0u8; nmax];
    // gate 0: exactness, every arm, every block
    for b in &built {
        for arm in 0..6 {
            out.fill(0);
            run_arm(arm, b, &mut out);
            if arm < 3 {
                assert_eq!(&out[..b.n], &b.want_r[..], "R arm {arm} inexact");
            } else {
                assert_eq!(&out[..b.nodes], &b.want_c[..], "C arm {arm} inexact");
            }
        }
    }
    let sum = |f: &dyn Fn(&Block) -> usize| built.iter().map(f).sum::<usize>();
    let (n, r, links, nodes, chains) = (
        sum(&|b| b.n),
        sum(&|b| b.r),
        sum(&|b| b.links),
        sum(&|b| b.nodes),
        sum(&|b| b.starts.len()),
    );
    eprintln!(
        "blocks {total} admitted {} held-out {} n {n} r {r} links {links} chains {chains} nodes {nodes}: exact",
        blocks.len(),
        built.len()
    );
    if std::env::var("RESCUE_Q").is_ok() {
        rescue_q(&mut built, links, &args[3]);
        return;
    }
    // timing: rescue P, block-paired, arms rotated by round and block
    let paired = std::env::var("PAIRED").is_ok();
    let rounds = if paired { PAIRED_ROUNDS } else { ROUNDS };
    let mut per = vec![vec![vec![0u128; rounds]; 6]; built.len()];
    let mut tot = vec![vec![0u128; rounds]; 6];
    for round in 0..rounds {
        if paired {
            for (bi, b) in built.iter().enumerate() {
                for s in 0..6 {
                    let arm = (s + round + bi) % 6;
                    let dt = run_arm(arm, b, &mut out);
                    per[bi][arm][round] = dt;
                    tot[arm][round] += dt;
                }
            }
        } else {
            for s in 0..6 {
                let arm = (s + round) % 6;
                for (bi, b) in built.iter().enumerate() {
                    let dt = run_arm(arm, b, &mut out);
                    per[bi][arm][round] = dt;
                    tot[arm][round] += dt;
                }
            }
        }
    }
    let med = |xs: &[u128]| -> f64 {
        let mut v = xs.to_vec();
        v.sort_unstable();
        v[v.len() / 2] as f64
    };
    let mut f = std::fs::File::create(&args[3]).unwrap();
    writeln!(
        f,
        "block\tn\tr\tlinks\tchains\tnodes\tsingletons\tin_I_runstarts\tl_max\tR1_ns\tR4_ns\tR8_ns\tC1_ns\tC4_ns\tC8_ns\tkappa4"
    )
    .unwrap();
    for (bi, b) in built.iter().enumerate() {
        let m: Vec<f64> = (0..6).map(|a| med(&per[bi][a])).collect();
        let k4 = (m[4] / b.links as f64) / (m[1] / b.n as f64);
        writeln!(
            f,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{:.0}\t{:.0}\t{:.0}\t{:.0}\t{:.0}\t{:.0}\t{:.4}",
            TRAIN_SPLIT_BLOCKS + bi,
            b.n,
            b.r,
            b.links,
            b.starts.len(),
            b.nodes,
            b.singletons,
            b.in_i_runstarts,
            b.l_max,
            m[0],
            m[1],
            m[2],
            m[3],
            m[4],
            m[5],
            k4
        )
        .unwrap();
    }
    println!("rounds (ns, per arm): ");
    for a in 0..6 {
        let v: Vec<String> = tot[a].iter().map(|x| x.to_string()).collect();
        println!("{}\t{}", ARMS[a], v.join("\t"));
    }
    let mr: Vec<f64> = (0..6).map(|a| med(&tot[a])).collect();
    let spread = |a: usize| {
        let mx = *tot[a].iter().max().unwrap() as f64;
        let mn = *tot[a].iter().min().unwrap() as f64;
        mx / mn
    };
    println!(
        "held-out blocks {} n {n} r {r} links {links} chains {chains} nodes {nodes}",
        built.len()
    );
    println!(
        "links/n {:.4} chains/n {:.4} r/n {:.4}",
        links as f64 / n as f64,
        chains as f64 / n as f64,
        r as f64 / n as f64
    );
    for k in 0..3 {
        let rk: Vec<f64> = (0..rounds)
            .map(|q| (tot[3 + k][q] as f64 / links as f64) / (tot[k][q] as f64 / n as f64))
            .collect();
        let mut srt = rk.clone();
        srt.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let rmin = *tot[k].iter().min().unwrap() as f64 / n as f64;
        println!(
            "k={} round-kappa median {:.4} min {:.4} max {:.4} spread {:.3} kappa(R at min) {:.4} rounds {}",
            [1, 4, 8][k],
            srt[srt.len() / 2],
            srt[0],
            srt[srt.len() - 1],
            srt[srt.len() - 1] / srt[0],
            (mr[3 + k] / links as f64) / rmin,
            rk.iter().map(|x| format!("{x:.4}")).collect::<Vec<_>>().join(",")
        );
        let r_step = mr[k] / n as f64;
        let c_link = mr[3 + k] / links as f64;
        let c_node = mr[3 + k] / nodes as f64;
        println!(
            "k={} R ns/step {:.3} C ns/link {:.3} C ns/node {:.3} kappa {:.4} spread R {:.3} C {:.3}",
            [1, 4, 8][k],
            r_step,
            c_link,
            c_node,
            c_link / r_step,
            spread(k),
            spread(3 + k)
        );
    }
}
