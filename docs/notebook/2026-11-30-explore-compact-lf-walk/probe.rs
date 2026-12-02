use std::env;
use std::fs;
use std::path::Path;

use mibz2::bwt::{InverseBwt, Segmented};
use mibz2::mtf;
use mibz2::rle;
use mibz2::runs::{self, Runs};
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::Kernels;

fn build_lf32(ll: &[u8], counts: &[u32; 256]) -> Vec<u32> {
    let mut next = [0u32; 256];
    let mut cum = 0u32;
    for c in 0..256 {
        next[c] = cum;
        cum += counts[c];
    }
    let mut lf = Vec::with_capacity(ll.len());
    for &c in ll {
        let pos = next[c as usize];
        next[c as usize] = pos + 1;
        lf.push((pos << 8) | c as u32);
    }
    lf
}

struct BlockData {
    index: u64,
    n_bwt: usize,
    n_out: usize,
    orig_ptr: u32,
    rle_runs: usize,
    rle_shift: usize,
    out_read_bytes_find_runs: usize,
    out_read_bytes_total_decode_owned: usize,
    takes_runs: bool,
    counts: [u32; 256],
    ll: Vec<u8>,
    lf32: Vec<u32>,
    want: Vec<u8>,
}

/// Exact `find_runs_avx2` byte-read accounting (mirrors `src/rle.rs:352-375`):
/// each iteration of `while i + 35 <= n` performs four 32-byte loads (`v0..v3` = 128 B).
/// On `m == 0`, advances `i += 32`; on hit at `j`, restarts at `i = j + 5`.
fn count_decode_owned_out_reads(rle_bytes: &[u8]) -> (usize, usize, usize, usize) {
    let n = rle_bytes.len();
    let mut runs = Vec::<(u32, u8, u8)>::new();
    let mut i = 0usize;
    let mut find_reads = 0usize;
    while i + 35 <= n {
        find_reads += 128; // 4 x 32-byte AVX2 loads
        let mut hit = None;
        for off in 0..32 {
            let c = rle_bytes[i + off];
            if rle_bytes[i + off + 1] == c
                && rle_bytes[i + off + 2] == c
                && rle_bytes[i + off + 3] == c
            {
                hit = Some(i + off);
                break;
            }
        }
        if let Some(j) = hit {
            let extra = rle_bytes[j + 4];
            runs.push((j as u32, rle_bytes[j], extra));
            find_reads += 2; // rle[j] + rle[j+4]
            i = j + 5;
        } else {
            i += 32;
        }
    }
    while i + 3 < n {
        let c = rle_bytes[i];
        find_reads += 1;
        if rle_bytes[i + 1] == c && rle_bytes[i + 2] == c && rle_bytes[i + 3] == c {
            let extra = rle_bytes[i + 4];
            runs.push((i as u32, c, extra));
            find_reads += 4;
            i += 5;
        } else {
            i += 1;
        }
    }
    let mut grown: isize = 0;
    let mut shift: isize = 0;
    for &(_, _, extra) in &runs {
        grown += extra as isize - 1;
        shift = shift.max(grown);
    }
    let shift = shift as usize;
    let n_out = (n as isize + grown) as usize;
    let mut total_reads = find_reads;
    if let Some(&(first, _, _)) = runs.first() {
        let first = first as usize;
        if shift > n {
            // swaps into stage and runs unrle_avx2_2load + crc32
            total_reads += n * 2 + n_out;
        } else {
            if shift > 0 {
                total_reads += n - first; // shift-up copy_within
            }
            // forward expansion copy_within reads every literal byte after `first`
            let mut src = first + shift;
            for &(j, _, _) in &runs {
                let from = j as usize + shift;
                if from > src {
                    total_reads += from - src;
                }
                src = from + 5;
            }
            if n + shift > src {
                total_reads += n + shift - src;
            }
            // tiled crc32 reads all n_out bytes
            total_reads += n_out;
        }
    } else {
        // crc32 reads all n_out bytes
        total_reads += n_out;
    }
    // reader copy-out reads all n_out bytes
    total_reads += n_out;
    (runs.len(), shift, find_reads, total_reads)
}

fn load_blocks(path: &Path, limit_blocks: usize) -> Vec<BlockData> {
    let data = fs::read(path).expect("read bz2");
    let mut scanner = Scanner::new(SliceSource(&data));
    let mut syms = Vec::new();
    let k = Kernels::detect();
    let mut blocks = Vec::new();
    let mut seg_inv = Segmented::default();
    let mut r_scratch = Runs::default();
    loop {
        match scanner.next(syms).expect("scan") {
            Event::Done => break,
            Event::Block { index, symbols, .. } => {
                let mut ll = Vec::new();
                let mut counts = [0u32; 256];
                mtf::mtf(&symbols, &mut ll, &mut counts, k).expect("mtf");
                let n_bwt = ll.len();
                let takes_runs = runs::takes_runs(&symbols)
                    && runs::front(&symbols, &mut r_scratch, k).is_ok();
                let lf32 = build_lf32(&ll, &counts);
                let mut want = Vec::new();
                seg_inv.invert(&ll, &counts, symbols.orig_ptr, &mut want);
                let mut decoded = Vec::new();
                rle::unrle(&want, &mut decoded, k).expect("unrle");
                let n_out = decoded.len();
                let (rle_runs, rle_shift, find_reads, total_reads) =
                    count_decode_owned_out_reads(&want);
                syms = symbols.syms;
                blocks.push(BlockData {
                    index,
                    n_bwt,
                    n_out,
                    orig_ptr: symbols.orig_ptr,
                    rle_runs,
                    rle_shift,
                    out_read_bytes_find_runs: find_reads,
                    out_read_bytes_total_decode_owned: total_reads,
                    takes_runs,
                    counts,
                    ll,
                    lf32,
                    want,
                });
                if blocks.len() >= limit_blocks {
                    break;
                }
            }
        }
    }
    blocks
}

// ---- Byte-free F[row] lookup via coarse block table ----

struct FTable {
    shift: u32,
    /// If bit 8 == 0: pure chunk, low 8 bits are exact byte F[row].
    /// If bit 8 == 1: boundary chunk, low 8 bits are lowest byte `c0` present in chunk.
    coarse: Vec<u16>,
    /// Cumulative end of each byte bucket: `end[c]` = exclusive end of byte `c` in F.
    end: [u32; 256],
}

impl FTable {
    fn build(counts: &[u32; 256], n: usize, shift: u32) -> Self {
        let mut end = [0u32; 256];
        let mut cum = 0u32;
        for c in 0..256 {
            cum += counts[c];
            end[c] = cum;
        }
        debug_assert_eq!(cum as usize, n);
        let chunk = 1usize << shift;
        let n_chunks = n.div_ceil(chunk);
        let mut coarse = vec![0u16; n_chunks];
        let mut c = 0usize;
        for ci in 0..n_chunks {
            let lo = (ci << shift) as u32;
            let hi = (((ci + 1) << shift).min(n)) as u32;
            while c < 255 && end[c] <= lo {
                c += 1;
            }
            if end[c] >= hi {
                coarse[ci] = c as u16; // pure chunk
            } else {
                coarse[ci] = 0x100 | (c as u16); // boundary chunk starting at c
            }
        }
        FTable { shift, coarse, end }
    }

    #[inline(always)]
    fn lookup(&self, row: u32, boundary_hits: &mut u64, boundary_steps: &mut u64) -> u8 {
        let e = self.coarse[(row >> self.shift) as usize];
        if e < 256 {
            return e as u8;
        }
        *boundary_hits += 1;
        let mut c = (e & 0xff) as usize;
        while row >= self.end[c] {
            c += 1;
            *boundary_steps += 1;
        }
        c as u8
    }
}

/// Exact `mibz2::bwt::random_rows` mirror
fn random_rows(n: usize, m: usize) -> Vec<u32> {
    let mut rows = Vec::with_capacity(m + 1);
    let mut x = 0x2545_f491_4f6c_dd1du64 ^ n as u64;
    for _ in 0..m {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        rows.push((x % n as u64) as u32);
    }
    rows
}

// ---- Exact byte-free u24 (3 B/row) & u21 (3-in-u64, 2.67 B/row) builders and walkers ----

const START24: u32 = 1 << 23;
const MASK24: u32 = (1 << 20) - 1;
const START21: u32 = 1 << 20;
const MASK21: u32 = (1 << 20) - 1;

fn build_lf_u24(ll: &[u8], counts: &[u32; 256]) -> Vec<u8> {
    let n = ll.len();
    let mut next = [0u32; 256];
    let mut cum = 0u32;
    for c in 0..256 {
        next[c] = cum;
        cum += counts[c];
    }
    let mut buf = vec![0u8; 3 * n + 1];
    for (i, &c) in ll.iter().enumerate() {
        let lf = next[c as usize];
        next[c as usize] = lf + 1;
        let off = 3 * i;
        buf[off] = lf as u8;
        buf[off + 1] = (lf >> 8) as u8;
        buf[off + 2] = (lf >> 16) as u8;
    }
    buf
}

#[inline(always)]
fn read_u24(buf: &[u8], row: u32) -> u32 {
    let off = 3 * row as usize;
    u32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], 0])
}

fn walk_u24_verify(
    buf: &mut [u8],
    n: usize,
    orig_ptr: u32,
    ftab: &FTable,
    segments: usize,
) -> (Vec<u8>, u64, u64) {
    let mut starts = random_rows(n, segments - 1);
    starts.push(orig_ptr);
    starts.sort_unstable();
    starts.dedup();
    let ns = starts.len();
    for &r in &starts {
        buf[3 * r as usize + 2] |= 0x80; // bit 23 = START24
    }
    let seg_of = |row: u32| starts.binary_search(&row).unwrap();
    let mut seg_bufs: Vec<Vec<u8>> = (0..ns).map(|_| Vec::new()).collect();
    let mut next_seg = vec![usize::MAX; ns];
    let mut bhits = 0u64;
    let mut bsteps = 0u64;
    for s in 0..ns {
        let mut r = starts[s];
        let e = read_u24(buf, r) & !START24;
        let mut nxt = e & MASK24;
        // Key identity: L[r] == F[LF(r)] == F[nxt]
        seg_bufs[s].push(ftab.lookup(nxt, &mut bhits, &mut bsteps));
        loop {
            let e = read_u24(buf, nxt);
            if e & START24 != 0 {
                next_seg[s] = seg_of(nxt);
                break;
            }
            r = nxt;
            let _ = r;
            nxt = e & MASK24;
            seg_bufs[s].push(ftab.lookup(nxt, &mut bhits, &mut bsteps));
        }
    }
    for &r in &starts {
        buf[3 * r as usize + 2] &= 0x7f;
    }
    let mut out = vec![0u8; n];
    let mut at = n;
    let first = seg_of(orig_ptr);
    let mut s = first;
    while at > 0 {
        let b = &seg_bufs[s];
        let len = b.len().min(at);
        at -= len;
        for j in 0..len {
            out[at + len - 1 - j] = b[j];
        }
        s = next_seg[s];
        if s == first {
            break;
        }
    }
    if at > 0 {
        let period = n - at;
        out.copy_within(at..n, 0);
        let mut filled = period;
        while filled < n {
            let take = filled.min(n - filled);
            out.copy_within(0..take, filled);
            filled += take;
        }
    }
    (out, bhits, bsteps)
}

fn build_lf_u21(ll: &[u8], counts: &[u32; 256]) -> Vec<u64> {
    let n = ll.len();
    let mut next = [0u32; 256];
    let mut cum = 0u32;
    for c in 0..256 {
        next[c] = cum;
        cum += counts[c];
    }
    let mut words = vec![0u64; n.div_ceil(3)];
    for (i, &c) in ll.iter().enumerate() {
        let lf = next[c as usize];
        next[c as usize] = lf + 1;
        let w = i / 3;
        let sh = (i % 3) * 21;
        words[w] |= (lf as u64) << sh;
    }
    words
}

#[inline(always)]
fn read_u21(words: &[u64], row: u32) -> u32 {
    let r = row as usize;
    let w = r / 3;
    let sh = (r % 3) * 21;
    ((words[w] >> sh) & 0x1F_FFFF) as u32
}

fn walk_u21_verify(
    words: &mut [u64],
    n: usize,
    orig_ptr: u32,
    ftab: &FTable,
    segments: usize,
) -> Vec<u8> {
    let mut starts = random_rows(n, segments - 1);
    starts.push(orig_ptr);
    starts.sort_unstable();
    starts.dedup();
    let ns = starts.len();
    for &r in &starts {
        let w = r as usize / 3;
        let sh = (r as usize % 3) * 21;
        words[w] |= (START21 as u64) << sh;
    }
    let seg_of = |row: u32| starts.binary_search(&row).unwrap();
    let mut seg_bufs: Vec<Vec<u8>> = (0..ns).map(|_| Vec::new()).collect();
    let mut next_seg = vec![usize::MAX; ns];
    let (mut bh, mut bs) = (0u64, 0u64);
    for s in 0..ns {
        let mut nxt = read_u21(words, starts[s]) & MASK21;
        seg_bufs[s].push(ftab.lookup(nxt, &mut bh, &mut bs));
        loop {
            let e = read_u21(words, nxt);
            if e & START21 != 0 {
                next_seg[s] = seg_of(nxt);
                break;
            }
            nxt = e & MASK21;
            seg_bufs[s].push(ftab.lookup(nxt, &mut bh, &mut bs));
        }
    }
    for &r in &starts {
        let w = r as usize / 3;
        let sh = (r as usize % 3) * 21;
        words[w] &= !((START21 as u64) << sh);
    }
    let mut out = vec![0u8; n];
    let mut at = n;
    let first = seg_of(orig_ptr);
    let mut s = first;
    while at > 0 {
        let b = &seg_bufs[s];
        let len = b.len().min(at);
        at -= len;
        for j in 0..len {
            out[at + len - 1 - j] = b[j];
        }
        s = next_seg[s];
        if s == first {
            break;
        }
    }
    if at > 0 {
        let period = n - at;
        out.copy_within(at..n, 0);
        let mut filled = period;
        while filled < n {
            let take = filled.min(n - filled);
            out.copy_within(0..take, filled);
            filled += take;
        }
    }
    out
}

// ---- Exact Set-Associative LRU Cache Simulator (Comet Lake-S geometry) ----
// L1d: 32 KiB, 8-way (64 sets)
// L2 : 256 KiB, 4-way (1024 sets)
// L3 : 20 MiB, 16-way (20480 sets; 20 * 1024 * 1024 / (64 * 16) = 20480)

struct SetAssocCache {
    n_sets: usize,
    ways: usize,
    /// tags[set * ways .. (set+1) * ways], stored MRU..LRU (index 0 = MRU)
    tags: Vec<u64>,
    /// whether the line was brought in by the L2 adjacent-line spatial prefetcher and not yet used
    spatial_unused: Vec<u8>,
}

impl SetAssocCache {
    fn new(size_bytes: usize, ways: usize) -> Self {
        let n_sets = size_bytes / (64 * ways);
        assert_eq!(n_sets * ways * 64, size_bytes);
        Self {
            n_sets,
            ways,
            tags: vec![u64::MAX; n_sets * ways],
            spatial_unused: vec![0; n_sets * ways],
        }
    }

    #[inline(always)]
    fn set_index(&self, line: u64) -> usize {
        // Fast modulo (n_sets is power-of-2 for L1/L2, 20480 = 5 * 4096 for 20 MiB L3).
        // Mix 4 KiB page frame with splitmix64 to simulate physical frame mapping without aliasing.
        let page = line >> 6;
        let off = line & 63;
        let p = page.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        let p = (p ^ (p >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let phys_line = ((p ^ (p >> 27)) << 6) | off;
        (phys_line as usize) % self.n_sets
    }

    /// Access `line`. Returns `(hit, was_spatial_unused, evicted_was_spatial_unused)`.
    #[inline(always)]
    fn access(&mut self, line: u64, is_spatial: bool) -> (bool, bool, bool) {
        let s = self.set_index(line);
        let base = s * self.ways;
        let tags = &mut self.tags[base..base + self.ways];
        let sp = &mut self.spatial_unused[base..base + self.ways];
        for i in 0..self.ways {
            if tags[i] == line {
                let was_sp = sp[i] != 0;
                if !is_spatial {
                    sp[i] = 0;
                }
                if i > 0 {
                    let t = tags[i];
                    let f = sp[i];
                    tags.copy_within(0..i, 1);
                    sp.copy_within(0..i, 1);
                    tags[0] = t;
                    sp[0] = f;
                }
                return (true, was_sp, false);
            }
        }
        // Miss: evict LRU (index ways-1)
        let ev_unused = sp[self.ways - 1] != 0;
        tags.copy_within(0..self.ways - 1, 1);
        sp.copy_within(0..self.ways - 1, 1);
        tags[0] = line;
        sp[0] = u8::from(is_spatial);
        (false, false, ev_unused)
    }
}

#[derive(Clone, Copy)]
enum Repr {
    U32, // 4.00 B/row, 3.60 MB
    U24, // 3.00 B/row, 2.70 MB (byte-free, exact 2-line splits)
    U21, // 2.67 B/row, 2.40 MB (3-in-u64, 0% splits)
    U20, // 2.50 B/row, 2.25 MB (5-in-128b / lower bound)
}

impl Repr {
    fn name(self) -> &'static str {
        match self {
            Repr::U32 => "u32(4.00B)",
            Repr::U24 => "u24(3.00B)",
            Repr::U21 => "u21(2.67B)",
            Repr::U20 => "u20(2.50B)",
        }
    }

    /// Returns `(first_line, optional_second_line)` relative to base byte offset 0.
    #[inline(always)]
    fn lines(self, row: u32) -> (u64, Option<u64>) {
        let r = row as u64;
        match self {
            Repr::U32 => ((r * 4) >> 6, None),
            Repr::U24 => {
                let b0 = r * 3;
                let l0 = b0 >> 6;
                let l1 = (b0 + 2) >> 6;
                if l1 != l0 {
                    (l0, Some(l1))
                } else {
                    (l0, None)
                }
            }
            Repr::U21 => {
                // 3 entries per aligned 8-byte u64 => 24 entries per 64B line, zero splits
                let w = r / 3;
                ((w * 8) >> 6, None)
            }
            Repr::U20 => {
                // 2.5 bytes/row (20 bits/entry): byte range [20*r/8 .. (20*r+19)/8]
                let b0 = (r * 20) >> 3;
                let b1 = (r * 20 + 19) >> 3;
                let l0 = b0 >> 6;
                let l1 = b1 >> 6;
                if l1 != l0 {
                    (l0, Some(l1))
                } else {
                    (l0, None)
                }
            }
        }
    }
}

/// Exact `room_segments::<32, PF_L1, true>` walker state for one worker, yielding one
/// 32-lane round of `row` accesses at a time (plus `tile` flush writes to `s.bufs` every 256 steps).
struct WorkerTrace<'a> {
    worker_id: u64,
    lf32: &'a [u32],
    starts_flag: Vec<bool>,
    starts: Vec<u32>,
    queued: usize,
    lanes_row: [u32; 32],
    lanes_seg: [usize; 32],
    lanes_pos: [usize; 32],
    active: [bool; 32],
    tile_step: usize,
    done: bool,
    steps: u64,
}

impl<'a> WorkerTrace<'a> {
    fn new(worker_id: u64, b: &'a BlockData) -> Self {
        let n = b.n_bwt;
        let mut starts = random_rows(n, 511);
        starts.push(b.orig_ptr);
        starts.sort_unstable();
        starts.dedup();
        let mut starts_flag = vec![false; n];
        for &r in &starts {
            starts_flag[r as usize] = true;
        }
        let mut lanes_row = [0u32; 32];
        let mut lanes_seg = [0usize; 32];
        let mut active = [false; 32];
        let mut queued = 0usize;
        for k in 0..32 {
            if queued < starts.len() {
                let s = queued;
                queued += 1;
                lanes_seg[k] = s;
                lanes_row[k] = b.lf32[starts[s] as usize] >> 8;
                active[k] = true;
            }
        }
        Self {
            worker_id,
            lf32: &b.lf32,
            starts_flag,
            starts,
            queued,
            lanes_row,
            lanes_seg,
            lanes_pos: [1usize; 32],
            active,
            tile_step: 0,
            done: false,
            steps: 0,
        }
    }

    /// Execute one round across active lanes; pushes `(row, flush_buf_line_opt)` into `out_rows`.
    fn step_round(&mut self, rows_out: &mut Vec<u32>, flush_lines_out: &mut Vec<u64>, seg_stride_lines: u64) {
        rows_out.clear();
        flush_lines_out.clear();
        let mut any = false;
        let do_flush = self.tile_step == 255;
        for k in 0..32 {
            if !self.active[k] {
                continue;
            }
            any = true;
            let r = self.lanes_row[k];
            rows_out.push(r);
            self.steps += 1;
            if self.starts_flag[r as usize] {
                if self.queued < self.starts.len() {
                    let s = self.queued;
                    self.queued += 1;
                    self.lanes_seg[k] = s;
                    self.lanes_row[k] = self.lf32[self.starts[s] as usize] >> 8;
                    self.lanes_pos[k] = 1;
                } else {
                    self.active[k] = false;
                }
            } else {
                self.lanes_row[k] = self.lf32[r as usize] >> 8;
                self.lanes_pos[k] += 1;
                if do_flush {
                    // Flush 256 bytes = 4 cache lines into segment buffer
                    let seg_base = ((self.worker_id << 24) | 0x0080_0000)
                        + (self.lanes_seg[k] as u64) * seg_stride_lines;
                    let off_lines = (self.lanes_pos[k] / 64) as u64;
                    for d in 0..4u64 {
                        flush_lines_out.push(seg_base + off_lines.saturating_sub(d));
                    }
                }
            }
        }
        self.tile_step = (self.tile_step + 1) & 255;
        if !any {
            self.done = true;
        }
    }
}

struct SimStats {
    steps: u64,
    l1_misses: u64,
    l2_demand_misses: u64,
    l2_spatial_misses: u64,
    l2_spatial_useful: u64,
    l2_spatial_wasted: u64,
    l3_demand_misses: u64,
    l3_spatial_misses: u64,
    l3_buf_misses: u64,
    split_loads: u64,
}

fn run_cache_sim(
    blocks: &[BlockData],
    workers: usize,
    repr: Repr,
    spatial_l2: bool,
    include_bufs: bool,
    seg_stride_bytes: usize,
    include_ftable: bool,
    steps_per_worker: u64,
    warmup_steps: u64,
) -> SimStats {
    let mut l1s: Vec<SetAssocCache> = (0..workers)
        .map(|_| SetAssocCache::new(32 * 1024, 8))
        .collect();
    let mut l2s: Vec<SetAssocCache> = (0..workers)
        .map(|_| SetAssocCache::new(256 * 1024, 4))
        .collect();
    // Comet Lake i9-10900K: 20 MiB, 16-way L3
    let mut l3 = SetAssocCache::new(20 * 1024 * 1024, 16);
    let mut traces: Vec<WorkerTrace> = (0..workers)
        .map(|w| WorkerTrace::new(w as u64 + 1, &blocks[w % blocks.len()]))
        .collect();
    let seg_stride_lines = (seg_stride_bytes.div_ceil(64)) as u64;

    let mut stats = SimStats {
        steps: 0,
        l1_misses: 0,
        l2_demand_misses: 0,
        l2_spatial_misses: 0,
        l2_spatial_useful: 0,
        l2_spatial_wasted: 0,
        l3_demand_misses: 0,
        l3_spatial_misses: 0,
        l3_buf_misses: 0,
        split_loads: 0,
    };
    let mut rows = Vec::with_capacity(32);
    let mut flushes = Vec::with_capacity(128);

    let access_line = |l1: &mut SetAssocCache,
                       l2: &mut SetAssocCache,
                       l3: &mut SetAssocCache,
                       line: u64,
                       record: bool,
                       is_buf: bool,
                       stats: &mut SimStats| {
        let (h1, _, _) = l1.access(line, false);
        if h1 {
            return;
        }
        if record {
            stats.l1_misses += 1;
        }
        let (h2, was_sp, ev_sp) = l2.access(line, false);
        if record && was_sp {
            stats.l2_spatial_useful += 1;
        }
        if record && ev_sp {
            stats.l2_spatial_wasted += 1;
        }
        if !h2 {
            if record {
                stats.l2_demand_misses += 1;
            }
            let (h3, _, _) = l3.access(line, false);
            if !h3 && record {
                if is_buf {
                    stats.l3_buf_misses += 1;
                } else {
                    stats.l3_demand_misses += 1;
                }
            }
            // Comet Lake L2 Adjacent Cache Line (128B pair) Spatial Prefetcher
            if spatial_l2 && !is_buf {
                let sib = line ^ 1;
                let (sh2, _, sev_sp) = l2.access(sib, true);
                if record && sev_sp {
                    stats.l2_spatial_wasted += 1;
                }
                if !sh2 {
                    if record {
                        stats.l2_spatial_misses += 1;
                    }
                    let (sh3, _, _) = l3.access(sib, false);
                    if !sh3 && record {
                        stats.l3_spatial_misses += 1;
                    }
                }
            }
        }
    };

    let target_total = (warmup_steps + steps_per_worker) * workers as u64;
    let mut total_steps = 0u64;
    while total_steps < target_total {
        let mut any_alive = false;
        for w in 0..workers {
            if traces[w].done {
                continue;
            }
            any_alive = true;
            let record = traces[w].steps >= warmup_steps
                && traces[w].steps < warmup_steps + steps_per_worker;
            traces[w].step_round(&mut rows, &mut flushes, seg_stride_lines);
            let tt_base = ((w as u64) + 1) << 24;
            let ftab_base = tt_base | 0x00C0_0000;
            for &r in &rows {
                if record {
                    stats.steps += 1;
                }
                let (l0, l1_opt) = repr.lines(r);
                access_line(&mut l1s[w], &mut l2s[w], &mut l3, tt_base + l0, record, false, &mut stats);
                if let Some(l1_extra) = l1_opt {
                    if record {
                        stats.split_loads += 1;
                    }
                    access_line(&mut l1s[w], &mut l2s[w], &mut l3, tt_base + l1_extra, record, false, &mut stats);
                }
                if include_ftable {
                    // coarse[r >> 8] is u16 (32 entries per 64B line) -> line = (r >> 13)
                    let fl = ftab_base + ((r as u64) >> 13);
                    access_line(&mut l1s[w], &mut l2s[w], &mut l3, fl, record, false, &mut stats);
                }
            }
            if include_bufs {
                for &bl in &flushes {
                    access_line(&mut l1s[w], &mut l2s[w], &mut l3, bl, record, true, &mut stats);
                }
            }
            total_steps += rows.len() as u64;
        }
        if !any_alive {
            break;
        }
    }
    stats
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let dir = args.get(1).map(String::as_str).unwrap_or("target/explore-corpora");
    let corpora = ["text.bz2", "random.bz2", "records.bz2"];

    println!("=== PART 1: EXACT BLOCK & OUT-READ CENSUS ===");
    let mut text_blocks = Vec::new();
    let mut random_blocks = Vec::new();
    for name in corpora {
        let p = Path::new(dir).join(name);
        let lim = if name == "text.bz2" { 64 } else { 16 };
        let blocks = load_blocks(&p, lim);
        let tot_bwt: usize = blocks.iter().map(|b| b.n_bwt).sum();
        let tot_out: usize = blocks.iter().map(|b| b.n_out).sum();
        let tot_rle_runs: usize = blocks.iter().map(|b| b.rle_runs).sum();
        let n_shift_pos = blocks.iter().filter(|b| b.rle_shift > 0).count();
        let n_runs_route = blocks.iter().filter(|b| b.takes_runs).count();
        let tot_find_reads: usize = blocks.iter().map(|b| b.out_read_bytes_find_runs).sum();
        let tot_owned_reads: usize = blocks.iter().map(|b| b.out_read_bytes_total_decode_owned).sum();
        println!(
            "{name:12} blocks={:2} n_bwt={:9} n_out={:9} bwt/out={:.4} takes_runs={:2}/{} rle_runs={:7} shift>0={:2}/{} | find_runs_rd={:.2} B/B total_out_rd={:.2} B/B",
            blocks.len(),
            tot_bwt,
            tot_out,
            tot_bwt as f64 / tot_out as f64,
            n_runs_route,
            blocks.len(),
            tot_rle_runs,
            n_shift_pos,
            blocks.len(),
            tot_find_reads as f64 / tot_out as f64,
            tot_owned_reads as f64 / tot_out as f64,
        );
        if name == "text.bz2" {
            let full: Vec<&BlockData> = blocks.iter().filter(|b| b.n_bwt >= 800_000).collect();
            let mean_n = full.iter().map(|b| b.n_bwt).sum::<usize>() as f64 / full.len() as f64;
            println!(
                "  text full blocks (>=800k): {}/{}, mean n_bwt={:.0} (u32={:.2} MiB, u24={:.2} MiB, u21={:.2} MiB, u20={:.2} MiB)",
                full.len(),
                blocks.len(),
                mean_n,
                mean_n * 4.0 / 1048576.0,
                mean_n * 3.0 / 1048576.0,
                mean_n * (8.0 / 3.0) / 1048576.0,
                mean_n * 2.5 / 1048576.0,
            );
            text_blocks = blocks;
        } else if name == "random.bz2" {
            random_blocks = blocks;
        }
    }

    println!("\n=== PART 2: BYTE-FREE COMPACT LF (u24 & u21) EXACTNESS & F[row] COARSE-TABLE CENSUS ===");
    for (cname, blks) in [("text", &text_blocks[..8]), ("random", &random_blocks[..8])] {
        for shift in [6u32, 7, 8, 9, 10] {
            let mut tot_steps = 0u64;
            let mut tot_bhits = 0u64;
            let mut tot_bsteps = 0u64;
            let mut tab_bytes_sum = 0usize;
            for b in blks {
                let ft = FTable::build(&b.counts, b.n_bwt, shift);
                tab_bytes_sum += ft.coarse.len() * 2 + 1024;
                if shift == 8 {
                    let mut u24 = build_lf_u24(&b.ll, &b.counts);
                    let (got24, bh, bs) = walk_u24_verify(&mut u24, b.n_bwt, b.orig_ptr, &ft, 512);
                    assert_eq!(got24, b.want, "{cname} block {} u24 mismatch!", b.index);
                    let mut u21 = build_lf_u21(&b.ll, &b.counts);
                    let got21 = walk_u21_verify(&mut u21, b.n_bwt, b.orig_ptr, &ft, 512);
                    assert_eq!(got21, b.want, "{cname} block {} u21 mismatch!", b.index);
                    tot_bhits += bh;
                    tot_bsteps += bs;
                } else {
                    for &e in &b.lf32 {
                        let nxt = e >> 8;
                        let _ = ft.lookup(nxt, &mut tot_bhits, &mut tot_bsteps);
                    }
                }
                tot_steps += b.n_bwt as u64;
            }
            let pure_pct = 100.0 * (1.0 - tot_bhits as f64 / tot_steps as f64);
            let avg_bstep = if tot_bhits > 0 { tot_bsteps as f64 / tot_bhits as f64 } else { 0.0 };
            println!(
                "  {cname:6} S={:4} (table={:5.2} KiB): pure_hit={:6.2}%  boundary_hit={:5.2}%  mean_scan_on_bdy={:.2}{}",
                1usize << shift,
                tab_bytes_sum as f64 / (blks.len() as f64 * 1024.0),
                pure_pct,
                100.0 - pure_pct,
                avg_bstep,
                if shift == 8 { "  [u24 & u21 8/8 BIT-EXACT]" } else { "" },
            );
        }
    }

    // Filter to full blocks for multi-worker L3 simulation
    let text_full: Vec<BlockData> = text_blocks.into_iter().filter(|b| b.n_bwt >= 800_000).collect();
    let rand_full: Vec<BlockData> = random_blocks.into_iter().filter(|b| b.n_bwt >= 800_000).collect();
    // Measured steady-state window: 150k warmup + 350k measured steps per worker (~half a 900k block,
    // long enough to flush the entire 20 MiB L3 multiple times at W=8 while running in seconds).
    let warmup = 150_000u64;
    let measure = 350_000u64;

    println!("\n=== PART 3A: SINGLE-WORKER L1/L2 + 128B SPATIAL PREFETCHER CHECK (u32, text vs random) ===");
    for (cname, blks) in [("text", &text_full), ("random", &rand_full)] {
        for spatial in [false, true] {
            let st = run_cache_sim(blks, 1, Repr::U32, spatial, true, 3584, false, measure, warmup);
            let s = st.steps as f64;
            let sp_tot = st.l2_spatial_useful + st.l2_spatial_wasted;
            let sp_waste = if sp_tot > 0 { 100.0 * st.l2_spatial_wasted as f64 / sp_tot as f64 } else { 0.0 };
            println!(
                "  {cname:6} spatial={:5} | L1m/step={:.4} | L2_dem/step={:.4} L2_sp/step={:.4} L2_tot/step={:.4} | sp_wasted={:5.1}%",
                spatial,
                st.l1_misses as f64 / s,
                st.l2_demand_misses as f64 / s,
                st.l2_spatial_misses as f64 / s,
                (st.l2_demand_misses + st.l2_spatial_misses) as f64 / s,
                sp_waste,
            );
        }
    }

    println!("\n=== PART 3B: COMET LAKE 20 MiB 16-WAY L3 MULTI-WALKER CLIFF (text, spatial=ON, with s.bufs=3.26 MiB/w) ===");
    println!("  W  |   u32(4.00B) L3m/st (L3%/L2) |   u24(3.00B) L3m/st (L3%/L2) |   u21(2.67B) L3m/st (L3%/L2) |   u20(2.50B) L3m/st (L3%/L2)");
    for w in [1, 2, 4, 5, 6, 7, 8, 9, 10] {
        let mut cols = Vec::new();
        for repr in [Repr::U32, Repr::U24, Repr::U21, Repr::U20] {
            let inc_f = !matches!(repr, Repr::U32);
            let st = run_cache_sim(&text_full, w, repr, true, true, 3584, inc_f, measure, warmup);
            let s = st.steps as f64;
            let l2_tot = (st.l2_demand_misses + st.l2_spatial_misses) as f64;
            let l3_tot = (st.l3_demand_misses + st.l3_spatial_misses + st.l3_buf_misses) as f64;
            cols.push(format!("{:6.4} ({:5.1}%)", l3_tot / s, 100.0 * l3_tot / l2_tot));
        }
        println!("  {:2} | {:28} | {:28} | {:28} | {:28}", w, cols[0], cols[1], cols[2], cols[3]);
    }

    println!("\n=== PART 3C: ABLATION AT W=6,7,8 (text): SPATIAL=OFF vs ON, BUFS=3.26M vs FLAT 1.0M vs OFF ===");
    for (label, spatial, inc_buf, stride) in [
        ("tt only, spatial=OFF", false, false, 0usize),
        ("tt only, spatial=ON ", true, false, 0usize),
        ("tt+flat1M, spatial=ON", true, true, 1024usize),
        ("tt+bufs3.3M, spatial=ON", true, true, 3584usize),
    ] {
        println!("  -- {label} --");
        for w in [6, 7, 8] {
            let mut row = format!("    W={w}: ");
            for repr in [Repr::U32, Repr::U24, Repr::U21] {
                let inc_f = !matches!(repr, Repr::U32);
                let st = run_cache_sim(&text_full, w, repr, spatial, inc_buf, stride, inc_f, measure, warmup);
                let s = st.steps as f64;
                let l2_tot = (st.l2_demand_misses + st.l2_spatial_misses) as f64 / s;
                let l3_tot = (st.l3_demand_misses + st.l3_spatial_misses + st.l3_buf_misses) as f64 / s;
                row.push_str(&format!("{} L2={:.3} L3={:.3} ({:.0}%)  ", repr.name(), l2_tot, l3_tot, 100.0 * l3_tot / l2_tot));
            }
            println!("{row}");
        }
    }
}
