#![deny(unsafe_code)]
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
    starts3: Vec<(u32, u32, u32)>,
    simd_floor: bool,
    simd_ns: u64,
    simd_out: simd::Out,
    simd_ref: [u64; 4],
    kt_floor: bool,
    kt_ns: u64,
    kt_build_ns: u64,
    kt_out: simd::Out,
    kt_ref: [u64; 4],
    kt_skip: u64,
    ftgt: Vec<u32>,
    scanh: Vec<u64>,
    ms: bool,
    pr: bool,
    prb: bool,
    prb2: bool,
    prb_mode: u8,
    prb_lit: bool,
    pr_lits: u64,
    n_rows: u32,
    cbuf: Vec<u8>,
    cyb: Vec<u32>,
    cpb: Vec<u32>,
    cpmb: Vec<u32>,
    prk: bool,
    mv32: Vec<Mv32>,
    prb_build_ns: u64,
    pr_lin: bool,
    pr_debug: bool,
    pr_fresh: u64,
    pr_ns_bandwork: u64,
    pr_full: u64,
    bal: bool,
    mends: Vec<u32>,
    bal_ns: u64,
    bal_rounds: u64,
    bal_pieces0: u64,
    bal_pieces1: u64,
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
        self.n_rows = n as u32;
        self.mends.clear();
        if self.bal {
            let tb = Instant::now();
            self.bal_rounds += self.balance();
            self.bal_ns += tb.elapsed().as_nanos() as u64;
        }
        if self.prb2 {
            self.simulate_prb2(m);
        } else if self.prk {
            self.simulate_prk();
        } else if self.prb {
            self.simulate_prb();
        } else if self.pr {
            self.simulate_pr();
        } else if self.ms {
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
        self.n_rows = n as u32;
        self.mends.clear();
        if self.bal {
            let tb = Instant::now();
            self.bal_rounds += self.balance();
            self.bal_ns += tb.elapsed().as_nanos() as u64;
        }
        let t1 = Instant::now();
        if self.prb2 {
            self.simulate_prb2(m);
        } else if self.prk {
            self.simulate_prk();
        } else if self.prb {
            self.simulate_prb();
        } else if self.pr {
            self.simulate_pr();
        } else if self.ms {
            self.simulate_ms();
        } else if self.mv {
            self.simulate_mv();
        } else {
            self.simulate();
        }
        let t2 = Instant::now();
        if self.prb_mode == 0 {
            self.wire(m);
        }
        let t3 = Instant::now();
        if self.prb_mode == 0 {
            self.chase(m, dp, n, out);
        }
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
        if self.mends.len() != self.pieces.len() {
            self.mends.clear();
            self.mends.extend(self.pieces.iter().map(|p| p.end));
        }
        let pieces = &self.pieces;
        let mends = &self.mends;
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
        self.starts3.clear();
        while nlive > 0 {
            for l in 0..k {
                if !live[l] {
                    continue;
                }
                let yl = y[l];
                let pc = pieces[pi[l] as usize];
                lw[l].push(pc.byte);
                dr[l] = dr[l].min(mends[pi[l] as usize] - yl - 1);
                if !pc.lfr {
                    let y2 = yl.wrapping_add(pc.add);
                    let mut t = pc.target as usize;
                    let t0 = t;
                    while pieces[t].end <= y2 {
                        t += 1;
                        scans += 1;
                    }
                    if self.scanh.len() < 64 {
                        self.scanh.resize(64, 0);
                    }
                    self.scanh[(t - t0).min(63)] += 1;
                    y[l] = y2;
                    pi[l] = t as u32;
                    steps += 1;
                    continue;
                }
                // band done: rows x..=x+dr, successor I-start y + add
                let h = dr[l] + 1;
                self.starts.push((x[l], i0[l]));
                self.starts3.push((x[l], i0[l], ce[l] - x[l] - 1));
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
        if self.simd_floor {
            let np = self.pieces.len();
            let mut ends: Vec<u32> = self.pieces.iter().map(|p| p.end).collect();
            let mut mend = self.mends.clone();
            let mut add: Vec<u32> = self.pieces.iter().map(|p| p.add).collect();
            let mut tb: Vec<u32> = self.pieces.iter().map(|p| if p.lfr { simd::TT | u32::from(p.byte) << 24 } else { p.target | u32::from(p.byte) << 24 }).collect();
            assert!(np < simd::TT as usize);
            // dummy terminal piece at index np
            ends.push(u32::MAX);
            mend.push(u32::MAX);
            add.push(0);
            tb.push(simd::TT);
            ends.extend_from_slice(&[u32::MAX; 3]);
            let tabs = simd::Tables { ends: &ends, mend: &mend, add: &add, tb: &tb, dummy: np as u32 };
            let t = Instant::now();
            let o = simd::walk16(&tabs, &self.starts3);
            self.simd_ns += t.elapsed().as_nanos() as u64;
            self.simd_out.lookups += o.lookups;
            self.simd_out.bands += o.bands;
            self.simd_out.sum_dr += o.sum_dr;
            self.simd_out.sum_is += o.sum_is;
            self.simd_out.sum_b += o.sum_b;
            // scalar reference sums from this block's bands
            self.simd_ref[0] += self.bh.iter().map(|&h| u64::from(h - 1)).sum::<u64>();
            self.simd_ref[1] += self.bisucc.iter().map(|&v| u64::from(v)).sum::<u64>();
            self.simd_ref[2] += self.tape.iter().map(|&v| u64::from(v)).sum::<u64>();
            self.simd_ref[3] += self.tape.len() as u64;
        }
        if self.kt_floor {
            let t = Instant::now();
            let np = self.pieces.len();
            let mut start = Vec::with_capacity(np + 4);
            let mut ok = true;
            let mut prev = 0u32;
            for p in &self.pieces {
                ok &= p.end > prev;
                start.push(prev);
                prev = p.end;
            }
            let mut rec: Vec<[u32; 4]> = Vec::with_capacity(np + 4);
            for (i, p) in self.pieces.iter().enumerate() {
                let mrel = self.mends[i].wrapping_sub(start[i]).wrapping_sub(1);
                if p.lfr {
                    rec.push([simd::TT | u32::from(p.byte) << 24, mrel, 0, 0]);
                    continue;
                }
                let len = p.end - start[i];
                let tg = p.target as usize;
                let img = start[i].wrapping_add(p.add);
                ok &= len <= 0xFFFF && mrel <= 0xFFFF && tg < np && (tg as u32) < simd::TT;
                if !ok {
                    break;
                }
                let mut sk = [0xFFFFu32; 3];
                for (k, s) in sk.iter_mut().enumerate() {
                    if tg + k < np {
                        let e = self.pieces[tg + k].end.wrapping_sub(img);
                        if e < len {
                            *s = e;
                        }
                    }
                }
                // balanced: at most 3 interior starts
                ok &= tg + 3 >= np || self.pieces[tg + 3].end.wrapping_sub(img) >= len;
                rec.push([p.target | u32::from(p.byte) << 24, img.wrapping_sub(start[tg]), sk[0] | sk[1] << 16, sk[2] | mrel << 16]);
            }
            if ok {
                let mut add: Vec<u32> = self.pieces.iter().map(|p| p.add).collect();
                let mut tb: Vec<u32> = self.pieces.iter().map(|p| if p.lfr { simd::TT | u32::from(p.byte) << 24 } else { p.target | u32::from(p.byte) << 24 }).collect();
                let mut mend = self.mends.clone();
                for _ in 0..4 {
                    rec.push([simd::TT, u32::MAX, 0, 0]);
                    start.push(0);
                    add.push(0);
                    tb.push(simd::TT);
                    mend.push(u32::MAX);
                }
                self.kt_build_ns += t.elapsed().as_nanos() as u64;
                let tabs = simd::KtTables { rec: &rec, start: &start, add: &add, tb: &tb, mend: &mend, dummy: np as u32 };
                let t = Instant::now();
                let o = simd::kt16(&tabs, &self.starts3);
                self.kt_ns += t.elapsed().as_nanos() as u64;
                self.kt_out.lookups += o.lookups;
                self.kt_out.bands += o.bands;
                self.kt_out.sum_dr += o.sum_dr;
                self.kt_out.sum_is += o.sum_is;
                self.kt_out.sum_b += o.sum_b;
                self.kt_ref[0] += self.bh.iter().map(|&h| u64::from(h - 1)).sum::<u64>();
                self.kt_ref[1] += self.bisucc.iter().map(|&v| u64::from(v)).sum::<u64>();
                self.kt_ref[2] += self.tape.iter().map(|&v| u64::from(v)).sum::<u64>();
                self.kt_ref[3] += self.tape.len() as u64;
            } else {
                self.kt_skip += 1;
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


impl Fsim {
    /// Balance the move structure (source splits, Nishimoto-Tabei style): every fragment piece's image
    /// [q, q+len) may contain at most 3 piece starts in its interior; an image with k >= 4 interior starts
    /// u_1 < .. < u_k is cut at u_3, u_6, .. (sub-images keep <= 2), repeated until no image violates.
    /// Sub-pieces keep the parent's translation, byte and ORIGINAL end (mends) for the band margin, so
    /// bands and words are unchanged; targets are recomputed. Returns rounds.
    fn balance(&mut self) -> u64 {
        // (start, end, add, byte, lfr, mend)
        let mut pcs: Vec<(u32, u32, u32, u8, bool, u32)> = Vec::with_capacity(self.pieces.len() * 2);
        let mut st = 0u32;
        for p in &self.pieces {
            pcs.push((st, p.end, p.add, p.byte, p.lfr, p.end));
            st = p.end;
        }
        self.stats_bal_pieces(pcs.len(), true);
        let mut rounds = 0u64;
        let mut imgs: Vec<(u32, u32, u32)> = Vec::new();
        let mut cuts: Vec<(u32, u32)> = Vec::new(); // (piece idx, offset within piece)
        loop {
            imgs.clear();
            for (i, pc) in pcs.iter().enumerate() {
                if !pc.4 {
                    let q = pc.0.wrapping_add(pc.2);
                    imgs.push((q, q + (pc.1 - pc.0), i as u32));
                }
            }
            imgs.sort_unstable_by_key(|v| v.0);
            cuts.clear();
            let mut j = 1usize; // pcs[j].0 are the starts, ascending
            for &(q, qe, i) in &imgs {
                while j < pcs.len() && pcs[j].0 <= q {
                    j += 1;
                }
                let mut k = 0u32;
                let mut jj = j;
                while jj < pcs.len() && pcs[jj].0 < qe {
                    k += 1;
                    if k % 3 == 0 {
                        // cut the image at this start (it becomes a sub-image's left end)
                        cuts.push((i, pcs[jj].0 - q));
                    }
                    jj += 1;
                }
                if k < 4 {
                    // undo cuts recorded for this image (balanced already)
                    while let Some(&(ci, _)) = cuts.last() {
                        if ci == i {
                            cuts.pop();
                        } else {
                            break;
                        }
                    }
                }
            }
            if cuts.is_empty() {
                break;
            }
            rounds += 1;
            cuts.sort_unstable();
            let mut out = Vec::with_capacity(pcs.len() + cuts.len());
            let mut c = 0usize;
            for (i, pc) in pcs.iter().enumerate() {
                let mut s0 = pc.0;
                while c < cuts.len() && cuts[c].0 as usize == i {
                    let at = pc.0 + cuts[c].1;
                    if at > s0 && at < pc.1 {
                        out.push((s0, at, pc.2, pc.3, pc.4, pc.5));
                        s0 = at;
                    }
                    c += 1;
                }
                out.push((s0, pc.1, pc.2, pc.3, pc.4, pc.5));
            }
            pcs = out;
            assert!(rounds < 64, "balancing did not converge");
        }
        // rebuild pieces, mends, targets (piece containing q for each fragment piece)
        self.pieces.clear();
        self.mends.clear();
        for pc in &pcs {
            self.pieces.push(Piece { end: pc.1, add: pc.2, target: TERM, byte: pc.3, lfr: pc.4 });
            self.mends.push(pc.5);
        }
        imgs.clear();
        for (i, pc) in pcs.iter().enumerate() {
            if !pc.4 {
                imgs.push((pc.0.wrapping_add(pc.2), 0, i as u32));
            }
        }
        imgs.sort_unstable_by_key(|v| v.0);
        let mut t = 0usize;
        for &(q, _, i) in &imgs {
            while self.pieces[t].end <= q {
                t += 1;
            }
            self.pieces[i as usize].target = t as u32;
        }
        self.stats_bal_pieces(pcs.len(), false);
        rounds
    }

    fn stats_bal_pieces(&mut self, n: usize, before: bool) {
        if before {
            self.bal_pieces0 += n as u64;
        } else {
            self.bal_pieces1 += n as u64;
        }
    }
}


/// Research-only AVX2 kernel for the balanced move structure (the i9 target ISA; no AVX-512). The only
/// unsafe code in the harness: gathers on index vectors whose bounds are established by the caller.
#[allow(unsafe_code)]
mod simd {
    use std::arch::x86_64::*;
    pub const TT: u32 = 0x00FF_FFFF;

    #[derive(Default, Debug, Clone, Copy)]
    pub struct Out {
        pub lookups: u64,
        pub bands: u64,
        pub sum_dr: u64,
        pub sum_is: u64,
        pub sum_b: u64,
    }

    /// Tables, all indexed by balanced piece (plus one dummy terminal piece at index `dummy`):
    /// `ends` sub-piece ends padded with 3 trailing u32::MAX; `mend` original ends (margins); `add`
    /// translation; `tb` target | byte << 24 (target TT = terminal LF(R) piece). Starts: (x, piece, margin).
    pub struct Tables<'a> {
        pub ends: &'a [u32],
        pub mend: &'a [u32],
        pub add: &'a [u32],
        pub tb: &'a [u32],
        pub dummy: u32,
    }

    pub fn walk16(t: &Tables, starts: &[(u32, u32, u32)]) -> Out {
        assert!(is_x86_feature_detected!("avx2"));
        let n = t.mend.len();
        assert!(t.add.len() == n && t.tb.len() == n && t.ends.len() == n + 3 && (t.dummy as usize) < n);
        for &v in t.tb {
            let tg = v & TT;
            assert!(tg == TT || (tg as usize) + 2 < t.ends.len());
        }
        for &(_, i, _) in starts {
            assert!((i as usize) < n);
        }
        // SAFETY: avx2 checked above; every gather index is a piece index < n (starts checked, targets
        // checked, scanned targets stay <= target + 3 <= ends.len() - 1 for `ends`, and lanes whose
        // target is TT are masked to index 0), so all gathers read inside their slices.
        unsafe { walk16_avx2(t, starts) }
    }

    #[target_feature(enable = "avx2")]
    unsafe fn walk16_avx2(t: &Tables, starts: &[(u32, u32, u32)]) -> Out {
        let mut y = [0u32; 16];
        let mut pi = [t.dummy; 16];
        let mut dr = [0u32; 16];
        let mut o = Out::default();
        let mut next = 0usize;
        let mut live: u32 = 0;
        // literal fast path: take the next non-literal start, finishing literal bands on the way
        macro_rules! take {
            () => {{
                let mut got = None;
                while next < starts.len() {
                    let (x, i, d) = starts[next];
                    next += 1;
                    let tbv = t.tb[i as usize];
                    if tbv & TT == TT {
                        let m = t.mend[i as usize] - x - 1;
                        o.bands += 1;
                        o.lookups += 1;
                        o.sum_dr += u64::from(d.min(m));
                        o.sum_is += u64::from(x.wrapping_add(t.add[i as usize]));
                        o.sum_b += u64::from(tbv >> 24);
                    } else {
                        got = Some((x, i, d));
                        break;
                    }
                }
                got
            }};
        }
        for l in 0..16 {
            if let Some((x, i, d)) = take!() {
                y[l] = x;
                pi[l] = i;
                dr[l] = d;
                live |= 1 << l;
            }
        }
        let one = _mm256_set1_epi32(1);
        let ttv = _mm256_set1_epi32(TT as i32);
        let mut accb = _mm256_setzero_si256();
        while live != 0 {
            for h in 0..2usize {
                let off = h * 8;
                let lm = (live >> off) & 0xFF;
                if lm == 0 {
                    continue;
                }
                let yv = _mm256_loadu_si256(y.as_ptr().add(off) as *const __m256i);
                let pv = _mm256_loadu_si256(pi.as_ptr().add(off) as *const __m256i);
                let dv = _mm256_loadu_si256(dr.as_ptr().add(off) as *const __m256i);
                let me = _mm256_i32gather_epi32::<4>(t.mend.as_ptr() as *const i32, pv);
                let ad = _mm256_i32gather_epi32::<4>(t.add.as_ptr() as *const i32, pv);
                let tbv = _mm256_i32gather_epi32::<4>(t.tb.as_ptr() as *const i32, pv);
                let mg = _mm256_sub_epi32(_mm256_sub_epi32(me, yv), one);
                let dv2 = _mm256_min_epu32(dv, mg);
                let tg = _mm256_and_si256(tbv, ttv);
                let term = _mm256_cmpeq_epi32(tg, ttv);
                let ts = _mm256_andnot_si256(term, tg);
                let y2 = _mm256_add_epi32(yv, ad);
                let e0 = _mm256_i32gather_epi32::<4>(t.ends.as_ptr() as *const i32, ts);
                let e1 = _mm256_i32gather_epi32::<4>(t.ends.as_ptr().add(1) as *const i32, ts);
                let e2 = _mm256_i32gather_epi32::<4>(t.ends.as_ptr().add(2) as *const i32, ts);
                let c0 = _mm256_cmpeq_epi32(_mm256_max_epu32(e0, y2), y2);
                let c1 = _mm256_cmpeq_epi32(_mm256_max_epu32(e1, y2), y2);
                let c2 = _mm256_cmpeq_epi32(_mm256_max_epu32(e2, y2), y2);
                let t2 = _mm256_sub_epi32(_mm256_sub_epi32(_mm256_sub_epi32(ts, c0), c1), c2);
                // terminal (and idle dummy) lanes keep their piece: idle lanes must stay on the dummy
                let t2 = _mm256_blendv_epi8(t2, pv, term);
                // live-lane byte sum (idle lanes sit on the dummy piece, byte 0)
                accb = _mm256_add_epi32(accb, _mm256_srli_epi32(tbv, 24));
                _mm256_storeu_si256(y.as_mut_ptr().add(off) as *mut __m256i, y2);
                _mm256_storeu_si256(pi.as_mut_ptr().add(off) as *mut __m256i, t2);
                _mm256_storeu_si256(dr.as_mut_ptr().add(off) as *mut __m256i, dv2);
                o.lookups += u64::from(lm.count_ones());
                let tm = (_mm256_movemask_ps(_mm256_castsi256_ps(term)) as u32) & lm;
                let mut bits = tm;
                while bits != 0 {
                    let l = off + bits.trailing_zeros() as usize;
                    bits &= bits - 1;
                    o.bands += 1;
                    o.sum_dr += u64::from(dr[l]);
                    o.sum_is += u64::from(y[l]);
                    if let Some((x, i, d)) = take!() {
                        y[l] = x;
                        pi[l] = i;
                        dr[l] = d;
                    } else {
                        live &= !(1 << l);
                        pi[l] = t.dummy;
                        y[l] = 0;
                        dr[l] = 0;
                    }
                }
            }
        }
        let mut lanes = [0u32; 8];
        _mm256_storeu_si256(lanes.as_mut_ptr() as *mut __m256i, accb);
        o.sum_b += lanes.iter().map(|&v| u64::from(v)).sum::<u64>();
        o
    }

    /// P11.1 decision floor: gather-free K-T16 (R4 simd-realisation). One 16-B record per balanced piece:
    /// d0 = tgt | byte << 24 (tgt = TT: terminal), d1 = g (image start - start(tgt)) or, terminal, mrel,
    /// d2 = s1 | s2 << 16, d3 = s3 | mrel << 16 (s_k = interior piece starts relative to the image start,
    /// 0xFFFF = none; mrel = ORIGINAL end - piece start - 1). Lane state (piece, offset o, right margin).
    /// Records are loaded by 8 128-bit loads per 8-lane group and transposed; no gather, no scatter.
    /// `start`, `add`, `tb`, `mend` are the scalar tables for the literal refill path and successors.
    pub struct KtTables<'a> {
        pub rec: &'a [[u32; 4]],
        pub start: &'a [u32],
        pub add: &'a [u32],
        pub tb: &'a [u32],
        pub mend: &'a [u32],
        pub dummy: u32,
    }

    pub fn kt16(t: &KtTables, starts: &[(u32, u32, u32)]) -> Out {
        assert!(is_x86_feature_detected!("avx2"));
        let n = t.rec.len();
        assert!(t.start.len() == n && t.add.len() == n && t.tb.len() == n && t.mend.len() == n && (t.dummy as usize) < n);
        for r in t.rec {
            let tg = r[0] & TT;
            // non-terminal: tgt + 3 <= n - 1 keeps i' = tgt + c in bounds
            assert!(tg == TT || (tg as usize) + 3 < n);
        }
        for &(x, i, _) in starts {
            assert!((i as usize) < n && x >= t.start[i as usize]);
        }
        // SAFETY: avx2 checked above; record loads use lane piece indices that are < n: starts are checked,
        // a non-terminal step gives tgt + c with c <= 3 and tgt + 3 < n (checked), terminal and idle lanes keep
        // their piece (the dummy for idle lanes). All other accesses are bounds-checked slice indexing.
        unsafe { kt16_avx2(t, starts) }
    }

    #[target_feature(enable = "avx2")]
    unsafe fn kt16_avx2(t: &KtTables, starts: &[(u32, u32, u32)]) -> Out {
        let mut ov = [0u32; 16];
        let mut pi = [t.dummy; 16];
        let mut dr = [0u32; 16];
        let mut o = Out::default();
        let mut next = 0usize;
        let mut live: u32 = 0;
        macro_rules! take {
            () => {{
                let mut got = None;
                while next < starts.len() {
                    let (x, i, d) = starts[next];
                    next += 1;
                    let tbv = t.tb[i as usize];
                    if tbv & TT == TT {
                        let m = t.mend[i as usize] - x - 1;
                        o.bands += 1;
                        o.lookups += 1;
                        o.sum_dr += u64::from(d.min(m));
                        o.sum_is += u64::from(x.wrapping_add(t.add[i as usize]));
                        o.sum_b += u64::from(tbv >> 24);
                    } else {
                        got = Some((x - t.start[i as usize], i, d));
                        break;
                    }
                }
                got
            }};
        }
        for l in 0..16 {
            if let Some((x, i, d)) = take!() {
                ov[l] = x;
                pi[l] = i;
                dr[l] = d;
                live |= 1 << l;
            }
        }
        let rp = t.rec.as_ptr() as *const __m128i;
        let ttv = _mm256_set1_epi32(TT as i32);
        let m16 = _mm256_set1_epi32(0xFFFF);
        let mut accb = _mm256_setzero_si256();
        while live != 0 {
            for h in 0..2usize {
                let off = h * 8;
                let lm = (live >> off) & 0xFF;
                if lm == 0 {
                    continue;
                }
                let p = &pi[off..off + 8];
                // transposed record load: row k = (lane k, lane k + 4)
                let r0 = _mm256_inserti128_si256::<1>(_mm256_castsi128_si256(_mm_loadu_si128(rp.add(p[0] as usize))), _mm_loadu_si128(rp.add(p[4] as usize)));
                let r1 = _mm256_inserti128_si256::<1>(_mm256_castsi128_si256(_mm_loadu_si128(rp.add(p[1] as usize))), _mm_loadu_si128(rp.add(p[5] as usize)));
                let r2 = _mm256_inserti128_si256::<1>(_mm256_castsi128_si256(_mm_loadu_si128(rp.add(p[2] as usize))), _mm_loadu_si128(rp.add(p[6] as usize)));
                let r3 = _mm256_inserti128_si256::<1>(_mm256_castsi128_si256(_mm_loadu_si128(rp.add(p[3] as usize))), _mm_loadu_si128(rp.add(p[7] as usize)));
                let t0 = _mm256_unpacklo_epi32(r0, r1);
                let t1 = _mm256_unpacklo_epi32(r2, r3);
                let t2 = _mm256_unpackhi_epi32(r0, r1);
                let t3 = _mm256_unpackhi_epi32(r2, r3);
                let d0 = _mm256_unpacklo_epi64(t0, t1);
                let d1 = _mm256_unpackhi_epi64(t0, t1);
                let d2 = _mm256_unpacklo_epi64(t2, t3);
                let d3 = _mm256_unpackhi_epi64(t2, t3);
                // lane order of d* is (0,1,2,3 | 4,5,6,7): the state arrays are in the same order
                let pv = _mm256_loadu_si256(pi.as_ptr().add(off) as *const __m256i);
                let ovv = _mm256_loadu_si256(ov.as_ptr().add(off) as *const __m256i);
                let dv = _mm256_loadu_si256(dr.as_ptr().add(off) as *const __m256i);
                let tg = _mm256_and_si256(d0, ttv);
                let term = _mm256_cmpeq_epi32(tg, ttv);
                let mrel = _mm256_blendv_epi8(_mm256_srli_epi32::<16>(d3), d1, term);
                let dv2 = _mm256_min_epu32(dv, _mm256_sub_epi32(mrel, ovv));
                let s1 = _mm256_and_si256(d2, m16);
                let s2 = _mm256_srli_epi32::<16>(d2);
                let s3 = _mm256_and_si256(d3, m16);
                let c1 = _mm256_cmpeq_epi32(_mm256_max_epu32(s1, ovv), ovv);
                let c2 = _mm256_cmpeq_epi32(_mm256_max_epu32(s2, ovv), ovv);
                let c3 = _mm256_cmpeq_epi32(_mm256_max_epu32(s3, ovv), ovv);
                // masks are -1 when s_k <= o: i' = tgt + #{k}
                let i2 = _mm256_sub_epi32(tg, _mm256_add_epi32(_mm256_add_epi32(c1, c2), c3));
                let mut o2 = _mm256_add_epi32(ovv, d1);
                o2 = _mm256_blendv_epi8(o2, _mm256_sub_epi32(ovv, s1), c1);
                o2 = _mm256_blendv_epi8(o2, _mm256_sub_epi32(ovv, s2), c2);
                o2 = _mm256_blendv_epi8(o2, _mm256_sub_epi32(ovv, s3), c3);
                let i2 = _mm256_blendv_epi8(i2, pv, term);
                let o2 = _mm256_blendv_epi8(o2, ovv, term);
                accb = _mm256_add_epi32(accb, _mm256_srli_epi32::<24>(d0));
                _mm256_storeu_si256(ov.as_mut_ptr().add(off) as *mut __m256i, o2);
                _mm256_storeu_si256(pi.as_mut_ptr().add(off) as *mut __m256i, i2);
                _mm256_storeu_si256(dr.as_mut_ptr().add(off) as *mut __m256i, dv2);
                o.lookups += u64::from(lm.count_ones());
                let tm = (_mm256_movemask_ps(_mm256_castsi256_ps(term)) as u32) & lm;
                let mut bits = tm;
                while bits != 0 {
                    let l = off + bits.trailing_zeros() as usize;
                    bits &= bits - 1;
                    let i = pi[l] as usize;
                    o.bands += 1;
                    o.sum_dr += u64::from(dr[l]);
                    o.sum_is += u64::from(t.start[i].wrapping_add(ov[l]).wrapping_add(t.add[i]));
                    if let Some((x, i, d)) = take!() {
                        ov[l] = x;
                        pi[l] = i;
                        dr[l] = d;
                    } else {
                        live &= !(1 << l);
                        pi[l] = t.dummy;
                        ov[l] = 0;
                        dr[l] = 0;
                    }
                }
            }
        }
        let mut lanes = [0u32; 8];
        _mm256_storeu_si256(lanes.as_mut_ptr() as *mut __m256i, accb);
        o.sum_b += lanes.iter().map(|&v| u64::from(v)).sum::<u64>();
        o
    }
}


impl Fsim {
    /// P8 + row-order prefix reuse (R3 post-p8-residual): one lane walks all bands in row order and
    /// keeps the previous path in a frame (rows - G, margins + G, prefix-min of margins, piece, byte).
    /// For a band at x', G = x' - X0; the first cached step with prefix-min margin < G is j*: steps
    /// < j* are rigid shifts (same piece, byte), so only steps >= j* are simulated. Exact by the
    /// rigid-shift lemma; checked against Open by `check`.
    fn simulate_pr(&mut self) {
        self.bdst.clear();
        self.bh.clear();
        self.bisucc.clear();
        self.btape.clear();
        self.blen.clear();
        self.tape.clear();
        if self.mends.len() != self.pieces.len() {
            self.mends.clear();
            self.mends.extend(self.pieces.iter().map(|p| p.end));
        }
        let pieces = &self.pieces;
        let mends = &self.mends;
        let (mut own, mut reused, mut fresh, mut full) = (0u64, 0u64, 0u64, 0u64);
        let mut cy: Vec<u32> = Vec::with_capacity(4096);
        let mut cp: Vec<u32> = Vec::with_capacity(4096);
        let mut cpm: Vec<u32> = Vec::with_capacity(4096);
        let mut cb: Vec<u8> = Vec::with_capacity(4096);
        let mut c_is = 0u32; // terminal successor I-rank of the cached path, in frame
        let mut c_term = false; // cache ends with its terminal (LF(R)) lookup
        let mut x0 = 0u32;
        let pr_debug = self.pr_debug;
        let mut gi = 0usize; // monotone piece pointer for band starts
        for ci in 0..self.comps.len() {
            let (cs, ce, cd) = self.comps[ci];
            let mut x = cs;
            while x < ce {
                while pieces[gi].end <= x {
                    gi += 1;
                }
                let mut g = x.wrapping_sub(x0);
                // j* = first i with cpm[i] < g (cpm non-increasing): binary search
                let len = cy.len();
                let j = if len == 0 || cpm[0] < g {
                    0
                } else if self.pr_lin {
                    cpm.iter().position(|&v| v < g).unwrap_or(len)
                } else {
                    cpm.partition_point(|&v| v >= g)
                };
                let (mut y, mut t);
                if j == 0 {
                    fresh += 1;
                    x0 = x;
                    g = 0;
                    cy.clear();
                    cp.clear();
                    cpm.clear();
                    cb.clear();
                    c_term = false;
                    y = x;
                    t = gi;
                } else if j == len && c_term {
                    // full reuse: identical word, successor shifted by g
                    full += 1;
                    reused += len as u64;
                    let h = (ce - x - 1).min(cpm[len - 1] - g) + 1;
                    let ts = self.tape.len() as u32;
                    self.tape.extend_from_slice(&cb);
                    self.bdst.push(cd + (x - cs));
                    self.bh.push(h);
                    self.bisucc.push(c_is.wrapping_add(g));
                    self.btape.push(ts);
                    self.blen.push(len as u32);
                    x += h;
                    continue;
                } else {
                    reused += j as u64;
                    cy.truncate(j);
                    cp.truncate(j);
                    cpm.truncate(j);
                    cb.truncate(j);
                    c_term = false;
                    // row at step j: psi of the rigid row at j-1, i.e. cached row j-1's successor shifted
                    let pj = cp[j - 1] as usize;
                    let ypj = cy[j - 1].wrapping_add(g);
                    y = ypj.wrapping_add(pieces[pj].add);
                    t = pieces[pj].target as usize;
                    while pieces[t].end <= y {
                        t += 1;
                    }
                }
                // own steps from (y, t)
                loop {
                    own += 1;
                    let pc = pieces[t];
                    let mg = (mends[t] - y - 1).wrapping_add(g); // frame margin
                    let pm = match cpm.last() {
                        Some(&v) => v.min(mg),
                        None => mg,
                    };
                    cy.push(y.wrapping_sub(g));
                    cp.push(t as u32);
                    cpm.push(pm);
                    cb.push(pc.byte);
                    if pc.lfr {
                        c_is = y.wrapping_add(pc.add).wrapping_sub(g);
                        c_term = true;
                        break;
                    }
                    y = y.wrapping_add(pc.add);
                    t = pc.target as usize;
                    while pieces[t].end <= y {
                        t += 1;
                    }
                }
                let last = cpm.len() - 1;
                if pr_debug {
                    let isu = c_is.wrapping_add(g);
                    let pstart = |t: usize| if t == 0 { 0 } else { pieces[t - 1].end };
                    let tl = cp[last] as usize;
                    if isu > 2_000_000 || cpm[last] < g {
                        eprintln!("BAD band x={x} x0={x0} g={g} j={j} len_before={len} isu={isu} cpm_last={} last piece {} [{}, {}) lfr {} add {} row {}", cpm[last], tl, pstart(tl), pieces[tl].end, pieces[tl].lfr, pieces[tl].add as i32, cy[last].wrapping_add(g));
                        std::process::exit(1);
                    }
                }
                let h = (ce - x - 1).min(cpm[last] - g) + 1;
                let ts = self.tape.len() as u32;
                self.tape.extend_from_slice(&cb);
                self.bdst.push(cd + (x - cs));
                self.bh.push(h);
                self.bisucc.push(c_is.wrapping_add(g));
                self.btape.push(ts);
                self.blen.push(cb.len() as u32);
                x += h;
            }
        }
        self.stats.steps += own;
        self.stats.scans += reused;
        self.stats.long_bands += self.blen.iter().filter(|&&l| l > 16).count() as u64;
        self.stats.bands += self.bdst.len() as u64;
        self.pr_fresh += fresh;
        self.pr_full += full;
        self.pr_ns_bandwork += 0;
    }
}


/// One balanced move-structure piece with its target window inlined: a step is ONE dependent
/// load. t' = target + #{k < 3 : e[k] <= y'} (balancing guarantees <= 3 interior starts).
#[derive(Clone, Copy, Default)]
#[repr(C, align(32))]
struct Mv32 {
    add: u32,
    target: u32,
    e: [u32; 3],
    mend: u32,
    bl: u32, // byte | lfr << 8
    _pad: u32,
}

impl Fsim {
    fn build_mv32(&mut self) {
        let np = self.pieces.len();
        self.mv32.clear();
        self.mv32.reserve(np);
        let end = |t: usize| if t < np { self.pieces[t].end } else { u32::MAX };
        for (i, pc) in self.pieces.iter().enumerate() {
            let tg = pc.target as usize;
            let e = if pc.lfr { [u32::MAX; 3] } else { [end(tg), end(tg + 1), end(tg + 2)] };
            self.mv32.push(Mv32 {
                add: pc.add,
                target: pc.target,
                e,
                mend: self.mends[i],
                bl: u32::from(pc.byte) | u32::from(pc.lfr) << 8,
                _pad: 0,
            });
        }
    }

    /// Prefix reuse over the balanced, window-inlined move structure: branchless step.
    fn simulate_prb(&mut self) {
        self.bdst.clear();
        self.bh.clear();
        self.bisucc.clear();
        self.btape.clear();
        self.blen.clear();
        self.tape.clear();
        if self.mends.len() != self.pieces.len() {
            self.mends.clear();
            self.mends.extend(self.pieces.iter().map(|p| p.end));
        }
        let tb0 = Instant::now();
        self.build_mv32();
        self.prb_build_ns += tb0.elapsed().as_nanos() as u64;
        let mv = &self.mv32;
        let pieces = &self.pieces;
        let (mut own, mut reused, mut fresh, mut full) = (0u64, 0u64, 0u64, 0u64);
        let mut cy: Vec<u32> = Vec::with_capacity(4096);
        let mut cp: Vec<u32> = Vec::with_capacity(4096);
        let mut cpm: Vec<u32> = Vec::with_capacity(4096);
        let mut cb: Vec<u8> = Vec::with_capacity(4096);
        let mut c_is = 0u32;
        let mut c_term = false;
        let mut x0 = 0u32;
        let mut gi = 0usize;
        let step = |t: usize, y: u32| -> (u32, usize) {
            let r = &mv[t];
            let y2 = y.wrapping_add(r.add);
            let t2 = r.target as usize + usize::from(r.e[0] <= y2) + usize::from(r.e[1] <= y2) + usize::from(r.e[2] <= y2);
            (y2, t2)
        };
        for ci in 0..self.comps.len() {
            let (cs, ce, cd) = self.comps[ci];
            let mut x = cs;
            while x < ce {
                while pieces[gi].end <= x {
                    gi += 1;
                }
                let mut g = x.wrapping_sub(x0);
                let len = cy.len();
                let j = if len == 0 || cpm[0] < g { 0 } else { cpm.partition_point(|&v| v >= g) };
                let (mut y, mut t);
                if j == 0 {
                    fresh += 1;
                    x0 = x;
                    g = 0;
                    cy.clear();
                    cp.clear();
                    cpm.clear();
                    cb.clear();
                    c_term = false;
                    y = x;
                    t = gi;
                } else if j == len && c_term {
                    full += 1;
                    reused += len as u64;
                    let h = (ce - x - 1).min(cpm[len - 1] - g) + 1;
                    let ts = self.tape.len() as u32;
                    self.tape.extend_from_slice(&cb);
                    self.bdst.push(cd + (x - cs));
                    self.bh.push(h);
                    self.bisucc.push(c_is.wrapping_add(g));
                    self.btape.push(ts);
                    self.blen.push(len as u32);
                    x += h;
                    continue;
                } else {
                    reused += j as u64;
                    cy.truncate(j);
                    cp.truncate(j);
                    cpm.truncate(j);
                    cb.truncate(j);
                    c_term = false;
                    // margins use ORIGINAL piece ends, so the shifted row may sit in a later
                    // sub-piece of the same original piece (same add/byte, other window)
                    let yr = cy[j - 1].wrapping_add(g);
                    let mut tr = cp[j - 1] as usize;
                    while pieces[tr].end <= yr {
                        tr += 1;
                    }
                    (y, t) = step(tr, yr);
                }
                let mut pm = cpm.last().copied().unwrap_or(u32::MAX);
                loop {
                    own += 1;
                    let r = &mv[t];
                    pm = pm.min((r.mend - y - 1).wrapping_add(g));
                    cy.push(y.wrapping_sub(g));
                    cp.push(t as u32);
                    cpm.push(pm);
                    cb.push(r.bl as u8);
                    if r.bl > 0xff {
                        c_is = y.wrapping_add(r.add).wrapping_sub(g);
                        c_term = true;
                        break;
                    }
                    (y, t) = step(t, y);
                }
                let h = (ce - x - 1).min(pm - g) + 1;
                let ts = self.tape.len() as u32;
                self.tape.extend_from_slice(&cb);
                self.bdst.push(cd + (x - cs));
                self.bh.push(h);
                self.bisucc.push(c_is.wrapping_add(g));
                self.btape.push(ts);
                self.blen.push(cb.len() as u32);
                x += h;
            }
        }
        self.stats.steps += own;
        self.stats.scans += reused;
        self.stats.long_bands += self.blen.iter().filter(|&&l| l > 16).count() as u64;
        self.stats.bands += self.bdst.len() as u64;
        self.pr_fresh += fresh;
        self.pr_full += full;
    }
}


/// One lane of the interleaved prefix-reuse simulation: a contiguous range of components.
#[derive(Default)]
struct PrLane {
    ci: usize,
    ci_end: usize,
    cs: u32,
    ce: u32,
    cd: u32,
    x: u32,
    x0: u32,
    g: u32,
    gi: usize,
    y: u32,
    t: usize,
    pm: u32,
    c_is: u32,
    c_term: bool,
    done: bool,
    cy: Vec<u32>,
    cp: Vec<u32>,
    cpm: Vec<u32>,
    cb: Vec<u8>,
    bdst: Vec<u32>,
    bh: Vec<u32>,
    bisucc: Vec<u32>,
    btape: Vec<u32>,
    blen: Vec<u32>,
    tape: Vec<u8>,
    own: u64,
    reused: u64,
}

impl PrLane {
    #[inline(always)]
    fn emit(&mut self, len: usize) {
        let h = (self.ce - self.x - 1).min(self.pm - self.g) + 1;
        let ts = self.tape.len() as u32;
        self.tape.extend_from_slice(&self.cb[..len]);
        self.bdst.push(self.cd + (self.x - self.cs));
        self.bh.push(h);
        self.bisucc.push(self.c_is.wrapping_add(self.g));
        self.btape.push(ts);
        self.blen.push(len as u32);
        self.x += h;
    }

    /// Start bands until one needs own steps (state = stepping) or the lane is exhausted.
    #[inline(always)]
    fn start(&mut self, mv: &[Mv32], pieces: &[Piece], comps: &[(u32, u32, u32)]) {
        loop {
            while self.x >= self.ce {
                if self.ci >= self.ci_end {
                    self.done = true;
                    return;
                }
                let (cs, ce, cd) = comps[self.ci];
                self.ci += 1;
                (self.cs, self.ce, self.cd, self.x) = (cs, ce, cd, cs);
            }
            let x = self.x;
            while pieces[self.gi].end <= x {
                self.gi += 1;
            }
            self.g = x.wrapping_sub(self.x0);
            let len = self.cy.len();
            let g = self.g;
            let j = if len == 0 || self.cpm[0] < g { 0 } else { self.cpm.partition_point(|&v| v >= g) };
            if j == 0 {
                self.x0 = x;
                self.g = 0;
                self.cy.clear();
                self.cp.clear();
                self.cpm.clear();
                self.cb.clear();
                self.c_term = false;
                self.y = x;
                self.t = self.gi;
                self.pm = u32::MAX;
                return;
            } else if j == len && self.c_term {
                self.reused += len as u64;
                self.pm = self.cpm[len - 1];
                self.emit(len);
                continue;
            }
            self.reused += j as u64;
            self.cy.truncate(j);
            self.cp.truncate(j);
            self.cpm.truncate(j);
            self.cb.truncate(j);
            self.c_term = false;
            let yr = self.cy[j - 1].wrapping_add(g);
            let mut tr = self.cp[j - 1] as usize;
            while pieces[tr].end <= yr {
                tr += 1;
            }
            let r = &mv[tr];
            let y2 = yr.wrapping_add(r.add);
            self.t = r.target as usize + usize::from(r.e[0] <= y2) + usize::from(r.e[1] <= y2) + usize::from(r.e[2] <= y2);
            self.y = y2;
            self.pm = self.cpm[j - 1];
            return;
        }
    }

    /// One own step; at the terminal, emit the band and start the next.
    #[inline(always)]
    fn step(&mut self, mv: &[Mv32], pieces: &[Piece], comps: &[(u32, u32, u32)]) {
        let (y, t, g) = (self.y, self.t, self.g);
        let r = &mv[t];
        self.own += 1;
        self.pm = self.pm.min((r.mend - y - 1).wrapping_add(g));
        self.cy.push(y.wrapping_sub(g));
        self.cp.push(t as u32);
        self.cpm.push(self.pm);
        self.cb.push(r.bl as u8);
        let y2 = y.wrapping_add(r.add);
        if r.bl > 0xff {
            self.c_is = y2.wrapping_sub(g);
            self.c_term = true;
            let len = self.cb.len();
            self.emit(len);
            self.start(mv, pieces, comps);
            return;
        }
        self.t = r.target as usize + usize::from(r.e[0] <= y2) + usize::from(r.e[1] <= y2) + usize::from(r.e[2] <= y2);
        self.y = y2;
    }
}

impl Fsim {
    /// K-lane interleaved prefix reuse (lanes = contiguous component ranges, equal rows).
    fn simulate_prk(&mut self) {
        if self.mends.len() != self.pieces.len() {
            self.mends.clear();
            self.mends.extend(self.pieces.iter().map(|p| p.end));
        }
        let tb0 = Instant::now();
        self.build_mv32();
        self.prb_build_ns += tb0.elapsed().as_nanos() as u64;
        let k = self.lanes.max(1);
        let total: u64 = self.comps.iter().map(|&(cs, ce, _)| u64::from(ce - cs)).sum();
        let mut lanes: Vec<PrLane> = (0..k).map(|_| PrLane::default()).collect();
        {
            let mut acc = 0u64;
            let mut li = 0usize;
            lanes[0].ci = 0;
            for (i, &(cs, ce, _)) in self.comps.iter().enumerate() {
                if li + 1 < k && acc * k as u64 >= total * (li as u64 + 1) {
                    lanes[li].ci_end = i;
                    li += 1;
                    lanes[li].ci = i;
                }
                acc += u64::from(ce - cs);
            }
            lanes[li].ci_end = self.comps.len();
            for l in lanes.iter_mut().skip(li + 1) {
                l.ci = self.comps.len();
                l.ci_end = self.comps.len();
            }
        }
        let (mv, pieces, comps) = (&self.mv32, &self.pieces, &self.comps);
        for l in lanes.iter_mut() {
            l.start(mv, pieces, comps);
        }
        if k == 4 {
            let [a, b, c, d] = &mut lanes[..] else { unreachable!() };
            while !(a.done && b.done && c.done && d.done) {
                if !a.done { a.step(mv, pieces, comps); }
                if !b.done { b.step(mv, pieces, comps); }
                if !c.done { c.step(mv, pieces, comps); }
                if !d.done { d.step(mv, pieces, comps); }
            }
        } else {
            let mut live = lanes.iter().filter(|l| !l.done).count();
            while live > 0 {
                live = 0;
                for l in lanes.iter_mut() {
                    if !l.done {
                        l.step(mv, pieces, comps);
                        live += usize::from(!l.done);
                    }
                }
            }
        }
        self.bdst.clear();
        self.bh.clear();
        self.bisucc.clear();
        self.btape.clear();
        self.blen.clear();
        self.tape.clear();
        for l in &lanes {
            let off = self.tape.len() as u32;
            self.tape.extend_from_slice(&l.tape);
            self.bdst.extend_from_slice(&l.bdst);
            self.bh.extend_from_slice(&l.bh);
            self.bisucc.extend_from_slice(&l.bisucc);
            self.btape.extend(l.btape.iter().map(|&o| o + off));
            self.blen.extend_from_slice(&l.blen);
            self.stats.steps += l.own;
            self.stats.scans += l.reused;
        }
        self.stats.long_bands += self.blen.iter().filter(|&&l| l > 16).count() as u64;
        self.stats.bands += self.bdst.len() as u64;
    }
}


impl Fsim {
    /// `prb` with branch-light emission: fixed-buffer path cache, 32-byte chunk word copies into a
    /// tape with slack, band records written by index into pre-sized arrays. PRB_MODE (profiling
    /// only, inexact): 1 = no tape copy, 2 = no tape copy and no band records.
    fn simulate_prb2(&mut self, m: u32) {
        if self.mends.len() != self.pieces.len() {
            self.mends.clear();
            self.mends.extend(self.pieces.iter().map(|p| p.end));
        }
        let tb0 = Instant::now();
        self.build_mv32();
        self.prb_build_ns += tb0.elapsed().as_nanos() as u64;
        let mode = self.prb_mode;
        let lit = self.prb_lit;
        let mut lits = 0u64;
        let mv = &self.mv32;
        let pieces = &self.pieces;
        let nbmax = m as usize + 1;
        for v in [&mut self.bdst, &mut self.bh, &mut self.bisucc, &mut self.btape, &mut self.blen] {
            v.clear();
            v.reserve(nbmax);
        }
        let cap = (self.n_rows as usize) + 64;
        if self.cbuf.len() < cap {
            self.cbuf.resize(cap, 0);
            self.cyb.resize(cap, 0);
            self.cpb.resize(cap, 0);
            self.cpmb.resize(cap, 0);
        }
        if self.tape.len() < 1 << 16 {
            self.tape.resize(1 << 16, 0);
        }
        let (cy, cp, cpm, cb) = (&mut self.cyb, &mut self.cpb, &mut self.cpmb, &mut self.cbuf);
        let tape = &mut self.tape;
        let (bdst, bh, bis, btp, bln) = (&mut self.bdst, &mut self.bh, &mut self.bisucc, &mut self.btape, &mut self.blen);
        let (mut own, mut reused, mut fresh, mut full) = (0u64, 0u64, 0u64, 0u64);
        let (mut clen, mut tlen, mut nb) = (0usize, 0usize, 0usize);
        let mut c_is = 0u32;
        let mut c_term = false;
        let mut x0 = 0u32;
        let mut gi = 0usize;
        let step = |t: usize, y: u32| -> (u32, usize) {
            let r = &mv[t];
            let y2 = y.wrapping_add(r.add);
            let t2 = r.target as usize + usize::from(r.e[0] <= y2) + usize::from(r.e[1] <= y2) + usize::from(r.e[2] <= y2);
            (y2, t2)
        };
        macro_rules! emit {
            ($x:expr, $h:expr, $cs:expr, $cd:expr, $g:expr) => {{
                if mode < 1 {
                    if tape.len() < tlen + clen + 64 {
                        let nl = (tape.len() * 2).max(tlen + clen + 64);
                        tape.resize(nl, 0);
                    }
                    let mut k = 0;
                    while k < clen {
                        tape[tlen + k..tlen + k + 32].copy_from_slice(&cb[k..k + 32]);
                        k += 32;
                    }
                }
                if mode < 2 {
                    bdst.push($cd + ($x - $cs));
                    bh.push($h);
                    bis.push(c_is.wrapping_add($g));
                    btp.push(tlen as u32);
                    bln.push(clen as u32);
                    nb += 1;
                }
                tlen += clen;
            }};
        }
        for ci in 0..self.comps.len() {
            let (cs, ce, cd) = self.comps[ci];
            let mut x = cs;
            while x < ce {
                while pieces[gi].end <= x {
                    gi += 1;
                }
                if lit {
                    let r0 = &mv[gi];
                    if r0.bl > 0xff {
                        // literal band: the first piece lands in R, so the band is one overlap of the
                        // R-block with that piece (original-piece margin); no cache, no reuse search
                        lits += 1;
                        own += 1;
                        let h = (ce - x).min(r0.mend - x);
                        if mode < 1 {
                            if tape.len() < tlen + 64 {
                                let nl = (tape.len() * 2).max(tlen + 64);
                                tape.resize(nl, 0);
                            }
                            tape[tlen] = r0.bl as u8;
                        }
                        if mode < 2 {
                            bdst.push(cd + (x - cs));
                            bh.push(h);
                            bis.push(x.wrapping_add(r0.add));
                            btp.push(tlen as u32);
                            bln.push(1);
                            nb += 1;
                        }
                        tlen += 1;
                        x += h;
                        continue;
                    }
                }
                let mut g = x.wrapping_sub(x0);
                let len = clen;
                let j = if len == 0 || cpm[0] < g { 0 } else { cpm[..len].partition_point(|&v| v >= g) };
                let (mut y, mut t);
                if j == 0 {
                    fresh += 1;
                    x0 = x;
                    g = 0;
                    clen = 0;
                    c_term = false;
                    y = x;
                    t = gi;
                } else if j == len && c_term {
                    full += 1;
                    reused += len as u64;
                    let h = (ce - x - 1).min(cpm[len - 1] - g) + 1;
                    emit!(x, h, cs, cd, g);
                    x += h;
                    continue;
                } else {
                    reused += j as u64;
                    clen = j;
                    c_term = false;
                    let yr = cy[j - 1].wrapping_add(g);
                    let mut tr = cp[j - 1] as usize;
                    while pieces[tr].end <= yr {
                        tr += 1;
                    }
                    (y, t) = step(tr, yr);
                }
                let mut pm = if clen == 0 { u32::MAX } else { cpm[clen - 1] };
                loop {
                    own += 1;
                    let r = &mv[t];
                    pm = pm.min((r.mend - y - 1).wrapping_add(g));
                    cy[clen] = y.wrapping_sub(g);
                    cp[clen] = t as u32;
                    cpm[clen] = pm;
                    cb[clen] = r.bl as u8;
                    clen += 1;
                    if r.bl > 0xff {
                        c_is = y.wrapping_add(r.add).wrapping_sub(g);
                        c_term = true;
                        break;
                    }
                    (y, t) = step(t, y);
                }
                let h = (ce - x - 1).min(pm - g) + 1;
                emit!(x, h, cs, cd, g);
                x += h;
            }
        }
        let _ = tlen; // the tape keeps its grown length (slack); bands address it by offset
        self.stats.steps += own;
        self.stats.scans += reused;
        self.stats.long_bands += self.blen.iter().filter(|&&l| l > 16).count() as u64;
        self.stats.bands += nb as u64;
        self.pr_fresh += fresh;
        self.pr_full += full;
        self.pr_lits += lits;
    }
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
        "bal1" => Box::new(Fsim { lanes: 1, ms: true, bal: true, ..Fsim::default() }),
        "pr" => Box::new(Fsim { lanes: 1, pr: true, ..Fsim::default() }),
        "prbal" => Box::new(Fsim { lanes: 1, pr: true, bal: true, ..Fsim::default() }),
        "prb" => Box::new(Fsim { lanes: 1, pr: true, prb: true, bal: true, ..Fsim::default() }),
        "prk4" => Box::new(Fsim { lanes: 4, pr: true, prk: true, bal: true, ..Fsim::default() }),
        "prb2" => Box::new(Fsim { lanes: 1, pr: true, prb2: true, bal: true, ..Fsim::default() }),
        "prb3" => Box::new(Fsim { lanes: 1, pr: true, prb2: true, prb_lit: true, bal: true, ..Fsim::default() }),
        "prk8" => Box::new(Fsim { lanes: 8, pr: true, prk: true, bal: true, ..Fsim::default() }),
        "bal8" => Box::new(Fsim { lanes: 8, ms: true, bal: true, ..Fsim::default() }),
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
    let (mv, ms, bal, pr) = (kind == "mv", kind == "ms" || kind == "bal", kind == "bal" || kind == "prbal" || kind == "prb", kind == "pr" || kind == "prbal" || kind == "prb");
    let prb = kind == "prb";
    let prk = kind == "prk";
    let prb_lit = kind == "prb3";
    let prb2 = kind == "prb2" || prb_lit;
    let prb_mode: u8 = std::env::var("PRB_MODE").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    let (bal, pr) = (bal || prk || prb2, pr || prk || prb2);
    use mibz2::ideal::construction as ic;
    let k = Kernels::detect();
    let blocks = load(path, costs, k);
    let mut open = OpenCells::default();
    let floor_k: usize = std::env::var("FLOOR_K").ok().map_or(0, |v| v.parse().unwrap());
    let simd_floor = std::env::var("FLOOR_SIMD").is_ok();
    let kt_floor = std::env::var("FLOOR_KT").is_ok();
    let pr_lin = std::env::var("PR_LIN").is_ok();
    let mut f = Fsim { lanes, mv, ms, bal, pr, prb, prb2, prb_mode, prb_lit, prk, pr_lin, floor_k, simd_floor, kt_floor, ..Fsim::default() };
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
            if round == 0 && f.prb_mode == 0 {
                assert!(a == b, "block {} differs from Open", blk.id);
            }
        }
        let st = ic::take_phase_stats();
        let s = f.stats;
        eprintln!("A sub-stages ns: pass1 {} pass2 {} sort+pieces {} idx {} | recs {} | per rec pass1 {:.2} pass2 {:.2}", s.sub[0], s.sub[1], s.sub[2], s.sub[3], s.recs, s.sub[0] as f64 / s.recs as f64, s.sub[1] as f64 / s.recs as f64);
        if f.pr {
            eprintln!("prefix reuse: own lookups {} (incl. terminal), reused entries {}, fresh bands {}, fully reused bands {}, bands {}; own/(steps+bands of P8 = 12,072,613) = {:.4}; mv32 build ns {}; literal fast-path bands {}", s.steps, s.scans, f.pr_fresh, f.pr_full, s.bands, s.steps as f64 / 12_072_613.0, f.prb_build_ns, f.pr_lits);
            f.pr_lits = 0;
            f.prb_build_ns = 0;
            f.pr_fresh = 0;
            f.pr_full = 0;
        }
        if f.simd_floor {
            let o = f.simd_out;
            let ok = o.sum_dr == f.simd_ref[0] && o.sum_is == f.simd_ref[1] && o.sum_b == f.simd_ref[2] && o.lookups == f.simd_ref[3];
            eprintln!("simd16 floor: {} lookups in {} ns = {:.3} ns/lookup; bands {}; sums match scalar: {} (dr {} vs {}, is {} vs {}, bytes {} vs {}, lookups vs words {} vs {})", o.lookups, f.simd_ns, f.simd_ns as f64 / o.lookups.max(1) as f64, o.bands, ok, o.sum_dr, f.simd_ref[0], o.sum_is, f.simd_ref[1], o.sum_b, f.simd_ref[2], o.lookups, f.simd_ref[3]);
            f.simd_out = simd::Out::default();
            f.simd_ref = [0; 4];
            f.simd_ns = 0;
        }
        if f.kt_floor {
            let o = f.kt_out;
            let ok = o.sum_dr == f.kt_ref[0] && o.sum_is == f.kt_ref[1] && o.sum_b == f.kt_ref[2] && o.lookups == f.kt_ref[3];
            eprintln!("kt16 floor (gather-free): {} lookups in {} ns = {:.3} ns/lookup; record build {} ns; bands {}; blocks skipped (u16 limits) {}; sums match scalar: {} (dr {} vs {}, is {} vs {}, bytes {} vs {}, lookups {} vs {})", o.lookups, f.kt_ns, f.kt_ns as f64 / o.lookups.max(1) as f64, f.kt_build_ns, o.bands, f.kt_skip, ok, o.sum_dr, f.kt_ref[0], o.sum_is, f.kt_ref[1], o.sum_b, f.kt_ref[2], o.lookups, f.kt_ref[3]);
            f.kt_out = simd::Out::default();
            f.kt_ref = [0; 4];
            f.kt_ns = 0;
            f.kt_build_ns = 0;
            f.kt_skip = 0;
        }
        if f.bal {
            eprintln!("balance: {} ns total, rounds {}, pieces {} -> {} ({:.3}x)", f.bal_ns, f.bal_rounds, f.bal_pieces0, f.bal_pieces1, f.bal_pieces1 as f64 / f.bal_pieces0.max(1) as f64);
            f.bal_ns = 0;
            f.bal_rounds = 0;
            f.bal_pieces0 = 0;
            f.bal_pieces1 = 0;
        }
        if f.ms {
            let tot: u64 = f.scanh.iter().sum();
            let mut cum = 0u64;
            let mut line = String::from("scan hist (cum frac):");
            for (i, &c) in f.scanh.iter().enumerate() {
                cum += c;
                if [0usize, 1, 2, 3, 4, 7, 15, 31, 63].contains(&i) {
                    line += &format!(" <={i}:{:.4}", cum as f64 / tot.max(1) as f64);
                }
            }
            eprintln!("{line}");
            f.scanh.iter_mut().for_each(|c| *c = 0);
        }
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


/// `hop`: VM calibration of the MLP random hop (rand_hop_mlp_open_l2 analogue): K independent pointer
/// chases over one random cyclic permutation of S u32 entries (S*4 bytes), ns per hop.
fn hop() {
    for &bytes in &[32usize << 10, 128 << 10, 256 << 10, 1 << 20, 4 << 20] {
        let s = bytes / 4;
        // random cyclic permutation (Sattolo) with a fixed LCG
        let mut perm: Vec<u32> = (0..s as u32).collect();
        let mut st = 0x9E3779B97F4A7C15u64;
        for i in (1..s).rev() {
            st = st.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let j = ((st >> 33) as usize) % i;
            perm.swap(i, j);
        }
        let mut next = vec![0u32; s];
        for i in 0..s {
            next[perm[i] as usize] = perm[(i + 1) % s];
        }
        let mut line = String::new();
        for &k in &[1usize, 4, 8, 12, 16, 32] {
            let hops = 8_000_000usize;
            let per = hops / k;
            let mut cur: Vec<u32> = (0..k).map(|l| ((l * s) / k) as u32).collect();
            let t = Instant::now();
            for _ in 0..per {
                for c in cur.iter_mut() {
                    *c = next[*c as usize];
                }
            }
            let ns = t.elapsed().as_nanos() as f64 / (per * k) as f64;
            black_box(&cur);
            line += &format!(" K={k}:{ns:.2}");
        }
        println!("table {} KiB:{}", bytes >> 10, line);
    }
}

/// P11.2: realised F2 consumer K. LZ77 records (len, dist; dist 0 = literal) decoded by a wildcopy loop:
/// 32-B chunks when dist >= 32, 16-B when dist >= 16, forward bytes otherwise (overlap = LZ semantics).
/// Chunks may run up to 31 bytes past the phrase end; those bytes are ahead of the write position and are
/// rewritten before any later source reads them; the buffer carries 64 B of padding.
fn lz_decode(rec: &[[u32; 2]], lit: &[u8], n: usize, out: &mut Vec<u8>) {
    out.clear();
    out.resize(n + 64, 0);
    let (mut pos, mut li) = (0usize, 0usize);
    for r in rec {
        let (l, d) = (r[0] as usize, r[1] as usize);
        if d == 0 {
            out[pos] = lit[li];
            li += 1;
            pos += 1;
            continue;
        }
        let s = pos - d;
        if d >= 32 {
            let mut k = 0;
            while k < l {
                let (a, b) = out.split_at_mut(pos + k);
                b[..32].copy_from_slice(&a[s + k..s + k + 32]);
                k += 32;
            }
        } else if d >= 16 {
            let mut k = 0;
            while k < l {
                let (a, b) = out.split_at_mut(pos + k);
                b[..16].copy_from_slice(&a[s + k..s + k + 16]);
                k += 16;
            }
        } else {
            for k in 0..l {
                out[pos + k] = out[s + k];
            }
        }
        pos += l;
    }
    assert!(pos == n && li == lit.len());
    out.truncate(n);
}

/// P11.2 variant: predictable fast path for the dominant class (copy <= 16 B with dist >= 16: one 16-B wildcopy),
/// then a 32-B wildcopy loop for dist >= 32, a 16-B loop for dist >= 16, and an LZ-overlap path (dist < 16:
/// replicate the period with 8-B steps once 8 bytes exist, bytes below that).
fn lz_decode2(rec: &[[u32; 2]], lit: &[u8], n: usize, out: &mut Vec<u8>, v3: bool) {
    out.clear();
    out.resize(n + 64, 0);
    let (mut pos, mut li) = (0usize, 0usize);
    for r in rec {
        let (l, d) = (r[0] as usize, r[1] as usize);
        if v3 && l <= 8 && d >= 8 {
            let (a, b) = out.split_at_mut(pos);
            b[..8].copy_from_slice(&a[pos - d..pos - d + 8]);
            pos += l;
            continue;
        }
        if !v3 && l <= 16 && d >= 16 {
            let (a, b) = out.split_at_mut(pos);
            b[..16].copy_from_slice(&a[pos - d..pos - d + 16]);
            pos += l;
            continue;
        }
        if d == 0 {
            out[pos] = lit[li];
            li += 1;
            pos += 1;
            continue;
        }
        let s = pos - d;
        if d >= 32 {
            let mut k = 0;
            while k < l {
                let (a, b) = out.split_at_mut(pos + k);
                b[..32].copy_from_slice(&a[s + k..s + k + 32]);
                k += 32;
            }
        } else if d >= 16 {
            let mut k = 0;
            while k < l {
                let (a, b) = out.split_at_mut(pos + k);
                b[..16].copy_from_slice(&a[s + k..s + k + 16]);
                k += 16;
            }
        } else if d >= 8 {
            let mut k = 0;
            while k < l {
                let (a, b) = out.split_at_mut(pos + k);
                b[..8].copy_from_slice(&a[s + k..s + k + 8]);
                k += 8;
            }
        } else {
            for k in 0..l {
                out[pos + k] = out[s + k];
            }
        }
        pos += l;
    }
    assert!(pos == n && li == lit.len());
    out.truncate(n);
}

fn calib_ghz() -> f64 {
    // dependent chain: 4 x (imul 3 + rol 1) = 16 cycles per iteration
    let mut x: u64 = black_box(0x1234_5678_9abc_def1);
    let iters = 50_000_000u64;
    let t = Instant::now();
    for _ in 0..iters {
        x = x.wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(7);
        x = x.wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(7);
        x = x.wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(7);
        x = x.wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(7);
    }
    black_box(x);
    (iters * 16) as f64 / t.elapsed().as_nanos() as f64
}

fn lzk(path: &str, costs: &str, dir: &str, rounds: usize) {
    let k = Kernels::detect();
    let blocks = load(path, costs, k);
    let mut open = OpenCells::default();
    let mut recs: Vec<(Vec<[u32; 2]>, Vec<u8>)> = Vec::new();
    let (mut z, mut lits, mut bytes_far, mut far, mut mid, mut short, mut ovl, mut fast) = (0u64, 0u64, 0u64, 0u64, 0u64, 0u64, 0u64, 0u64);
    let v3 = env::var("LZ_V3").is_ok();
    let v2 = env::var("LZ_V2").is_ok() || v3;
    for blk in &blocks {
        let raw = fs::read(format!("{dir}/{}.rec", blk.id)).unwrap();
        let rec: Vec<[u32; 2]> = raw.chunks_exact(8).map(|c| [u32::from_le_bytes(c[0..4].try_into().unwrap()), u32::from_le_bytes(c[4..8].try_into().unwrap())]).collect();
        let lit = fs::read(format!("{dir}/{}.lit", blk.id)).unwrap();
        for r in &rec {
            z += 1;
            if r[1] == 0 {
                lits += 1;
            } else if r[1] > 256 * 1024 {
                far += 1;
                bytes_far += u64::from(r[0]);
            } else if r[1] > 32 * 1024 {
                mid += 1;
            }
            if r[1] != 0 && r[0] <= 16 {
                short += 1;
            }
            if r[1] != 0 && r[1] < 16 {
                ovl += 1;
            }
            if r[1] != 0 && r[0] <= 16 && r[1] >= 16 {
                fast += 1;
            }
        }
        recs.push((rec, lit));
    }
    let ghz = calib_ghz();
    eprintln!("variant {}; records {z} literals {lits} copies<=16B {short} (fast path {fast}), dist<16 {ovl}; source dist >256KiB {far} ({bytes_far} B), 32K-256K {mid}; calibrated core clock {ghz:.3} GHz", if v3 { "lz_decode2 v3 (8-B fast path)" } else if v2 { "lz_decode2 (16-B fast path)" } else { "lz_decode" });
    let (mut a, mut b, mut post) = (Vec::new(), Vec::new(), Vec::new());
    println!("round,blocks,open_ns,lz_ns,settle_ns,lz_over_open,lz_ns_per_rec,lz_cyc_per_rec,settle_ns_per_byte");
    for round in 0..rounds {
        let (mut to, mut tl, mut ts, mut nb) = (0u64, 0u64, 0u64, 0u64);
        for (i, blk) in blocks.iter().enumerate() {
            let (rec, lit) = &recs[i];
            let flip = (i + round) % 2 == 1;
            for arm in 0..2 {
                if (arm == 0) == flip {
                    let t = Instant::now();
                    if v2 {
                        lz_decode2(rec, lit, blk.n, &mut b, v3);
                    } else {
                        lz_decode(rec, lit, blk.n, &mut b);
                    }
                    black_box(&b);
                    tl += t.elapsed().as_nanos() as u64;
                    let t = Instant::now();
                    post.clear();
                    rle::unrle(&b, &mut post, k).unwrap();
                    let c = crc::crc32(&post, k);
                    black_box(c);
                    ts += t.elapsed().as_nanos() as u64;
                    if round == 0 {
                        assert_eq!(c, blk.crc, "block {} CRC", blk.id);
                    }
                    nb += post.len() as u64;
                } else {
                    let t = Instant::now();
                    assert!(open.invert_runs(&blk.r, blk.n, blk.p, &mut a, k));
                    black_box(&a);
                    to += t.elapsed().as_nanos() as u64;
                }
            }
            if round == 0 {
                assert!(a == b, "block {} consumer differs from Open", blk.id);
            }
        }
        println!("{round},{},{to},{tl},{ts},{:.4},{:.3},{:.2},{:.4}", blocks.len(), tl as f64 / to as f64, tl as f64 / z as f64, tl as f64 * ghz / z as f64, ts as f64 / nb as f64);
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let costs = env::var("BLOCK_COSTS").unwrap_or_else(|_| "../../cost-map/results/block-costs.tsv".into());
    let name = args.get(3).map_or("plain", |s| s.as_str());
    match args.get(1).map(|s| s.as_str()) {
        Some("check") => check(&args[2], &costs, name, args.get(4).map_or(usize::MAX, |s| s.parse().unwrap())),
        Some("time") => time(&args[2], &costs, name, args.get(4).map_or(11, |s| s.parse().unwrap())),
        Some("hop") => hop(),
        Some("lz") => lzk(&args[2], &costs, &args[3], args.get(4).map_or(5, |s| s.parse().unwrap())),
        Some("stage") => stage(&args[2], &costs, args.get(3).map_or(5, |s| s.parse().unwrap()), args.get(4).map_or(1, |s| s.parse().unwrap()), args.get(5).map_or("idx", |s| s.as_str())),
        _ => eprintln!("usage: check CORPUS [CAND] [LIMIT] | time CORPUS [CAND] [ROUNDS] | stage CORPUS [ROUNDS]"),
    }
}
