//! SPI forward constructor over a run graph built by ONE sequential merge (W2 angle spi-forest-kernel).
//!
//! Exact, safe Rust (bounds-checked by default; `--features unchecked` removes the checks in the hot loops).
//! Input to the measured constructor: the front's run records only (row-order lengths/bytes and the byte-major
//! per-byte run lists), the primary row p and the separator byte.  T is read only by `check` (not measured).
//!
//! Phases (each `#[inline(never)]` so Cachegrind attributes them per function):
//!   front_emit  : simulates the front's run-record emission (NOT the constructor; charged separately)
//!   merge       : run graph = common refinement of the L-run partition and the F-piece partition of [0, n),
//!                 one record per L-run (inline target for single runs, an edge list for multi runs)
//!   roots       : X-rank root cells (separator runs + p), split into M chunks
//!   dfs / dfs_k : forward walk of the prefix trie of the words; run-id-direct transitions; chain fast path;
//!                 dictionary written from the L1-resident path buffer; final pieces (domain, image, width, word)
//!   check       : wires links per X row, spells n bytes along the cycle of X-rank(p) (wrapping, as the reference
//!                 decoder does on multi-cycle inputs), compares with T (NOT measured)
//!
//! usage: spi-forest-kernel MODE SSET SEP K M REPEAT ID [ID ...]
//!   MODE  front | merge | full | check     (each mode runs the phases up to and including the named one;
//!                                             check = full + exactness; Cachegrind isolates phases by function)
//!   K     lanes (1 = serial DFS; >1 = K interleaved DFS lanes)   M  root chunks (>= K)
//!   REPEAT constructor repetitions per block (E2 timing only)
use std::time::Instant;
/// spi--check fk2: high-water mark of the dfs2 arena (frame end), reported by xport
static MAX_TOP: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

#[cfg(feature = "unchecked")]
macro_rules! at {
    ($v:expr, $i:expr) => {
        unsafe { *$v.get_unchecked($i) }
    };
}
#[cfg(not(feature = "unchecked"))]
macro_rules! at {
    ($v:expr, $i:expr) => {
        $v[$i]
    };
}
// spi--check: atc! = at! on its own source lines, used only for the chain fast path's record load, so that
// Cachegrind's line attribution separates the dependent chain loads from the cell-loop loads.
#[cfg(feature = "unchecked")]
macro_rules! atc {
    ($v:expr, $i:expr) => {
        unsafe { *$v.get_unchecked($i) }
    };
}
#[cfg(not(feature = "unchecked"))]
macro_rules! atc {
    ($v:expr, $i:expr) => {
        $v[$i]
    };
}
#[cfg(feature = "unchecked")]
macro_rules! set {
    ($v:expr, $i:expr, $x:expr) => {
        unsafe { *$v.get_unchecked_mut($i) = $x }
    };
}
#[cfg(not(feature = "unchecked"))]
macro_rules! set {
    ($v:expr, $i:expr, $x:expr) => {
        $v[$i] = $x
    };
}

struct Block {
    n: usize,
    p: usize,
    l: Vec<u8>,
    t: Vec<u8>,
}

fn data_dir() -> String {
    std::env::var("UC_DATA").unwrap_or_else(|_| "/tmp/claude-0/s/999598212557/scratchpad/uc/data".to_string())
}

fn load(sset: &str, id: usize, want_t: bool) -> Block {
    let dir = format!("{}/{}", data_dir(), sset);
    let man = std::fs::read_to_string(format!("{}/manifest.tsv", dir)).expect("manifest");
    let mut n = 0usize;
    let mut p = 0usize;
    let mut found = false;
    for line in man.lines().skip(1) {
        let f: Vec<usize> = line.split('\t').map(|x| x.parse().unwrap()).collect();
        if f[0] == id {
            n = f[2];
            p = f[3];
            found = true;
        }
    }
    assert!(found, "block id not in manifest");
    let l = std::fs::read(format!("{}/b{:04}.L", dir, id)).expect("L");
    assert_eq!(l.len(), n);
    let t = if want_t { std::fs::read(format!("{}/b{:04}.T", dir, id)).expect("T") } else { Vec::new() };
    Block { n, p, l, t }
}

// ------------------------------------------------------------------------------------------------------------
// Front emission (simulated).  The shipped front walks L in row order and pushes per byte; here it emits
//   rows[k]  = len << 8 | byte          (row order, 4 B a run, sequential)
//   flist[i] = k | st << 20 | len << 40  (byte-major, row order inside a byte, 8 B a run; the per-byte lists)
// ------------------------------------------------------------------------------------------------------------
struct Front {
    r: usize,
    rows: Vec<u32>,
    flist: Vec<u64>,
    fb: [u32; 257], // per-byte index ranges in flist
    cnt: [u32; 256],
    kp: u32,        // run holding the primary row (the front passes p while it walks the rows)
}

#[inline(never)]
fn front_emit(l: &[u8], p: usize, fr: &mut Front) {
    let n = l.len();
    fr.rows.clear();
    let mut i = 0usize;
    let mut rc = [0u32; 256];
    let mut cnt = [0u32; 256];
    while i < n {
        let b = l[i];
        let mut j = i + 1;
        while j < n && l[j] == b {
            j += 1;
        }
        if i <= p && p < j {
            fr.kp = fr.rows.len() as u32;
        }
        fr.rows.push(((j - i) as u32) << 8 | b as u32);
        rc[b as usize] += 1;
        cnt[b as usize] += (j - i) as u32;
        i = j;
    }
    let r = fr.rows.len();
    fr.r = r;
    let mut acc = 0u32;
    for c in 0..256 {
        fr.fb[c] = acc;
        acc += rc[c];
    }
    fr.fb[256] = acc;
    let mut pos = [0u32; 256];
    pos.copy_from_slice(&fr.fb[..256]);
    fr.flist.clear();
    fr.flist.resize(r, 0);
    let mut st = 0u64;
    for (k, &w) in fr.rows.iter().enumerate() {
        let b = (w & 0xFF) as usize;
        let len = (w >> 8) as u64;
        fr.flist[pos[b] as usize] = k as u64 | st << 20 | len << 40;
        pos[b] += 1;
        st += len;
    }
    fr.cnt = cnt;
}

// ------------------------------------------------------------------------------------------------------------
// Run graph.  Single-format record (also used for every edge of a multi run):
//   bits 0..20 target run k', 20..41 delta + BIAS (a' = a + delta), 41..49 byte of k', 49 SEP, 50 KP; bit 63 = 0
// Multi record: bit 63 = 1, bits 0..32 edge offset, 32..52 degree.  ehi[e] = end row (exclusive) of edge e.
// ------------------------------------------------------------------------------------------------------------
const BIAS: i64 = 1 << 20;
const F_SEP: u64 = 1 << 49;
const F_KP: u64 = 1 << 50;
const F_MULTI: u64 = 1 << 63;
const STOP: u64 = F_SEP | F_KP | F_MULTI;

struct Graph {
    rec: Vec<u64>,
    ehi: Vec<u32>,
    erec: Vec<u64>,
    n: u32,
    p: u32,
    kp: u32,
    p_extra: bool,
    csep: u32,
    sep: u8,
}

#[inline(always)]
fn pack(k2: u64, delta: i64, byte: u64, sep: u8, kp: u64) -> u64 {
    let mut r = k2 | ((delta + BIAS) as u64) << 20 | byte << 41;
    if byte == sep as u64 {
        r |= F_SEP;
    }
    if k2 == kp {
        r |= F_KP;
    }
    r
}

#[inline(never)]
fn merge(fr: &Front, n: usize, p: usize, sep: u8, g: &mut Graph) {
    let r = fr.r;
    // p's run (one pass over the row-order lengths is avoided: found during the merge walk)
    g.rec.clear();
    g.rec.reserve(r);
    g.ehi.clear();
    g.erec.clear();
    let mut csep = 0u32;
    for c in 0..(sep as usize) {
        csep += fr.cnt[c];
    }
    g.csep = csep;
    g.n = n as u32;
    g.p = p as u32;
    // locate kp by a scan of row-order lengths (sequential, r/16 cache lines)
    let mut ks = 0u32;
    let mut kp = 0u32;
    for (k, &w) in fr.rows.iter().enumerate() {
        let ke = ks + (w >> 8);
        if (ks as usize) <= p && p < ke as usize {
            kp = k as u32;
            g.p_extra = (w & 0xFF) as u8 != sep;
            break;
        }
        ks = ke;
    }
    g.kp = kp;
    g.sep = sep;
    let kp = kp as u64;
    // F-piece cursor
    let fl = &fr.flist;
    let mut fi = 0usize;
    let mut fbyte = 0usize;
    while fr.fb[fbyte + 1] as usize <= fi {
        fbyte += 1;
    }
    let mut fs: u64 = 0;
    let mut fv = at!(fl, 0);
    let mut fe: u64 = fs + (fv >> 40);
    let mut ks: u64 = 0;
    for k in 0..r {
        let w = at!(fr.rows, k);
        let ke = ks + (w >> 8) as u64;
        if ke <= fe {
            let k2 = fv & 0xFFFFF;
            let st2 = (fv >> 20) & 0xFFFFF;
            g.rec.push(pack(k2, st2 as i64 - fs as i64, fbyte as u64, sep, kp));
            if ke == fe && k + 1 < r {
                fi += 1;
                fs = fe;
                fv = at!(fl, fi);
                fe = fs + (fv >> 40);
                while at!(fr.fb, fbyte + 1) as usize <= fi {
                    fbyte += 1;
                }
            }
        } else {
            let off = g.ehi.len() as u64;
            let mut deg = 0u64;
            loop {
                let k2 = fv & 0xFFFFF;
                let st2 = (fv >> 20) & 0xFFFFF;
                g.ehi.push(fe.min(ke) as u32);
                g.erec.push(pack(k2, st2 as i64 - fs as i64, fbyte as u64, sep, kp));
                deg += 1;
                if fe > ke {
                    break;
                }
                let done = fe == ke;
                if fi + 1 < r {
                    fi += 1;
                    fs = fe;
                    fv = at!(fl, fi);
                    fe = fs + (fv >> 40);
                    while at!(fr.fb, fbyte + 1) as usize <= fi {
                        fbyte += 1;
                    }
                }
                if done {
                    break;
                }
            }
            g.rec.push(F_MULTI | off | deg << 32);
        }
        ks = ke;
    }
}

// ------------------------------------------------------------------------------------------------------------
// Forward DFS over the prefix trie of the words.
// ------------------------------------------------------------------------------------------------------------
#[derive(Clone, Copy, Default)]
struct Cell {
    kb: u32, // run k (20 bits) | byte << 24
    a: u32,  // first row (L-row inside run k); for terminal children: domain->image X-rank
    w: u32,
    o: u32, // origin X-rank of the first row
}

#[derive(Clone, Copy)]
struct Frame {
    s: u32,
    e: u32,
    d: u32,
    byte: u32,
}

#[derive(Default)]
struct Out {
    pieces: Vec<[u32; 4]>, // (domain X-rank, image X-rank, width, word id)
    dict: Vec<u8>,
    doff: Vec<u32>,
    events: u64,
    covered: u64,
    chain_steps: u64,
    frames: u64,
    xr_p: u32,
    v: u32,
    refused: bool,
}

#[inline(never)]
fn roots(fr: &Front, g: &Graph, m: usize, out: &mut Out, chunks: &mut Vec<Vec<Cell>>) {
    let sep = g.sep as usize;
    let (b0, b1) = (fr.fb[sep] as usize, fr.fb[sep + 1] as usize);
    let mut cells: Vec<Cell> = Vec::with_capacity(b1 - b0 + 1);
    let mut xr = 0u32;
    let p = g.p;
    let mut p_done = !g.p_extra;
    for i in b0..b1 {
        let v = fr.flist[i];
        let k = (v & 0xFFFFF) as u32;
        let st = ((v >> 20) & 0xFFFFF) as u32;
        let len = (v >> 40) as u32;
        if !p_done && st > p {
            out.xr_p = xr;
            cells.push(Cell { kb: g.kp, a: p, w: 1, o: xr });
            xr += 1;
            p_done = true;
        }
        if !g.p_extra && st <= p && p < st + len {
            out.xr_p = xr + (p - st);
        }
        cells.push(Cell { kb: k, a: st, w: len, o: xr });
        xr += len;
    }
    if !p_done {
        out.xr_p = xr;
        cells.push(Cell { kb: g.kp, a: p, w: 1, o: xr });
        xr += 1;
    }
    out.v = xr;
    // M chunks of about V/M X rows each (a cell may be split)
    chunks.clear();
    let per = ((xr as usize + m - 1) / m).max(1) as u32;
    let mut cur: Vec<Cell> = Vec::new();
    let mut room = per;
    for c in cells {
        let mut c = c;
        while c.w > room {
            if room > 0 {
                cur.push(Cell { kb: c.kb, a: c.a, w: room, o: c.o });
                c.a += room;
                c.o += room;
                c.w -= room;
            }
            chunks.push(std::mem::take(&mut cur));
            room = per;
        }
        room -= c.w;
        cur.push(c);
    }
    if !cur.is_empty() {
        chunks.push(cur);
    }
}

/// Emit the children of one cell (k, a, w, o) at node depth d into `arena`.
#[inline(always)]
fn emit(g: &Graph, rr: u64, a: u32, w: u32, o: u32, d: usize, path: &[u8], arena: &mut Vec<Cell>, out: &mut Out) {
    let k2 = (rr & 0xFFFFF) as u32;
    let delta = ((rr >> 20) & 0x1FFFFF) as i64 - BIAS;
    let byte = ((rr >> 41) & 0xFF) as u32;
    let a2 = (a as i64 + delta) as u32;
    out.events += 1;
    if rr & (F_SEP | F_KP) == 0 {
        arena.push(Cell { kb: k2 | byte << 24, a: a2, w, o });
    } else if rr & F_SEP != 0 {
        // terminal child: store the image X-rank in `a` (a - C[sep] is the rank among separator rows)
        let xr = a - g.csep + (g.p_extra && a2 > g.p) as u32;
        arena.push(Cell { kb: k2 | byte << 24, a: xr, w, o });
    } else {
        let p = g.p;
        if g.p_extra && a2 <= p && p < a2 + w {
            if a2 < p {
                arena.push(Cell { kb: k2 | byte << 24, a: a2, w: p - a2, o });
            }
            // the word that ends at p (no separator): path[0..d] + byte
            let wid = out.doff.len() as u32;
            out.dict.extend_from_slice(&path[..d]);
            out.dict.push(byte as u8);
            out.doff.push(out.dict.len() as u32);
            out.pieces.push([o + (p - a2), out.xr_p, 1, wid]);
            if p + 1 < a2 + w {
                arena.push(Cell { kb: k2 | byte << 24, a: p + 1, w: a2 + w - p - 1, o: o + (p - a2) + 1 });
            }
        } else {
            arena.push(Cell { kb: k2 | byte << 24, a: a2, w, o });
        }
    }
}

#[inline(always)]
fn first_edge(hi: &[u32], a: u32) -> usize {
    // index of the first edge whose end row is > a (edges sorted by end row)
    let deg = hi.len();
    if deg <= 16 {
        let mut c = 0usize;
        for &h in hi {
            c += (h <= a) as usize;
        }
        c
    } else {
        // branchless binary search
        let mut base = 0usize;
        let mut len = deg;
        while len > 1 {
            let half = len / 2;
            let mid = base + half;
            base = if at!(hi, mid - 1) <= a { mid } else { base };
            len -= half;
        }
        base + (at!(hi, base) <= a) as usize
    }
}

#[inline(always)]
fn process_cell(g: &Graph, c: Cell, d: usize, path: &[u8], arena: &mut Vec<Cell>, out: &mut Out) {
    let k = (c.kb & 0xFFFFF) as usize;
    let rr = at!(g.rec, k);
    out.covered += c.w as u64;
    if rr & F_MULTI == 0 {
        emit(g, rr, c.a, c.w, c.o, d, path, arena, out);
    } else {
        let off = (rr & 0xFFFF_FFFF) as usize;
        let deg = ((rr >> 32) & 0xFFFFF) as usize;
        let hi = &g.ehi[off..off + deg];
        let mut j = first_edge(hi, c.a);
        let end = c.a + c.w;
        let mut lo = c.a;
        loop {
            let h = at!(hi, j);
            let r2 = at!(g.erec, off + j);
            let top = h.min(end);
            emit(g, r2, lo, top - lo, c.o + (lo - c.a), d, path, arena, out);
            if h >= end {
                break;
            }
            lo = h;
            j += 1;
        }
    }
}

const MAXD: usize = 1 << 16;

/// Serial DFS over all chunks (each chunk is a root frame at depth 0).
#[inline(never)]
fn dfs(g: &Graph, chunks: &[Vec<Cell>], out: &mut Out, arena: &mut Vec<Cell>, frames: &mut Vec<Frame>, path: &mut [u8]) {
    let sep = g.sep as u32;
    for ch in chunks {
        arena.clear();
        frames.clear();
        arena.extend_from_slice(ch);
        frames.push(Frame { s: 0, e: ch.len() as u32, d: 0, byte: 0 });
        while let Some(f) = frames.pop() {
            let (s, e) = (f.s as usize, f.e as usize);
            let mut d = f.d as usize;
            if d > 0 {
                path[d - 1] = f.byte as u8;
            }
            arena.truncate(e);
            out.frames += 1;
            if e - s == 1 {
                // chain fast path: one cell in a single run whose target is neither a separator run nor p's run
                let mut c = arena[s];
                loop {
                    let rr = at!(g.rec, (c.kb & 0xFFFFF) as usize);
                    if rr & STOP != 0 {
                        break;
                    }
                    if d + 2 >= MAXD {
                        out.refused = true;
                        return;
                    }
                    let byte = ((rr >> 41) & 0xFF) as u32;
                    path[d] = byte as u8;
                    d += 1;
                    out.covered += c.w as u64;
                    out.events += 1;
                    out.chain_steps += 1;
                    c.kb = (rr & 0xFFFFF) as u32 | byte << 24;
                    c.a = (c.a as i64 + (((rr >> 20) & 0x1FFFFF) as i64 - BIAS)) as u32;
                }
                arena[s] = c;
            }
            if d + 2 >= MAXD {
                out.refused = true;
                return;
            }
            let ch0 = arena.len();
            for i in s..e {
                let c = arena[i];
                process_cell(g, c, d, path, arena, out);
            }
            let top = arena.len();
            let mut i = ch0;
            while i < top {
                let b = arena[i].kb >> 24;
                let mut j = i + 1;
                while j < top && (arena[j].kb >> 24) == b {
                    j += 1;
                }
                if b == sep {
                    let wid = out.doff.len() as u32;
                    out.dict.extend_from_slice(&path[..d]);
                    out.dict.push(sep as u8);
                    out.doff.push(out.dict.len() as u32);
                    for c in &arena[i..j] {
                        out.pieces.push([c.o, c.a, c.w, wid]);
                    }
                } else {
                    frames.push(Frame { s: i as u32, e: j as u32, d: d as u32 + 1, byte: b });
                }
                i = j;
            }
        }
    }
}

// ------------------------------------------------------------------------------------------------------------
// K interleaved lanes.  Each lane owns a DFS (arena, frames, path) and pulls root chunks from a shared queue.
// One lane step = one record load (a chain step, or one cell of the current frame).  Round-robin over lanes
// gives K independent dependent-load chains in flight.
// ------------------------------------------------------------------------------------------------------------
struct Lane {
    arena: Vec<Cell>,
    frames: Vec<Frame>,
    path: Vec<u8>,
    // current frame state
    s: usize,
    e: usize,
    i: usize,
    ch0: usize,
    d: usize,
    chain: bool,
    c: Cell,
    live: bool,
}

impl Lane {
    fn new() -> Lane {
        Lane { arena: Vec::with_capacity(4096), frames: Vec::with_capacity(1024), path: vec![0u8; MAXD], s: 0, e: 0, i: 0, ch0: 0, d: 0, chain: false, c: Cell::default(), live: false }
    }
}

#[inline(always)]
fn lane_pop(l: &mut Lane, out: &mut Out) -> bool {
    match l.frames.pop() {
        None => false,
        Some(f) => {
            let (s, e) = (f.s as usize, f.e as usize);
            l.d = f.d as usize;
            if l.d > 0 {
                l.path[l.d - 1] = f.byte as u8;
            }
            l.arena.truncate(e);
            out.frames += 1;
            l.s = s;
            l.e = e;
            l.i = s;
            l.ch0 = e;
            l.chain = e - s == 1;
            if l.chain {
                l.c = l.arena[s];
            }
            true
        }
    }
}

#[inline(always)]
fn lane_finish(l: &mut Lane, g: &Graph, out: &mut Out) {
    let sep = g.sep as u32;
    let top = l.arena.len();
    let d = l.d;
    let mut i = l.ch0;
    while i < top {
        let b = l.arena[i].kb >> 24;
        let mut j = i + 1;
        while j < top && (l.arena[j].kb >> 24) == b {
            j += 1;
        }
        if b == sep {
            let wid = out.doff.len() as u32;
            out.dict.extend_from_slice(&l.path[..d]);
            out.dict.push(sep as u8);
            out.doff.push(out.dict.len() as u32);
            for c in &l.arena[i..j] {
                out.pieces.push([c.o, c.a, c.w, wid]);
            }
        } else {
            l.frames.push(Frame { s: i as u32, e: j as u32, d: d as u32 + 1, byte: b });
        }
        i = j;
    }
}

#[inline(never)]
fn dfs_k(g: &Graph, chunks: &[Vec<Cell>], k: usize, out: &mut Out, lanes: &mut Vec<Lane>) {
    while lanes.len() < k {
        lanes.push(Lane::new());
    }
    let mut next = 0usize;
    let mut live = 0usize;
    for l in lanes.iter_mut().take(k) {
        l.live = false;
        l.frames.clear();
        l.arena.clear();
        if next < chunks.len() {
            l.arena.extend_from_slice(&chunks[next]);
            l.frames.push(Frame { s: 0, e: chunks[next].len() as u32, d: 0, byte: 0 });
            next += 1;
            lane_pop(l, out);
            l.live = true;
            live += 1;
        }
    }
    while live > 0 {
        for l in lanes.iter_mut().take(k) {
            if !l.live {
                continue;
            }
            if l.chain {
                let rr = at!(g.rec, (l.c.kb & 0xFFFFF) as usize);
                if rr & STOP == 0 {
                    if l.d + 2 >= MAXD {
                        out.refused = true;
                        return;
                    }
                    let byte = ((rr >> 41) & 0xFF) as u32;
                    l.path[l.d] = byte as u8;
                    l.d += 1;
                    out.covered += l.c.w as u64;
                    out.events += 1;
                    out.chain_steps += 1;
                    l.c.kb = (rr & 0xFFFFF) as u32 | byte << 24;
                    l.c.a = (l.c.a as i64 + (((rr >> 20) & 0x1FFFFF) as i64 - BIAS)) as u32;
                    continue;
                }
                l.arena[l.s] = l.c;
                l.chain = false;
            }
            if l.d + 2 >= MAXD {
                out.refused = true;
                return;
            }
            // one cell of the current frame
            let c = l.arena[l.i];
            let d = l.d;
            process_cell(g, c, d, &l.path, &mut l.arena, out);
            l.i += 1;
            if l.i == l.e {
                lane_finish(l, g, out);
                if !lane_pop(l, out) {
                    if next < chunks.len() {
                        l.arena.clear();
                        l.arena.extend_from_slice(&chunks[next]);
                        l.frames.push(Frame { s: 0, e: chunks[next].len() as u32, d: 0, byte: 0 });
                        next += 1;
                        lane_pop(l, out);
                    } else {
                        l.live = false;
                        live -= 1;
                    }
                }
            }
        }
    }
}

// ------------------------------------------------------------------------------------------------------------
#[inline(never)]
fn check(b: &Block, out: &Out) -> bool {
    let v = out.v as usize;
    let mut nxt = vec![u32::MAX; v];
    let mut wid = vec![0u32; v];
    let mut written = 0usize;
    for pc in &out.pieces {
        let (d0, i0, w, f) = (pc[0] as usize, pc[1], pc[2] as usize, pc[3]);
        for t in 0..w {
            if nxt[d0 + t] != u32::MAX {
                return false; // an X row written twice
            }
            nxt[d0 + t] = i0 + t as u32;
            wid[d0 + t] = f;
            written += 1;
        }
    }
    // Every X row on a psi cycle that holds an X row is written once.  Rows on cycles without X rows (only on
    // inputs that are not a single-cycle block) stay unwritten; they cannot affect the output, which follows p's
    // cycle only.
    if written > v {
        return false;
    }
    // Reference semantics: the decoder emits n bytes along p's cycle (psi from p, n steps), wrapping if the cycle
    // is shorter than n.  Spell words along xr_p's cycle of Psi_X until n bytes, truncating the last word.
    let mut x = out.xr_p as usize;
    let mut pos = 0usize;
    let mut steps = 0usize;
    while pos < b.n {
        if nxt[x] == u32::MAX {
            return false; // p's cycle not wired: a constructor bug
        }
        let f = wid[x] as usize;
        let lo = if f == 0 { 0 } else { out.doff[f - 1] as usize };
        let hi = out.doff[f] as usize;
        let take = (hi - lo).min(b.n - pos);
        if &b.t[pos..pos + take] != &out.dict[lo..lo + take] {
            return false;
        }
        pos += take;
        steps += 1;
        x = nxt[x] as usize;
    }
    let single = steps == v && x == out.xr_p as usize && written == v;
    if !single {
        eprintln!("note: not a single-cycle block (steps {} of V {}, written {}): wrapped along p's cycle", steps, v, written);
    }
    true
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() >= 4 && a[1] == "xport" {
        // spi--check: xport OUTDIR SSET ID... (HELD allowed: checker, after TRAIN was reproduced and the forecast frozen)
        let ids: Vec<usize> = a[4..].iter().map(|x| x.parse().unwrap()).collect();
        run_xport(&a[2], &a[3], &ids);
        return;
    }
    if a.len() < 8 {
        eprintln!("usage: spi-forest-kernel MODE SSET SEP K M REPEAT ID [ID ...]");
        std::process::exit(2);
    }
    let mode = a[1].as_str();
    let sset = a[2].as_str();
    let sep = a[3].as_bytes()[0];
    let k: usize = a[4].parse().unwrap();
    let m: usize = a[5].parse::<usize>().unwrap().max(k);
    let rep: usize = a[6].parse().unwrap();
    let ids: Vec<usize> = a[7..].iter().map(|x| x.parse().unwrap()).collect();
    if mode.ends_with('2') {
        for &id in &ids {
            if sset == "x1" {
                assert!(id < 117, "inventor: TRAIN only");
            } else {
                assert!(id % 50 == 0, "inventor: DEV only");
            }
        }
        run_v2(mode, sset, sep, m, rep, &ids);
        return;
    }
    for &id in &ids {
        if sset == "x1" {
            assert!(id < 117, "inventor: TRAIN only");
        } else {
            assert!(id % 50 == 0, "inventor: DEV only");
        }
    }
    let mut fr = Front { r: 0, rows: Vec::new(), flist: Vec::new(), fb: [0; 257], cnt: [0; 256], kp: 0 };
    let mut g = Graph { rec: Vec::new(), ehi: Vec::new(), erec: Vec::new(), n: 0, p: 0, kp: 0, p_extra: false, csep: 0, sep };
    let mut arena: Vec<Cell> = Vec::with_capacity(1 << 14);
    let mut frames: Vec<Frame> = Vec::with_capacity(1 << 12);
    let mut path = vec![0u8; MAXD];
    let mut lanes: Vec<Lane> = Vec::new();
    let mut chunks: Vec<Vec<Cell>> = Vec::new();
    for &id in &ids {
        let b = load(sset, id, mode == "check");
        front_emit(&b.l, b.p, &mut fr);
        if mode == "front" {
            println!("{{\"id\":{},\"r\":{}}}", id, fr.r);
            continue;
        }
        let mut t_merge = 0f64;
        let mut t_dfs = 0f64;
        let mut out = Out::default();
        for _ in 0..rep {
            let t0 = Instant::now();
            merge(&fr, b.n, b.p, sep, &mut g);
            let t1 = Instant::now();
            t_merge += (t1 - t0).as_secs_f64();
            if mode == "merge" {
                continue;
            }
            out = Out::default();
            out.pieces.reserve(1 << 14);
            out.dict.reserve(1 << 19);
            out.doff.reserve(1 << 13);
            let t2 = Instant::now();
            roots(&fr, &g, m, &mut out, &mut chunks);
            if k <= 1 {
                dfs(&g, &chunks, &mut out, &mut arena, &mut frames, &mut path);
            } else {
                dfs_k(&g, &chunks, k, &mut out, &mut lanes);
            }
            t_dfs += (Instant::now() - t2).as_secs_f64();
        }
        let exact = if mode == "check" { check(&b, &out) } else { false };
        let ok_cov = out.covered == b.n as u64;
        println!(
            "{{\"id\":{},\"n\":{},\"r\":{},\"edges\":{},\"multi\":{},\"V\":{},\"events\":{},\"chain_steps\":{},\"frames\":{},\"pieces\":{},\"words\":{},\"dict\":{},\"covered_ok\":{},\"refused\":{},\"exact\":{},\"us_merge\":{:.1},\"us_dfs\":{:.1}}}",
            id, b.n, fr.r, g.rec.len() - g.ehi.len().min(0) + g.ehi.len() - g.rec.iter().filter(|&&x| x & F_MULTI != 0).count(),
            g.rec.iter().filter(|&&x| x & F_MULTI != 0).count(), out.v, out.events, out.chain_steps, out.frames,
            out.pieces.len(), out.doff.len(), out.dict.len(), ok_cov, out.refused, exact,
            t_merge / rep as f64 * 1e6, t_dfs / rep as f64 * 1e6
        );
    }
}

// ============================================================================================================
// v2: lean kernels (pre-sized buffers, branchless merge advance, emission fused with byte grouping,
// local counters, 16 B edges holding (record, end row)).  These are the measured E1 kernels.
// ============================================================================================================
const M20: u64 = 0xFFFFF;
const M21: u64 = 0x1FFFFF;

#[derive(Clone, Copy, Default)]
struct Edge {
    rec: u64,
    hi: u32,
    _pad: u32,
}

struct Graph2 {
    rec: Vec<u64>,
    edges: Vec<Edge>,
    ne: usize,
    p: u32,
    kp: u32,
    p_extra: bool,
    csep: u32,
    sep: u8,
}

#[inline(always)]
fn pack2(fv: u64, fs: u64, byte: u64, sep: u64, kp: u64) -> u64 {
    let k2 = fv & M20;
    let st2 = (fv >> 20) & M20;
    k2 | ((st2 + BIAS as u64 - fs) << 20) | byte << 41 | ((byte == sep) as u64) << 49 | ((k2 == kp) as u64) << 50
}

#[inline(never)]
fn merge2(fr: &Front, p: usize, sep: u8, g: &mut Graph2) {
    let r = fr.r;
    if g.rec.len() < r {
        g.rec.resize(r, 0);
    }
    if g.edges.len() < 2 * r + 10 {
        g.edges.resize(2 * r + 10, Edge::default());
    }
    let kp = fr.kp as u64;
    g.kp = fr.kp;
    g.p = p as u32;
    g.sep = sep;
    g.p_extra = (at!(fr.rows, fr.kp as usize) & 0xFF) as u8 != sep;
    let mut csep = 0u32;
    for c in 0..(sep as usize) {
        csep += fr.cnt[c];
    }
    g.csep = csep;
    let sepw = sep as u64;
    let rows = &fr.rows[..r];
    let fl = &fr.flist[..r];
    let rec = &mut g.rec[..r];
    let edges = &mut g.edges[..];
    let mut fi = 0usize;
    let mut fbyte = 0usize;
    while fr.fb[fbyte + 1] as usize <= fi {
        fbyte += 1;
    }
    let mut nb = fr.fb[fbyte + 1] as usize;
    let mut fs: u64 = 0;
    let mut fv = at!(fl, 0);
    let mut fe: u64 = fv >> 40;
    let mut ks: u64 = 0;
    let mut ne = 0usize;
    let last = r - 1;
    for k in 0..r {
        let ke = ks + (at!(rows, k) >> 8) as u64;
        if ke <= fe {
            rec[k] = pack2(fv, fs, fbyte as u64, sepw, kp);
            let adv = (ke == fe) as u64;
            fi += adv as usize;
            fs += (fe - fs) * adv;
            fv = at!(fl, fi.min(last));
            fe = fs + (fv >> 40);
            while fi >= nb && fbyte < 255 {
                fbyte += 1;
                nb = at!(fr.fb, fbyte + 1) as usize;
            }
        } else {
            let off = ne as u64;
            loop {
                edges[ne] = Edge { rec: pack2(fv, fs, fbyte as u64, sepw, kp), hi: fe.min(ke) as u32, _pad: 0 };
                ne += 1;
                if fe > ke {
                    break;
                }
                let done = fe == ke;
                fi += 1;
                fs = fe;
                fv = at!(fl, fi.min(last));
                fe = fs + (fv >> 40);
                while fi >= nb && fbyte < 255 {
                    fbyte += 1;
                    nb = at!(fr.fb, fbyte + 1) as usize;
                }
                if done {
                    break;
                }
            }
            rec[k] = F_MULTI | off | ((ne as u64 - off) << 32);
        }
        ks = ke;
    }
    for t in 0..8 {
        edges[ne + t] = Edge { rec: 0, hi: u32::MAX, _pad: 0 };
    }
    g.ne = ne;
}


/// merge3 = merge2 with the F-piece record packed once per cursor advance (per-byte high bits kept in a register)
#[inline(never)]
fn merge3(fr: &Front, p: usize, sep: u8, g: &mut Graph2) {
    let r = fr.r;
    if g.rec.len() < r {
        g.rec.resize(r, 0);
    }
    if g.edges.len() < 2 * r + 10 {
        g.edges.resize(2 * r + 10, Edge::default());
    }
    let kp = fr.kp as u64;
    g.kp = fr.kp;
    g.p = p as u32;
    g.sep = sep;
    g.p_extra = (at!(fr.rows, fr.kp as usize) & 0xFF) as u8 != sep;
    let mut csep = 0u32;
    for c in 0..(sep as usize) {
        csep += fr.cnt[c];
    }
    g.csep = csep;
    let rows = &fr.rows[..r];
    let fl = &fr.flist[..r];
    let rec = &mut g.rec[..r];
    let edges = &mut g.edges[..];
    let mut fi = 0usize;
    let mut fbyte = 0usize;
    while fr.fb[fbyte + 1] as usize <= fi {
        fbyte += 1;
    }
    let mut nb = fr.fb[fbyte + 1] as usize;
    let hib = |b: usize| -> u64 { (b as u64) << 41 | ((b == sep as usize) as u64) << 49 };
    let mut bh = hib(fbyte);
    let mut fs: u64 = 0;
    let mut fv = at!(fl, 0);
    let mut fe: u64 = fv >> 40;
    // record of the current F-piece: target k', delta (st' - LFst) + BIAS, byte, SEP, KP
    let pk = |fv: u64, fs: u64, bh: u64| -> u64 {
        let k2 = fv & M20;
        k2 | ((((fv >> 20) & M20) + BIAS as u64 - fs) << 20) | bh | ((k2 == kp) as u64) << 50
    };
    let mut fpk = pk(fv, fs, bh);
    let mut ks: u64 = 0;
    let mut ne = 0usize;
    let last = r - 1;
    for k in 0..r {
        let ke = ks + (at!(rows, k) >> 8) as u64;
        if ke <= fe {
            set!(rec, k, fpk);
            let adv = (ke == fe) as u64;
            fi += adv as usize;
            fs += (fe - fs) * adv;
            fv = at!(fl, fi.min(last));
            fe = fs + (fv >> 40);
            if fi >= nb {
                while fi >= nb && fbyte < 255 {
                    fbyte += 1;
                    nb = at!(fr.fb, fbyte + 1) as usize;
                }
                bh = hib(fbyte);
            }
            fpk = pk(fv, fs, bh);
        } else {
            let off = ne as u64;
            loop {
                set!(edges, ne, Edge { rec: fpk, hi: fe.min(ke) as u32, _pad: 0 });
                ne += 1;
                if fe > ke {
                    break;
                }
                let done = fe == ke;
                fi += 1;
                fs = fe;
                fv = at!(fl, fi.min(last));
                fe = fs + (fv >> 40);
                if fi >= nb {
                    while fi >= nb && fbyte < 255 {
                        fbyte += 1;
                        nb = at!(fr.fb, fbyte + 1) as usize;
                    }
                    bh = hib(fbyte);
                }
                fpk = pk(fv, fs, bh);
                if done {
                    break;
                }
            }
            set!(rec, k, F_MULTI | off | ((ne as u64 - off) << 32));
        }
        ks = ke;
    }
    for t in 0..8 {
        edges[ne + t] = Edge { rec: 0, hi: u32::MAX, _pad: 0 };
    }
    g.ne = ne;
}

const CAP: usize = 1 << 16;
const FCAP: usize = 1 << 14;

struct Ws {
    arena: Vec<Cell>,
    frames: Vec<Frame>,
    path: Vec<u8>,
}

#[cold]
#[inline(never)]
fn p_split(g: &Graph2, k2: u32, byte: u32, a2: u32, w: u32, o: u32, d: usize, path: &[u8], arena: &mut [Cell], top: &mut usize, out: &mut Out) {
    let p = g.p;
    if g.p_extra && a2 <= p && p < a2 + w {
        if a2 < p {
            arena[*top] = Cell { kb: k2 | byte << 24, a: a2, w: p - a2, o };
            *top += 1;
        }
        let wid = out.doff.len() as u32;
        out.dict.extend_from_slice(&path[1..=d]);
        out.dict.push(byte as u8);
        out.doff.push(out.dict.len() as u32);
        out.pieces.push([o + (p - a2), out.xr_p, 1, wid]);
        if p + 1 < a2 + w {
            arena[*top] = Cell { kb: k2 | byte << 24, a: p + 1, w: a2 + w - p - 1, o: o + (p - a2) + 1 };
            *top += 1;
        }
    } else {
        arena[*top] = Cell { kb: k2 | byte << 24, a: a2, w, o };
        *top += 1;
    }
}

#[inline(always)]
fn first_edge2(es: &[Edge], a: u32) -> usize {
    let deg = es.len();
    if deg <= 8 {
        let mut c = 0usize;
        for e in es {
            c += (e.hi <= a) as usize;
        }
        c
    } else {
        let mut base = 0usize;
        let mut len = deg;
        while len > 1 {
            let half = len / 2;
            base += half * (at!(es, base + half - 1).hi <= a) as usize;
            len -= half;
        }
        base + (at!(es, base).hi <= a) as usize
    }
}

/// first edge of run edges[off..off+deg] whose end row is > a.  deg <= 8: a fixed 8-entry count (entries past
/// the run belong to later runs, whose end rows are larger, or are u32::MAX padding), no data-dependent exit.
#[inline(always)]
fn first_edge3(edges: &[Edge], off: usize, deg: usize, a: u32) -> usize {
    if deg <= 8 {
        let mut c = 0usize;
        for t in 0..8 {
            c += (at!(edges, off + t).hi <= a) as usize;
        }
        c
    } else {
        let mut base = 0usize;
        let mut len = deg;
        while len > 1 {
            let half = len / 2;
            base += half * (at!(edges, off + base + half - 1).hi <= a) as usize;
            len -= half;
        }
        base + (at!(edges, off + base).hi <= a) as usize
    }
}

#[inline(never)]
fn dfs2(g: &Graph2, chunks: &[Vec<Cell>], out: &mut Out, ws: &mut Ws) {
    let rec = &g.rec[..];
    let edges = &g.edges[..g.ne + 8];
    let arena = &mut ws.arena[..];
    let frames = &mut ws.frames[..];
    let path = &mut ws.path[..];
    let sep = g.sep as u32;
    let csep = g.csep;
    let (p, p_extra) = (g.p, g.p_extra);
    let mut events = 0u64;
    let mut covered = 0u64;
    let mut chain = 0u64;
    let mut nfr = 0u64;
    'chunks: for ch in chunks {
        let len = ch.len();
        if len > CAP / 2 {
            out.refused = true;
            break;
        }
        arena[..len].copy_from_slice(ch);
        frames[0] = Frame { s: 0, e: len as u32, d: 0, byte: 0 };
        let mut ftop = 1usize;
        while ftop > 0 {
            ftop -= 1;
            let f = at!(frames, ftop);
            let (s, e) = (f.s as usize, f.e as usize);
            let mut d = f.d as usize;
            set!(path, d, f.byte as u8); // word bytes live in path[1..=d]
            nfr += 1;
            let mut top = e;
            if e - s == 1 {
                let mut c = at!(arena, s);
                loop {
                    let rr = atc!(rec, (c.kb as u64 & M20) as usize);
                    if rr & STOP != 0 {
                        break;
                    }
                    d += 1;
                    if d >= MAXD - 2 {
                        out.refused = true;
                        break 'chunks;
                    }
                    let byte = ((rr >> 41) & 0xFF) as u32;
                    set!(path, d, byte as u8);
                    covered += c.w as u64;
                    events += 1;
                    chain += 1;
                    c.kb = (rr & M20) as u32 | byte << 24;
                    c.a = c.a.wrapping_add(((rr >> 20) & M21) as u32).wrapping_sub(BIAS as u32);
                }
                set!(arena, s, c);
            }
            if d >= MAXD - 2 || top + 4096 > CAP {
                out.refused = true;
                break 'chunks;
            }
            let mut ovf = false;
            let mut gs = top;
            let mut gb = u32::MAX;
            macro_rules! close {
                () => {
                    if gb == sep {
                        let wid = out.doff.len() as u32;
                        out.dict.extend_from_slice(&path[1..=d]);
                        out.dict.push(sep as u8);
                        out.doff.push(out.dict.len() as u32);
                        for c in &arena[gs..top] {
                            out.pieces.push([c.o, c.a, c.w, wid]);
                        }
                        top = gs;
                    } else if gb != u32::MAX {
                        if ftop >= FCAP {
                            out.refused = true;
                            break 'chunks;
                        }
                        set!(frames, ftop, Frame { s: gs as u32, e: top as u32, d: d as u32 + 1, byte: gb });
                        ftop += 1;
                    }
                };
            }
            macro_rules! emit {
                ($rr:expr, $a:expr, $w:expr, $o:expr) => {{
                    let rr: u64 = $rr;
                    let byte = ((rr >> 41) & 0xFF) as u32;
                    if byte != gb {
                        close!();
                        gs = top;
                        gb = byte;
                    }
                    let k2 = (rr & M20) as u32;
                    let a: u32 = $a;
                    if top + 2 > CAP {
                        // spi--check fk2: arena guard (the per-frame `top + 4096 > CAP` check does not bound a frame's children)
                        ovf = true;
                    } else {
                    let a2 = a.wrapping_add(((rr >> 20) & M21) as u32).wrapping_sub(BIAS as u32);
                    events += 1;
                    if rr & (F_SEP | F_KP) == 0 {
                        set!(arena, top, Cell { kb: k2 | byte << 24, a: a2, w: $w, o: $o });
                        top += 1;
                    } else if rr & F_SEP != 0 {
                        set!(arena, top, Cell { kb: k2 | byte << 24, a: a - csep + (p_extra && a2 > p) as u32, w: $w, o: $o });
                        top += 1;
                    } else {
                        p_split(g, k2, byte, a2, $w, $o, d, path, arena, &mut top, out);
                    }
                    }
                }};
            }
            for i in s..e {
                let c = at!(arena, i);
                let rr = at!(rec, (c.kb as u64 & M20) as usize);
                covered += c.w as u64;
                if rr & F_MULTI == 0 {
                    emit!(rr, c.a, c.w, c.o);
                } else {
                    let off = (rr & 0xFFFF_FFFF) as usize;
                    let deg = ((rr >> 32) & M20) as usize;
                    let mut j = off + first_edge3(edges, off, deg, c.a);
                    let es = edges;
                    let end = c.a + c.w;
                    let mut lo = c.a;
                    loop {
                        let ed = at!(es, j);
                        let h = ed.hi;
                        let tp = h.min(end);
                        emit!(ed.rec, lo, tp - lo, c.o + (lo - c.a));
                        if h >= end {
                            break;
                        }
                        lo = h;
                        j += 1;
                    }
                }
            }
            close!();
            MAX_TOP.fetch_max(top, std::sync::atomic::Ordering::Relaxed);
            if ovf {
                out.refused = true;
                break 'chunks;
            }
        }
    }
    out.events = events;
    out.covered = covered;
    out.chain_steps = chain;
    out.frames = nfr;
}

/// roots for Graph2 (same as `roots`, reading kp / p_extra from Graph2)
#[inline(never)]
fn roots2(fr: &Front, g: &Graph2, m: usize, out: &mut Out, chunks: &mut Vec<Vec<Cell>>) {
    let g1 = Graph { rec: Vec::new(), ehi: Vec::new(), erec: Vec::new(), n: 0, p: g.p, kp: g.kp, p_extra: g.p_extra, csep: g.csep, sep: g.sep };
    roots(fr, &g1, m, out, chunks);
}

fn run_v2(mode: &str, sset: &str, sep: u8, m: usize, rep: usize, ids: &[usize]) {
    let mut fr = Front { r: 0, rows: Vec::new(), flist: Vec::new(), fb: [0; 257], cnt: [0; 256], kp: 0 };
    let mut g = Graph2 { rec: Vec::new(), edges: Vec::new(), ne: 0, p: 0, kp: 0, p_extra: false, csep: 0, sep };
    let mut ws = Ws { arena: vec![Cell::default(); CAP], frames: vec![Frame { s: 0, e: 0, d: 0, byte: 0 }; FCAP], path: vec![0u8; MAXD] };
    let mut chunks: Vec<Vec<Cell>> = Vec::new();
    // pre-size the per-worker run-graph buffers once (outside the measured functions; a decoder sizes them from
    // the 900k-row block cap once per worker): r_max over the requested blocks
    let mut r_max = 0usize;
    for &id in ids {
        let b = load(sset, id, false);
        let mut r = 1usize;
        for i in 1..b.n {
            r += (b.l[i] != b.l[i - 1]) as usize;
        }
        r_max = r_max.max(r);
    }
    g.rec.resize(r_max, 0);
    g.edges.resize(2 * r_max + 10, Edge::default());
    let mut out = Out::default();
    out.pieces.reserve(1 << 15);
    out.dict.reserve(1 << 20);
    out.doff.reserve(1 << 14);
    for &id in ids {
        let b = load(sset, id, mode == "check2");
        front_emit(&b.l, b.p, &mut fr);
        let mut t_merge = 0f64;
        let mut t_dfs = 0f64;
        for _ in 0..rep {
            let t0 = Instant::now();
            if mode.starts_with("m2") {
                merge2(&fr, b.p, sep, &mut g);
            } else {
                merge3(&fr, b.p, sep, &mut g);
            }
            t_merge += t0.elapsed().as_secs_f64();
            if mode == "merge2" {
                continue;
            }
            out.pieces.clear();
            out.dict.clear();
            out.doff.clear();
            out.refused = false;
            let t2 = Instant::now();
            roots2(&fr, &g, m, &mut out, &mut chunks);
            dfs2(&g, &chunks, &mut out, &mut ws);
            t_dfs += t2.elapsed().as_secs_f64();
        }
        let exact = if mode == "check2" { check(&b, &out) } else { false };
        let multi = g.rec[..fr.r].iter().filter(|&&x| x & F_MULTI != 0).count();
        // emission order: pieces whose domain start is below the previous piece's (0 means no final piece sort)
        let inv = out.pieces.windows(2).filter(|w| w[1][0] < w[0][0]).count();
        // the same pieces with the word groups taken in reverse emission order (siblings pop LIFO): a sequential
        // reversal, no sort; count the inversions that remain
        let mut rev: Vec<[u32; 4]> = Vec::with_capacity(out.pieces.len());
        let mut hi = out.pieces.len();
        while hi > 0 {
            let mut lo = hi - 1;
            while lo > 0 && out.pieces[lo - 1][3] == out.pieces[hi - 1][3] {
                lo -= 1;
            }
            rev.extend_from_slice(&out.pieces[lo..hi]);
            hi = lo;
        }
        let inv_rev = rev.windows(2).filter(|w| w[1][0] < w[0][0]).count();
        if std::env::var("SPI_DUMP_INV").is_ok() {
            for (i, w) in rev.windows(2).enumerate() {
                if w[1][0] < w[0][0] {
                    eprintln!("inv at {}: {:?} -> {:?}", i, w[0], w[1]);
                }
            }
        }
        println!(
            "{{\"id\":{},\"n\":{},\"r\":{},\"edges\":{},\"multi\":{},\"V\":{},\"events\":{},\"chain_steps\":{},\"frames\":{},\"pieces\":{},\"words\":{},\"dict\":{},\"order_inversions\":{},\"order_inversions_wordrev\":{},\"covered_ok\":{},\"refused\":{},\"exact\":{},\"us_merge\":{:.1},\"us_dfs\":{:.1}}}",
            id, b.n, fr.r, fr.r - multi + g.ne, multi, out.v, out.events, out.chain_steps, out.frames, out.pieces.len(),
            out.doff.len(), out.dict.len(), inv, inv_rev, out.covered == b.n as u64, out.refused, exact,
            t_merge / rep as f64 * 1e6, t_dfs / rep as f64 * 1e6
        );
    }
}


// ============================================================================================================
// spi--check additions (not part of the measured kernels): export the constructor's output in the consumer's
// SPI1 format, so that constructor + consumer run end to end. The measured functions (merge3, roots2, dfs2) are
// called unchanged. Admission guards are Open's front checks (map/open-route.md s7): 1 <= n <= 900,000, p < n.
// final_n (length after RLE1) and the CRC are oracle CHECK values only: the consumer computes its own final length
// from the pieces and edited words and asserts equality; neither feeds any computation.
// ============================================================================================================
fn crc_tab() -> [u32; 256] {
    let mut t = [0u32; 256];
    for (i, e) in t.iter_mut().enumerate() {
        let mut c = (i as u32) << 24;
        for _ in 0..8 {
            c = if c & 0x8000_0000 != 0 { (c << 1) ^ 0x04C1_1DB7 } else { c << 1 };
        }
        *e = c;
    }
    t
}

fn unrle_len_crc(t: &[u8]) -> (usize, u32) {
    let tab = crc_tab();
    let mut c = !0u32;
    let mut n = 0usize;
    let mut put = |b: u8, c: &mut u32| {
        *c = (*c << 8) ^ tab[((*c >> 24) ^ u32::from(b)) as usize];
    };
    let (mut prev, mut run) = (-1i32, 0u32);
    let mut i = 0;
    while i < t.len() {
        let ch = t[i];
        put(ch, &mut c);
        n += 1;
        if i32::from(ch) == prev {
            run += 1;
        } else {
            prev = i32::from(ch);
            run = 1;
        }
        if run == 4 && i + 1 < t.len() {
            for _ in 0..t[i + 1] {
                put(ch, &mut c);
                n += 1;
            }
            i += 2;
            prev = -1;
            run = 0;
            continue;
        }
        i += 1;
    }
    (n, !c)
}

fn run_xport(outdir: &str, sset: &str, ids: &[usize]) {
    let mut fr = Front { r: 0, rows: Vec::new(), flist: Vec::new(), fb: [0; 257], cnt: [0; 256], kp: 0 };
    let mut g = Graph2 { rec: Vec::new(), edges: Vec::new(), ne: 0, p: 0, kp: 0, p_extra: false, csep: 0, sep: b',' };
    let mut ws = Ws { arena: vec![Cell::default(); CAP], frames: vec![Frame { s: 0, e: 0, d: 0, byte: 0 }; FCAP], path: vec![0u8; MAXD] };
    let mut chunks: Vec<Vec<Cell>> = Vec::new();
    let mut out = Out::default();
    for &id in ids {
        let b = load(sset, id, true);
        let crc_override = std::env::var("SPI_CRC").ok();
        // admission (Open's front checks): one compare each
        let no_admit = std::env::var("SPI_NO_ADMIT").is_ok(); // test only: shows the admission guard is load-bearing
        if !no_admit && (b.n == 0 || b.n > 900_000 || b.p >= b.n) {
            println!("{{\"id\":{},\"sset\":\"{}\",\"n\":{},\"p\":{},\"admitted\":false}}", id, sset, b.n, b.p);
            continue;
        }
        front_emit(&b.l, b.p, &mut fr);
        if g.rec.len() < fr.r {
            g.rec.resize(fr.r, 0);
        }
        if g.edges.len() < 2 * fr.r + 10 {
            g.edges.resize(2 * fr.r + 10, Edge::default());
        }
        merge3(&fr, b.p, b',', &mut g);
        out.pieces.clear();
        out.dict.clear();
        out.doff.clear();
        out.refused = false;
        roots2(&fr, &g, 1, &mut out, &mut chunks);
        dfs2(&g, &chunks, &mut out, &mut ws);
        let own_exact = if out.refused { false } else { check(&b, &out) };
        if out.refused {
            MAX_TOP.store(0, std::sync::atomic::Ordering::Relaxed);
            println!("{{\"id\":{},\"sset\":\"{}\",\"n\":{},\"admitted\":true,\"refused\":true,\"events\":{}}}", id, sset, b.n, out.events);
            continue;
        }
        // pieces in domain order (the checked consumer's tiling guard needs it): charged in the ledger as a
        // 1.577 M x1 record sort, or replaced by an order-free wiring guard
        let mut pcs = out.pieces.clone();
        let inv = pcs.windows(2).filter(|w| w[1][0] < w[0][0]).count();
        pcs.sort_unstable_by_key(|q| q[0]);
        let d = out.doff.len();
        let lam = out.dict.len();
        let mut off: Vec<u32> = Vec::with_capacity(d + 1);
        off.push(0);
        off.extend_from_slice(&out.doff);
        let g1 = !(0..d).any(|k| off[k + 1] - off[k] == 1 && out.dict[off[k] as usize] == b',');
        let (final_n, crc_t) = unrle_len_crc(&b.t);
        let crc = match &crc_override {
            Some(_) => crc_t,
            None => manifest_crc(sset, id).unwrap_or(crc_t),
        };
        let mut f: Vec<u8> = Vec::new();
        f.extend_from_slice(b"SPI1");
        for x in [b.n as u64, out.v as u64, out.xr_p as u64, pcs.len() as u64, d as u64, lam as u64, final_n as u64, crc as u64, g1 as u64, 1u64] {
            f.extend_from_slice(&x.to_le_bytes());
        }
        for q in &pcs {
            for x in q {
                f.extend_from_slice(&x.to_le_bytes());
            }
        }
        for x in &off {
            f.extend_from_slice(&x.to_le_bytes());
        }
        f.extend_from_slice(&out.dict);
        std::fs::write(format!("{}/{}-{}.spi", outdir, sset, id), &f).expect("write");
        let maxw = (0..d).map(|k| off[k + 1] - off[k]).max().unwrap_or(0);
        println!(
            "{{\"id\":{},\"sset\":\"{}\",\"n\":{},\"admitted\":true,\"refused\":false,\"r\":{},\"V\":{},\"events\":{},\"pieces\":{},\"walk_order_inversions\":{},\"words\":{},\"lambda\":{},\"max_word\":{},\"max_top\":{},\"g1\":{},\"covered_ok\":{},\"own_exact\":{},\"final_n\":{},\"crc_t\":{},\"crc\":{}}}",
            id, sset, b.n, fr.r, out.v, out.events, pcs.len(), inv, d, lam, maxw, MAX_TOP.swap(0, std::sync::atomic::Ordering::Relaxed), g1, out.covered == b.n as u64, own_exact, final_n, crc_t, crc
        );
    }
}

fn manifest_crc(sset: &str, id: usize) -> Option<u32> {
    let man = std::fs::read_to_string(format!("{}/{}/manifest.tsv", data_dir(), sset)).ok()?;
    for line in man.lines().skip(1) {
        let f: Vec<&str> = line.split('\t').collect();
        if f[0].parse::<usize>().ok()? == id {
            return f[4].parse::<u64>().ok().map(|x| x as u32);
        }
    }
    None
}
