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
use crate::block::{self, CompactItem, CompactSymbols, ScanScratch, SymBuf, BLOCK_MAGIC, END_MAGIC};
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
}

impl Options {
    pub fn new(threads: usize) -> Self {
        Options {
            threads: threads.max(1),
            parallel_scan: true,
            verify_all: false,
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
    /// blocks decoded on the calling thread for a seam
    pub seam_decodes: u64,
    /// blocks decoded on the calling thread to complete a line
    pub line_decodes: u64,
    /// whether the parallel scan's chain fell back to the serial scan
    pub fell_back: bool,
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
    /// its distinct bytes, and each byte's slot among them (u8::MAX: not in the pattern)
    alpha: Vec<u8>,
    slot: [u8; 256],
    /// a block passes if any of these holds: every pattern in a conjunct occurs in `T'`
    any_of: Vec<Vec<Vec<u8>>>,
    /// a block of fewer rows is always decoded (it may decode to fewer than |P| - 1 bytes)
    runt_rows: usize,
    /// (a, b) with a = P[j-1], b = P[j], 1 <= j < |P|: a boundary whose left block may end in
    /// `a` and whose right block starts with `b` may hold a crossing occurrence
    pairs: Vec<u64>,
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
        let mut alpha = p.to_vec();
        alpha.sort_unstable();
        alpha.dedup();
        let mut slot = [u8::MAX; 256];
        for (j, &c) in alpha.iter().enumerate() {
            slot[c as usize] = j as u8;
        }
        let mut pairs = vec![0u64; 1024];
        for w in p.windows(2) {
            let i = (w[0] as usize) << 8 | w[1] as usize;
            pairs[i >> 6] |= 1 << (i & 63);
        }
        Plan {
            p: p.to_vec(),
            alpha,
            slot,
            any_of,
            runt_rows: 2 * p.len() + 8,
            pairs,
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

/// Checkpoints over a block's run records for the pattern's bytes, and the facts a seam needs
#[derive(Default)]
struct Index {
    /// each checkpoint's first row
    row: Vec<u32>,
    /// occurrences of alpha[j] before checkpoint k: occ[k * na + j]
    occ: Vec<u32>,
    na: usize,
    /// C[c]: rows of bytes below c
    cc: Vec<u32>,
    run: Vec<u32>,
}

impl Index {
    /// Builds the table, and returns L[orig_ptr] (`T'`'s last byte) and LF(orig_ptr)
    fn build(&mut self, recs: &[u16], counts: &[u32; 256], plan: &Plan, orig_ptr: u32) -> (u8, u32) {
        let na = plan.alpha.len();
        self.na = na;
        self.row.clear();
        self.occ.clear();
        self.run.clear();
        self.run.resize(na, 0);
        self.cc.clear();
        let mut acc = 0u32;
        for &c in counts.iter() {
            self.cc.push(acc);
            acc += c;
        }
        self.cc.push(acc);
        let mut all = [0u32; 256];
        let mut r = 0u32;
        let (mut last, mut lf) = (0u8, 0u32);
        for (i, chunk) in recs.chunks(CK).enumerate() {
            let _ = i;
            self.row.push(r);
            self.occ.extend_from_slice(&self.run);
            for &x in chunk {
                let (c, len) = ((x >> 8) as usize, u32::from(x & 0xff));
                if r <= orig_ptr && orig_ptr < r + len {
                    last = c as u8;
                    lf = self.cc[c] + all[c] + (orig_ptr - r);
                }
                all[c] += len;
                let s = plan.slot[c];
                if s != u8::MAX {
                    self.run[s as usize] += len;
                }
                r += len;
            }
        }
        (last, lf)
    }

    /// Occurrences of byte `c` (slot `j`) in L[..i]
    #[inline]
    fn rank(&self, recs: &[u16], j: usize, c: u8, i: u32) -> u32 {
        let k = self.row.partition_point(|&r| r <= i) - 1;
        let mut r = self.row[k];
        let mut acc = self.occ[k * self.na + j];
        for &x in &recs[k * CK..] {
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

    /// L[i]
    fn at(&self, recs: &[u16], i: u32) -> u8 {
        let k = self.row.partition_point(|&r| r <= i) - 1;
        let mut r = self.row[k];
        for &x in &recs[k * CK..] {
            let len = u32::from(x & 0xff);
            if i < r + len {
                return (x >> 8) as u8;
            }
            r += len;
        }
        unreachable!("row {i} past the records")
    }

    /// Occurrences of `q` (bytes of the pattern) in `T'`, cyclically: backward search
    fn count(&self, recs: &[u16], plan: &Plan, q: &[u8], n: u32) -> u32 {
        let (mut lo, mut hi) = (0u32, n);
        for &c in q.iter().rev() {
            let j = plan.slot[c as usize] as usize;
            lo = self.cc[c as usize] + self.rank(recs, j, c, lo);
            hi = self.cc[c as usize] + self.rank(recs, j, c, hi);
            if lo >= hi {
                return 0;
            }
        }
        hi - lo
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
}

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
        Ok(dec_of(std::mem::take(&mut self.out), plan, mode, &mut self.out))
    }

    fn block(
        &mut self,
        b: &CompactSymbols,
        plan: &Plan,
        opts: &Options,
        mode: Mode,
    ) -> Result<(u8, [u8; 2], Option<Dec>, bool, bool), ErrorKind> {
        let n = runs::front_compact(b, &mut self.runs, self.k)?;
        if b.orig_ptr as usize >= n {
            return Err(ErrorKind::BadOrigPtr);
        }
        let runt = n < plan.runt_rows;
        if runt || opts.verify_all {
            let d = self.decode(b, plan, mode)?;
            let first = d.head.first().copied().unwrap_or(0);
            let l = d.tail.last().copied().unwrap_or(0);
            return Ok((first, [l, l], Some(d), runt, false));
        }
        let (recs, counts) = self.runs.records_and_counts();
        let (last, lf) = self.index.build(recs, counts, plan, b.orig_ptr);
        let first = self.index.first(b.orig_ptr);
        let last2 = self.index.at(recs, lf);
        let n32 = n as u32;
        let candidate = plan.any_of.iter().any(|conj| {
            conj.iter()
                .all(|q| self.index.count(recs, plan, q, n32) > 0)
        });
        let dec = if candidate {
            Some(self.decode(b, plan, mode)?)
        } else {
            None
        };
        Ok((first, [last, last2], dec, false, candidate))
    }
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
            let d = reread(self.data, c.bit, c.level, &mut self.w, self.plan, self.mode).map_err(|kind| Error {
                kind,
                block: Some(c.index),
                bit: Some(c.bit),
            })?;
            debug_assert_eq!(d.within, 0, "the filter passed over an occurrence");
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
        if c.dec.is_none() || n.dec.is_none() {
            self.stats.seam_decodes += u64::from(c.dec.is_none()) + u64::from(n.dec.is_none());
        }
        self.ensure(c)?;
        self.ensure(n)?;
        let (cd, nd) = (c.dec.as_ref().unwrap(), n.dec.as_ref().unwrap());
        // the left context: what came before `c` where it may matter, then `c`'s tail
        let mut left: Vec<(u8, u64, u32)> = Vec::new();
        if cd.len < m {
            left.extend(c.ctx.iter().map(|&(b, i)| (b, i, u32::MAX)));
        }
        let off = cd.len - cd.tail.len();
        left.extend(cd.tail.iter().enumerate().map(|(j, &b)| (b, c.index, (off + j) as u32)));
        if left.len() > m {
            left.drain(..left.len() - m);
        }
        let p = &self.plan.p;
        let a = left.len();
        for s in 0..a {
            let need = p.len() - (a - s);
            if need == 0 || need > nd.head.len() {
                continue;
            }
            if left[s..].iter().map(|x| x.0).eq(p[..a - s].iter().copied()) && nd.head[..need] == p[a - s..] {
                let (_, blk, o) = left[s];
                (self.emit)(Emit::Count(blk, 1));
                if self.mode == Mode::Lines {
                    if blk == c.index {
                        c.extra.push(o);
                    } else {
                        self.in_match = true;
                    }
                }
            }
        }
        n.ctx = left.iter().map(|&(b, i, _)| (b, i)).collect();
        Ok(())
    }

    /// A block whose boundaries are resolved: counted, or its lines given out
    fn finish(&mut self, mut c: Cur) -> Result<(), Error> {
        if let Some(d) = &c.dec {
            (self.emit)(Emit::Count(c.index, d.within));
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
                    let d = reread(self.data, bit, level, &mut self.w, self.plan, Mode::Lines).map_err(|kind| {
                        Error {
                            kind,
                            block: Some(index),
                            bit: Some(bit),
                        }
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
        s.hit_blocks += u64::from(d.dec.as_ref().is_some_and(|x| x.within > 0) && d.candidate);
        let mut n = Cur {
            index: d.index,
            bit: d.bit,
            level: d.level,
            first: d.first,
            last: d.last,
            dec: d.dec,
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
                    let r = w.block(&b, plan, opts, mode).map(|(first, last, dec, runt, candidate)| Done {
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
                    });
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
            let (cands, levels, next, stop, state, moved) = (&cands, &levels, &next, &stop, &state, &moved);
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
                    let item =
                        block::read_item_compact_with_scratch(&mut br, level, std::mem::take(&mut syms), &mut scan);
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
                                    |(first, last, dec, runt, candidate)| Done {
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
