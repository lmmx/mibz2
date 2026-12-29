#![forbid(unsafe_code)]
//! Development diagnostic after the frozen screen's STOP (LOG.md), not a rule reading: what consumed the
//! budget. Arms, each paired against plain: `bare` (the interval update alone, branch-free, span fields
//! precomputed outside the timer, no records), `nowire` (the screened tags kernel with span fields and the
//! packed link built outside the timer). Env: BLOCKS, ROUNDS.
use sibling_span_tags::{anchors, load, spans, Block, LANES};

const STOP: u32 = 1 << 31;
const TAG: u32 = 1 << 30;
const MASK: u32 = (1 << 22) - 1;

struct Pre {
    plink: Vec<u32>,
}

#[derive(Default)]
struct Work {
    tours: [Vec<u32>; LANES],
    tag: Vec<u32>,
    recs: Vec<[u32; 3]>,
    steps: usize,
}

fn pre(b: &Block) -> Pre {
    let at = anchors(b, LANES);
    let mut sp = Vec::new();
    spans(&b.code, &b.link, &at, &mut sp);
    let mut plink: Vec<u32> = b.link.iter().zip(&sp).map(|(&l, &s)| l | u32::from(s) << 22).collect();
    for &a in &at {
        plink[a] |= STOP;
    }
    Pre { plink }
}

fn start(b: &Block, p: &Pre, w: &mut Work) -> [u32; LANES] {
    let at = anchors(b, LANES);
    for t in w.tours.iter_mut() {
        t.clear();
    }
    let mut cur = [0u32; LANES];
    for i in 0..LANES {
        w.tours[i].push(b.code[at[i]]);
        cur[i] = p.plink[at[i]] & MASK;
    }
    w.steps = LANES;
    cur
}

#[inline(never)]
fn plain(b: &Block, p: &Pre, w: &mut Work) {
    let mut cur = start(b, p, w);
    let mut live = [true; LANES];
    let mut left = LANES;
    while left > 0 {
        for i in 0..LANES {
            if live[i] {
                let e = p.plink[cur[i] as usize];
                if e & STOP != 0 {
                    live[i] = false;
                    left -= 1;
                    continue;
                }
                w.tours[i].push(b.code[cur[i] as usize]);
                w.steps += 1;
                cur[i] = e & MASK;
            }
        }
    }
}

#[inline(never)]
fn bare(b: &Block, p: &Pre, w: &mut Work, sink: &mut u64) {
    let mut cur = start(b, p, w);
    let mut live = [true; LANES];
    let mut left = LANES;
    let mut st = [0u32; LANES];
    let mut acc = 0u32;
    while left > 0 {
        for i in 0..LANES {
            if live[i] {
                let e = p.plink[cur[i] as usize];
                if e & STOP != 0 {
                    live[i] = false;
                    left -= 1;
                    continue;
                }
                w.tours[i].push(b.code[cur[i] as usize]);
                w.steps += 1;
                let s = st[i];
                let (a, c) = ((e >> 22) & 15, (e >> 26) & 15);
                let (nlo, nhi) = ((s & 15).min(a), ((s >> 4) & 15).min(c));
                let shrink = u32::from((nlo < (s & 15)) | (nhi < ((s >> 4) & 15)));
                acc = acc.wrapping_add(shrink);
                let dead = nlo + nhi == 0;
                st[i] = if dead { a | c << 4 } else { nlo | nhi << 4 };
                cur[i] = e & MASK;
            }
        }
    }
    *sink = sink.wrapping_add(u64::from(acc));
}

#[inline(never)]
fn nowire(b: &Block, p: &mut Pre, w: &mut Work, sink: &mut u64) {
    let m = b.link.len();
    w.tag.clear();
    w.tag.resize(m, u32::MAX);
    w.recs.clear();
    let mut cur = start(b, p, w);
    let mut live = [true; LANES];
    let mut st = [0u64; LANES];
    let mut left = LANES;
    let mut hits = 0u64;
    while left > 0 {
        for i in 0..LANES {
            if live[i] {
                let x = cur[i] as usize;
                let e = p.plink[x];
                if e & STOP != 0 {
                    live[i] = false;
                    left -= 1;
                    continue;
                }
                if e & TAG != 0 {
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
                        sib(w, p, x0 - d, [(i as u32) << 24 | p0, j, exit - d]);
                    }
                    for d in nhi + 1..=hi {
                        sib(w, p, x0 + d, [(i as u32) << 24 | p0, j, exit + d]);
                    }
                }
                if (nlo + nhi == 0) | (j == 4095) {
                    let p0 = w.tours[i].len() as u64 - 1;
                    ns = u64::from(a) | u64::from(c) << 4 | (x as u64) << 20 | p0 << 42;
                }
                st[i] = ns + (1 << 8);
                cur[i] = e & MASK;
            }
        }
    }
    // the tags written into the packed links must not leak into the next call
    for (x, t) in w.tag.iter().enumerate() {
        if *t != u32::MAX {
            p.plink[x] &= !TAG;
        }
    }
    *sink = sink.wrapping_add(hits);
}

#[inline]
fn sib(w: &mut Work, p: &mut Pre, s: u32, r: [u32; 3]) {
    let t = w.tag[s as usize];
    if t != u32::MAX && w.recs[t as usize][1] >= r[1] {
        return;
    }
    w.tag[s as usize] = w.recs.len() as u32;
    w.recs.push(r);
    p.plink[s as usize] |= TAG;
}

fn main() {
    let path = std::env::args().nth(1).unwrap_or_else(|| "corpora/wikidata.bz2".into());
    let env = |k: &str, d: usize| std::env::var(k).ok().map_or(d, |v| v.parse().unwrap());
    let blocks = load(&path, 0, env("BLOCKS", usize::MAX));
    let rounds = env("ROUNDS", 6);
    let mut pres: Vec<Pre> = blocks.iter().map(pre).collect();
    let mut w = Work::default();
    let mut sink = 0u64;
    for arm in ["bare", "nowire"] {
        let mut ratios = Vec::new();
        for round in 0..rounds {
            let (mut a, mut c) = (0f64, 0f64);
            for (i, (b, p)) in blocks.iter().zip(pres.iter_mut()).enumerate() {
                let mut run = |which: bool, w: &mut Work, sink: &mut u64| {
                    let t = std::time::Instant::now();
                    if which {
                        plain(b, p, w);
                    } else if arm == "bare" {
                        bare(b, p, w, sink);
                    } else {
                        nowire(b, p, w, sink);
                    }
                    t.elapsed().as_secs_f64()
                };
                if (i + round) % 2 == 0 {
                    a += run(true, &mut w, &mut sink);
                    c += run(false, &mut w, &mut sink);
                } else {
                    c += run(false, &mut w, &mut sink);
                    a += run(true, &mut w, &mut sink);
                }
            }
            if round > 0 {
                ratios.push(c / a);
            }
        }
        ratios.sort_by(f64::total_cmp);
        println!("{arm}/plain {:.4} [{:.4}, {:.4}] over {} rounds", ratios[ratios.len() / 2], ratios[0], ratios[ratios.len() - 1], ratios.len());
    }
    std::hint::black_box(sink);
}
