#![forbid(unsafe_code)]
//! The frozen screen (PLAN.md): #4010's plain twelve-lane chase on Open's real links, against the same
//! chase with sibling span tags' bookkeeping (span fields built in the timed call, the interval update at
//! every step, records and sibling tag stores when siblings leave, the tag bit tested on every link). No
//! copies are taken. Paired and rotated. Args: corpus. Env: BLOCKS, ROUNDS, ONLY (plain|tags, for callgrind).
use sibling_span_tags::{anchors, load, spans, Block, LANES};

fn main() {
    let path = std::env::args().nth(1).unwrap_or_else(|| "corpora/wikidata.bz2".into());
    let env = |k: &str, d: usize| std::env::var(k).ok().map_or(d, |v| v.parse().unwrap());
    let mut blocks = load(&path, 0, env("BLOCKS", usize::MAX));
    let rounds = env("ROUNDS", 11);
    let only = std::env::var("ONLY").ok();
    let m: usize = blocks.iter().map(|b| b.link.len()).sum();
    eprintln!("blocks {} retained ranks {m}", blocks.len());
    let mut w = Work::default();
    let mut sink = 0u64;
    let mut recs = 0u64;
    for b in blocks.iter_mut() {
        assert!(b.link.len() < 1 << 22);
        plain(b, &mut w);
        let (p, n1) = (digest(&w), w.steps);
        tags(b, &mut w, &mut sink);
        assert_eq!((p, n1), (digest(&w), w.steps));
        assert_eq!(n1, b.link.len());
        recs += w.recs.len() as u64;
    }
    eprintln!("records written {recs}, tag hits {sink}");
    if let Some(o) = only {
        for _ in 0..rounds {
            for b in blocks.iter_mut() {
                if o == "plain" {
                    plain(b, &mut w);
                } else {
                    tags(b, &mut w, &mut sink);
                }
            }
        }
        std::hint::black_box(sink);
        return;
    }
    let mut ratios = Vec::new();
    let (mut tp, mut tq) = (0f64, 0f64);
    for round in 0..rounds {
        let (mut a, mut c) = (0f64, 0f64);
        for (i, b) in blocks.iter_mut().enumerate() {
            if (i + round) % 2 == 0 {
                let t = std::time::Instant::now();
                plain(b, &mut w);
                a += t.elapsed().as_secs_f64();
                let t = std::time::Instant::now();
                tags(b, &mut w, &mut sink);
                c += t.elapsed().as_secs_f64();
            } else {
                let t = std::time::Instant::now();
                tags(b, &mut w, &mut sink);
                c += t.elapsed().as_secs_f64();
                let t = std::time::Instant::now();
                plain(b, &mut w);
                a += t.elapsed().as_secs_f64();
            }
        }
        if round > 0 {
            ratios.push(c / a);
            tp += a;
            tq += c;
            eprintln!("round {round}: plain {:.2} ms tags {:.2} ms ratio {:.4}", a * 1e3, c * 1e3, c / a);
        }
    }
    ratios.sort_by(f64::total_cmp);
    let k = ratios.len();
    let med = ratios[k / 2];
    let (lo, hi) = (ratios[k / 6], ratios[k - 1 - k / 6]);
    let r = (rounds - 1) as f64;
    // PLAN.md: f = 0.7009 (census-death, twelve lanes); S = 35.50 ms, bar 10.58 (price.py)
    let added = (med - 1.0) * 42.64 * 0.7009;
    println!(
        "plain {:.3} ms tags {:.3} ms a pass ({m} ranks); tags/plain {med:.4} [{lo:.4}, {hi:.4}] over {k} rounds",
        tp * 1e3 / r,
        tq * 1e3 / r
    );
    println!(
        "projected added cost {added:.2} ms x1 on 10t_direct; frozen rule STOP at >= {:.2}: {}; strict (net) STOP at >= {:.2}: {}",
        35.50 - 10.58,
        if added >= 35.50 - 10.58 { "STOP" } else { "CONTINUE" },
        24.53 - 10.58,
        if added >= 24.53 - 10.58 { "STOP" } else { "CONTINUE" }
    );
    std::hint::black_box(sink);
}

#[derive(Default)]
struct Work {
    tours: [Vec<u32>; LANES],
    sp: Vec<u8>,
    plink: Vec<u32>,
    tag: Vec<u32>,
    recs: Vec<[u32; 3]>,
    steps: usize,
}

const STOP: u32 = 1 << 31;
const TAG: u32 = 1 << 30;
const MASK: u32 = (1 << 22) - 1;

fn setup(b: &mut Block, w: &mut Work) -> ([usize; LANES], [u32; LANES], [u32; LANES]) {
    let at: [usize; LANES] = anchors(b, LANES).try_into().unwrap();
    let saved: [u32; LANES] = std::array::from_fn(|i| b.link[at[i]]);
    for t in w.tours.iter_mut() {
        t.clear();
    }
    for i in 0..LANES {
        w.tours[i].push(b.code[at[i]]);
    }
    for &a in &at {
        b.link[a] |= STOP;
    }
    (at, saved, saved)
}

fn restore(b: &mut Block, at: [usize; LANES], saved: [u32; LANES]) {
    for i in 0..LANES {
        b.link[at[i]] = saved[i];
    }
}

fn digest(w: &Work) -> u64 {
    w.tours.iter().flatten().fold(0u64, |h, &c| h.wrapping_mul(0x100000001b3) ^ u64::from(c))
}

/// #4010's plain chase, unchanged
#[inline(never)]
fn plain(b: &mut Block, w: &mut Work) {
    let (at, saved, mut cur) = setup(b, w);
    let mut live = [true; LANES];
    let mut left = LANES;
    w.steps = LANES;
    while left > 0 {
        for i in 0..LANES {
            if live[i] {
                let x = cur[i] as usize;
                let e = b.link[x];
                if e & STOP != 0 {
                    live[i] = false;
                    left -= 1;
                    continue;
                }
                w.tours[i].push(b.code[x]);
                w.steps += 1;
                cur[i] = e;
            }
        }
    }
    restore(b, at, saved);
}

#[inline(never)]
fn tags(b: &mut Block, w: &mut Work, sink: &mut u64) {
    let m = b.link.len();
    let at: [usize; LANES] = anchors(b, LANES).try_into().unwrap();
    // wiring: span fields, packed into the link word beside the stop bit
    spans(&b.code, &b.link, &at, &mut w.sp);
    w.plink.clear();
    w.plink.extend(b.link.iter().zip(&w.sp).map(|(&l, &s)| l | u32::from(s) << 22));
    for &a in &at {
        w.plink[a] |= STOP;
    }
    w.tag.clear();
    w.tag.resize(m, u32::MAX);
    w.recs.clear();
    for t in w.tours.iter_mut() {
        t.clear();
    }
    let mut cur = [0u32; LANES];
    for i in 0..LANES {
        w.tours[i].push(b.code[at[i]]);
        cur[i] = w.plink[at[i]] & MASK;
    }
    let mut live = [true; LANES];
    // lane state in one word: lo 4 | hi 4 | j 12 | x0 22 | p0 22
    let mut st = [0u64; LANES];
    let mut left = LANES;
    let mut hits = 0u64;
    w.steps = LANES;
    while left > 0 {
        for i in 0..LANES {
            if live[i] {
                let x = cur[i] as usize;
                let e = w.plink[x];
                if e & STOP != 0 {
                    live[i] = false;
                    left -= 1;
                    continue;
                }
                if e & TAG != 0 {
                    // the copy is not taken here: the visit is chased as usual
                    hits += 1;
                }
                w.tours[i].push(b.code[x]);
                w.steps += 1;
                let s = st[i];
                let (lo, hi, j) = ((s & 15) as u32, ((s >> 4) & 15) as u32, ((s >> 8) & 4095) as u32);
                let (a, c) = ((e >> 22) & 15, (e >> 26) & 15);
                let (nlo, nhi) = (lo.min(a), hi.min(c));
                let mut ns = (s & !0xff) | u64::from(nlo) | u64::from(nhi) << 4;
                if (nlo < lo) | (nhi < hi) && j >= 2 {
                    let (x0, p0) = (((s >> 20) & MASK as u64) as u32, (s >> 42) as u32);
                    let exit = x as u32;
                    for d in nlo + 1..=lo {
                        sib(w, x0 - d, [(i as u32) << 24 | p0, j, exit - d]);
                    }
                    for d in nhi + 1..=hi {
                        sib(w, x0 + d, [(i as u32) << 24 | p0, j, exit + d]);
                    }
                }
                if (nlo + nhi == 0) | (j == 4095) {
                    // a new recording at this visit (none if its span is empty)
                    let p0 = w.tours[i].len() as u64 - 1;
                    ns = u64::from(a) | u64::from(c) << 4 | (x as u64) << 20 | p0 << 42;
                }
                st[i] = ns + (1 << 8);
                cur[i] = e & MASK;
            }
        }
    }
    *sink = sink.wrapping_add(hits);
}

#[inline]
fn sib(w: &mut Work, s: u32, r: [u32; 3]) {
    let t = w.tag[s as usize];
    if t != u32::MAX && w.recs[t as usize][1] >= r[1] {
        return;
    }
    w.tag[s as usize] = w.recs.len() as u32;
    w.recs.push(r);
    w.plink[s as usize] |= TAG;
}
