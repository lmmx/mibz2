#![forbid(unsafe_code)]
//! Open's retained ranks, links and word codes on the 233 Open Wikidata blocks, as in #4010's census
//! (`research/explorations/synth-operation-holes/census`): a strip is a run of more than LIMIT rows of
//! the last column, cut at the primary row; every other row is retained. Words are deduplicated into
//! codes. Plus the span fields this investigation adds in wiring.
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{mtf, Kernels};

const LIMIT: u32 = 16;
pub const LANES: usize = 12;

pub struct Block {
    /// rank of the tour's first visit
    pub root: u32,
    /// next retained rank
    pub link: Vec<u32>,
    /// word code of each rank
    pub code: Vec<u32>,
    /// byte length of each code's word
    pub wlen: Vec<u32>,
    pub n: usize,
}

struct Strip {
    from: u32,
    w: u32,
}

fn strips(l: &[u8], p: u32) -> Vec<Strip> {
    let mut v = Vec::new();
    let mut i = 0;
    while i < l.len() {
        let c = l[i];
        let mut j = i + 1;
        while j < l.len() && l[j] == c {
            j += 1;
        }
        let (from, w) = (i as u32, (j - i) as u32);
        if w > LIMIT {
            if (from..from + w).contains(&p) {
                let k = p - from;
                if k > 0 {
                    v.push(Strip { from, w: k });
                }
                if k + 1 < w {
                    v.push(Strip { from: p + 1, w: w - k - 1 });
                }
            } else {
                v.push(Strip { from, w });
            }
        }
        i = j;
    }
    v
}

/// Open blocks of the corpus at `path`, at most `limit`; `skip` blocks of them first.
pub fn load(path: &str, skip: usize, limit: usize) -> Vec<Block> {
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
    let (mut out, mut seen) = (Vec::new(), 0usize);
    while let Event::Block { symbols: b, .. } = sc.next(std::mem::take(&mut syms)).unwrap() {
        mtf::mtf(&b, &mut l, &mut counts, k).unwrap();
        if open.get(idx) == Some(&true) {
            seen += 1;
            if seen > skip && out.len() < limit {
                out.push(block(&l, b.orig_ptr));
            }
        }
        idx += 1;
        syms = b.syms;
    }
    out
}

fn block(l: &[u8], orig: u32) -> Block {
    let n = l.len();
    let p = orig as usize;
    // LF, then row of each text position: T[n-1-s] = L[LF^s(p)]
    let mut c = [0usize; 257];
    for &x in l {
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
    let mut row_at = vec![0u32; n];
    let mut i = p;
    for s in 0..n {
        row_at[n - 1 - s] = i as u32;
        i = lf[i] as usize;
    }
    assert_eq!(i, p, "one cycle");
    let mut kept = vec![true; n];
    for s in strips(l, orig) {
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
    let rv: Vec<u32> = starts.iter().map(|&t| rank[row_at[t as usize] as usize]).collect();
    let mut vis = vec![0u32; mv];
    for (j, &x) in rv.iter().enumerate() {
        vis[x as usize] = j as u32;
    }
    let mut dict = std::collections::HashMap::<Vec<u8>, u32>::new();
    let (mut code, mut link, mut wlen) = (vec![0u32; mv], vec![0u32; mv], Vec::new());
    for x in 0..mv {
        let j = vis[x] as usize;
        let (a, e) = (
            starts[j] as usize,
            if j + 1 < mv { starts[j + 1] as usize } else { n + starts[0] as usize },
        );
        let w: Vec<u8> = (a..e).map(|t| l[row_at[t % n] as usize]).collect();
        let next = dict.len() as u32;
        let len = w.len() as u32;
        let cd = *dict.entry(w).or_insert(next);
        if cd == next {
            wlen.push(len);
        }
        code[x] = cd;
        link[x] = rv[(j + 1) % mv];
    }
    Block { root: rv[0], link, code, wlen, n }
}

/// Lane anchors as the shipped chase and #4010's screen: ranks root + i m / lanes.
pub fn anchors(b: &Block, lanes: usize) -> Vec<usize> {
    let m = b.link.len();
    (0..lanes).map(|i| (b.root as usize + i * m / lanes) % m).collect()
}

/// Span fields, the wiring this investigation adds: for rank x, how many ranks directly below and
/// above it are lockstep with it (same word, consecutive links), capped at 15. `brk` ranks (lane
/// anchors) are lockstep with nothing. Packed as left | right << 4.
pub fn spans(code: &[u32], link: &[u32], brk: &[usize], out: &mut Vec<u8>) {
    let m = link.len();
    out.clear();
    out.resize(m, 0);
    // pair[x]: x and x + 1 lockstep
    let pair = |x: usize| code[x] == code[x + 1] && link[x + 1] == link[x].wrapping_add(1);
    let mut run = 0u8;
    for x in 1..m {
        run = if pair(x - 1) { (run + 1).min(15) } else { 0 };
        out[x] = run;
    }
    let mut run = 0u8;
    for x in (0..m - 1).rev() {
        run = if pair(x) { (run + 1).min(15) } else { 0 };
        out[x] |= run << 4;
    }
    // a break at anchor a: nothing crosses it, so cap the ranks on either side
    for &a in brk {
        out[a] = 0;
        for d in 1..16usize {
            if a >= d {
                let r = out[a - d] >> 4;
                if r as usize >= d {
                    out[a - d] = (out[a - d] & 15) | (((d - 1) as u8) << 4);
                }
            }
            if a + d < m {
                let lft = out[a + d] & 15;
                if lft as usize >= d {
                    out[a + d] = (out[a + d] & 0xf0) | (d - 1) as u8;
                }
            }
        }
    }
}
