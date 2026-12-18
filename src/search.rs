//! Research only (`bwt-search`, claim `backward-search`): a substring query over a whole .bz2
//! answered from each block's BWT, after the Huffman scan and `runs::front`, inverting only the
//! blocks that may hold a match. The design, its exactness argument (E1-E4) and the frozen
//! projection are research/explorations/backward-search/DESIGN.md.
//!
//! Each block's run records (`runs::front`) give its BWT's last column `L`. A table of checkpoints
//! every [`CK`] records, for the pattern's bytes only, supports backward search. The search
//! answers about `T'`, the block's text after bzip2's first run-length stage (RLE1), taken
//! cyclically. That is a *filter*: a block whose filter is zero holds no occurrence that starts
//! and ends inside it, and a block it passes is decoded (production's per-block route, CRC
//! checked) and counted. Occurrences across a block boundary are resolved in order from each
//! block's first output byte and a superset of its last (decoded on demand where one may cross).
//!
//! Without the feature the decoder compiles exactly as shipped.
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{mpsc, Condvar, Mutex};

use memchr::memmem;

use crate::bits::Bits;
use crate::block::{
    self, CompactItem, CompactSymbols, ScanScratch, SymBuf, BLOCK_MAGIC, END_MAGIC,
};
use crate::stream::{CompactEvent, Scanner, SliceSource};
use crate::{open, pooled, runs, Error, ErrorKind, Kernels, Scratch};

/// Checkpoint interval, in run records
pub const CK: usize = 64;

/// How a query runs
#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// worker threads (at least 1). The serial-scan route adds a scanner thread; both routes
    /// merge on the calling thread
    pub threads: usize,
    /// find the blocks with the pooled finder (`pooled::block_magics`) and scan them on the
    /// workers, the chain checked in order; anything it does not accept falls back to the
    /// serial scan
    pub parallel_scan: bool,
    /// decode every block (no filter): every block's CRC is checked, as a decode checks it
    pub verify_all: bool,
    /// (count and block list) take a candidate block's count from its BWT where it is proven
    /// exact (no RLE1 group of a pattern byte, no occurrence after a group; the occurrences
    /// across the cyclic origin taken off), decoding only the rest
    pub certify: bool,
}

impl Options {
    pub fn new(threads: usize) -> Self {
        Options {
            threads: threads.max(1),
            parallel_scan: true,
            verify_all: false,
            certify: true,
        }
    }
}

/// What a query did, for the record
#[derive(Clone, Debug, Default)]
pub struct Stats {
    /// blocks in the input
    pub blocks: u64,
    /// blocks decoded because they are runts (fewer rows than the pattern needs)
    pub runts: u64,
    /// blocks the filter passed (each decoded on a worker)
    pub candidates: u64,
    /// candidates that held an occurrence (the rest were the filter's false positives)
    pub hit_blocks: u64,
    /// candidates counted from their BWT, proven exact, without a decode
    pub certified: u64,
    /// blocks decoded on the calling thread for a seam
    pub seam_decodes: u64,
    /// blocks decoded on the calling thread to complete a line
    pub line_decodes: u64,
    /// whether the parallel scan's chain fell back to the serial scan
    pub fell_back: bool,
    /// blocks whose CRC was not checked (never decoded). A block whose symbols are valid but
    /// whose bytes do not match its stored CRC is found only by decoding it: where such a block
    /// is filtered out, the answer is given without that check (production's `decode` would
    /// fail with `BlockCrc`). `Options::verify_all` checks every block, at a decode's cost
    pub crc_unchecked: u64,
}

/// One block that holds occurrences: its index (counted across streams, from 0) and how many
/// occurrences start in it
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BlockCount {
    pub block: u64,
    pub count: u64,
}

/// Occurrences of `pat` in the decoded input, overlapping ones included. `pat` is not empty.
pub fn count(data: &[u8], pat: &[u8], opts: Options) -> Result<(u64, Stats), Error> {
    let mut total = 0;
    let stats = run(data, pat, opts, Mode::Count, &mut |e| {
        if let Emit::Count(_, c) = e {
            total += c;
        }
    })?;
    Ok((total, stats))
}

/// The blocks holding occurrences, in order, each with the occurrences that start in it
pub fn blocks(data: &[u8], pat: &[u8], opts: Options) -> Result<(Vec<BlockCount>, Stats), Error> {
    let mut by = BTreeMap::new();
    let stats = run(data, pat, opts, Mode::Count, &mut |e| {
        if let Emit::Count(b, c) = e {
            *by.entry(b).or_insert(0) += c;
        }
    })?;
    let v = by
        .into_iter()
        .filter(|&(_, c)| c > 0)
        .map(|(block, count)| BlockCount { block, count })
        .collect();
    Ok((v, stats))
}

/// Each line holding an occurrence of `pat`, in file order, given to `sink` in one or more
/// pieces (a line's last piece ends with its newline, except a last line without one).
/// Returns the number of lines. `pat` is not empty and holds no newline (as for grep, a line is
/// the unit; `count` and `blocks` take any pattern).
pub fn lines(
    data: &[u8],
    pat: &[u8],
    opts: Options,
    mut sink: impl FnMut(&[u8]),
) -> Result<(u64, Stats), Error> {
    assert!(!pat.contains(&b'\n'), "lines: the pattern holds a newline");
    let mut n = 0;
    let stats = run(data, pat, opts, Mode::Lines, &mut |e| match e {
        Emit::Piece(p) => sink(p),
        Emit::LineEnd => n += 1,
        Emit::Count(..) => {}
    })?;
    Ok((n, stats))
}

// ---- the pattern ------------------------------------------------------------------------------

/// The pattern's filter (DESIGN.md, E1)
struct Plan {
    p: Vec<u8>,
    /// a block passes if any of these holds: every pattern in a conjunct occurs in `T'`
    any_of: Vec<Vec<Vec<u8>>>,
    /// its maximal runs (byte, length)
    runs: Vec<(u8, usize)>,
    /// a block of fewer rows is always decoded (it may decode to fewer than |P| - 1 bytes)
    runt_rows: usize,
    /// (a, b) with a = P[j-1], b = P[j], 1 <= j < |P|: a boundary whose left block may end in
    /// `a` and whose right block starts with `b` may hold a crossing occurrence
    pairs: Vec<u64>,
    /// bytes of P[1..] (a block starting with one may end a crossing occurrence) and of
    /// P[..|P|-1] (a block ending with one may start one)
    later: [bool; 256],
    earlier: [bool; 256],
}

impl Plan {
    fn new(p: &[u8]) -> Plan {
        assert!(!p.is_empty(), "search: the pattern is empty");
        let mut runs: Vec<(u8, usize)> = Vec::new();
        for &c in p {
            match runs.last_mut() {
                Some((b, l)) if *b == c => *l += 1,
                _ => runs.push((c, 1)),
            }
        }
        let any_of = if runs.len() == 1 {
            let (c, l) = runs[0];
            vec![vec![vec![c; l.min(4)]]]
        } else {
            // the core S: r_2.. while each is at most three bytes, ending after the first four
            // bytes of the first longer run (or of the last run)
            let mut core = Vec::new();
            for (i, &(c, l)) in runs.iter().enumerate().skip(1) {
                core.extend(std::iter::repeat(c).take(l.min(4)));
                if l >= 4 || i == runs.len() - 1 {
                    break;
                }
            }
            let (c1, l1) = runs[0];
            let mut v = vec![vec![core.clone(), vec![c1; 4]]];
            if l1 <= 3 {
                let mut lit = vec![c1; l1];
                lit.extend_from_slice(&core);
                v.push(vec![lit]);
            }
            v
        };
        let mut pairs = vec![0u64; 1024];
        for w in p.windows(2) {
            let i = (w[0] as usize) << 8 | w[1] as usize;
            pairs[i >> 6] |= 1 << (i & 63);
        }
        let (mut later, mut earlier) = ([false; 256], [false; 256]);
        for &c in &p[1..] {
            later[c as usize] = true;
        }
        for &c in &p[..p.len() - 1] {
            earlier[c as usize] = true;
        }
        Plan {
            p: p.to_vec(),
            runs,
            any_of,
            runt_rows: 2 * p.len() + 8,
            pairs,
            later,
            earlier,
        }
    }

    fn pair(&self, a: u8, b: u8) -> bool {
        let i = (a as usize) << 8 | b as usize;
        self.pairs[i >> 6] >> (i & 63) & 1 != 0
    }

    /// A boundary may hold a crossing occurrence: some byte the left block may end with, then
    /// the right block's first byte, is a pair of adjacent pattern bytes
    fn seam(&self, last: &[u8], first: u8) -> bool {
        self.p.len() > 1 && last.iter().any(|&a| self.pair(a, first))
    }
}

// ---- one block's checkpoints ------------------------------------------------------------------

/// Checkpoints over a block's run records: every byte's count before each [`SNAP`]-record
/// snapshot. One table serves the backward search, LF and Psi
#[derive(Default)]
struct Index {
    /// C[c]: rows of bytes below c
    cc: Vec<u32>,
    /// every byte's occurrences before each snapshot, and its first row
    snaps: Vec<u32>,
    snap_row: Vec<u32>,
}

/// Snapshot interval, in run records
pub const SNAP: usize = 512;

impl Index {
    /// Builds the table
    fn build(&mut self, recs: &[u16], counts: &[u32; 256]) {
        self.cc.clear();
        let mut acc = 0u32;
        for &c in counts.iter() {
            self.cc.push(acc);
            acc += c;
        }
        self.cc.push(acc);
        self.snaps.clear();
        self.snap_row.clear();
        let mut all = [0u32; 256];
        let mut r = 0u32;
        for chunk in recs.chunks(SNAP) {
            self.snap_row.push(r);
            self.snaps.extend_from_slice(&all);
            for &x in chunk {
                let len = u32::from(x & 0xff);
                all[(x >> 8) as usize] += len;
                r += len;
            }
        }
    }

    /// L[i]
    fn at(&self, recs: &[u16], i: u32) -> u8 {
        let k = self.snap_row.partition_point(|&r| r <= i) - 1;
        let mut r = self.snap_row[k];
        for &x in &recs[k * SNAP..] {
            let len = u32::from(x & 0xff);
            if i < r + len {
                return (x >> 8) as u8;
            }
            r += len;
        }
        unreachable!("row {i} past the records")
    }

    /// The rows of `q`'s occurrences in `T'`, cyclically (empty: lo == hi)
    fn interval(&self, recs: &[u16], q: &[u8], n: u32) -> (u32, u32) {
        let (mut lo, mut hi) = (0u32, n);
        for &c in q.iter().rev() {
            (lo, hi) = self.extend(recs, lo, hi, c);
            if lo >= hi {
                return (0, 0);
            }
        }
        (lo, hi)
    }

    /// The rows of `c` followed by the occurrences in rows lo..hi
    fn extend(&self, recs: &[u16], lo: u32, hi: u32, c: u8) -> (u32, u32) {
        let b = self.cc[c as usize];
        (
            b + self.rank_any(recs, c, lo),
            b + self.rank_any(recs, c, hi),
        )
    }

    /// The distinct bytes of L[lo..hi]
    fn distinct(&self, recs: &[u16], lo: u32, hi: u32) -> Vec<u8> {
        let mut seen = [false; 256];
        let k = self.snap_row.partition_point(|&r| r <= lo) - 1;
        let mut r = self.snap_row[k];
        for &x in &recs[k * SNAP..] {
            if r >= hi {
                break;
            }
            let len = u32::from(x & 0xff);
            if r + len > lo {
                seen[(x >> 8) as usize] = true;
            }
            r += len;
        }
        (0..=255u8).filter(|&c| seen[c as usize]).collect()
    }

    /// Occurrences of `q` in `T'`, cyclically: backward search
    fn count(&self, recs: &[u16], q: &[u8], n: u32) -> u32 {
        let (mut lo, mut hi) = (0u32, n);
        for &c in q.iter().rev() {
            lo = self.cc[c as usize] + self.rank_any(recs, c, lo);
            hi = self.cc[c as usize] + self.rank_any(recs, c, hi);
            if lo >= hi {
                return 0;
            }
        }
        hi - lo
    }

    /// Occurrences of any byte `c` in L[..i] (from the 256-way snapshots)
    fn rank_any(&self, recs: &[u16], c: u8, i: u32) -> u32 {
        let k = self.snap_row.partition_point(|&r| r <= i) - 1;
        let mut r = self.snap_row[k];
        let mut acc = self.snaps[k * 256 + c as usize];
        for &x in &recs[k * SNAP..] {
            if r >= i {
                break;
            }
            let len = u32::from(x & 0xff);
            if (x >> 8) as u8 == c {
                acc += len.min(i - r);
            }
            r += len;
        }
        acc
    }

    /// The row of the `j`-th (from 0) occurrence of `c` in L
    fn select(&self, recs: &[u16], c: u8, j: u32) -> u32 {
        let col = |k: usize| self.snaps[k * 256 + c as usize];
        let (mut lo, mut hi) = (0usize, self.snap_row.len());
        while hi - lo > 1 {
            let mid = (lo + hi) / 2;
            if col(mid) <= j {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let (mut r, mut acc) = (self.snap_row[lo], col(lo));
        for &x in &recs[lo * SNAP..] {
            let len = u32::from(x & 0xff);
            if (x >> 8) as u8 == c {
                if acc + len > j {
                    return r + (j - acc);
                }
                acc += len;
            }
            r += len;
        }
        unreachable!("select past the records")
    }

    /// `T'`'s first `h` bytes, forward from `orig_ptr` by Psi
    fn head(&self, recs: &[u16], orig_ptr: u32, h: usize, out: &mut Vec<u8>) {
        out.clear();
        let mut i = orig_ptr;
        for t in 0..h {
            let c = self.first(i);
            out.push(c);
            if t + 1 < h {
                i = self.select(recs, c, i - self.cc[c as usize]);
            }
        }
    }

    /// `T'`'s last `h` bytes (in text order), backward from `orig_ptr` by LF
    fn tail(&self, recs: &[u16], orig_ptr: u32, h: usize, out: &mut Vec<u8>) {
        out.clear();
        let mut i = orig_ptr;
        for t in 0..h {
            let c = self.at(recs, i);
            out.push(c);
            if t + 1 < h {
                i = self.cc[c as usize] + self.rank_any(recs, c, i);
            }
        }
        out.reverse();
    }

    /// F[i]: the byte whose rows hold row i
    fn first(&self, i: u32) -> u8 {
        (self.cc.partition_point(|&x| x <= i) - 1) as u8
    }
}

// ---- workers ----------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Count,
    Lines,
}

enum Emit<'a> {
    /// occurrences starting in a block
    Count(u64, u64),
    /// a piece of a matching line
    Piece(&'a [u8]),
    /// a matching line has ended
    LineEnd,
}

/// A decoded block: what the merge needs of it
struct Dec {
    len: usize,
    /// its first and last min(len, |P| - 1) bytes
    head: Vec<u8>,
    tail: Vec<u8>,
    /// occurrences inside it
    within: u64,
    /// (lines) its bytes and the occurrences' starts
    full: Option<(Vec<u8>, Vec<u32>)>,
}

/// One block as a worker leaves it
struct Done {
    index: u64,
    bit: u64,
    end: u64,
    level: u32,
    crc: u32,
    /// T'[0] (the first output byte) and the bytes the output may end with
    first: u8,
    last: [u8; 2],
    dec: Option<Dec>,
    runt: bool,
    candidate: bool,
    edges: Edges,
}

/// A worker's result for a block: its first output byte, the bytes its output may end with, its
/// decode (if decoded), whether it is a runt, whether the filter passed it, its exact edges
type Filtered = (u8, [u8; 2], Option<Dec>, bool, bool, Edges);

struct Worker {
    k: Kernels,
    runs: runs::Runs,
    index: Index,
    scratch: Scratch<open::SeqRouted>,
    out: Vec<u8>,
}

impl Worker {
    fn new(k: Kernels) -> Self {
        Worker {
            k,
            runs: runs::Runs::default(),
            index: Index::default(),
            scratch: Scratch::default(),
            out: Vec::new(),
        }
    }

    /// The block decoded (production's per-block route, its CRC checked) and counted
    fn decode(&mut self, b: &CompactSymbols, plan: &Plan, mode: Mode) -> Result<Dec, ErrorKind> {
        self.out.clear();
        crate::decode_routed_block_compact(b, self.k, &mut self.scratch, &mut self.out)?;
        Ok(dec_of(
            std::mem::take(&mut self.out),
            plan,
            mode,
            &mut self.out,
        ))
    }

    fn block(
        &mut self,
        b: &CompactSymbols,
        plan: &Plan,
        opts: &Options,
        mode: Mode,
    ) -> Result<Filtered, ErrorKind> {
        let n = runs::front_compact(b, &mut self.runs, self.k)?;
        if b.orig_ptr as usize >= n {
            return Err(ErrorKind::BadOrigPtr);
        }
        let runt = n < plan.runt_rows;
        if runt || opts.verify_all {
            let d = self.decode(b, plan, mode)?;
            let first = d.head.first().copied().unwrap_or(0);
            let l = d.tail.last().copied().unwrap_or(0);
            return Ok((first, [l, l], Some(d), runt, false, Edges::default()));
        }
        let (recs, counts) = self.runs.records_and_counts();
        self.index.build(recs, counts);
        let first = self.index.first(b.orig_ptr);
        let last = self.index.at(recs, b.orig_ptr);
        let lf = self.index.cc[last as usize] + self.index.rank_any(recs, last, b.orig_ptr);
        let last2 = self.index.at(recs, lf);
        let n32 = n as u32;
        let candidate = plan
            .any_of
            .iter()
            .any(|conj| conj.iter().all(|q| self.index.count(recs, q, n32) > 0));
        // a candidate's count from its BWT, where it is proven exact
        let certified = if candidate && mode == Mode::Count && opts.certify {
            self.certify(recs, plan, b.orig_ptr, n32)
        } else {
            None
        };
        // a seam's exact bytes, where this block's edge could take part in one
        let m = plan.p.len() - 1;
        let mut edges = Edges {
            certified,
            ..Edges::default()
        };
        if (!candidate || certified.is_some()) && m > 0 {
            if plan.later[first as usize] {
                let mut t = Vec::new();
                self.index.head(recs, b.orig_ptr, m + m / 4 + 5, &mut t);
                edges.head = Some(rle1_head(&t, m));
            }
            if plan.earlier[last as usize] || plan.earlier[last2 as usize] {
                let mut t = Vec::new();
                self.index.tail(recs, b.orig_ptr, m + 4, &mut t);
                // no four equal bytes in the window: none of the last m is a count byte
                if !t.windows(4).any(|w| w.iter().all(|&x| x == w[0])) {
                    edges.tail = Some(t[4..].to_vec());
                }
            }
        }
        let dec = if candidate && certified.is_none() {
            Some(self.decode(b, plan, mode)?)
        } else {
            None
        };
        Ok((first, [last, last2], dec, false, candidate, edges))
    }

    /// The block's occurrences from its BWT, if that count is provably the decoded one (DESIGN.md,
    /// i4). Every occurrence of `P` in the output is then one in `T'`, and the reverse:
    /// - no occurrence is hidden. For one run `c^l` (l <= 3): `T'` holds no `cccc` at all. Else
    ///   every run is at most 3 and no occurrence follows a group of its first byte `c1`: `T'`
    ///   holds no `c1^4 · n · c1^j · S` (S: `P` after its leading run of l1; j < l1; n any byte);
    /// - none covers a count byte: none follows `d^4` for any `d` (offset 0), nor `c1^(4-j)` for
    ///   j in 1..=min(l1, 3) (offset j inside its leading run); inside it, a run of 4 would be
    ///   needed, which is refused;
    /// - the occurrences across `T'`'s cyclic origin, from its first and last |P| - 1 bytes, are
    ///   taken off.
    fn certify(&self, recs: &[u16], plan: &Plan, orig_ptr: u32, n: u32) -> Option<u64> {
        let ix = &self.index;
        let nonempty_after = |lo: u32, hi: u32, first: u8, then: u8, times: usize| {
            let (mut l, mut h) = ix.extend(recs, lo, hi, first);
            for _ in 0..times {
                if l >= h {
                    break;
                }
                (l, h) = ix.extend(recs, l, h, then);
            }
            l < h
        };
        if let [(c, l)] = plan.runs[..] {
            if l >= 4 || ix.count(recs, &[c; 4], n) > 0 {
                return None;
            }
        } else {
            if plan.runs.iter().any(|&(_, l)| l >= 4) {
                return None;
            }
            let (c1, l1) = plan.runs[0];
            let tail = &plan.p[l1..];
            for j in 0..l1 {
                let mut q = vec![c1; j];
                q.extend_from_slice(tail);
                let (lo, hi) = ix.interval(recs, &q, n);
                if lo < hi
                    && ix
                        .distinct(recs, lo, hi)
                        .into_iter()
                        .any(|d| nonempty_after(lo, hi, d, c1, 4))
                {
                    return None;
                }
            }
            for j in 1..=l1.min(3) {
                let mut q = vec![c1; 4 - j];
                q.extend_from_slice(&plan.p);
                if ix.count(recs, &q, n) > 0 {
                    return None;
                }
            }
        }
        let (lo, hi) = ix.interval(recs, &plan.p, n);
        if lo >= hi {
            return Some(0);
        }
        for d in ix.distinct(recs, lo, hi) {
            let (mut l, mut h) = (lo, hi);
            for _ in 0..4 {
                (l, h) = ix.extend(recs, l, h, d);
                if l >= h {
                    break;
                }
            }
            if l < h {
                return None;
            }
        }
        let m = plan.p.len() - 1;
        let mut wrap = 0;
        if m > 0 {
            let (mut t, mut h) = (Vec::new(), Vec::new());
            ix.tail(recs, orig_ptr, m, &mut t);
            ix.head(recs, orig_ptr, m, &mut h);
            let left: Vec<(u8, u64, u32)> = t.iter().map(|&b| (b, 0, 0)).collect();
            wrap = crossings(&plan.p, &left, &h).len() as u32;
        }
        Some(u64::from(hi - lo - wrap))
    }
}

/// A filtered block's exact output edges, where they were needed and are certain
#[derive(Default)]
struct Edges {
    /// its first |P| - 1 output bytes
    head: Option<Vec<u8>>,
    /// its last |P| - 1 output bytes
    tail: Option<Vec<u8>>,
    /// its occurrences, counted from its BWT and proven exact (not decoded)
    certified: Option<u64>,
}

/// The first `m` output bytes of a block whose `T'` begins with `t` (RLE1 undone forward: a
/// block's RLE1 starts afresh, so the parse is certain)
fn rle1_head(t: &[u8], m: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(m);
    let (mut prev, mut same) = (None, 0usize);
    let mut i = 0;
    while out.len() < m && i < t.len() {
        let c = t[i];
        i += 1;
        if same == 4 {
            let p = prev.unwrap();
            out.extend(std::iter::repeat(p).take(c as usize));
            prev = None;
            same = 0;
            continue;
        }
        if Some(c) == prev {
            same += 1;
        } else {
            prev = Some(c);
            same = 1;
        }
        out.push(c);
    }
    assert!(out.len() >= m, "rle1_head: too few bytes extracted");
    out.truncate(m);
    out
}

/// Occurrence starts of `p` in `h`, overlapping ones included
fn starts(h: &[u8], f: &memmem::Finder, mut each: impl FnMut(usize)) {
    let mut at = 0;
    while let Some(i) = f.find(&h[at..]) {
        each(at + i);
        at += i + 1;
    }
}

fn dec_of(bytes: Vec<u8>, plan: &Plan, mode: Mode, spare: &mut Vec<u8>) -> Dec {
    let m = plan.p.len() - 1;
    let f = memmem::Finder::new(&plan.p);
    let head = bytes[..m.min(bytes.len())].to_vec();
    let tail = bytes[bytes.len() - m.min(bytes.len())..].to_vec();
    let len = bytes.len();
    if mode == Mode::Lines {
        let mut s = Vec::new();
        starts(&bytes, &f, |i| s.push(i as u32));
        return Dec {
            len,
            head,
            tail,
            within: s.len() as u64,
            full: Some((bytes, s)),
        };
    }
    let mut within = 0;
    starts(&bytes, &f, |_| within += 1);
    *spare = bytes;
    Dec {
        len,
        head,
        tail,
        within,
        full: None,
    }
}

/// The block at `bit` read again and decoded (the merge's on-demand decode)
fn reread(
    data: &[u8],
    bit: u64,
    level: u32,
    w: &mut Worker,
    plan: &Plan,
    mode: Mode,
) -> Result<Dec, ErrorKind> {
    let mut scan = ScanScratch::default();
    let mut br = Bits::at(data, bit);
    match block::read_item_compact_with_scratch(&mut br, level, SymBuf::default(), &mut scan) {
        Ok((CompactItem::Block(b), _)) => w.decode(&b, plan, mode),
        Ok(_) => Err(ErrorKind::BadBlockMagic),
        Err((e, _)) => Err(e),
    }
}

// ---- the merge --------------------------------------------------------------------------------

/// A block in the merge
struct Cur {
    index: u64,
    bit: u64,
    level: u32,
    first: u8,
    last: [u8; 2],
    dec: Option<Dec>,
    edges: Edges,
    /// exact output bytes just before this block (each with its block), where an occurrence
    /// crossing into this block may have started there
    ctx: Vec<(u8, u64)>,
    /// (lines) crossing occurrences starting in this block, at these offsets
    extra: Vec<u32>,
}

struct Merge<'a, 'e> {
    data: &'a [u8],
    plan: &'a Plan,
    mode: Mode,
    w: Worker,
    stats: Stats,
    emit: &'e mut dyn FnMut(Emit),
    /// (lines) the open line: whether it holds an occurrence, and its pieces not yet given out
    /// (known bytes, or a block whose bytes are not held)
    in_match: bool,
    pending: Vec<Piece>,
}

enum Piece {
    Bytes(Vec<u8>),
    Block(u64, u64, u32),
}

impl Merge<'_, '_> {
    fn ensure(&mut self, c: &mut Cur) -> Result<(), Error> {
        if c.dec.is_none() {
            self.stats.crc_unchecked -= 1;
            let d = reread(self.data, c.bit, c.level, &mut self.w, self.plan, self.mode).map_err(
                |kind| Error {
                    kind,
                    block: Some(c.index),
                    bit: Some(c.bit),
                },
            )?;
            debug_assert_eq!(
                d.within,
                c.edges.certified.unwrap_or(0),
                "a filtered or certified count is wrong"
            );
            c.dec = Some(d);
        }
        Ok(())
    }

    /// The boundary between `c` and the next block `n`: crossing occurrences found exactly
    fn boundary(&mut self, c: &mut Cur, n: &mut Cur) -> Result<(), Error> {
        let m = self.plan.p.len() - 1;
        if m == 0 {
            return Ok(());
        }
        let last: &[u8] = match &c.dec {
            Some(d) => &d.tail[d.tail.len() - 1..],
            None => &c.last,
        };
        let first = match &n.dec {
            Some(d) => d.head[0],
            None => n.first,
        };
        if !self.plan.seam(last, first) {
            return Ok(());
        }
        // exact bytes on both sides, from the BWT where a block was not decoded; a decode only
        // where they are not certain
        let exact = (c.dec.is_some() || c.edges.tail.is_some())
            && (n.dec.is_some() || n.edges.head.is_some());
        if !exact {
            self.stats.seam_decodes += u64::from(c.dec.is_none()) + u64::from(n.dec.is_none());
            self.ensure(c)?;
            self.ensure(n)?;
        }
        let mut left = self.left(c);
        let head: &[u8] = match &n.dec {
            Some(d) => &d.head,
            None => n.edges.head.as_deref().unwrap(),
        };
        let mut found = crossings(&self.plan.p, &left, head);
        if !found.is_empty() && self.mode == Mode::Lines && c.dec.is_none() {
            // a crossing occurrence starts in a block not held: its line needs the block
            self.stats.line_decodes += 1;
            self.ensure(c)?;
            left = self.left(c);
            found = crossings(&self.plan.p, &left, head);
        }
        for s in found {
            let (_, blk, o) = left[s];
            (self.emit)(Emit::Count(blk, 1));
            if self.mode == Mode::Lines {
                if blk == c.index {
                    c.extra.push(o);
                } else if !self.in_match {
                    // it started before `c` (a runt it spans): the open line holds it, and
                    // its parked start is given out now, `c` and what follows as they finish
                    self.in_match = true;
                    self.flush_prefix(c.index)?;
                }
            }
        }
        n.ctx = left.iter().map(|&(b, i, _)| (b, i)).collect();
        Ok(())
    }

    /// The exact bytes before the boundary after `c` that a crossing occurrence may start in,
    /// each with its block and its offset there (u32::MAX: not known, the block not held)
    fn left(&self, c: &Cur) -> Vec<(u8, u64, u32)> {
        let m = self.plan.p.len() - 1;
        let mut left: Vec<(u8, u64, u32)> = Vec::new();
        match &c.dec {
            Some(cd) => {
                if cd.len < m {
                    left.extend(c.ctx.iter().map(|&(b, i)| (b, i, u32::MAX)));
                }
                let off = cd.len - cd.tail.len();
                left.extend(
                    cd.tail
                        .iter()
                        .enumerate()
                        .map(|(j, &b)| (b, c.index, (off + j) as u32)),
                );
            }
            None => {
                let t = c.edges.tail.as_ref().unwrap();
                left.extend(t.iter().map(|&b| (b, c.index, u32::MAX)));
            }
        }
        if left.len() > m {
            left.drain(..left.len() - m);
        }
        left
    }

    /// A block whose boundaries are resolved: counted, or its lines given out
    fn finish(&mut self, mut c: Cur) -> Result<(), Error> {
        if let Some(d) = &c.dec {
            (self.emit)(Emit::Count(c.index, d.within));
        } else if let Some(k) = c.edges.certified {
            (self.emit)(Emit::Count(c.index, k));
        }
        if self.mode == Mode::Count {
            return Ok(());
        }
        if c.dec.is_none() {
            if !self.in_match {
                self.pending.push(Piece::Block(c.index, c.bit, c.level));
                return Ok(());
            }
            self.stats.line_decodes += 1;
            self.ensure(&mut c)?;
        }
        let d = c.dec.take().unwrap();
        let (bytes, mut st) = d.full.expect("lines mode keeps a decoded block's bytes");
        st.extend_from_slice(&c.extra);
        st.sort_unstable();
        let mut si = 0;
        let mut a = 0;
        while a < bytes.len() {
            let e = memchr::memchr(b'\n', &bytes[a..]).map(|i| a + i + 1);
            let b = e.unwrap_or(bytes.len());
            while si < st.len() && (st[si] as usize) < a {
                si += 1;
            }
            let hit = si < st.len() && (st[si] as usize) < b;
            if hit && !self.in_match {
                self.in_match = true;
                self.flush_prefix(c.index)?;
            }
            if self.in_match {
                (self.emit)(Emit::Piece(&bytes[a..b]));
            } else if e.is_none() {
                self.pending.push(Piece::Bytes(bytes[a..b].to_vec()));
            }
            if e.is_some() {
                if self.in_match {
                    (self.emit)(Emit::LineEnd);
                }
                self.in_match = false;
                self.pending.clear();
            }
            a = b;
        }
        Ok(())
    }

    /// The open line's start, from its pending pieces (decoding blocks not held, newest first,
    /// back to the line's start)
    fn flush_prefix(&mut self, _at: u64) -> Result<(), Error> {
        let pending = std::mem::take(&mut self.pending);
        let mut parts: VecDeque<Vec<u8>> = VecDeque::new();
        for piece in pending.into_iter().rev() {
            match piece {
                Piece::Bytes(b) => parts.push_front(b),
                Piece::Block(index, bit, level) => {
                    self.stats.line_decodes += 1;
                    let d = reread(self.data, bit, level, &mut self.w, self.plan, Mode::Lines)
                        .map_err(|kind| Error {
                            kind,
                            block: Some(index),
                            bit: Some(bit),
                        })?;
                    let (bytes, _) = d.full.unwrap();
                    match memchr::memrchr(b'\n', &bytes) {
                        Some(i) => {
                            parts.push_front(bytes[i + 1..].to_vec());
                            break;
                        }
                        None => parts.push_front(bytes),
                    }
                }
            }
        }
        for p in parts {
            (self.emit)(Emit::Piece(&p));
        }
        Ok(())
    }

    fn end(&mut self) {
        if self.mode == Mode::Lines && self.in_match {
            (self.emit)(Emit::LineEnd);
        }
    }
}

/// Starts (in `left`) of occurrences of `p` that begin in `left` and end in `head`
fn crossings(p: &[u8], left: &[(u8, u64, u32)], head: &[u8]) -> Vec<usize> {
    let a = left.len();
    (0..a)
        .filter(|&s| {
            let need = p.len() - (a - s);
            need > 0
                && need <= head.len()
                && left[s..].iter().map(|x| x.0).eq(p[..a - s].iter().copied())
                && head[..need] == p[a - s..]
        })
        .collect()
}

/// Feeds the merge the blocks in order
struct Order<'a, 'b, 'e> {
    merge: &'b mut Merge<'a, 'e>,
    cur: Option<Cur>,
}

impl Order<'_, '_, '_> {
    fn push(&mut self, d: Done) -> Result<(), Error> {
        let s = &mut self.merge.stats;
        s.blocks += 1;
        s.runts += u64::from(d.runt);
        s.candidates += u64::from(d.candidate);
        s.hit_blocks += u64::from(
            d.candidate
                && (d.dec.as_ref().is_some_and(|x| x.within > 0)
                    || d.edges.certified.is_some_and(|k| k > 0)),
        );
        s.certified += u64::from(d.edges.certified.is_some());
        s.crc_unchecked += u64::from(d.dec.is_none());
        let mut n = Cur {
            index: d.index,
            bit: d.bit,
            level: d.level,
            first: d.first,
            last: d.last,
            dec: d.dec,
            edges: d.edges,
            ctx: Vec::new(),
            extra: Vec::new(),
        };
        if let Some(mut c) = self.cur.take() {
            self.merge.boundary(&mut c, &mut n)?;
            self.merge.finish(c)?;
        }
        self.cur = Some(n);
        Ok(())
    }

    fn end(mut self) -> Result<Stats, Error> {
        if let Some(c) = self.cur.take() {
            self.merge.finish(c)?;
        }
        self.merge.end();
        Ok(std::mem::take(&mut self.merge.stats))
    }
}

// ---- the routes -------------------------------------------------------------------------------

/// Where the parallel scan's chain stopped accepting: the serial scanner resumes exactly here
struct Resume {
    bit: u64,
    stream: Option<(u32, u32)>,
    started: bool,
    index: u64,
}

enum Stop {
    /// the chain met something it does not accept as it stands
    Fallback(Resume),
    /// the merge's own error (a decode on the calling thread)
    Err(Error),
}

fn run(
    data: &[u8],
    pat: &[u8],
    opts: Options,
    mode: Mode,
    emit: &mut dyn FnMut(Emit),
) -> Result<Stats, Error> {
    let plan = Plan::new(pat);
    let k = Kernels::detect();
    let mut merge = Merge {
        data,
        plan: &plan,
        mode,
        w: Worker::new(k),
        stats: Stats::default(),
        emit,
        in_match: false,
        pending: Vec::new(),
    };
    let mut order = Order {
        merge: &mut merge,
        cur: None,
    };
    let mut resume = None;
    if opts.parallel_scan {
        match pooled_route(data, &plan, &opts, mode, k, &mut order) {
            Ok(()) => return order.end(),
            Err(Stop::Err(e)) => return Err(e),
            Err(Stop::Fallback(r)) => {
                order.merge.stats.fell_back = true;
                resume = Some(r);
            }
        }
    }
    serial_route(data, &plan, &opts, mode, k, &mut order, resume)?;
    order.end()
}

/// Blocks in flight beyond the merge, per worker
const WINDOW_PER_WORKER: usize = 4;

enum Msg {
    /// a worker's result for the block `index` at `bit`
    Block(u64, u64, Result<Done, ErrorKind>),
    /// the scanner's error, after the last block it gave
    Scan(Error),
}

/// The serial-scan route: production's scanner on its own thread (from the start, or from where
/// the parallel scan's chain stopped), the workers filtering and verifying, the calling thread
/// merging in order
fn serial_route(
    data: &[u8],
    plan: &Plan,
    opts: &Options,
    mode: Mode,
    k: Kernels,
    order: &mut Order,
    resume: Option<Resume>,
) -> Result<(), Error> {
    let workers = opts.threads.max(1);
    let window = WINDOW_PER_WORKER * workers;
    type Job = (u64, u64, u64, u32, CompactSymbols);
    let (job_tx, job_rx) = mpsc::sync_channel::<Job>(window);
    let job_rx = Mutex::new(job_rx);
    let (res_tx, res_rx) = mpsc::channel::<Msg>();
    let (spent_tx, spent_rx) = mpsc::channel::<SymBuf>();
    let stop = AtomicBool::new(false);
    let mut next = resume.as_ref().map_or(0, |r| r.index);
    std::thread::scope(|s| {
        let res_scan = res_tx.clone();
        let stop_ref = &stop;
        s.spawn(move || {
            let mut sc = match resume {
                None => Scanner::new(SliceSource(data)),
                Some(r) => Scanner::resume(SliceSource(data), r.bit, r.stream, !r.started, r.index),
            };
            loop {
                if stop_ref.load(Ordering::Relaxed) {
                    return;
                }
                let syms = spent_rx.try_recv().unwrap_or_default();
                match sc.next_compact(syms) {
                    Ok(CompactEvent::Block {
                        index,
                        bit,
                        end,
                        level,
                        symbols,
                        ..
                    }) => {
                        if job_tx.send((index, bit, end, level, symbols)).is_err() {
                            return;
                        }
                    }
                    Ok(CompactEvent::Done) => return,
                    Err(e) => {
                        let _ = res_scan.send(Msg::Scan(e));
                        return;
                    }
                }
            }
        });
        for _ in 0..workers {
            let res_tx = res_tx.clone();
            let spent_tx = spent_tx.clone();
            let job_rx = &job_rx;
            let stop_ref = &stop;
            s.spawn(move || {
                let mut w = Worker::new(k);
                loop {
                    let job = job_rx.lock().unwrap().recv();
                    let Ok((index, bit, end, level, b)) = job else {
                        return;
                    };
                    if stop_ref.load(Ordering::Relaxed) {
                        return;
                    }
                    let r = w.block(&b, plan, opts, mode).map(
                        |(first, last, dec, runt, candidate, edges)| Done {
                            index,
                            bit,
                            end,
                            level,
                            crc: b.crc,
                            first,
                            last,
                            dec,
                            runt,
                            candidate,
                            edges,
                        },
                    );
                    let _ = spent_tx.send(b.syms);
                    if res_tx.send(Msg::Block(index, bit, r)).is_err() {
                        return;
                    }
                }
            });
        }
        drop(res_tx);
        drop(spent_tx);
        // in order: each block's result, then the scanner's error after the last block it gave
        let mut early: BTreeMap<u64, (u64, Result<Done, ErrorKind>)> = BTreeMap::new();
        let mut scan_err: Option<Error> = None;
        let res = (|| {
            for m in res_rx.iter() {
                match m {
                    Msg::Block(i, bit, r) => {
                        early.insert(i, (bit, r));
                    }
                    Msg::Scan(e) => scan_err = Some(e),
                }
                while let Some((bit, r)) = early.remove(&next) {
                    let d = r.map_err(|kind| Error {
                        kind,
                        block: Some(next),
                        bit: Some(bit),
                    })?;
                    order.push(d)?;
                    next += 1;
                }
            }
            match scan_err {
                Some(e) => Err(e),
                None => Ok(()),
            }
        })();
        stop.store(true, Ordering::Relaxed);
        drop(res_rx);
        // (the workers and the scanner see the closed channels or `stop`, and leave)
        while job_rx.lock().unwrap().try_recv().is_ok() {}
        res
    })
}

/// The parallel-scan route: the pooled finder's candidates read and filtered on the workers,
/// the chain followed in order on the calling thread (streams, levels, combined CRCs) as
/// `pooled::Walk` follows it, each block merged as the chain accepts it
fn pooled_route(
    data: &[u8],
    plan: &Plan,
    opts: &Options,
    mode: Mode,
    k: Kernels,
    order: &mut Order,
) -> Result<(), Stop> {
    let workers = opts.threads.max(1);
    let cands = pooled::block_magics(data, workers);
    let mut lv = None;
    let levels: Vec<u32> = cands
        .iter()
        .map(|&c| {
            if let Some(l) = pooled::header_level(data, c) {
                lv = Some(l);
            }
            lv.unwrap_or(9)
        })
        .collect();
    let n = cands.len();
    let window = WINDOW_PER_WORKER * workers;
    let next = AtomicUsize::new(0);
    let stop = AtomicBool::new(false);
    type Slot = Option<Option<Done>>;
    let state: Mutex<(Vec<Slot>, usize)> = Mutex::new(((0..n).map(|_| None).collect(), 0));
    let moved = Condvar::new();
    std::thread::scope(|s| {
        for _ in 0..workers {
            let (cands, levels, next, stop, state, moved) =
                (&cands, &levels, &next, &stop, &state, &moved);
            s.spawn(move || {
                let mut w = Worker::new(k);
                let mut scan = ScanScratch::default();
                let mut syms = SymBuf::default();
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= cands.len() || stop.load(Ordering::Acquire) {
                        return;
                    }
                    {
                        let mut st = state.lock().unwrap();
                        while i >= st.1 + window && !stop.load(Ordering::Acquire) {
                            st = moved.wait(st).unwrap();
                        }
                        if stop.load(Ordering::Acquire) {
                            return;
                        }
                        if i < st.1 {
                            continue; // (the chain has passed it: a magic inside a payload)
                        }
                    }
                    let (bit, level) = (cands[i], levels[i]);
                    let mut br = Bits::at(data, bit);
                    let item = block::read_item_compact_with_scratch(
                        &mut br,
                        level,
                        std::mem::take(&mut syms),
                        &mut scan,
                    );
                    let res = if br.overran() {
                        match item {
                            Ok((CompactItem::Block(b), _)) => syms = b.syms,
                            Ok((CompactItem::End(_), Some(s))) | Err((_, s)) => syms = s,
                            _ => {}
                        }
                        None
                    } else {
                        let end = br.bit_pos();
                        match item {
                            Ok((CompactItem::Block(b), _)) => {
                                // (an error here: the chain falls back, and the serial route
                                // reports production's)
                                let r = w.block(&b, plan, opts, mode).ok().map(
                                    |(first, last, dec, runt, candidate, edges)| Done {
                                        index: 0,
                                        bit,
                                        end,
                                        level,
                                        crc: b.crc,
                                        first,
                                        last,
                                        dec,
                                        runt,
                                        candidate,
                                        edges,
                                    },
                                );
                                syms = b.syms;
                                r
                            }
                            Ok((CompactItem::End(_), s)) => {
                                if let Some(s) = s {
                                    syms = s;
                                }
                                None
                            }
                            Err((_, s)) => {
                                syms = s;
                                None
                            }
                        }
                    };
                    let mut st = state.lock().unwrap();
                    if i >= st.1 {
                        st.0[i] = Some(res);
                    }
                    drop(st);
                    moved.notify_all();
                }
            });
        }
        let r = chain(data, &cands, &state, &moved, order);
        stop.store(true, Ordering::Release);
        moved.notify_all();
        r
    })
}

/// The chain of streams and blocks from the input's start, each block taken from the pool's
/// results and merged; `Fallback` with the exact position on anything not accepted as it stands
fn chain(
    data: &[u8],
    cands: &[u64],
    state: &Mutex<(Vec<Option<Option<Done>>>, usize)>,
    moved: &Condvar,
    order: &mut Order,
) -> Result<(), Stop> {
    let len_bits = data.len() as u64 * 8;
    let mut bit = 0u64;
    let mut started = false;
    let mut stream: Option<(u32, u32)> = None;
    let mut index = 0u64;
    loop {
        let Some((level, combined)) = stream else {
            let at = (bit / 8) as usize;
            if at == data.len() && started {
                return Ok(());
            }
            let level = match data.get(at..at + 4) {
                Some([b'B', b'Z', b'h', l @ b'1'..=b'9']) => (l - b'0') as u32,
                _ => return Err(fall(bit, None, started, index)),
            };
            started = true;
            bit += 32;
            stream = Some((level, 0));
            continue;
        };
        match pooled::read48(data, bit) {
            Some(END_MAGIC) => {
                let mut br = Bits::at(data, bit);
                let item = block::read_item(&mut br, level, Vec::new());
                if br.overran() || br.bit_pos() > len_bits {
                    return Err(fall(bit, stream, started, index));
                }
                match item {
                    Ok(block::Item::End(stored)) if stored == combined => {}
                    _ => return Err(fall(bit, stream, started, index)),
                }
                bit = br.bit_pos().div_ceil(8) * 8;
                stream = None;
            }
            Some(BLOCK_MAGIC) => {
                let Ok(i) = cands.binary_search(&bit) else {
                    return Err(fall(bit, stream, started, index));
                };
                let mut st = state.lock().unwrap();
                if st.1 > i {
                    return Err(fall(bit, stream, started, index));
                }
                st.1 = i;
                moved.notify_all();
                while st.0[i].is_none() {
                    st = moved.wait(st).unwrap();
                }
                let got = st.0[i].take().unwrap();
                st.1 = i + 1;
                drop(st);
                moved.notify_all();
                let Some(mut d) = got else {
                    return Err(fall(bit, stream, started, index));
                };
                if d.level != level {
                    return Err(fall(bit, stream, started, index));
                }
                d.index = index;
                let (crc, end) = (d.crc, d.end);
                order.push(d).map_err(Stop::Err)?;
                index += 1;
                stream = Some((level, combined.rotate_left(1) ^ crc));
                bit = end;
            }
            _ => return Err(fall(bit, stream, started, index)),
        }
    }
}

fn fall(bit: u64, stream: Option<(u32, u32)>, started: bool, index: u64) -> Stop {
    Stop::Fallback(Resume {
        bit,
        stream,
        started,
        index,
    })
}
