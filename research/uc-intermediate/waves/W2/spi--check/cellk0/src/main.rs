//! E1 kernels for an exact separator-parse inversion (SPI) constructor whose cell events run at sequential prices.
//!
//! Input per block (what the front has): the maximal L runs in row order (len, byte) and the primary row p.
//! T is read only by `check` (never by a constructor). X = {x : L[x] = ','} u {p}.
//! Output: final pieces of Psi_X (domain X-rank, image X-rank, width, word id) plus the word bytes, exactly.
//!
//! Run table (lfst order t, i.e. runs grouped by byte, each byte's runs in row order; F-intervals tile [0, n)):
//!   rec[t] = { lfst: F-row start, tgt: k0 << 8 | bucket(k0) | F_SLOW, d: st_t - lfst_t (wrapping) }
//!   k0 = the F-run containing st_t (row start of L-run t). For ',' runs d = xb_t - lfst_t (xb = X-rank of st_t).
//! A cell is (q hint, absolute F-row y, width w, origin X-rank): rows [y, y+w) inside one F-bucket, read F[y],
//! image rows [y + d_q, ...). The F-run holding y is found from the hint by a branchless 4-window over lfst.
//!
//! Stages (each `#[inline(never)]`, so Cachegrind attributes Ir and misses per function):
//!   pre_hist   P1 histogram over runs in row order (rows and runs per byte) -> C, segment starts S
//!   pre_scat   P3 per-byte run lists in rank order: rec[t].lfst                 (256-stream append)
//!   pre_merge  P4 two-pointer merge of the L tiling (row order) against the F tiling (lfst order):
//!              rec[t].tgt, rec[t].d, initial cells (the ',' L-runs as F-rows, and p), one sequential pass
//!   ii_*   schedule (ii): 256 per-F-bucket FIFO queues drained in rounds; record access local to the bucket's
//!          run segment; children appended to target-bucket queues; trie nodes stamped per (group, target
//!          byte); words grown in place in a lineage arena (first child extends, later children copy)
//!   iii_*  schedule (iii): depth-first over the prefix trie; a group's sorted cells give its children
//!          contiguously by target byte (no scatter, no node table); words from a path stack; record access
//!          random over the whole table (the control)
//!   i_*    schedule (i): level-synchronous; each level sorted by F-row so record access is monotone; the
//!          next level is re-sorted by a byte-directed merge over an r-bit run bitmap (no comparisons);
//!          trie nodes by a (parent node, byte) stamp table indexed by parent id (random)
use std::fs;
use std::io::Write;

const COMMA: u8 = b',';
const F_SLOW: u32 = 1 << 31; // L-run straddles an F-bucket boundary in row space, or holds p (p extra)
const QMASK: u32 = 0x7F_FFFF; // k0 field (23 bits) after >> 8
const CAP0: u32 = 6; // initial lineage capacity 64 B (log2)
const MAXD: usize = 4096; // depth guard (fallback above)
const PADR: usize = 8; // sentinel records past the end (lfst = u32::MAX)
// entry points: a thick L-run (len > G) gets one sampled F-run hint per G rows of its L-interval
#[cfg(not(any(feature = "g32", feature = "g64", feature = "g0")))]
const LOG_G: u32 = 4;
#[cfg(feature = "g32")]
const LOG_G: u32 = 5;
#[cfg(feature = "g64")]
const LOG_G: u32 = 6;
#[cfg(feature = "g0")]
const LOG_G: u32 = 31; // no entry points (W2 first cut)

#[cfg(feature = "stats")]
macro_rules! st {
    ($s:expr, $f:ident, $v:expr) => {
        $s.$f += $v as u64
    };
}
#[cfg(not(feature = "stats"))]
macro_rules! st {
    ($s:expr, $f:ident, $v:expr) => {{
        let _ = &$s;
    }};
}

#[inline(always)]
fn g<T: Copy>(a: &[T], i: usize) -> T {
    #[cfg(feature = "unchecked")]
    unsafe {
        *a.get_unchecked(i)
    }
    #[cfg(not(feature = "unchecked"))]
    {
        a[i]
    }
}
#[inline(always)]
fn gm<T>(a: &mut [T], i: usize) -> &mut T {
    #[cfg(feature = "unchecked")]
    unsafe {
        a.get_unchecked_mut(i)
    }
    #[cfg(not(feature = "unchecked"))]
    {
        &mut a[i]
    }
}

#[derive(Default, Clone, Debug)]
struct Stats {
    init_cells: u64,
    ev_nonfinal: u64,
    ev_final: u64,
    pushes: u64,
    skip_iters: u64,
    skip_windows: u64,
    slow: u64,
    nodes: u64,
    copies: u64,
    copy_bytes: u64,
    relocs: u64,
    rounds: u64,
    drains: u64,
    max_inflight: u64,
    arena_top: u64,
    words: u64,
    word_bytes: u64,
    pieces: u64,
    levels: u64,
    bitmap_words: u64,
    stack_moves: u64,
    maxdepth: u64,
    max_cells: u64,
}

#[derive(Clone, Copy, Default)]
#[repr(C)]
struct Rec {
    lfst: u32,
    tgt: u32,
    d: u32,
    sub: u32, // index of entry point k = 1 minus 1 (so entry k is sub_arr[sub + k - 1]); 0 = dummy for thin runs
}

#[derive(Clone, Copy, Default)]
#[repr(C)]
struct Init {
    q: u32,
    y: u32,
    w: u32,
    org: u32,
    cb: u32,
}

/// cell of schedule (ii): hint q, F-row y, width w, origin X-rank, group id, lineage buffer, depth | cap << 24
#[derive(Clone, Copy, Default)]
#[repr(C)]
struct Cell {
    q: u32,
    y: u32,
    w: u32,
    org: u32,
    gid: u32,
    buf: u32,
    dc: u32,
    _pad: u32,
}

/// cell of schedules (iii) and (i)
#[derive(Clone, Copy, Default)]
#[repr(C)]
struct Cell16 {
    q: u32,
    y: u32,
    w: u32,
    org: u32,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
#[repr(C)]
struct Piece {
    dom: u32,
    img: u32,
    w: u32,
    wid: u32,
}

#[derive(Clone, Copy, Default, Debug)]
struct Word {
    off: u32,
    len: u32,
}

struct Pre {
    nr: usize,
    n: u32,
    rec: Vec<Rec>,
    seg: [u32; 257],
    cst: [u32; 257],
    tp: u32,
    p: u32,
    p_extra: bool,
    xrank_p: u32,
    v: u32,
    init: Vec<Init>,
    sub_arr: Vec<u32>,
    sseg: [u32; 257],
    // L-order byte of each run (needed only by schedule (i)'s merge; written by pre_merge only when asked)
    lord: Vec<u32>,
}

impl Pre {
    fn new(cap_runs: usize) -> Pre {
        Pre {
            nr: 0,
            n: 0,
            rec: vec![Rec::default(); cap_runs + PADR],
            seg: [0; 257],
            cst: [0; 257],
            tp: u32::MAX,
            p: 0,
            p_extra: false,
            xrank_p: 0,
            v: 0,
            init: Vec::with_capacity(cap_runs),
            sub_arr: vec![0; 1 << 20],
            sseg: [0; 257],
            lord: vec![0; cap_runs + PADR],
        }
    }
}

struct Block {
    id: usize,
    n: usize,
    p: usize,
    t: Vec<u8>,
    rlen: Vec<u32>,
    rbyte: Vec<u8>,
}

fn load(dir: &str, sset: &str, id: usize) -> Block {
    let man = fs::read_to_string(format!("{dir}/{sset}/manifest.tsv")).expect("manifest");
    let mut n = 0;
    let mut p = 0;
    for line in man.lines().skip(1) {
        let f: Vec<usize> = line.split('\t').map(|x| x.parse().unwrap()).collect();
        if f[0] == id {
            n = f[2];
            p = f[3];
        }
    }
    let l = fs::read(format!("{dir}/{sset}/b{id:04}.L")).expect("L");
    let t = fs::read(format!("{dir}/{sset}/b{id:04}.T")).expect("T");
    assert_eq!(l.len(), n);
    assert_eq!(t.len(), n);
    let mut rlen = Vec::new();
    let mut rbyte = Vec::new();
    let mut i = 0;
    while i < n {
        let b = l[i];
        let mut j = i + 1;
        while j < n && l[j] == b {
            j += 1;
        }
        rlen.push((j - i) as u32);
        rbyte.push(b);
        i = j;
    }
    Block { id, n, p, t, rlen, rbyte }
}

// ---------------------------------------------------------------------------------------------------------------
// preprocessing (shared by all schedules)
// ---------------------------------------------------------------------------------------------------------------

#[inline(never)]
fn pre_hist(rlen: &[u32], rbyte: &[u8], pre: &mut Pre) {
    let mut rows = [0u32; 256];
    let mut cnt = [0u32; 256];
    let mut sub = [0u32; 256];
    for j in 0..rlen.len() {
        let b = g(rbyte, j) as usize;
        let l = g(rlen, j);
        rows[b] += l;
        cnt[b] += 1;
        sub[b] += (l - 1) >> LOG_G;
    }
    pre.cst[0] = 0;
    pre.seg[0] = 0;
    pre.sseg[0] = 1;
    for b in 0..256 {
        pre.cst[b + 1] = pre.cst[b] + rows[b];
        pre.seg[b + 1] = pre.seg[b] + cnt[b];
        pre.sseg[b + 1] = pre.sseg[b] + sub[b];
    }
    pre.nr = rlen.len();
    pre.n = pre.cst[256];
}

#[inline(never)]
fn pre_scat(rlen: &[u32], rbyte: &[u8], pre: &mut Pre) {
    let mut cur = [0u32; 256];
    let mut pos = [0u32; 256];
    cur.copy_from_slice(&pre.seg[..256]);
    pos.copy_from_slice(&pre.cst[..256]);
    let rec = &mut pre.rec[..];
    for j in 0..rlen.len() {
        let b = g(rbyte, j) as usize;
        let t = cur[b] as usize;
        cur[b] = t as u32 + 1;
        gm(rec, t).lfst = pos[b];
        pos[b] += g(rlen, j);
    }
    let nr = pre.nr;
    for k in 0..PADR {
        rec[nr + k] = Rec { lfst: if k == 0 { pre.n } else { u32::MAX }, tgt: 0, d: 0, sub: 0 };
    }
}

#[inline(always)]
fn emit_init(init: &mut Vec<Init>, seg: &[u32; 257], cst: &[u32; 257], q: u32, st: u32, len: u32, org: u32, bq: usize) {
    // rows [st, st+len) as F-rows start in F-run q, bucket bq; split at F-bucket boundaries
    let end = st + len;
    let e1 = end.min(cst[bq + 1]);
    init.push(Init { q, y: st, w: e1 - st, org, cb: bq as u32 });
    let mut y = e1;
    let mut b = bq + 1;
    while y < end {
        while cst[b + 1] <= y {
            b += 1;
        }
        let e = end.min(cst[b + 1]);
        init.push(Init { q: seg[b], y, w: e - y, org: org + (y - st), cb: b as u32 });
        y = e;
        b += 1;
    }
}

#[inline(never)]
fn pre_merge(rlen: &[u32], rbyte: &[u8], p: u32, pre: &mut Pre, want_lord: bool) {
    let nr = rlen.len();
    let seg = pre.seg;
    let cst = pre.cst;
    let mut cur = [0u32; 256];
    cur.copy_from_slice(&seg[..256]);
    pre.init.clear();
    pre.tp = u32::MAX;
    pre.p_extra = false;
    let rec = &mut pre.rec[..nr + PADR];
    let mut st = 0u32;
    let mut q = 0usize;
    let mut fq_end = g(rec, 1).lfst;
    let mut bq = 0usize;
    while seg[bq + 1] as usize <= q {
        bq += 1;
    }
    let mut xr = 0u32;
    let mut pext = 0u32; // 1 once an extra p is behind st
    let mut scur = [0u32; 256];
    scur.copy_from_slice(&pre.sseg[..256]);
    if (pre.sseg[256] as usize) > pre.sub_arr.len() {
        pre.sub_arr.resize(pre.sseg[256] as usize, 0);
    }
    let sub_arr = &mut pre.sub_arr[..];
    for j in 0..nr {
        let b = g(rbyte, j) as usize;
        let len = g(rlen, j);
        let t = cur[b] as usize;
        cur[b] = t as u32 + 1;
        if want_lord {
            *gm(&mut pre.lord, j) = t as u32;
        }
        while fq_end <= st {
            q += 1;
            fq_end = g(rec, q + 1).lfst;
        }
        while seg[bq + 1] as usize <= q {
            bq += 1;
        }
        let end = st + len;
        let mut flag = if end > cst[bq + 1] { F_SLOW } else { 0 };
        if st <= p && p < end {
            if b as u8 != COMMA {
                pre.p_extra = true;
                flag = F_SLOW;
                pre.tp = t as u32;
                pre.xrank_p = xr;
                let mut pq = q;
                while g(rec, pq + 1).lfst <= p {
                    pq += 1;
                }
                let mut pb = bq;
                while seg[pb + 1] as usize <= pq {
                    pb += 1;
                }
                pre.init.push(Init { q: pq as u32, y: p, w: 1, org: xr, cb: pb as u32 });
                pext = 1;
            } else {
                pre.xrank_p = xr + (p - st);
            }
        }
        let lf = g(rec, t).lfst;
        let mut sb = 0u32;
        if len > (1u32 << LOG_G) {
            // entry points k = 1.. at rows st + kG (F-run holding each), sequential over this run's F-runs
            sb = scur[b];
            let mut k = sb as usize;
            let mut yk = st + (1u32 << LOG_G);
            let mut qq = q;
            while yk < end {
                while g(rec, qq + 1).lfst <= yk {
                    qq += 1;
                }
                *gm(sub_arr, k) = qq as u32;
                k += 1;
                yk += 1u32 << LOG_G;
            }
            scur[b] = k as u32;
            sb -= 1;
        }
        let r = gm(rec, t);
        r.sub = sb;
        r.tgt = ((q as u32) << 8) | bq as u32 | flag;
        if b as u8 == COMMA {
            let xb = xr + pext;
            r.d = xb.wrapping_sub(lf);
            emit_init(&mut pre.init, &seg, &cst, q as u32, st, len, xb, bq);
            xr += len;
        } else {
            r.d = st.wrapping_sub(lf);
        }
        st = end;
    }
    pre.p = p;
    pre.v = xr + pre.p_extra as u32;
}

fn run_pre(blk: &Block, pre: &mut Pre, want_lord: bool) {
    pre_hist(&blk.rlen, &blk.rbyte, pre);
    pre_scat(&blk.rlen, &blk.rbyte, pre);
    pre_merge(&blk.rlen, &blk.rbyte, blk.p as u32, pre, want_lord);
}

/// hint for the child of a piece at F-row y in run r: k0 for the first G rows of the run, else the entry point
#[inline(always)]
fn hint(sub_arr: &[u32], r: Rec, y: u32) -> u32 {
    let k = y.wrapping_sub(r.lfst) >> LOG_G;
    let e = g(sub_arr, (r.sub + k) as usize);
    let k0 = (r.tgt >> 8) & QMASK;
    if k == 0 {
        k0
    } else {
        e
    }
}

/// F-run holding row y, from a hint q <= that run (lfst increasing; sentinels past the end)
#[inline(always)]
fn locate(rec: &[Rec], mut q: usize, y: u32, s: &mut Stats) -> usize {
    loop {
        let c = (g(rec, q + 1).lfst <= y) as usize
            + (g(rec, q + 2).lfst <= y) as usize
            + (g(rec, q + 3).lfst <= y) as usize
            + (g(rec, q + 4).lfst <= y) as usize;
        st!(s, skip_iters, c);
        st!(s, skip_windows, 1);
        q += c;
        if c < 4 {
            return q;
        }
    }
}

/// Split the image rows [img, img+w) of a piece read in a flagged F-run (straddle and/or p) into parts:
/// (bucket, hint, row, width, origin, is_p_final)
#[inline(never)]
fn slow_parts(pre: &Pre, r: Rec, t: u32, y0: u32, w: u32, org: u32, out: &mut Vec<(u32, u32, u32, u32, u32, bool)>) {
    out.clear();
    let q2 = (r.tgt >> 8) & QMASK;
    let cb0 = (r.tgt & 255) as usize;
    let img = y0.wrapping_add(r.d);
    let end = img + w;
    let mut y = img;
    let mut b = cb0;
    while y < end {
        while pre.cst[b + 1] <= y {
            b += 1;
        }
        let mut e = end.min(pre.cst[b + 1]);
        if pre.p_extra && t == pre.tp {
            let p = pre.p;
            if y == p {
                out.push((0, 0, 0, 1, org + (y - img), true));
                y += 1;
                continue;
            }
            if y < p && p < e {
                e = p;
            }
        }
        let h = if b == cb0 { let _ = q2; hint(&pre.sub_arr, r, y0) } else { pre.seg[b] };
        out.push((b as u32, h, y, e - y, org + (y - img), false));
        y = e;
    }
}

// ---------------------------------------------------------------------------------------------------------------
// schedule (ii): bucket-grouped worklist
// ---------------------------------------------------------------------------------------------------------------

const CH: u32 = 16; // cells per queue chunk (512 B)
const NONE: u32 = u32::MAX;

/// 256 FIFO queues over one pool of CH-cell chunks; freed chunks are reused LIFO (hot)
struct Pool {
    cells: Vec<Cell>,
    nxt: Vec<u32>,
    free: Vec<u32>,
    nchunks: u32,
    head: [u32; 256],
    hpos: [u32; 256],
    tail: [u32; 256],
    tpos: [u32; 256],
}

impl Pool {
    fn new() -> Pool {
        let cap = 1 << 14;
        Pool { cells: vec![Cell::default(); (cap * CH) as usize], nxt: vec![NONE; cap as usize], free: Vec::with_capacity(cap as usize), nchunks: 0, head: [NONE; 256], hpos: [0; 256], tail: [NONE; 256], tpos: [0; 256] }
    }
    fn reset(&mut self) {
        self.free.clear();
        self.nchunks = 0;
        self.head = [NONE; 256];
        self.tail = [NONE; 256];
    }
    #[inline(always)]
    fn alloc(&mut self) -> Result<u32, ()> {
        if let Some(c) = self.free.pop() {
            return Ok(c);
        }
        let c = self.nchunks;
        if c as usize >= self.nxt.len() {
            return Err(());
        }
        self.nchunks += 1;
        Ok(c)
    }
    #[inline(always)]
    fn push(&mut self, cb: usize, cell: Cell) -> Result<(), ()> {
        let mut t = self.tail[cb];
        let mut p = self.tpos[cb];
        if p == CH || t == NONE {
            let n = self.alloc()?;
            if t == NONE {
                self.head[cb] = n;
                self.hpos[cb] = 0;
            } else {
                *gm(&mut self.nxt, t as usize) = n;
            }
            t = n;
            p = 0;
            self.tail[cb] = n;
        }
        *gm(&mut self.cells, (t * CH + p) as usize) = cell;
        self.tpos[cb] = p + 1;
        Ok(())
    }
    /// next cell of queue c, freeing exhausted chunks
    #[inline(always)]
    fn pop(&mut self, c: usize) -> Option<Cell> {
        loop {
            let h = self.head[c];
            if h == NONE {
                return None;
            }
            let end = if h == self.tail[c] { self.tpos[c] } else { CH };
            let hp = self.hpos[c];
            if hp < end {
                self.hpos[c] = hp + 1;
                return Some(g(&self.cells, (h * CH + hp) as usize));
            }
            if h == self.tail[c] {
                self.free.push(h);
                self.head[c] = NONE;
                self.tail[c] = NONE;
                return None;
            }
            let nx = g(&self.nxt, h as usize);
            self.free.push(h);
            self.head[c] = nx;
            self.hpos[c] = 0;
        }
    }
    fn len_total(&self) -> u64 {
        (self.nchunks as u64 - self.free.len() as u64) * CH as u64
    }
}

struct Ii {
    q: Pool,
    stamp_g: [u32; 256],
    stamp_c: [(u32, u32, u32); 256],
    arena: Vec<u8>,
    top: u32,
    next_gid: u32,
    pieces: Vec<Piece>,
    words: Vec<Word>,
    parts: Vec<(u32, u32, u32, u32, u32, bool)>,
    s: Stats,
}

impl Ii {
    fn new() -> Ii {
        Ii {
            q: Pool::new(),
            stamp_g: [u32::MAX; 256],
            stamp_c: [(0, 0, 0); 256],
            arena: vec![0u8; 4 << 20],
            top: 0,
            next_gid: 1,
            pieces: Vec::with_capacity(1 << 16),
            words: Vec::with_capacity(1 << 14),
            parts: Vec::with_capacity(64),
            s: Stats::default(),
        }
    }
}

/// child node of group (gid, gbuf, gdc) for target byte cb: stamp hit, or allocate (first child extends the
/// lineage buffer in place, later children copy the parent prefix into a fresh buffer)
#[inline(always)]
fn ii_child(
    stamp_g: &mut [u32; 256],
    stamp_c: &mut [(u32, u32, u32); 256],
    arena: &mut [u8],
    top: &mut u32,
    next_gid: &mut u32,
    first_done: &mut bool,
    gid: u32,
    gbuf: u32,
    gdc: u32,
    cb: usize,
    s: &mut Stats,
) -> Result<(u32, u32, u32), ()> {
    if stamp_g[cb] == gid {
        return Ok(stamp_c[cb]);
    }
    stamp_g[cb] = gid;
    let cgid = *next_gid;
    *next_gid += 1;
    st!(s, nodes, 1);
    let d = gdc & 0xFF_FFFF;
    let capl = gdc >> 24;
    let (buf, ncap) = if !*first_done && d < (1u32 << capl) { (gbuf, capl) } else { ii_newbuf(arena, top, first_done, gbuf, d, s)? };
    *first_done = true;
    *gm(arena, (buf + d) as usize) = cb as u8;
    let ch = (cgid, buf, (d + 1) | (ncap << 24));
    stamp_c[cb] = ch;
    Ok(ch)
}

#[inline(never)]
fn ii_newbuf(arena: &mut [u8], top: &mut u32, first_done: &mut bool, gbuf: u32, d: u32, s: &mut Stats) -> Result<(u32, u32), ()> {
    let mut nc = CAP0;
    while (1u32 << nc) < d + 1 {
        nc += 1;
    }
    if *first_done {
        st!(s, copies, 1);
    } else {
        st!(s, relocs, 1);
    }
    st!(s, copy_bytes, d);
    let buf = *top;
    let ntop = buf as usize + (1usize << nc);
    if ntop > arena.len() || (d as usize) > MAXD {
        return Err(());
    }
    *top = ntop as u32;
    arena.copy_within(gbuf as usize..(gbuf + d) as usize, buf as usize);
    Ok((buf, nc))
}

#[inline(never)]
fn ii_run(pre: &Pre, st: &mut Ii) -> Result<(), ()> {
    let rec = &pre.rec[..pre.nr + PADR];
    st.q.reset();
    st.pieces.clear();
    st.words.clear();
    st.stamp_g = [u32::MAX; 256];
    st.top = 1 << CAP0; // root lineage buffer at [0, 64)
    st.next_gid = 1;
    let mut s = Stats::default();
    {
        let mut first_done = false;
        for c in &pre.init {
            let cb = c.cb as usize;
            let ch = ii_child(&mut st.stamp_g, &mut st.stamp_c, &mut st.arena, &mut st.top, &mut st.next_gid, &mut first_done, 0, 0, CAP0 << 24, cb, &mut s)?;
            st.q.push(cb, Cell { q: c.q, y: c.y, w: c.w, org: c.org, gid: ch.0, buf: ch.1, dc: ch.2, _pad: 0 })?;
            st!(s, init_cells, 1);
        }
    }
    loop {
        let mut work = false;
        st!(s, rounds, 1);
        for c in 0..256usize {
            if st.q.head[c] == NONE {
                continue;
            }
            work = true;
            st!(s, drains, 1);
            #[cfg(feature = "stats")]
            {
                s.max_inflight = s.max_inflight.max(st.q.len_total());
            }
            if c as u8 == COMMA {
                ii_drain_final(rec, &mut st.q, &mut st.pieces, &mut st.words, &mut s);
            } else {
                ii_drain(pre, rec, c, st, &mut s)?;
            }
        }
        if !work {
            break;
        }
    }
    #[cfg(feature = "stats")]
    {
        s.arena_top = st.top as u64;
        s.words = st.words.len() as u64;
        s.word_bytes = st.words.iter().map(|w| w.len as u64).sum();
        s.pieces = st.pieces.len() as u64;
    }
    st.s = s;
    Ok(())
}

#[inline(never)]
fn ii_drain_final(rec: &[Rec], qv: &mut Pool, pieces: &mut Vec<Piece>, words: &mut Vec<Word>, s: &mut Stats) {
    let mut cur = u32::MAX;
    let mut wid = 0u32;
    while let Some(c) = qv.pop(COMMA as usize) {
        if c.gid != cur {
            cur = c.gid;
            wid = words.len() as u32;
            words.push(Word { off: c.buf, len: c.dc & 0xFF_FFFF });
        }
        let (mut y, mut w, mut org) = (c.y, c.w, c.org);
        let mut q = locate(rec, c.q as usize, y, s);
        loop {
            let r = g(rec, q);
            let fe = g(rec, q + 1).lfst;
            let wp = w.min(fe - y);
            pieces.push(Piece { dom: org, img: y.wrapping_add(r.d), w: wp, wid });
            st!(s, ev_final, 1);
            w -= wp;
            if w == 0 {
                break;
            }
            org += wp;
            y = fe;
            q += 1;
        }
    }
}

#[inline(never)]
fn ii_drain(pre: &Pre, rec: &[Rec], c: usize, st: &mut Ii, s: &mut Stats) -> Result<(), ()> {
    let mut cur = u32::MAX;
    let (mut gbuf, mut gdc) = (0u32, 0u32);
    let mut first_done = false;
    let mut gword = u32::MAX;
    while let Some(cell) = st.q.pop(c) {
        if cell.gid != cur {
            cur = cell.gid;
            gbuf = cell.buf;
            gdc = cell.dc;
            first_done = false;
            gword = u32::MAX;
        }
        let (mut y, mut w, mut org) = (cell.y, cell.w, cell.org);
        let mut q = locate(rec, cell.q as usize, y, s);
        loop {
            let r = g(rec, q);
            let fe = g(rec, q + 1).lfst;
            let wp = w.min(fe - y);
            st!(s, ev_nonfinal, 1);
            if r.tgt & F_SLOW == 0 {
                let cb = (r.tgt & 255) as usize;
                let ch = ii_child(&mut st.stamp_g, &mut st.stamp_c, &mut st.arena, &mut st.top, &mut st.next_gid, &mut first_done, cur, gbuf, gdc, cb, s)?;
                st.q.push(cb, Cell { q: hint(&pre.sub_arr, r, y), y: y.wrapping_add(r.d), w: wp, org, gid: ch.0, buf: ch.1, dc: ch.2, _pad: 0 })?;
                st!(s, pushes, 1);
            } else {
                st!(s, slow, 1);
                let mut parts = std::mem::take(&mut st.parts);
                slow_parts(pre, r, q as u32, y, wp, org, &mut parts);
                for &(b, hq, py, pw, porg, fin) in parts.iter() {
                    if fin {
                        if gword == u32::MAX {
                            gword = st.words.len() as u32;
                            st.words.push(Word { off: gbuf, len: gdc & 0xFF_FFFF });
                        }
                        st.pieces.push(Piece { dom: porg, img: pre.xrank_p, w: 1, wid: gword });
                    } else {
                        let cb = b as usize;
                        let ch = ii_child(&mut st.stamp_g, &mut st.stamp_c, &mut st.arena, &mut st.top, &mut st.next_gid, &mut first_done, cur, gbuf, gdc, cb, s)?;
                        st.q.push(cb, Cell { q: hq, y: py, w: pw, org: porg, gid: ch.0, buf: ch.1, dc: ch.2, _pad: 0 })?;
                        st!(s, pushes, 1);
                    }
                }
                st.parts = parts;
            }
            w -= wp;
            if w == 0 {
                break;
            }
            org += wp;
            y = fe;
            q += 1;
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------------
// schedule (iii): depth-first over the prefix trie (random record access; no scatter, no node table)
// ---------------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct Grp {
    a: u32,
    b: u32,
    byte: u8,
    depth: u32,
}

struct Iii {
    cells: Vec<Cell16>,
    grp: Vec<Grp>,
    kids: Vec<Grp>,
    path: Vec<u8>,
    dict: Vec<u8>,
    pieces: Vec<Piece>,
    words: Vec<Word>,
    parts: Vec<(u32, u32, u32, u32, u32, bool)>,
    s: Stats,
}

impl Iii {
    fn new() -> Iii {
        Iii {
            cells: Vec::with_capacity(1 << 18),
            grp: Vec::with_capacity(1 << 14),
            kids: Vec::with_capacity(256),
            path: vec![0u8; MAXD + 64],
            dict: Vec::with_capacity(1 << 20),
            pieces: Vec::with_capacity(1 << 16),
            words: Vec::with_capacity(1 << 14),
            parts: Vec::with_capacity(64),
            s: Stats::default(),
        }
    }
}

#[inline(never)]
fn iii_run(pre: &Pre, st: &mut Iii) -> Result<(), ()> {
    let rec = &pre.rec[..pre.nr + PADR];
    let mut s = Stats::default();
    st.cells.clear();
    st.grp.clear();
    st.dict.clear();
    st.pieces.clear();
    st.words.clear();
    {
        // root children: init cells are in row order, so target bytes are non-decreasing
        let mut last = u32::MAX;
        for c in &pre.init {
            if c.cb != last {
                if let Some(gl) = st.grp.last_mut() {
                    gl.b = st.cells.len() as u32;
                }
                st.grp.push(Grp { a: st.cells.len() as u32, b: 0, byte: c.cb as u8, depth: 1 });
                last = c.cb;
            }
            st.cells.push(Cell16 { q: c.q, y: c.y, w: c.w, org: c.org });
            st!(s, init_cells, 1);
        }
        if let Some(gl) = st.grp.last_mut() {
            gl.b = st.cells.len() as u32;
        }
    }
    while let Some(gp) = st.grp.pop() {
        let d = gp.depth as usize;
        if d > MAXD || gp.b as usize != st.cells.len() {
            return Err(());
        }
        st!(s, nodes, 1);
        #[cfg(feature = "stats")]
        {
            s.maxdepth = s.maxdepth.max(d as u64);
            s.max_cells = s.max_cells.max(st.cells.len() as u64);
        }
        *gm(&mut st.path, d - 1) = gp.byte;
        if gp.byte == COMMA {
            let wid = st.words.len() as u32;
            st.words.push(Word { off: st.dict.len() as u32, len: d as u32 });
            st.dict.extend_from_slice(&st.path[..d]);
            for i in gp.a as usize..gp.b as usize {
                let c = g(&st.cells, i);
                let (mut y, mut w, mut org) = (c.y, c.w, c.org);
                let mut q = locate(rec, c.q as usize, y, &mut s);
                loop {
                    let r = g(rec, q);
                    let fe = g(rec, q + 1).lfst;
                    let wp = w.min(fe - y);
                    st.pieces.push(Piece { dom: org, img: y.wrapping_add(r.d), w: wp, wid });
                    st!(s, ev_final, 1);
                    w -= wp;
                    if w == 0 {
                        break;
                    }
                    org += wp;
                    y = fe;
                    q += 1;
                }
            }
            st.cells.truncate(gp.a as usize);
            continue;
        }
        st.kids.clear();
        let mut last = u32::MAX;
        let mut gword = u32::MAX;
        let base = gp.b as usize;
        for i in gp.a as usize..gp.b as usize {
            let c = g(&st.cells, i);
            let (mut y, mut w, mut org) = (c.y, c.w, c.org);
            let mut q = locate(rec, c.q as usize, y, &mut s);
            loop {
                let r = g(rec, q);
                let fe = g(rec, q + 1).lfst;
                let wp = w.min(fe - y);
                st!(s, ev_nonfinal, 1);
                if r.tgt & F_SLOW == 0 {
                    let cb = r.tgt & 255;
                    if cb != last {
                        if let Some(k) = st.kids.last_mut() {
                            k.b = st.cells.len() as u32;
                        }
                        st.kids.push(Grp { a: st.cells.len() as u32, b: 0, byte: cb as u8, depth: gp.depth + 1 });
                        last = cb;
                    }
                    st.cells.push(Cell16 { q: hint(&pre.sub_arr, r, y), y: y.wrapping_add(r.d), w: wp, org });
                    st!(s, pushes, 1);
                } else {
                    st!(s, slow, 1);
                    let mut parts = std::mem::take(&mut st.parts);
                    slow_parts(pre, r, q as u32, y, wp, org, &mut parts);
                    for &(b, hq, py, pw, porg, fin) in parts.iter() {
                        if fin {
                            if gword == u32::MAX {
                                gword = st.words.len() as u32;
                                st.words.push(Word { off: st.dict.len() as u32, len: d as u32 });
                                st.dict.extend_from_slice(&st.path[..d]);
                            }
                            st.pieces.push(Piece { dom: porg, img: pre.xrank_p, w: 1, wid: gword });
                        } else {
                            if b != last {
                                if let Some(k) = st.kids.last_mut() {
                                    k.b = st.cells.len() as u32;
                                }
                                st.kids.push(Grp { a: st.cells.len() as u32, b: 0, byte: b as u8, depth: gp.depth + 1 });
                                last = b;
                            }
                            st.cells.push(Cell16 { q: hq, y: py, w: pw, org: porg });
                            st!(s, pushes, 1);
                        }
                    }
                    st.parts = parts;
                }
                w -= wp;
                if w == 0 {
                    break;
                }
                org += wp;
                y = fe;
                q += 1;
            }
        }
        if let Some(k) = st.kids.last_mut() {
            k.b = st.cells.len() as u32;
        }
        // compact children down over the consumed group, then push them (highest byte = topmost region on top)
        let shift = (base - gp.a as usize) as u32;
        let nk = st.cells.len() - base;
        st.cells.copy_within(base.., gp.a as usize);
        st.cells.truncate(gp.a as usize + nk);
        st!(s, stack_moves, nk);
        for k in st.kids.iter() {
            st.grp.push(Grp { a: k.a - shift, b: k.b - shift, byte: k.byte, depth: k.depth });
        }
    }
    #[cfg(feature = "stats")]
    {
        s.words = st.words.len() as u64;
        s.word_bytes = st.dict.len() as u64;
        s.pieces = st.pieces.len() as u64;
    }
    st.s = s;
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------------
// exactness check (not measured): spell T from (pieces, words)
// ---------------------------------------------------------------------------------------------------------------

fn check(blk: &Block, pre: &Pre, pieces: &[Piece], words: &[Word], bytes: &[u8]) -> Result<(), String> {
    let v = pre.v as usize;
    let mut nxt = vec![u32::MAX; v];
    let mut wid = vec![0u32; v];
    let mut cov = 0usize;
    for pc in pieces {
        for i in 0..pc.w {
            let x = (pc.dom + i) as usize;
            if x >= v || nxt[x] != u32::MAX {
                return Err(format!("domain overlap/out of range at {x}"));
            }
            nxt[x] = pc.img + i;
            wid[x] = pc.wid;
        }
        cov += pc.w as usize;
    }
    if cov != v {
        return Err(format!("domains cover {cov} of V {v}"));
    }
    let mut out = Vec::with_capacity(blk.n + 64);
    let mut x = pre.xrank_p as usize;
    for _ in 0..v {
        let wd = words[wid[x] as usize];
        out.extend_from_slice(&bytes[wd.off as usize..(wd.off + wd.len) as usize]);
        x = nxt[x] as usize;
        if x >= v {
            return Err("image out of range".into());
        }
    }
    if x != pre.xrank_p as usize {
        return Err("tour did not close after V steps".into());
    }
    if out != blk.t {
        let k = out.iter().zip(blk.t.iter()).position(|(a, b)| a != b).unwrap_or(out.len().min(blk.t.len()));
        return Err(format!("T mismatch at {k} (len {} vs {})", out.len(), blk.t.len()));
    }
    Ok(())
}

fn merged_pieces(pieces: &[Piece]) -> usize {
    let mut p: Vec<Piece> = pieces.to_vec();
    p.sort_unstable_by_key(|x| x.dom);
    let mut m = 0;
    for i in 0..p.len() {
        if i == 0 || !(p[i].wid == p[i - 1].wid && p[i].img == p[i - 1].img + p[i - 1].w && p[i].dom == p[i - 1].dom + p[i - 1].w) {
            m += 1;
        }
    }
    m
}

fn js(s: &Stats) -> String {
    format!(
        "{{\"init\":{},\"ev_nonfinal\":{},\"ev_final\":{},\"pushes\":{},\"skip\":{},\"skip_windows\":{},\"slow\":{},\"nodes\":{},\"copies\":{},\"copy_bytes\":{},\"relocs\":{},\"rounds\":{},\"drains\":{},\"max_inflight\":{},\"arena\":{},\"words\":{},\"word_bytes\":{},\"pieces\":{},\"levels\":{},\"bitmap_words\":{},\"stack_moves\":{},\"maxdepth\":{},\"max_cells\":{}}}",
        s.init_cells, s.ev_nonfinal, s.ev_final, s.pushes, s.skip_iters, s.skip_windows, s.slow, s.nodes, s.copies, s.copy_bytes, s.relocs, s.rounds, s.drains, s.max_inflight, s.arena_top, s.words, s.word_bytes, s.pieces, s.levels, s.bitmap_words, s.stack_moves, s.maxdepth, s.max_cells
    )
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 5 {
        eprintln!("usage: spi-cell-kernel MODE(setup|pre|ii|iii|check) DATA SSET ID... [--reps K]");
        std::process::exit(2);
    }
    let mode = args[1].as_str();
    let dir = args[2].as_str();
    let sset = args[3].as_str();
    let mut ids = Vec::new();
    let mut reps = 1usize;
    let mut i = 4;
    while i < args.len() {
        if args[i] == "--reps" {
            reps = args[i + 1].parse().unwrap();
            i += 2;
            continue;
        }
        ids.push(args[i].parse::<usize>().unwrap());
        i += 1;
    }
    let blocks: Vec<Block> = ids.iter().map(|&id| load(dir, sset, id)).collect();
    let maxr = blocks.iter().map(|b| b.rlen.len()).max().unwrap();
    let mut pre = Pre::new(maxr + 16);
    let mut ii = Ii::new();
    let mut iii = Iii::new();
    let mut sink = 0u64;
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    for _rep in 0..reps {
        for blk in &blocks {
            match mode {
                "setup" => {
                    sink += blk.rlen.len() as u64;
                }
                "pre" => {
                    run_pre(blk, &mut pre, false);
                    sink += pre.init.len() as u64;
                }
                "ii" => {
                    run_pre(blk, &mut pre, false);
                    ii_run(&pre, &mut ii).expect("fallback");
                    sink += ii.pieces.len() as u64;
                }
                "iii" => {
                    run_pre(blk, &mut pre, false);
                    iii_run(&pre, &mut iii).expect("fallback");
                    sink += iii.pieces.len() as u64;
                }
                "check" => {
                    run_pre(blk, &mut pre, false);
                    let e2 = match ii_run(&pre, &mut ii) {
                        Ok(()) => check(blk, &pre, &ii.pieces, &ii.words, &ii.arena),
                        Err(()) => Err("fallback".into()),
                    };
                    let m2 = merged_pieces(&ii.pieces);
                    let e3 = match iii_run(&pre, &mut iii) {
                        Ok(()) => check(blk, &pre, &iii.pieces, &iii.words, &iii.dict),
                        Err(()) => Err("fallback".into()),
                    };
                    let m3 = merged_pieces(&iii.pieces);
                    writeln!(
                        out,
                        "{{\"id\":{},\"sset\":\"{}\",\"n\":{},\"r\":{},\"V\":{},\"p_extra\":{},\"ii_exact\":{},\"iii_exact\":{},\"ii_err\":\"{}\",\"iii_err\":\"{}\",\"ii_merged\":{},\"iii_merged\":{},\"ii\":{},\"iii\":{}}}",
                        blk.id, sset, blk.n, blk.rlen.len(), pre.v, pre.p_extra, e2.is_ok(), e3.is_ok(),
                        e2.err().unwrap_or_default(), e3.err().unwrap_or_default(), m2, m3, js(&ii.s), js(&iii.s)
                    )
                    .unwrap();
                }
                _ => panic!("mode"),
            }
        }
    }
    if mode != "check" {
        eprintln!("sink {sink}");
    }
}
