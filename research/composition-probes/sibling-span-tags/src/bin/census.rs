#![forbid(unsafe_code)]
//! Coverage of sibling span tags (PLAN.md): the chase with copies taken, on twelve lanes and in text order.
//! Every lane's code sequence is checked against the plain chase. Args: corpus path. Env: SKIP, BLOCKS,
//! POLICY (death: restart a recording only when it dies; wider: also when the visited span is wider).
use sibling_span_tags::{anchors, load, spans, Block, LANES};

const NONE: u32 = u32::MAX;

#[derive(Default, Clone, Copy)]
struct Rec {
    lane: u32,
    p0: u32,
    k: u32,
    exit: u32,
}

#[derive(Default)]
struct Count {
    link_reads: u64,
    spelled: u64,
    copies: u64,
    copied_visits: u64,
    copied_bytes: u64,
    records: u64,
    useless: u64,
    shrinks: u64,
    starts: u64,
    hist_k: [u64; 8],
}

fn plain(b: &Block, at: &[usize]) -> Vec<Vec<u32>> {
    let mut stop = vec![false; b.link.len()];
    for &a in at {
        stop[a] = true;
    }
    at.iter()
        .map(|&a| {
            let mut t = vec![b.code[a]];
            let mut x = b.link[a] as usize;
            while !stop[x] {
                t.push(b.code[x]);
                x = b.link[x] as usize;
            }
            t
        })
        .collect()
}

struct Lane {
    cur: usize,
    out: Vec<u32>,
    live: bool,
    // recording: active, start rank, start index in out, interval, visits so far
    on: bool,
    x0: usize,
    p0: usize,
    lo: u32,
    hi: u32,
    j: u32,
}

#[allow(clippy::too_many_arguments)]
fn drop_sib(
    lane: usize, l: &Lane, d: i64, exit_base: usize, recs: &mut Vec<Rec>, tag: &mut [u32], visited: &[bool],
    c: &mut Count,
) {
    if l.j < 2 {
        return;
    }
    let s = (l.x0 as i64 + d) as usize;
    if visited[s] {
        c.useless += 1;
        return;
    }
    let r = Rec { lane: lane as u32, p0: l.p0 as u32, k: l.j, exit: (exit_base as i64 + d) as u32 };
    if tag[s] != NONE && recs[tag[s] as usize].k >= r.k {
        return;
    }
    tag[s] = recs.len() as u32;
    recs.push(r);
    c.records += 1;
}

fn finish(lane: usize, l: &mut Lane, at: usize, recs: &mut Vec<Rec>, tag: &mut [u32], visited: &[bool], c: &mut Count) {
    if l.on {
        for d in 1..=l.lo as i64 {
            drop_sib(lane, l, -d, at, recs, tag, visited, c);
        }
        for d in 1..=l.hi as i64 {
            drop_sib(lane, l, d, at, recs, tag, visited, c);
        }
        l.on = false;
    }
}

fn tagged(b: &Block, at: &[usize], wider: bool, c: &mut Count) -> Vec<Vec<u32>> {
    let m = b.link.len();
    let mut sp = Vec::new();
    spans(&b.code, &b.link, at, &mut sp);
    let mut stop = vec![false; m];
    for &a in at {
        stop[a] = true;
    }
    let mut visited = vec![false; m];
    let mut tag = vec![NONE; m];
    let mut recs: Vec<Rec> = Vec::new();
    let mut lanes: Vec<Lane> = at
        .iter()
        .map(|&a| Lane { cur: a, out: Vec::new(), live: true, on: false, x0: 0, p0: 0, lo: 0, hi: 0, j: 0 })
        .collect();
    let mut first = vec![true; at.len()];
    let mut left = at.len();
    while left > 0 {
        for i in 0..lanes.len() {
            if !lanes[i].live {
                continue;
            }
            let x = lanes[i].cur;
            if stop[x] && !first[i] {
                let mut l = std::mem::replace(&mut lanes[i], Lane { cur: 0, out: Vec::new(), live: false, on: false, x0: 0, p0: 0, lo: 0, hi: 0, j: 0 });
                finish(i, &mut l, x, &mut recs, &mut tag, &visited, c);
                l.live = false;
                lanes[i] = l;
                left -= 1;
                continue;
            }
            first[i] = false;
            c.link_reads += 1;
            if tag[x] != NONE {
                let r = recs[tag[x] as usize];
                let mut l = std::mem::replace(&mut lanes[i], Lane { cur: 0, out: Vec::new(), live: false, on: false, x0: 0, p0: 0, lo: 0, hi: 0, j: 0 });
                finish(i, &mut l, x, &mut recs, &mut tag, &visited, c);
                let src: Vec<u32> = if r.lane as usize == i {
                    l.out[r.p0 as usize..(r.p0 + r.k) as usize].to_vec()
                } else {
                    lanes[r.lane as usize].out[r.p0 as usize..(r.p0 + r.k) as usize].to_vec()
                };
                // the ranks the copy covers are x, ... (lockstep with the source's); mark them visited
                let mut y = x;
                for _ in 0..r.k {
                    visited[y] = true;
                    y = b.link[y] as usize;
                }
                assert_eq!(y, r.exit as usize, "copy exit is the recorder's rank plus d");
                c.copies += 1;
                c.copied_visits += u64::from(r.k);
                c.copied_bytes += src.iter().map(|&cd| u64::from(b.wlen[cd as usize])).sum::<u64>();
                c.hist_k[(r.k.ilog2() as usize).min(7)] += 1;
                l.out.extend_from_slice(&src);
                l.cur = r.exit as usize;
                lanes[i] = l;
                continue;
            }
            visited[x] = true;
            c.spelled += 1;
            let mut l = std::mem::replace(&mut lanes[i], Lane { cur: 0, out: Vec::new(), live: false, on: false, x0: 0, p0: 0, lo: 0, hi: 0, j: 0 });
            l.out.push(b.code[x]);
            let (a, bb) = (u32::from(sp[x] & 15), u32::from(sp[x] >> 4));
            if l.on {
                let (nlo, nhi) = (l.lo.min(a), l.hi.min(bb));
                if nlo < l.lo || nhi < l.hi {
                    c.shrinks += 1;
                }
                for d in nlo + 1..=l.lo {
                    drop_sib(i, &l, -(d as i64), x, &mut recs, &mut tag, &visited, c);
                }
                for d in nhi + 1..=l.hi {
                    drop_sib(i, &l, d as i64, x, &mut recs, &mut tag, &visited, c);
                }
                l.lo = nlo;
                l.hi = nhi;
                if nlo + nhi == 0 {
                    l.on = false;
                } else if wider && a + bb > nlo + nhi {
                    finish(i, &mut l, x, &mut recs, &mut tag, &visited, c);
                }
            }
            if !l.on && a + bb > 0 {
                c.starts += 1;
                l.on = true;
                l.x0 = x;
                l.p0 = l.out.len() - 1;
                l.lo = a;
                l.hi = bb;
                l.j = 0;
            }
            if l.on {
                l.j += 1;
            }
            l.cur = b.link[x] as usize;
            lanes[i] = l;
        }
    }
    assert!(visited.iter().all(|&v| v), "every rank visited once");
    lanes.into_iter().map(|l| l.out).collect()
}

fn main() {
    let path = std::env::args().nth(1).unwrap_or_else(|| "corpora/wikidata.bz2".into());
    let env = |k: &str, d: usize| std::env::var(k).ok().map_or(d, |v| v.parse().unwrap());
    let blocks = load(&path, env("SKIP", 0), env("BLOCKS", usize::MAX));
    let wider = std::env::var("POLICY").as_deref() == Ok("wider");
    let (mut m, mut n) = (0u64, 0u64);
    let mut cs = [Count::default(), Count::default()];
    for b in &blocks {
        m += b.link.len() as u64;
        n += b.n as u64;
        for (mode, c) in cs.iter_mut().enumerate() {
            let at = anchors(b, if mode == 0 { LANES } else { 1 });
            let want = plain(b, &at);
            let got = tagged(b, &at, wider, c);
            assert_eq!(want, got, "tag chase spells the plain tour");
        }
    }
    println!("blocks {} bytes {n} visits {m} policy {}", blocks.len(), if wider { "wider" } else { "death" });
    for (name, c) in ["twelve lanes", "text order"].iter().zip(&cs) {
        println!(
            "{name}: link reads {} ({:.4}) spelled {} ({:.4}) copies {} copied visits {} bytes copied {} ({:.4}) records {} useless {} starts {} shrinks {} copy k log2 {:?}",
            c.link_reads, c.link_reads as f64 / m as f64, c.spelled, c.spelled as f64 / m as f64, c.copies,
            c.copied_visits, c.copied_bytes, c.copied_bytes as f64 / n as f64, c.records, c.useless, c.starts,
            c.shrinks, c.hist_k
        );
    }
}
