#![forbid(unsafe_code)]
//! The twin-copy probe screen (PLAN.md, part 2): the twelve-lane chase on Open's real links, plain and
//! with the work a twin chase adds to every chased visit, paired. Env: BLOCKS, ROUNDS.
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
    let limit: usize = std::env::var("BLOCKS")
        .ok()
        .map_or(usize::MAX, |v| v.parse().unwrap());
    let rounds: usize = std::env::var("ROUNDS")
        .ok()
        .map_or(15, |v| v.parse().unwrap());
    let mut blocks_in: Vec<Block> = Vec::new();
    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        mtf::mtf(&b, &mut l, &mut counts, k).unwrap();
        if open.get(idx) == Some(&true) && blocks_in.len() < limit {
            let n = l.len();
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
            let mut rank = vec![u32::MAX; n];
            let mut kk = 0u32;
            for x in 0..n {
                if kept[x] {
                    rank[x] = kk;
                    kk += 1;
                }
            }
            let rv: Vec<u32> = starts
                .iter()
                .map(|&t| rank[row_at[t as usize] as usize])
                .collect();
            let mut vis = vec![0u32; mv];
            for (j, &x) in rv.iter().enumerate() {
                vis[x as usize] = j as u32;
            }
            // words, deduplicated into codes; T[t] = L[row_at[t]]
            let mut dict = std::collections::HashMap::<Vec<u8>, u32>::new();
            let mut code = vec![0u32; mv];
            let mut link = vec![0u32; mv];
            for x in 0..mv {
                let j = vis[x] as usize;
                let (a, b2) = (
                    starts[j] as usize,
                    if j + 1 < mv {
                        starts[j + 1] as usize
                    } else {
                        n + starts[0] as usize
                    },
                );
                let w: Vec<u8> = (a..b2).map(|t| l[row_at[t % n] as usize]).collect();
                let next = dict.len() as u32;
                code[x] = *dict.entry(w).or_insert(next);
                link[x] = rv[(j + 1) % mv];
            }
            blocks_in.push(Block {
                root: rv[0],
                code,
                link,
            });
        }
        idx += 1;
        syms = b.syms;
    }
    let m: usize = blocks_in.iter().map(|b| b.link.len()).sum();
    eprintln!("blocks {} retained ranks {m}", blocks_in.len());
    let mut w = Work::default();
    // check: both chases visit every rank once and agree on the tour; the digest is not timed
    let mut sink = 0u64;
    for b in blocks_in.iter_mut() {
        plain(b, &mut w);
        let (p, n1) = (digest(&w), w.steps);
        probe(b, &mut w, &mut sink);
        assert_eq!((p, n1), (digest(&w), w.steps));
        assert_eq!(n1, b.link.len());
    }
    let mut ratios = Vec::new();
    let (mut tp, mut tq) = (0f64, 0f64);
    for round in 0..rounds {
        let (mut a, mut c) = (0f64, 0f64);
        for (i, b) in blocks_in.iter_mut().enumerate() {
            // paired, order rotated by block and round
            if (i + round) % 2 == 0 {
                let t = std::time::Instant::now();
                plain(b, &mut w);
                a += t.elapsed().as_secs_f64();
                let t = std::time::Instant::now();
                probe(b, &mut w, &mut sink);
                c += t.elapsed().as_secs_f64();
            } else {
                let t = std::time::Instant::now();
                probe(b, &mut w, &mut sink);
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
        }
    }
    ratios.sort_by(f64::total_cmp);
    let k = ratios.len();
    let med = ratios[k / 2];
    let (lo, hi) = (ratios[k / 6], ratios[k - 1 - k / 6]);
    let r = (rounds - 1) as f64;
    let added = (med - 1.0) * 42.64 * 0.760;
    println!("plain {:.3} ms probe {:.3} ms a pass ({} ranks); probe/plain {med:.4} [{lo:.4}, {hi:.4}] over {} rounds",
             tp * 1e3 / r, tq * 1e3 / r, m, k);
    println!(
        "projected added cost {added:.2} ms x1 on 10t_direct (STOP at >= 17.59): {}",
        if added >= 17.59 {
            "STOP"
        } else {
            "CONTINUE to the full kernel"
        }
    );
    std::hint::black_box(sink);
}

struct Block {
    root: u32,
    code: Vec<u32>,
    link: Vec<u32>,
}

#[derive(Default)]
struct Work {
    tours: [Vec<u32>; 12],
    ranks: [Vec<u32>; 12],
    vis: Vec<u32>,
    twin: Vec<u64>,
    steps: usize,
}

const STOP: u32 = 1 << 31;
const EMPTY: u32 = u32::MAX;

/// Anchors m/12 apart from the root, as the shipped chase: each anchor's own entry carries the stop
/// bit, and its lane starts one step in. Returns the anchors, their saved entries and the start ranks.
fn setup(b: &mut Block, w: &mut Work) -> ([usize; 12], [u32; 12], [u32; 12]) {
    let m = b.link.len();
    let at: [usize; 12] = std::array::from_fn(|i| (b.root as usize + i * m / 12) % m);
    let saved: [u32; 12] = std::array::from_fn(|i| b.link[at[i]]);
    for t in w.tours.iter_mut().chain(w.ranks.iter_mut()) {
        t.clear();
    }
    for i in 0..12 {
        w.tours[i].push(b.code[at[i]]);
    }
    for &a in &at {
        b.link[a] |= STOP;
    }
    (at, saved, saved)
}

fn restore(b: &mut Block, at: [usize; 12], saved: [u32; 12]) {
    for i in 0..12 {
        b.link[at[i]] = saved[i];
    }
}

fn digest(w: &Work) -> u64 {
    w.tours
        .iter()
        .flatten()
        .fold(0u64, |h, &c| h.wrapping_mul(0x100000001b3) ^ u64::from(c))
}

#[inline(never)]
fn plain(b: &mut Block, w: &mut Work) {
    let (at, saved, mut cur) = setup(b, w);
    let mut live = [true; 12];
    let mut left = 12;
    w.steps = 12;
    while left > 0 {
        for i in 0..12 {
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
fn probe(b: &mut Block, w: &mut Work, sink: &mut u64) {
    let m = b.link.len();
    // wiring: twin bits, x and x + 1 with one word and consecutive links
    w.twin.clear();
    w.twin.resize(m / 64 + 1, 0);
    for x in 0..m - 1 {
        let t = b.code[x] == b.code[x + 1] && b.link[x + 1] == b.link[x].wrapping_add(1);
        w.twin[x / 64] |= u64::from(t) << (x % 64);
    }
    w.vis.clear();
    w.vis.resize(m, EMPTY);
    let (at, saved, mut cur) = setup(b, w);
    for (i, &a) in at.iter().enumerate() {
        w.ranks[i].push(a as u32);
        w.vis[a] = (i as u32) << 24;
    }
    let mut live = [true; 12];
    let mut left = 12;
    let mut acc = 0u32;
    w.steps = 12;
    while left > 0 {
        for i in 0..12 {
            if live[i] {
                let x = cur[i] as usize;
                let e = b.link[x];
                if e & STOP != 0 {
                    live[i] = false;
                    left -= 1;
                    continue;
                }
                w.tours[i].push(b.code[x]);
                // the twin chase's own per-visit work: log, scatter, and probe both neighbours
                let me = ((i as u32) << 24) | w.ranks[i].len() as u32;
                w.ranks[i].push(x as u32);
                w.vis[x] = me;
                if x > 0 && w.twin[(x - 1) / 64] >> ((x - 1) % 64) & 1 != 0 {
                    let v = w.vis[x - 1];
                    if v != EMPTY {
                        acc = acc.wrapping_add(v);
                    }
                }
                if w.twin[x / 64] >> (x % 64) & 1 != 0 && x + 1 < m {
                    let v = w.vis[x + 1];
                    if v != EMPTY {
                        acc ^= v;
                    }
                }
                w.steps += 1;
                cur[i] = e;
            }
        }
    }
    restore(b, at, saved);
    *sink = sink.wrapping_add(u64::from(acc));
}
