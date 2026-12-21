#![forbid(unsafe_code)]
//! Paired VM price screen for drop composition, same machine for cost and saving.
//!
//! Per Open block (prepared untimed): words get codes (literal byte b -> code b, other words
//! from 256), rows are written in the shipped forward wiring order (bands = maximal runs of
//! consecutive destination rows with one code, as `wire_fwd_flatq_u16_avx2` writes them),
//! and a u16-code spelling table is built.
//!
//! Timed, per arm:
//!   wire  : plain   edges[k] = target | code << bits for every row, plus nothing else
//!           L2      the same, and for a literal row whose target is already written, is an
//!                   uncomposed literal and is not the start row: one load of edges[target],
//!                   one pair-table lookup (minting a 2-byte word on a miss), compose
//!           I16     any row whose word is <= 15 bytes: load edges[target], read its width,
//!                   if the sum is <= 16 look up (code, code') in a hash table (minting a new
//!                   inline word on a miss), compose
//!   tour  : an 8-lane interleaved chase writing u16 codes (anchors evenly spaced along the
//!           arm's own tour), then spelling every code (16-byte slot copy, LONG from tape)
//! Output of every arm is checked byte-exact against the uncontracted tour, untimed.
#[path = "../common.rs"]
mod common;
use common::*;
use std::collections::HashMap;
use std::hint::black_box;
use std::time::Instant;

struct Dict {
    slots: Vec<[u8; 16]>,
    width: Vec<u32>,
    long_off: Vec<u32>,
    tape: Vec<u8>,
}
impl Dict {
    fn push(&mut self, w: &[u8]) -> u32 {
        let c = self.width.len() as u32;
        let mut s = [0u8; 16];
        let n = w.len().min(16);
        s[..n].copy_from_slice(&w[..n]);
        self.slots.push(s);
        self.width.push(w.len() as u32);
        self.long_off.push(self.tape.len() as u32);
        if w.len() > 16 {
            self.tape.extend_from_slice(w);
        }
        c
    }
    fn word(&self, c: u32) -> Vec<u8> {
        let w = self.width[c as usize] as usize;
        if w <= 16 {
            self.slots[c as usize][..w].to_vec()
        } else {
            let o = self.long_off[c as usize] as usize;
            self.tape[o..o + w].to_vec()
        }
    }
}

struct Prep {
    m: usize,
    bits: u32,
    s: u32,
    tgts: Vec<u32>,              // targets in write order
    bands: Vec<(u32, u32, u32)>, // (dst, span, code); targets consumed in order
    dict: Dict,
    reference: Vec<u8>,
}

fn prep(b: &Block) -> Prep {
    let st = build(b);
    let m = st.psi_m.len();
    let bits = if m <= 1 << 17 { 17 } else { 18 };
    let mut dict = Dict {
        slots: Vec::new(),
        width: Vec::new(),
        long_off: Vec::new(),
        tape: Vec::new(),
    };
    for c in 0..256u32 {
        dict.push(&[c as u8]);
    }
    let mut map: HashMap<Vec<u8>, u32> = HashMap::new();
    let mut code = vec![0u32; m];
    for k in 0..m {
        let w = word(&st, k);
        code[k] = if w.len() == 1 {
            w[0] as u32
        } else if let Some(&c) = map.get(w) {
            c
        } else {
            let c = dict.push(w);
            map.insert(w.to_vec(), c);
            c
        };
    }
    let mut seq: Vec<u32> = (0..m as u32).collect();
    seq.sort_unstable_by_key(|&k| st.key[k as usize]);
    let tgts: Vec<u32> = seq.iter().map(|&k| st.psi_m[k as usize]).collect();
    let mut bands = Vec::new();
    let mut i = 0;
    while i < m {
        let d = seq[i];
        let c = code[d as usize];
        let mut j = i + 1;
        while j < m && seq[j] == d + (j - i) as u32 && code[seq[j] as usize] == c {
            j += 1;
        }
        bands.push((d, (j - i) as u32, c));
        i = j;
    }
    let mut reference = Vec::with_capacity(b.l.len());
    let mut x = st.s as usize;
    for _ in 0..m {
        reference.extend_from_slice(word(&st, x));
        x = st.psi_m[x] as usize;
    }
    Prep {
        m,
        bits,
        s: st.s,
        tgts,
        bands,
        dict,
        reference,
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Arm {
    Plain,
    L2,
    I16,
    L2b,
}

struct Scratch {
    edges: Vec<u32>,
    written: Vec<u64>,
    pair: Vec<u16>,
    pair_used: Vec<u16>,
    hkeys: Vec<u32>,
    hvals: Vec<u16>,
    hused: Vec<u32>,
    tour: Vec<u16>,
    out: Vec<u8>,
}

const HBITS: u32 = 15;

#[inline(always)]
fn is_written(wr: &[u64], t: u32) -> bool {
    wr[(t >> 6) as usize] >> (t & 63) & 1 != 0
}

/// Returns rows absorbed. `dict` gains minted words.
fn wire(p: &Prep, arm: Arm, sc: &mut Scratch, dict: &mut Dict) -> u64 {
    let bits = p.bits;
    let mask = (1u32 << bits) - 1;
    let edges = &mut sc.edges[..p.m];
    let mut q = 0usize;
    let mut absorbed = 0u64;
    match arm {
        Arm::Plain => {
            for &(dst, span, code) in &p.bands {
                let pack = code << bits;
                let (d, n) = (dst as usize, span as usize);
                for (e, &t) in edges[d..d + n].iter_mut().zip(&p.tgts[q..q + n]) {
                    *e = t | pack;
                }
                q += n;
            }
        }
        Arm::L2b => {
            let wr = &mut sc.written[..p.m.div_ceil(64)];
            wr.fill(0);
            for &(dst, span, code) in &p.bands {
                let pack = code << bits;
                let (d, n) = (dst as usize, span as usize);
                if code >= 256 {
                    for (e, &t) in edges[d..d + n].iter_mut().zip(&p.tgts[q..q + n]) {
                        *e = t | pack;
                    }
                    for r in dst..dst + span {
                        wr[(r >> 6) as usize] |= 1u64 << (r & 63);
                    }
                    q += n;
                    continue;
                }
                let row = (code << 8) as usize;
                for i in 0..n {
                    let k = (d + i) as u32;
                    let t = p.tgts[q + i];
                    // unconditional loads, select without branches; t < m always
                    let e = edges[t as usize];
                    let ct = e >> bits;
                    let w = (wr[(t >> 6) as usize] >> (t & 63)) & 1;
                    let ok = (w != 0) & (ct < 256) & (t != p.s) & (k != p.s);
                    let key = row | (ct as usize & 255);
                    let mut pc = sc.pair[key];
                    if ok & (pc == 0) {
                        pc = dict.push(&[code as u8, ct as u8]) as u16;
                        sc.pair[key] = pc;
                        sc.pair_used.push(key as u16);
                    }
                    let comp = (e & mask) | (u32::from(pc) << bits);
                    let sel = 0u32.wrapping_sub(ok as u32);
                    edges[k as usize] = (comp & sel) | ((t | pack) & !sel);
                    absorbed += ok as u64;
                    wr[(k >> 6) as usize] |= 1u64 << (k & 63);
                }
                q += n;
            }
            for &k in &sc.pair_used {
                sc.pair[k as usize] = 0;
            }
            sc.pair_used.clear();
        }
        Arm::L2 | Arm::I16 => {
            let wr = &mut sc.written[..p.m.div_ceil(64)];
            wr.fill(0);
            for &(dst, span, code) in &p.bands {
                let pack = code << bits;
                let (d, n) = (dst as usize, span as usize);
                let lc = dict.width[code as usize];
                let try_band = if arm == Arm::L2 { code < 256 } else { lc <= 15 };
                if !try_band {
                    for (e, &t) in edges[d..d + n].iter_mut().zip(&p.tgts[q..q + n]) {
                        *e = t | pack;
                    }
                    let (a, z) = (dst, dst + span);
                    for r in a..z {
                        wr[(r >> 6) as usize] |= 1u64 << (r & 63);
                    }
                    q += n;
                    continue;
                }
                for i in 0..n {
                    let k = (d + i) as u32;
                    let t = p.tgts[q + i];
                    let mut v = t | pack;
                    if is_written(wr, t) && t != p.s && k != p.s {
                        let e = edges[t as usize];
                        let ct = e >> bits;
                        if arm == Arm::L2 {
                            if ct < 256 {
                                let key = ((code << 8) | ct) as usize;
                                let mut pc = sc.pair[key];
                                if pc == 0 {
                                    pc = dict.push(&[code as u8, ct as u8]) as u16;
                                    sc.pair[key] = pc;
                                    sc.pair_used.push(key as u16);
                                }
                                v = (e & mask) | (u32::from(pc) << bits);
                                absorbed += 1;
                            }
                        } else {
                            let lt = dict.width[ct as usize];
                            if lc + lt <= 16 {
                                let key = (code << 16) | ct;
                                let mut h =
                                    (key.wrapping_mul(0x9E37_79B1) >> (32 - HBITS)) as usize;
                                let pc = loop {
                                    let kk = sc.hkeys[h];
                                    if kk == key {
                                        break sc.hvals[h];
                                    }
                                    if kk == u32::MAX {
                                        let mut w =
                                            dict.slots[code as usize][..lc as usize].to_vec();
                                        w.extend_from_slice(
                                            &dict.slots[ct as usize][..lt as usize],
                                        );
                                        let c = dict.push(&w) as u16;
                                        sc.hkeys[h] = key;
                                        sc.hvals[h] = c;
                                        sc.hused.push(h as u32);
                                        break c;
                                    }
                                    h = (h + 1) & ((1 << HBITS) - 1);
                                };
                                v = (e & mask) | (u32::from(pc) << bits);
                                absorbed += 1;
                            }
                        }
                    }
                    edges[k as usize] = v;
                    wr[(k >> 6) as usize] |= 1u64 << (k & 63);
                }
                q += n;
            }
            for &k in &sc.pair_used {
                sc.pair[k as usize] = 0;
            }
            sc.pair_used.clear();
            for &h in &sc.hused {
                sc.hkeys[h as usize] = u32::MAX;
            }
            sc.hused.clear();
        }
    }
    absorbed
}

/// Lane starts (row, visits) along the tour of `edges` from s, untimed.
fn lanes(p: &Prep, edges: &[u32], visits: usize) -> [(u32, u32); 8] {
    let mask = (1u32 << p.bits) - 1;
    let mut a = [(0u32, 0u32); 8];
    let mut x = p.s;
    let per = visits.div_ceil(8);
    for v in 0..visits {
        if v % per == 0 {
            a[v / per] = (x, 0);
        }
        a[v / per].1 += 1;
        x = edges[x as usize] & mask;
    }
    a
}

/// 8-lane interleaved chase writing u16 codes, then spelling. Returns bytes written.
fn tour(p: &Prep, lanes: &[(u32, u32); 8], sc: &mut Scratch, dict: &Dict) -> usize {
    let bits = p.bits;
    let mask = (1u32 << bits) - 1;
    let edges = &sc.edges[..p.m];
    let mut base = [0usize; 8];
    let mut acc = 0usize;
    let mut x = [0u32; 8];
    let mut left = [0u32; 8];
    for i in 0..8 {
        base[i] = acc;
        acc += lanes[i].1 as usize;
        x[i] = lanes[i].0;
        left[i] = lanes[i].1;
    }
    let tour = &mut sc.tour[..acc];
    let mut pos = base;
    let mut active = 8;
    while active == 8 {
        for i in 0..8 {
            let e = edges[x[i] as usize];
            tour[pos[i]] = (e >> bits) as u16;
            pos[i] += 1;
            x[i] = e & mask;
            left[i] -= 1;
        }
        active = left.iter().filter(|&&l| l > 0).count();
    }
    for i in 0..8 {
        while left[i] > 0 {
            let e = edges[x[i] as usize];
            tour[pos[i]] = (e >> bits) as u16;
            pos[i] += 1;
            x[i] = e & mask;
            left[i] -= 1;
        }
    }
    let out = &mut sc.out;
    let mut o = 0usize;
    for &c in tour.iter() {
        let w = dict.width[c as usize] as usize;
        if w <= 16 {
            out[o..o + 16].copy_from_slice(&dict.slots[c as usize]);
        } else {
            let off = dict.long_off[c as usize] as usize;
            out[o..o + w].copy_from_slice(&dict.tape[off..off + w]);
        }
        o += w;
    }
    o
}

fn main() {
    let corpus = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "corpora/wikidata.bz2".into());
    let rounds: usize = std::env::args()
        .nth(2)
        .and_then(|s| s.parse().ok())
        .unwrap_or(7);
    let blocks = load_open_blocks(&corpus);
    let preps: Vec<Prep> = std::thread::scope(|s| {
        let hs: Vec<_> = blocks
            .chunks(59)
            .map(|ch| s.spawn(move || ch.iter().map(prep).collect::<Vec<_>>()))
            .collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    drop(blocks);
    let maxm = preps.iter().map(|p| p.m).max().unwrap();
    let maxn = preps.iter().map(|p| p.reference.len()).max().unwrap();
    let mut sc = Scratch {
        edges: vec![0; maxm],
        written: vec![0; maxm.div_ceil(64)],
        pair: vec![0; 1 << 16],
        pair_used: Vec::new(),
        hkeys: vec![u32::MAX; 1 << HBITS],
        hvals: vec![0; 1 << HBITS],
        hused: Vec::new(),
        tour: vec![0; maxm],
        out: vec![0; maxn + 64],
    };
    let arms = [Arm::Plain, Arm::L2, Arm::I16, Arm::L2b];
    // untimed exactness and per-arm lane plans
    let mut plans: Vec<Vec<[(u32, u32); 8]>> = vec![Vec::new(); 4];
    let mut absorbed = [0u64; 4];
    for (ai, &arm) in arms.iter().enumerate() {
        for p in &preps {
            let mut d = Dict {
                slots: p.dict.slots.clone(),
                width: p.dict.width.clone(),
                long_off: p.dict.long_off.clone(),
                tape: p.dict.tape.clone(),
            };
            let a = wire(p, arm, &mut sc, &mut d);
            absorbed[ai] += a;
            let ln = lanes(p, &sc.edges[..p.m], p.m - a as usize);
            let n = tour(p, &ln, &mut sc, &d);
            assert_eq!(n, p.reference.len(), "{arm:?} length");
            assert!(sc.out[..n] == p.reference[..], "{arm:?} bytes");
            let _ = d.word(0);
            plans[ai].push(ln);
        }
    }
    let m_tot: u64 = preps.iter().map(|p| p.m as u64).sum();
    println!(
        "exact: 4 arms x 233 blocks byte-exact; m = {m_tot}; absorbed plain/L2/I16/L2b = {:?}",
        absorbed
    );
    // timed rounds, arm order rotated each round
    let mut wire_ns = vec![Vec::new(); 4];
    let mut tour_ns = vec![Vec::new(); 4];
    for r in 0..rounds {
        for j in 0..4 {
            let ai = (r + j) % 4;
            let arm = arms[ai];
            let (mut tw, mut tt) = (0u128, 0u128);
            for (bi, p) in preps.iter().enumerate() {
                let mut d = Dict {
                    slots: p.dict.slots.clone(),
                    width: p.dict.width.clone(),
                    long_off: p.dict.long_off.clone(),
                    tape: p.dict.tape.clone(),
                };
                let t0 = Instant::now();
                black_box(wire(p, arm, &mut sc, &mut d));
                let t1 = Instant::now();
                black_box(tour(p, &plans[ai][bi], &mut sc, &d));
                let t2 = Instant::now();
                tw += (t1 - t0).as_nanos();
                tt += (t2 - t1).as_nanos();
            }
            wire_ns[ai].push(tw as f64);
            tour_ns[ai].push(tt as f64);
        }
    }
    let med = |v: &Vec<f64>| {
        let mut v = v.clone();
        v.sort_by(|a, b| a.partial_cmp(b).unwrap());
        v[v.len() / 2]
    };
    println!("arm\twire_ms\ttour_ms\ttotal_ms\twire_ns/row\ttour_ns/row(m)\tvs_plain_total");
    let base = med(&wire_ns[0]) + med(&tour_ns[0]);
    for (ai, arm) in arms.iter().enumerate() {
        let (w, t) = (med(&wire_ns[ai]), med(&tour_ns[ai]));
        println!(
            "{arm:?}\t{:.2}\t{:.2}\t{:.2}\t{:.3}\t{:.3}\t{:.4}",
            w / 1e6,
            t / 1e6,
            (w + t) / 1e6,
            w / m_tot as f64,
            t / m_tot as f64,
            (w + t) / base
        );
    }
    // paired per-round ratios
    for ai in 1..4 {
        let mut rr: Vec<f64> = (0..rounds)
            .map(|r| (wire_ns[ai][r] + tour_ns[ai][r]) / (wire_ns[0][r] + tour_ns[0][r]))
            .collect();
        rr.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let dw: Vec<f64> = (0..rounds)
            .map(|r| (wire_ns[ai][r] - wire_ns[0][r]) / 1e6)
            .collect();
        let dt: Vec<f64> = (0..rounds)
            .map(|r| (tour_ns[0][r] - tour_ns[ai][r]) / 1e6)
            .collect();
        println!("{:?}: paired total ratio min {:.4} median {:.4} max {:.4}; wire cost +{:.2} ms, tour saving {:.2} ms (medians)",
            arms[ai], rr[0], rr[rounds / 2], rr[rounds - 1], med(&dw), med(&dt));
    }
}
