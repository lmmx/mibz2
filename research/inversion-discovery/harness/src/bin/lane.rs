#![forbid(unsafe_code)]
//! Narrow native lane: a survivor's constructor/replay beside Open, on the same blocks.
//! `check CORPUS [CAND]`: candidate output == Open's invert_runs, byte for byte, then RLE1 + CRC.
//! `time CORPUS [CAND] [ROUNDS]`: paired, alternating order, first round discarded, median ratio.
//! Candidates implement `Cand`; they see only the maximal runs, n and the primary row.
use mibz2::{
    bits::Bits,
    block::{read_item, Item, BLOCK_MAGIC},
    bwt::{InverseBwt, OpenCells},
    crc, rle,
    runs::{self, Runs},
    Kernels,
};
use std::{env, fs, hint::black_box, time::Instant};

pub trait Cand {
    fn name(&self) -> &'static str;
    /// runs: maximal L runs (byte, width) in L order; must write the n pre-RLE1 bytes to out
    fn invert(&mut self, runs: &[(u8, u32)], n: usize, p: usize, out: &mut Vec<u8>);
}

/// Reference: the plain forward walk (psi), for scaffolding checks
#[derive(Default)]
struct Plain {
    psi: Vec<u32>,
}
impl Cand for Plain {
    fn name(&self) -> &'static str {
        "plain"
    }
    fn invert(&mut self, runs: &[(u8, u32)], n: usize, p: usize, out: &mut Vec<u8>) {
        let mut cnt = [0usize; 257];
        for &(c, w) in runs {
            cnt[c as usize + 1] += w as usize;
        }
        for c in 0..256 {
            cnt[c + 1] += cnt[c];
        }
        self.psi.resize(n, 0);
        let mut next = cnt;
        let mut i = 0u32;
        for &(c, w) in runs {
            for _ in 0..w {
                self.psi[next[c as usize]] = i;
                next[c as usize] += 1;
                i += 1;
            }
        }
        // F[x] by bucket: byte of row x
        out.clear();
        out.reserve(n);
        let mut x = p;
        for _ in 0..n {
            // first byte of row x: bucket search (scaffolding only)
            let c = cnt.partition_point(|&s| s <= x) - 1;
            out.push(c as u8);
            x = self.psi[x] as usize;
        }
    }
}


const LFR: u32 = u32::MAX;
const SH: u32 = 6;

#[derive(Default, Clone, Copy, Debug)]
struct FsimStats {
    a_ns: u64,
    b_ns: u64,
    c_ns: u64,
    d_ns: u64,
    steps: u64,
    bands: u64,
    long_bands: u64,
    scans: u64,
    m: u64,
    blocks: u64,
    sub: [u64; 6],
    recs: u64,
}

fn recs_len(r: &[u16]) -> u64 {
    r.len() as u64
}

/// P8 (principal/notes.md): bands by forward simulation of band-start paths over a small F-piece
/// table (fragment images + maximal LF(R) blocks, F order); no arena, no elimination, no seal.
/// Then Open-style wiring (links = band | Q[I + i]), a plain single-lane chase and spelling.
/// Piece: rows [.., end) of F; `add` maps a row y of the piece to psi(y) (fragment) or to its
/// I-rank (LF(R) block), both as y + add (wrapping).
#[derive(Clone, Copy, Default)]
struct Piece {
    end: u32,
    add: u32,
    target: u32,
    byte: u8,
    lfr: bool,
}

#[derive(Default)]
struct Fsim {
    recs: Vec<u16>,
    fr: Vec<(u32, u32, u32, u8)>, // fragments in L order: (pos, d, w, byte)
    fo: Vec<u32>,                 // fragment ids in F order
    pieces: Vec<Piece>,
    idx: Vec<u32>,
    comps: Vec<(u32, u32, u32)>,
    q: Vec<u32>,
    bdst: Vec<u32>,
    bh: Vec<u32>,
    bisucc: Vec<u32>,
    btape: Vec<u32>,
    blen: Vec<u32>,
    tape: Vec<u8>,
    next: Vec<u32>,
    code: Vec<u32>,
    lanes: usize,
    mv: bool,
    starts: Vec<(u32, u32)>,
    ftgt: Vec<u32>,
    ms: bool,
    lw: Vec<Vec<u8>>,
    floor_ns: u64,
    floor_steps: u64,
    floor_k: usize,
    frecs: Vec<Frec>,
    pfrag: Vec<u32>,
    stats: FsimStats,
}

/// maximal runs from 127-cut records (adjacent records share a byte only as a continuation)
fn for_runs(recs: &[u16], mut f: impl FnMut(u8, u32)) {
    let mut it = recs.iter();
    let Some(&r0) = it.next() else { return };
    let (mut c, mut w) = ((r0 >> 8) as u8, (r0 & 0xff) as u32);
    for &rec in it {
        let (c2, w2) = ((rec >> 8) as u8, (rec & 0xff) as u32);
        if c2 == c {
            w += w2;
        } else {
            f(c, w);
            c = c2;
            w = w2;
        }
    }
    f(c, w);
}

impl Fsim {
    /// Two passes over the records: counts; then D-ranks, thin queues Q, R components and
    /// fragments. Fragments only are sorted to F order; LF(R) blocks are the gaps. Returns (m, D(p)).
    fn build(&mut self, n: usize, p: usize) -> (u32, u32) {
        let pp = p as u32;
        let tb0 = Instant::now();
        let recs = std::mem::take(&mut self.recs);
        let mut cnt = [0u32; 256];
        let mut thin = [0u32; 256];
        let mut s = 0u32;
        for_runs(&recs, |c, w| {
            cnt[c as usize] += w;
            if w <= 16 {
                thin[c as usize] += w;
            } else if s <= pp && pp < s + w {
                thin[c as usize] += 1;
            }
            s += w;
        });
        debug_assert_eq!(s as usize, n);
        let tb1 = Instant::now();
        let (mut cbase, mut qpos) = ([0u32; 257], [0u32; 256]);
        let mut m = 0u32;
        for c in 0..256 {
            cbase[c + 1] = cbase[c] + cnt[c];
            qpos[c] = m;
            m += thin[c];
        }
        self.comps.clear();
        self.fr.clear();
        self.q.clear();
        self.q.resize(m as usize, 0);
        let mut occ = [0u32; 256];
        let mut fcnt = [0u32; 257];
        let (mut d, mut dp, mut s) = (0u32, 0u32, 0u32);
        let (mut cs, mut ce, mut cd) = (u32::MAX, u32::MAX, 0u32);
        let q = &mut self.q;
        let comps = &mut self.comps;
        let fr = &mut self.fr;
        for_runs(&recs, |c, w| {
            let ci = c as usize;
            let d0 = cbase[ci] + occ[ci];
            occ[ci] += w;
            if w <= 16 {
                if ce != s {
                    if cs != u32::MAX {
                        comps.push((cs, ce, cd));
                    }
                    cs = s;
                    cd = d;
                }
                ce = s + w;
                let qp = qpos[ci] as usize;
                for (k, e) in q[qp..qp + w as usize].iter_mut().enumerate() {
                    *e = d + k as u32;
                }
                qpos[ci] += w;
                if s <= pp && pp < s + w {
                    dp = d + (pp - s);
                }
                d += w;
            } else if s <= pp && pp < s + w {
                let a = pp - s;
                if a > 0 {
                    fr.push((s, d0, a, c));
                    fcnt[ci + 1] += 1;
                }
                if cs != u32::MAX {
                    comps.push((cs, ce, cd));
                }
                comps.push((pp, pp + 1, d));
                cs = u32::MAX;
                ce = u32::MAX;
                q[qpos[ci] as usize] = d;
                qpos[ci] += 1;
                dp = d;
                d += 1;
                if a + 1 < w {
                    fr.push((pp + 1, d0 + a + 1, w - a - 1, c));
                    fcnt[ci + 1] += 1;
                }
            } else {
                fr.push((s, d0, w, c));
                fcnt[ci + 1] += 1;
                if cs != u32::MAX {
                    comps.push((cs, ce, cd));
                }
                cs = u32::MAX;
                ce = u32::MAX;
            }
            s += w;
        });
        if cs != u32::MAX {
            self.comps.push((cs, ce, cd));
        }
        self.recs = recs;
        let tb2 = Instant::now();
        for c in 0..256 {
            fcnt[c + 1] += fcnt[c];
        }
        let nf = self.fr.len();
        self.fo.clear();
        self.fo.resize(nf, 0);
        let mut fp = fcnt;
        for (i, f) in self.fr.iter().enumerate() {
            let ci = f.3 as usize;
            self.fo[fp[ci] as usize] = i as u32;
            fp[ci] += 1;
        }
        // pieces: per bucket, gaps (LF(R) rows) between fragment images
        self.pieces.clear();
        self.pfrag.clear();
        let mut thick_before = 0u32;
        for c in 0..256usize {
            let (lo, hi) = (cbase[c], cbase[c + 1]);
            if lo == hi {
                continue;
            }
            let mut at = lo;
            for k in fcnt[c] as usize..fcnt[c + 1] as usize {
                let (pos, d0, w, byte) = self.fr[self.fo[k] as usize];
                if d0 > at {
                    self.pieces.push(Piece { end: d0, add: 0u32.wrapping_sub(thick_before), target: TERM, byte, lfr: true });
                    self.pfrag.push(TERM);
                }
                self.pieces.push(Piece { end: d0 + w, add: pos.wrapping_sub(d0), target: 0, byte, lfr: false });
                self.pfrag.push(self.fo[k]);
                thick_before += w;
                at = d0 + w;
            }
            if hi > at {
                self.pieces.push(Piece { end: hi, add: 0u32.wrapping_sub(thick_before), target: TERM, byte: c as u8, lfr: true });
                self.pfrag.push(TERM);
            }
        }
        // move-structure targets: piece containing each fragment's L start (fragments are in L order)
        self.ftgt.clear();
        let mut pi = 0usize;
        for f in &self.fr {
            while self.pieces[pi].end <= f.0 {
                pi += 1;
            }
            self.ftgt.push(pi as u32);
        }
        for k in 0..self.pieces.len() {
            let f = self.pfrag[k];
            if f != TERM {
                self.pieces[k].target = self.ftgt[f as usize];
            }
        }
        let tb3 = Instant::now();
        let nk = (n >> SH) + 1;
        self.idx.clear();
        self.idx.resize(nk, 0);
        let mut pi = 0usize;
        for k in 0..nk {
            let y = (k << SH) as u32;
            while pi + 1 < self.pieces.len() && self.pieces[pi].end <= y {
                pi += 1;
            }
            self.idx[k] = pi as u32;
        }
        let tb4 = Instant::now();
        self.stats.sub[0] += (tb1 - tb0).as_nanos() as u64;
        self.stats.sub[1] += (tb2 - tb1).as_nanos() as u64;
        self.stats.sub[2] += (tb3 - tb2).as_nanos() as u64;
        self.stats.sub[3] += (tb4 - tb3).as_nanos() as u64;
        self.stats.recs += recs_len(&self.recs);
        (m, dp)
    }

    /// Band discovery, `lanes` components interleaved; per step one index load and one piece load.
    fn simulate(&mut self) {
        self.bdst.clear();
        self.bh.clear();
        self.bisucc.clear();
        self.btape.clear();
        self.blen.clear();
        self.tape.clear();
        let lanes = self.lanes.max(1);
        let (pieces, idx) = (&self.pieces, &self.idx);
        let (mut steps, mut scans, mut longb) = (0u64, 0u64, 0u64);
        // lane state: (x, ce, cs, cd, y, dr, buf)
        struct Lane {
            x: u32,
            ce: u32,
            cs: u32,
            cd: u32,
            y: u32,
            dr: u32,
            buf: Vec<u8>,
            live: bool,
        }
        let mut next_comp = 0usize;
        let ncomp = self.comps.len();
        let mut ls: Vec<Lane> = (0..lanes).map(|_| Lane { x: 0, ce: 0, cs: 0, cd: 0, y: 0, dr: 0, buf: Vec::with_capacity(4096), live: false }).collect();
        let start = |l: &mut Lane, comps: &[(u32, u32, u32)], next_comp: &mut usize| -> bool {
            while *next_comp < comps.len() {
                let (cs, ce, cd) = comps[*next_comp];
                *next_comp += 1;
                if cs < ce {
                    *l = Lane { x: cs, ce, cs, cd, y: cs, dr: ce - cs - 1, buf: std::mem::take(&mut l.buf), live: true };
                    l.buf.clear();
                    return true;
                }
            }
            l.live = false;
            false
        };
        for l in ls.iter_mut() {
            start(l, &self.comps, &mut next_comp);
        }
        let mut live = ls.iter().filter(|l| l.live).count();
        while live > 0 {
            for l in ls.iter_mut() {
                if !l.live {
                    continue;
                }
                let y = l.y;
                let mut pi = idx[(y >> SH) as usize] as usize;
                pi += usize::from(pieces[pi].end <= y);
                pi += usize::from(pieces[pi].end <= y);
                while pieces[pi].end <= y {
                    pi += 1;
                    scans += 1;
                }
                let pc = pieces[pi];
                l.buf.push(pc.byte);
                l.dr = l.dr.min(pc.end - y - 1);
                l.y = y.wrapping_add(pc.add);
                if !pc.lfr {
                    steps += 1;
                    continue;
                }
                // band done: rows x..=x+dr, successor I-start l.y
                let h = l.dr + 1;
                let ts = self.tape.len() as u32;
                self.tape.extend_from_slice(&l.buf);
                longb += u64::from(l.buf.len() > 16);
                self.bdst.push(l.cd + (l.x - l.cs));
                self.bh.push(h);
                self.bisucc.push(l.y);
                self.btape.push(ts);
                self.blen.push(l.buf.len() as u32);
                l.buf.clear();
                l.x += h;
                if l.x < l.ce {
                    l.y = l.x;
                    l.dr = l.ce - l.x - 1;
                } else if !start(l, &self.comps, &mut next_comp) {
                    live -= 1;
                }
            }
        }
        let _ = ncomp;
        self.stats.steps += steps;
        self.stats.scans += scans;
        self.stats.long_bands += longb;
        self.stats.bands += self.bdst.len() as u64;
    }

    fn wire(&mut self, m: u32) {
        self.next.clear();
        self.next.resize(m as usize, 0);
        self.code.clear();
        self.code.resize(m as usize, 0);
        for b in 0..self.bdst.len() {
            let (dst, h, is) = (self.bdst[b] as usize, self.bh[b] as usize, self.bisucc[b] as usize);
            self.next[dst..dst + h].copy_from_slice(&self.q[is..is + h]);
            self.code[dst..dst + h].fill(b as u32);
        }
    }

    fn chase(&self, m: u32, dp: u32, n: usize, out: &mut Vec<u8>) {
        out.clear();
        out.reserve(n);
        let mut d = dp as usize;
        for _ in 0..m {
            let b = self.code[d] as usize;
            let ts = self.btape[b] as usize;
            out.extend_from_slice(&self.tape[ts..ts + self.blen[b] as usize]);
            d = self.next[d] as usize;
        }
        assert_eq!(out.len(), n, "tour did not close as one cycle");
    }

    fn run(&mut self, n: usize, p: usize, out: &mut Vec<u8>) {
        let (m, dp) = self.build(n, p);
        if self.ms {
            self.simulate_ms();
        } else if self.mv {
            self.simulate_mv();
        } else {
            self.simulate();
        }
        self.wire(m);
        self.chase(m, dp, n, out);
        self.stats.m += u64::from(m);
        self.stats.blocks += 1;
    }

    /// Timed from Open's own records, stage by stage.
    fn stage(&mut self, recs: &[u16], n: usize, p: usize, out: &mut Vec<u8>) {
        let t0 = Instant::now();
        self.recs.clear();
        self.recs.extend_from_slice(recs);
        let (m, dp) = self.build(n, p);
        let t1 = Instant::now();
        if self.ms {
            self.simulate_ms();
        } else if self.mv {
            self.simulate_mv();
        } else {
            self.simulate();
        }
        let t2 = Instant::now();
        self.wire(m);
        let t3 = Instant::now();
        self.chase(m, dp, n, out);
        let t4 = Instant::now();
        self.stats.a_ns += (t1 - t0).as_nanos() as u64;
        self.stats.b_ns += (t2 - t1).as_nanos() as u64;
        self.stats.c_ns += (t3 - t2).as_nanos() as u64;
        self.stats.d_ns += (t4 - t3).as_nanos() as u64;
        self.stats.m += u64::from(m);
        self.stats.blocks += 1;
    }
}


const TERM: u32 = u32::MAX;
const OVF: u32 = u32::MAX - 1;

/// Move-structure record of one fragment (thick L rows [pos, pos+w)): the F-pieces its rows fall
/// in, as up to 4 sub-intervals by offset o = y - pos. Sub j: next fragment (or TERM / OVF), o' =
/// o + delta (or the successor I-rank), margin = mend - o - 1, emitted byte.
#[derive(Clone, Copy, Default)]
struct Frec {
    cut: [u32; 3],
    next: [u32; 4],
    delta: [u32; 4],
    mend: [u32; 4],
    byte: [u8; 4],
}

impl Fsim {
    /// F-piece -> (byte, mend relative to `base`, next, delta relative to `base`)
    fn piece_rel(&self, pi: usize, base: u32) -> (u8, u32, u32, u32) {
        let pc = self.pieces[pi];
        let pstart = if pi == 0 { 0 } else { self.pieces[pi - 1].end };
        if pc.lfr {
            // isucc = y + add = (base + o) + add
            (pc.byte, pc.end.wrapping_sub(base), TERM, base.wrapping_add(pc.add))
        } else {
            // psi(y) = y + add, in fragment f with pos = pstart + add: o' = y - pstart... as o' = o + (base - pstart)
            let f = self.pfrag[pi];
            (pc.byte, pc.end.wrapping_sub(base), f, base.wrapping_sub(pstart))
        }
    }

    fn find_piece(&self, y: u32) -> usize {
        let mut pi = self.idx[(y >> SH) as usize] as usize;
        while self.pieces[pi].end <= y {
            pi += 1;
        }
        pi
    }

    /// Fragment records from the F-piece table (pfrag: fragment id of each fragment piece).
    fn build_frecs(&mut self) {
        let nf = self.fr.len();
        self.frecs.clear();
        self.frecs.resize(nf, Frec::default());
        for f in 0..nf {
            let (pos, _d, w, _c) = self.fr[f];
            let mut r = Frec { cut: [u32::MAX; 3], next: [OVF; 4], ..Frec::default() };
            let mut pi = self.find_piece(pos);
            let mut j = 0usize;
            loop {
                let lo = if pi == 0 { 0 } else { self.pieces[pi - 1].end };
                let lo_rel = lo.max(pos) - pos;
                if j == 4 {
                    // more than 4 sub-intervals: sub 3 becomes the overflow from cut[2]
                    r.next[3] = OVF;
                    break;
                }
                if j > 0 {
                    r.cut[j - 1] = lo_rel;
                }
                let (by, me, nx, dl) = self.piece_rel(pi, pos);
                r.byte[j] = by;
                r.mend[j] = me;
                r.next[j] = nx;
                r.delta[j] = dl;
                j += 1;
                if self.pieces[pi].end >= pos + w {
                    break;
                }
                pi += 1;
            }
            self.frecs[f] = r;
        }
    }

    fn simulate_mv(&mut self) {
        self.build_frecs();
        self.bdst.clear();
        self.bh.clear();
        self.bisucc.clear();
        self.btape.clear();
        self.blen.clear();
        self.tape.clear();
        let lanes = self.lanes.max(1);
        let (mut steps, mut longb, mut ovf) = (0u64, 0u64, 0u64);
        let (mut single, mut csteps) = (0u64, 0u64);
        let mut prev_single = vec![false; lanes];
        #[derive(Default)]
        struct Lane {
            x: u32,
            ce: u32,
            cs: u32,
            cd: u32,
            f: u32,
            o: u32,
            dr: u32,
            buf: Vec<u8>,
            live: bool,
        }
        let mut ls: Vec<Lane> = (0..lanes).map(|_| Lane { buf: Vec::with_capacity(4096), ..Lane::default() }).collect();
        let mut next_comp = 0usize;
        self.starts.clear();
        let mut rec_starts = std::mem::take(&mut self.starts);
        // begin a band at row x: one F-piece lookup; returns true if the band is literal (finished)
        macro_rules! begin {
            ($l:expr) => {{
                let l: &mut Lane = $l;
                let x = l.x;
                let pi = self.find_piece(x);
                let (by, me, nx, dl) = self.piece_rel(pi, x);
                l.buf.clear();
                l.buf.push(by);
                l.dr = (l.ce - x - 1).min(me - 1);
                l.o = dl;
                l.f = nx;
                if nx != TERM {
                    rec_starts.push((nx, dl));
                }
                nx == TERM
            }};
        }
        let mut live = 0usize;
        for li in 0..lanes {
            while next_comp < self.comps.len() {
                let (cs, ce, cd) = self.comps[next_comp];
                next_comp += 1;
                if cs < ce {
                    let l = &mut ls[li];
                    l.x = cs;
                    l.ce = ce;
                    l.cs = cs;
                    l.cd = cd;
                    l.live = true;
                    live += 1;
                    break;
                }
            }
        }
        for l in ls.iter_mut().filter(|l| l.live) {
            let _ = begin!(l);
        }
        // literal-at-begin handling: a lane whose state is TERM finishes its band on its next turn
        while live > 0 {
            for li in 0..lanes {
                let l = &mut ls[li];
                if !l.live {
                    continue;
                }
                if l.f != TERM {
                    let r = &self.frecs[l.f as usize];
                    let o = l.o;
                    let sg = r.cut[0] == u32::MAX && r.next[0] != OVF;
                    single += u64::from(sg);
                    csteps += u64::from(!(sg && prev_single[li]));
                    prev_single[li] = sg;
                    let j = usize::from(o >= r.cut[0]) + usize::from(o >= r.cut[1]) + usize::from(o >= r.cut[2]);
                    let (by, me, nx, dl) = if r.next[j] != OVF {
                        (r.byte[j], r.mend[j], r.next[j], r.delta[j])
                    } else {
                        ovf += 1;
                        let pos = self.fr[l.f as usize].0;
                        let pi = self.find_piece(pos + o);
                        self.piece_rel(pi, pos)
                    };
                    l.buf.push(by);
                    l.dr = l.dr.min(me.wrapping_sub(o).wrapping_sub(1));
                    l.o = o.wrapping_add(dl);
                    l.f = nx;
                    steps += 1;
                    continue;
                }
                // band done: rows x..=x+dr, successor I-start o
                prev_single[li] = false;
                let h = l.dr + 1;
                let ts = self.tape.len() as u32;
                self.tape.extend_from_slice(&l.buf);
                longb += u64::from(l.buf.len() > 16);
                self.bdst.push(l.cd + (l.x - l.cs));
                self.bh.push(h);
                self.bisucc.push(l.o);
                self.btape.push(ts);
                self.blen.push(l.buf.len() as u32);
                l.x += h;
                if l.x >= l.ce {
                    l.live = false;
                    while next_comp < self.comps.len() {
                        let (cs, ce, cd) = self.comps[next_comp];
                        next_comp += 1;
                        if cs < ce {
                            l.x = cs;
                            l.ce = ce;
                            l.cs = cs;
                            l.cd = cd;
                            l.live = true;
                            break;
                        }
                    }
                    if !l.live {
                        live -= 1;
                        continue;
                    }
                }
                let _ = begin!(l);
            }
        }
        self.starts = rec_starts;
        if self.floor_k > 0 {
            let t = Instant::now();
            let st = floor_walk(&self.frecs, &self.starts, self.floor_k);
            self.floor_ns += t.elapsed().as_nanos() as u64;
            self.floor_steps += st;
        }
        self.stats.steps += steps;
        self.stats.sub[4] += single;
        self.stats.sub[5] += csteps;
        self.stats.scans += ovf;
        self.stats.long_bands += longb;
        self.stats.bands += self.bdst.len() as u64;
    }
}

/// The dependent-step floor: K refilled lanes over the recorded non-literal band starts, each step
/// one Frec load + cut select + margin min + offset/fragment update; no tape, no band records.
/// Overflow sub-intervals (rare) are treated as terminal here, so this slightly undercounts work.
fn floor_walk(fr: &[Frec], starts: &[(u32, u32)], k: usize) -> u64 {
    const K: usize = 32;
    let k = k.min(K);
    let mut f = [TERM; K];
    let mut o = [0u32; K];
    let mut dr = [u32::MAX; K];
    let mut next = 0usize;
    let mut steps = 0u64;
    let mut acc = 0u32;
    let mut live = 0usize;
    for i in 0..k {
        if next < starts.len() {
            (f[i], o[i]) = starts[next];
            next += 1;
            live += 1;
        }
    }
    while live > 0 {
        for i in 0..k {
            let fi = f[i];
            if fi >= OVF {
                continue;
            }
            let r = &fr[fi as usize];
            let oi = o[i];
            let j = (usize::from(oi >= r.cut[0]) + usize::from(oi >= r.cut[1]) + usize::from(oi >= r.cut[2])) & 3;
            dr[i] = dr[i].min(r.mend[j].wrapping_sub(oi).wrapping_sub(1));
            acc = acc.wrapping_add(u32::from(r.byte[j]));
            o[i] = oi.wrapping_add(r.delta[j]);
            f[i] = r.next[j];
            steps += 1;
            if f[i] >= OVF {
                acc = acc.wrapping_add(dr[i]);
                dr[i] = u32::MAX;
                if next < starts.len() {
                    (f[i], o[i]) = starts[next];
                    next += 1;
                } else {
                    live -= 1;
                }
            }
        }
    }
    black_box(acc);
    steps
}


impl Fsim {
    /// Move-structure band simulation, K SoA lanes over R components; per step one piece load and a
    /// short forward scan from the target piece. Band starts and component starts by monotone scans.
    fn simulate_ms(&mut self) {
        self.bdst.clear();
        self.bh.clear();
        self.bisucc.clear();
        self.btape.clear();
        self.blen.clear();
        self.tape.clear();
        let k = self.lanes.max(1);
        if self.lw.len() < k {
            self.lw.resize_with(k, || Vec::with_capacity(4096));
        }
        let pieces = &self.pieces;
        let comps = &self.comps;
        let (mut steps, mut scans, mut longb) = (0u64, 0u64, 0u64);
        let mut x = vec![0u32; k];
        let mut ce = vec![0u32; k];
        let mut xd = vec![0u32; k]; // D-rank of x
        let mut i0 = vec![0u32; k]; // piece containing x
        let mut pi = vec![0u32; k]; // current piece
        let mut y = vec![0u32; k];
        let mut dr = vec![0u32; k];
        let mut live = vec![false; k];
        let mut next_comp = 0usize;
        let mut gi = 0usize;
        let mut nlive = 0usize;
        macro_rules! take_comp {
            ($l:expr) => {{
                let l = $l;
                live[l] = false;
                while next_comp < comps.len() {
                    let (cs, cend, cd) = comps[next_comp];
                    next_comp += 1;
                    if cs < cend {
                        while pieces[gi].end <= cs {
                            gi += 1;
                        }
                        x[l] = cs;
                        ce[l] = cend;
                        xd[l] = cd;
                        i0[l] = gi as u32;
                        pi[l] = gi as u32;
                        y[l] = cs;
                        dr[l] = cend - cs - 1;
                        live[l] = true;
                        break;
                    }
                }
                live[l]
            }};
        }
        for l in 0..k {
            if take_comp!(l) {
                nlive += 1;
            }
        }
        let lw = &mut self.lw;
        self.starts.clear();
        while nlive > 0 {
            for l in 0..k {
                if !live[l] {
                    continue;
                }
                let yl = y[l];
                let pc = pieces[pi[l] as usize];
                lw[l].push(pc.byte);
                dr[l] = dr[l].min(pc.end - yl - 1);
                if !pc.lfr {
                    let y2 = yl.wrapping_add(pc.add);
                    let mut t = pc.target as usize;
                    while pieces[t].end <= y2 {
                        t += 1;
                        scans += 1;
                    }
                    y[l] = y2;
                    pi[l] = t as u32;
                    steps += 1;
                    continue;
                }
                // band done: rows x..=x+dr, successor I-start y + add
                let h = dr[l] + 1;
                self.starts.push((x[l], i0[l]));
                let w = &mut lw[l];
                let ts = self.tape.len() as u32;
                self.tape.extend_from_slice(w);
                longb += u64::from(w.len() > 16);
                self.bdst.push(xd[l]);
                self.bh.push(h);
                self.bisucc.push(yl.wrapping_add(pc.add));
                self.btape.push(ts);
                self.blen.push(w.len() as u32);
                w.clear();
                let x2 = x[l] + h;
                if x2 < ce[l] {
                    let mut t = i0[l] as usize;
                    while pieces[t].end <= x2 {
                        t += 1;
                    }
                    x[l] = x2;
                    xd[l] += h;
                    i0[l] = t as u32;
                    pi[l] = t as u32;
                    y[l] = x2;
                    dr[l] = ce[l] - x2 - 1;
                } else if !take_comp!(l) {
                    nlive -= 1;
                }
            }
        }
        if self.floor_k > 0 {
            let ends: Vec<u32> = self.pieces.iter().map(|p| p.end).collect();
            let info: Vec<(u32, u32, u32)> = self.pieces.iter().map(|p| (p.add, if p.lfr { TERM } else { p.target }, u32::from(p.byte))).collect();
            let t = Instant::now();
            let st = floor2(&ends, &info, &self.starts, self.floor_k);
            self.floor_ns += t.elapsed().as_nanos() as u64;
            self.floor_steps += st;
        }
        self.stats.steps += steps;
        self.stats.scans += scans;
        self.stats.long_bands += longb;
        self.stats.bands += self.bdst.len() as u64;
    }
}

/// Floor for the move-structure step: K refilled SoA lanes over the recorded band starts (x, piece),
/// full paths to the terminal LF(R) piece; branchless 4-wide window scan, loop only beyond it.
fn floor2(ends: &[u32], info: &[(u32, u32, u32)], starts: &[(u32, u32)], k: usize) -> u64 {
    const K: usize = 32;
    let k = k.min(K);
    let mut y = [0u32; K];
    let mut pi = [0u32; K];
    let mut dr = [0u32; K];
    let mut live = [false; K];
    let (mut next, mut nlive, mut steps, mut acc) = (0usize, 0usize, 0u64, 0u32);
    let np = ends.len();
    for l in 0..k {
        if next < starts.len() {
            (y[l], pi[l]) = starts[next];
            dr[l] = u32::MAX;
            next += 1;
            live[l] = true;
            nlive += 1;
        }
    }
    while nlive > 0 {
        for l in 0..k {
            if !live[l] {
                continue;
            }
            let i = pi[l] as usize;
            let (add, tgt, byte) = info[i];
            let yl = y[l];
            dr[l] = dr[l].min(ends[i] - yl - 1);
            acc = acc.wrapping_add(byte);
            steps += 1;
            if tgt != TERM {
                let y2 = yl.wrapping_add(add);
                let t = tgt as usize;
                let mut t2 = t + usize::from(ends[t] <= y2);
                t2 += usize::from(ends[(t + 1).min(np - 1)] <= y2) & usize::from(t2 > t);
                t2 += usize::from(ends[(t + 2).min(np - 1)] <= y2) & usize::from(t2 > t + 1);
                t2 += usize::from(ends[(t + 3).min(np - 1)] <= y2) & usize::from(t2 > t + 2);
                while ends[t2] <= y2 {
                    t2 += 1;
                }
                y[l] = y2;
                pi[l] = t2 as u32;
            } else {
                acc = acc.wrapping_add(dr[l]);
                if next < starts.len() {
                    (y[l], pi[l]) = starts[next];
                    dr[l] = u32::MAX;
                    next += 1;
                } else {
                    live[l] = false;
                    nlive -= 1;
                }
            }
        }
    }
    black_box(acc);
    steps
}

impl Cand for Fsim {
    fn name(&self) -> &'static str {
        "fsim"
    }
    fn invert(&mut self, runs: &[(u8, u32)], n: usize, p: usize, out: &mut Vec<u8>) {
        self.recs.clear();
        for &(c, mut w) in runs {
            while w > 0 {
                let k = w.min(127);
                self.recs.push(u16::from(c) << 8 | k as u16);
                w -= k;
            }
        }
        self.run(n, p, out);
    }
}

struct Block {
    id: usize,
    n: usize,
    p: u32,
    crc: u32,
    r: Runs,
    maximal: Vec<(u8, u32)>,
}

fn load(path: &str, costs: &str, k: Kernels) -> Vec<Block> {
    let tsv = fs::read_to_string(costs).unwrap();
    let open: Vec<bool> = tsv.lines().skip(1).map(|r| r.split('\t').nth(1) == Some("1")).collect();
    let data = fs::read(path).unwrap();
    let mut bit = (0..data.len() as u64 * 8 - 48)
        .find(|&i| {
            let mut br = Bits::at(&data, i);
            (br.bits(24) as u64) << 24 | br.bits(24) as u64 == BLOCK_MAGIC
        })
        .unwrap();
    let mut blocks = Vec::new();
    let mut id = 0;
    while bit + 48 < data.len() as u64 * 8 {
        let mut br = Bits::at(&data, bit);
        let Ok(item) = read_item(&mut br, 9, Vec::new()) else { break };
        bit = br.bit_pos();
        let b = match item {
            Item::End(_) => {
                bit = bit.div_ceil(8) * 8 + 32;
                if bit + 48 >= data.len() as u64 * 8 {
                    break;
                }
                continue;
            }
            Item::Block(b) => b,
        };
        if open.get(id) == Some(&true) {
            let mut r = Runs::default();
            let n = runs::front(&b, &mut r, k).unwrap();
            let mut maximal: Vec<(u8, u32)> = Vec::new();
            for &rec in r.records() {
                let (c, w) = ((rec >> 8) as u8, (rec & 0xff) as u32);
                match maximal.last_mut() {
                    Some(last) if last.0 == c => last.1 += w,
                    _ => maximal.push((c, w)),
                }
            }
            blocks.push(Block { id, n, p: b.orig_ptr, crc: b.crc, r, maximal });
        }
        id += 1;
    }
    blocks
}

fn cand(name: &str) -> Box<dyn Cand> {
    match name {
        "plain" => Box::new(Plain::default()),
        "fsim" => Box::new(Fsim { lanes: 1, ..Fsim::default() }),
        "fsim8" => Box::new(Fsim { lanes: 8, ..Fsim::default() }),
        "mv1" => Box::new(Fsim { lanes: 1, mv: true, ..Fsim::default() }),
        "mv8" => Box::new(Fsim { lanes: 8, mv: true, ..Fsim::default() }),
        "mv16" => Box::new(Fsim { lanes: 16, mv: true, ..Fsim::default() }),
        "ms1" => Box::new(Fsim { lanes: 1, ms: true, ..Fsim::default() }),
        "ms8" => Box::new(Fsim { lanes: 8, ms: true, ..Fsim::default() }),
        "ms32" => Box::new(Fsim { lanes: 32, ms: true, ..Fsim::default() }),
        other => panic!("unknown candidate {other}"),
    }
}

fn check(path: &str, costs: &str, name: &str, limit: usize) {
    let k = Kernels::detect();
    let blocks = load(path, costs, k);
    let mut open = OpenCells::default();
    let mut c = cand(name);
    let (mut a, mut b, mut post) = (Vec::new(), Vec::new(), Vec::new());
    for blk in blocks.iter().take(limit) {
        assert!(open.invert_runs(&blk.r, blk.n, blk.p, &mut a, k));
        c.invert(&blk.maximal, blk.n, blk.p as usize, &mut b);
        assert!(a == b, "block {} differs from Open", blk.id);
        post.clear();
        rle::unrle(&b, &mut post, k).unwrap();
        assert_eq!(crc::crc32(&post, k), blk.crc, "block {} CRC", blk.id);
    }
    eprintln!("{}: {} blocks equal to Open and CRC-checked", c.name(), blocks.len().min(limit));
}

fn time(path: &str, costs: &str, name: &str, rounds: usize) {
    let k = Kernels::detect();
    let blocks = load(path, costs, k);
    let mut open = OpenCells::default();
    let mut c = cand(name);
    let (mut a, mut b) = (Vec::new(), Vec::new());
    println!("round,open_ns,cand_ns,ratio");
    let mut ratios = Vec::new();
    for round in 0..rounds {
        let (mut to, mut tc) = (0u64, 0u64);
        for (i, blk) in blocks.iter().enumerate() {
            let flip = (i + round) % 2 == 1;
            for arm in 0..2 {
                let use_c = (arm == 0) == flip;
                let t0 = Instant::now();
                if use_c {
                    c.invert(&blk.maximal, blk.n, blk.p as usize, &mut b);
                    black_box(&b);
                    tc += t0.elapsed().as_nanos() as u64;
                } else {
                    assert!(open.invert_runs(&blk.r, blk.n, blk.p, &mut a, k));
                    black_box(&a);
                    to += t0.elapsed().as_nanos() as u64;
                }
            }
        }
        let ratio = tc as f64 / to as f64;
        println!("{round},{to},{tc},{ratio:.4}");
        if round > 0 {
            ratios.push(ratio);
        }
    }
    ratios.sort_by(|x, y| x.partial_cmp(y).unwrap());
    if !ratios.is_empty() {
        eprintln!("median cand/Open {:.4} over {} rounds, range [{:.4}, {:.4}]", ratios[ratios.len() / 2], ratios.len(), ratios[0], ratios[ratios.len() - 1]);
    }
}


/// `stage CORPUS [ROUNDS]`: fsim's run pass (A), band simulation (B), wiring (C) and plain chase (D)
/// against Open's own construct_capped (C0: Pass 1 + arena + elimination + seal + wiring) and walk (E0),
/// measured by mibz2's ideal-construction counters on the same blocks, paired and alternating.
fn stage(path: &str, costs: &str, rounds: usize, lanes: usize, kind: &str) {
    let (mv, ms) = (kind == "mv", kind == "ms");
    use mibz2::ideal::construction as ic;
    let k = Kernels::detect();
    let blocks = load(path, costs, k);
    let mut open = OpenCells::default();
    let floor_k: usize = std::env::var("FLOOR_K").ok().map_or(0, |v| v.parse().unwrap());
    let mut f = Fsim { lanes, mv, ms, floor_k, ..Fsim::default() };
    let (mut a, mut b) = (Vec::new(), Vec::new());
    println!("round,blocks,open_c0_ns,open_e0_ns,fsim_a_ns,fsim_b_ns,fsim_c_ns,fsim_d_ns,steps,bands,long_bands,scans,m,abc_over_c0,b_ns_per_step");
    for round in 0..rounds {
        ic::reset_phase_stats();
        f.stats = FsimStats::default();
        for (i, blk) in blocks.iter().enumerate() {
            let flip = (i + round) % 2 == 1;
            for arm in 0..2 {
                if (arm == 0) == flip {
                    f.stage(blk.r.records(), blk.n, blk.p as usize, &mut b);
                    black_box(&b);
                } else {
                    assert!(open.invert_runs(&blk.r, blk.n, blk.p, &mut a, k));
                    black_box(&a);
                }
            }
            if round == 0 {
                assert!(a == b, "block {} differs from Open", blk.id);
            }
        }
        let st = ic::take_phase_stats();
        let s = f.stats;
        eprintln!("A sub-stages ns: pass1 {} pass2 {} sort+pieces {} idx {} | recs {} | per rec pass1 {:.2} pass2 {:.2}", s.sub[0], s.sub[1], s.sub[2], s.sub[3], s.recs, s.sub[0] as f64 / s.recs as f64, s.sub[1] as f64 / s.recs as f64);
        if f.floor_k > 0 {
            eprintln!("floor K={}: {} steps in {} ns = {:.3} ns/step", f.floor_k, f.floor_steps, f.floor_ns, f.floor_ns as f64 / f.floor_steps.max(1) as f64);
            f.floor_ns = 0;
            f.floor_steps = 0;
        }
        eprintln!("mv: steps {} single-target {} ({:.3}) chain-compressed steps {} ({:.3} of steps)", s.steps, s.sub[4], s.sub[4] as f64 / s.steps.max(1) as f64, s.sub[5], s.sub[5] as f64 / s.steps.max(1) as f64);
        let abc = (s.a_ns + s.b_ns + s.c_ns) as f64;
        println!(
            "{round},{},{},{},{},{},{},{},{},{},{},{},{},{:.4},{:.3}",
            st.construct_admitted, st.construct_admitted_ns, st.walk_ns, s.a_ns, s.b_ns, s.c_ns, s.d_ns, s.steps, s.bands,
            s.long_bands, s.scans, s.m, abc / st.construct_admitted_ns.max(1) as f64, s.b_ns as f64 / s.steps.max(1) as f64
        );
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let costs = env::var("BLOCK_COSTS").unwrap_or_else(|_| "../../cost-map/results/block-costs.tsv".into());
    let name = args.get(3).map_or("plain", |s| s.as_str());
    match args.get(1).map(|s| s.as_str()) {
        Some("check") => check(&args[2], &costs, name, args.get(4).map_or(usize::MAX, |s| s.parse().unwrap())),
        Some("time") => time(&args[2], &costs, name, args.get(4).map_or(11, |s| s.parse().unwrap())),
        Some("stage") => stage(&args[2], &costs, args.get(3).map_or(5, |s| s.parse().unwrap()), args.get(4).map_or(1, |s| s.parse().unwrap()), args.get(5).map_or("idx", |s| s.as_str())),
        _ => eprintln!("usage: check CORPUS [CAND] [LIMIT] | time CORPUS [CAND] [ROUNDS] | stage CORPUS [ROUNDS]"),
    }
}
