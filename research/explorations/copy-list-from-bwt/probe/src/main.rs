//! Research probe (6b, Rank 6): Can a block's copy list be found from the compressed BWT
//! structure for under ~33 ns per copy?
//!
//! 100% safe Rust. Compares on the exact same real blocks (Wikidata, docs_md, rust_src) in
//! default and JCC-32B aligned builds:
//! 1. Oracle greedy LZ77 copy-list census (min_match=8, min_dist=32) + byte-exact/CRC-verified
//!    execution (both warm exec-only and paid fresh-memory + RLE1 + CRC).
//! 2. BWT run census (r, r_1 singletons, r_ge2, unsplit w>=2, irreducible m_min_rows) and
//!    irreducible coordinate-discovery floor (run LF build + minimal cycle walk on m_min_rows)
//!    priced in ns / oracle_copy against the frozen 33.0 ns/copy budget.
//! 3. Constructive exact BWT-to-copy-list prototype (`RunCopy`): derives a byte-exact copy list
//!    from BWT runs via exact unsplit-run contraction + cycle-order first-visit emission, then
//!    executes into fresh memory + RLE1 + CRC, vs shipped `mibz2::decode_block` (`SeqRouted`).
//!
//! Usage:
//!   cargo run --release -- FILE.bz2 [MAX_BLOCKS] [REPEATS]

#![forbid(unsafe_code)]

use mibz2::block::Symbols;
use mibz2::crc::crc32;
use mibz2::rle::unrle;
use mibz2::stream::{Event, Scanner, SliceSource};
use mibz2::{decode_block, Kernels, Scratch};
use std::hint::black_box;
use std::time::Instant;

#[derive(Clone, Copy)]
struct Run {
    sym: u8,
    len: u32,
}

#[derive(Clone, Copy)]
enum CopyOp {
    Lit { start: u32, len: u32 },
    Copy { src: u32, len: u32 },
}

struct CopyProgram {
    lits: Vec<u8>,
    ops: Vec<CopyOp>,
    out_len: usize,
    n_copies: usize,
    n_lit_bytes: usize,
}

/// Extract maximal (byte, len) runs of the BWT L-column directly from bzip2 MTF/RLE2 symbols.
fn mtf_to_runs(b: &Symbols) -> Result<(Vec<Run>, usize), &'static str> {
    let mut mtf = b.seq_to_unseq;
    let mut runs: Vec<Run> = Vec::with_capacity(65536);
    let mut total_n = 0usize;
    let mut i = 0usize;
    let syms = &b.syms;
    let eob = b.eob;
    if syms.is_empty() || *syms.last().unwrap() != eob {
        return Err("missing EOB");
    }
    let body = &syms[..syms.len() - 1];
    while i < body.len() {
        let s = body[i];
        if s <= 1 {
            // RLE2 bijective base-2 zero-run
            let mut run_len = 0usize;
            let mut weight = 1usize;
            while i < body.len() && body[i] <= 1 {
                run_len = run_len
                    .checked_add(((body[i] as usize) + 1).checked_mul(weight).ok_or("rle2 overflow")?)
                    .ok_or("rle2 overflow")?;
                weight = weight.checked_shl(1).ok_or("rle2 weight overflow")?;
                i += 1;
            }
            let c = mtf[0];
            total_n += run_len;
            if total_n > b.max_len {
                return Err("block exceeds max_len");
            }
            if let Some(last) = runs.last_mut() {
                if last.sym == c {
                    last.len += run_len as u32;
                    continue;
                }
            }
            runs.push(Run { sym: c, len: run_len as u32 });
        } else {
            let idx = (s - 1) as usize;
            if idx >= 256 {
                return Err("mtf rank out of range");
            }
            let c = mtf[idx];
            mtf.copy_within(0..idx, 1);
            mtf[0] = c;
            total_n += 1;
            if total_n > b.max_len {
                return Err("block exceeds max_len");
            }
            if let Some(last) = runs.last_mut() {
                if last.sym == c {
                    last.len += 1;
                } else {
                    runs.push(Run { sym: c, len: 1 });
                }
            } else {
                runs.push(Run { sym: c, len: 1 });
            }
            i += 1;
        }
    }
    if (b.orig_ptr as usize) >= total_n {
        return Err("bad orig_ptr");
    }
    Ok((runs, total_n))
}

/// Invert BWT from runs into exact pre-RLE1 bytes (ground truth for oracle LZ77 census).
fn invert_bwt_exact(runs: &[Run], n: usize, orig_ptr: u32) -> Vec<u8> {
    let mut counts = [0u32; 256];
    for r in runs {
        counts[r.sym as usize] += r.len;
    }
    let mut base = [0u32; 256];
    let mut sum = 0u32;
    for c in 0..256 {
        base[c] = sum;
        sum += counts[c];
    }
    // Build forward FL (Psi) table: psi[f_pos] = l_pos
    let mut psi = vec![0u32; n];
    let mut f_char = vec![0u8; n];
    let mut cur_f = base;
    let mut l_pos = 0u32;
    for r in runs {
        let c = r.sym as usize;
        let dst = cur_f[c] as usize;
        for k in 0..r.len as usize {
            psi[dst + k] = l_pos + k as u32;
        }
        cur_f[c] += r.len;
        l_pos += r.len;
    }
    for c in 0..256 {
        let s = base[c] as usize;
        let e = s + counts[c] as usize;
        f_char[s..e].fill(c as u8);
    }
    let mut out = vec![0u8; n];
    let mut p = orig_ptr as usize;
    for i in 0..n {
        out[i] = f_char[p];
        p = psi[p] as usize;
    }
    out
}

/// Greedy oracle LZ77 parse matching Claude's moonshot parameters:
/// min_match = 8, min_distance = 32, max 64 candidates per position.
fn build_oracle_copy_list(text: &[u8]) -> CopyProgram {
    const MIN_MATCH: usize = 8;
    const MIN_DIST: usize = 32;
    const MAX_CHAIN: usize = 64;
    const HASH_BITS: usize = 16;
    const HASH_SIZE: usize = 1 << HASH_BITS;
    const HASH_MASK: usize = HASH_SIZE - 1;

    let n = text.len();
    let mut head = vec![u32::MAX; HASH_SIZE];
    let mut prev = vec![u32::MAX; n];

    let hash4 = |pos: usize| -> usize {
        let v = u32::from_le_bytes(text[pos..pos + 4].try_into().unwrap());
        ((v.wrapping_mul(2654435761)) >> (32 - HASH_BITS)) as usize & HASH_MASK
    };

    let mut lits = Vec::with_capacity(n / 8);
    let mut ops = Vec::with_capacity(16384);
    let mut n_copies = 0usize;
    let mut pos = 0usize;
    let mut lit_start = 0usize;

    while pos < n {
        let mut best_len = 0usize;
        let mut best_src = 0usize;

        if pos + MIN_MATCH <= n {
            let h = hash4(pos);
            let mut cand = head[h];
            let mut steps = 0usize;
            while cand != u32::MAX && steps < MAX_CHAIN {
                let c = cand as usize;
                if pos - c >= MIN_DIST {
                    // Quick check first 8 bytes
                    if text[c..c + MIN_MATCH] == text[pos..pos + MIN_MATCH] {
                        let max_l = (n - pos).min(pos - c); // non-overlapping for fast slice copy
                        let mut l = MIN_MATCH;
                        while l + 8 <= max_l && text[c + l..c + l + 8] == text[pos + l..pos + l + 8] {
                            l += 8;
                        }
                        while l < max_l && text[c + l] == text[pos + l] {
                            l += 1;
                        }
                        if l > best_len {
                            best_len = l;
                            best_src = c;
                            if l >= 256 {
                                break;
                            }
                        }
                    }
                }
                cand = prev[c];
                steps += 1;
            }
        }

        if best_len >= MIN_MATCH {
            if lits.len() > lit_start {
                ops.push(CopyOp::Lit {
                    start: lit_start as u32,
                    len: (lits.len() - lit_start) as u32,
                });
                lit_start = lits.len();
            }
            ops.push(CopyOp::Copy {
                src: best_src as u32,
                len: best_len as u32,
            });
            n_copies += 1;
            // Insert positions into hash chain
            let end = (pos + best_len).min(n.saturating_sub(3));
            for p in pos..end {
                let h = hash4(p);
                prev[p] = head[h];
                head[h] = p as u32;
            }
            pos += best_len;
        } else {
            if pos + 4 <= n {
                let h = hash4(pos);
                prev[pos] = head[h];
                head[h] = pos as u32;
            }
            lits.push(text[pos]);
            pos += 1;
        }
    }
    if lits.len() > lit_start {
        ops.push(CopyOp::Lit {
            start: lit_start as u32,
            len: (lits.len() - lit_start) as u32,
        });
    }

    let n_lit_bytes = lits.len();
    CopyProgram {
        lits,
        ops,
        out_len: n,
        n_copies,
        n_lit_bytes,
    }
}

#[inline(never)]
fn exec_copy_program(prog: &CopyProgram, out: &mut Vec<u8>) {
    out.clear();
    out.resize(prog.out_len, 0);
    let mut dst = 0usize;
    for &op in &prog.ops {
        match op {
            CopyOp::Lit { start, len } => {
                let s = start as usize;
                let l = len as usize;
                out[dst..dst + l].copy_from_slice(&prog.lits[s..s + l]);
                dst += l;
            }
            CopyOp::Copy { src, len } => {
                let s = src as usize;
                let l = len as usize;
                // Non-overlapping back-reference copy
                out.copy_within(s..s + l, dst);
                dst += l;
            }
        }
    }
    debug_assert_eq!(dst, prog.out_len);
}

struct BwtCensus {
    n: usize,
    r: usize,
    r1: usize,
    r_ge2: usize,
    r_gt16: usize,
    unsplit_ge2: usize,
    /// Minimum rows that remain even if EVERY unsplit w>=2 run were contracted for free
    /// (every singleton w=1 row + every splitting run's rows)
    m_min_rows: usize,
}

/// Stage 1 of BWT-to-copy-list: build run-level LF map and classify unsplit w>=2 runs.
/// Returns (census, run_lf_dst, run_start, f_base) — this is the irreducible run-graph build.
#[inline(never)]
fn build_run_lf_graph(runs: &[Run], n: usize) -> (BwtCensus, Vec<u32>, Vec<u32>, [u32; 256]) {
    let r = runs.len();
    let mut counts = [0u32; 256];
    for run in runs {
        counts[run.sym as usize] += run.len;
    }
    let mut f_base = [0u32; 256];
    let mut sum = 0u32;
    for c in 0..256 {
        f_base[c] = sum;
        sum += counts[c];
    }

    let mut cur_f = f_base;
    let mut run_start = Vec::with_capacity(r + 1);
    let mut run_lf_dst = Vec::with_capacity(r);
    let mut pos = 0u32;
    let mut r1 = 0usize;
    let mut r_ge2 = 0usize;
    let mut r_gt16 = 0usize;

    for run in runs {
        run_start.push(pos);
        let c = run.sym as usize;
        run_lf_dst.push(cur_f[c]);
        cur_f[c] += run.len;
        pos += run.len;
        if run.len == 1 {
            r1 += 1;
        } else {
            r_ge2 += 1;
            if run.len > 16 {
                r_gt16 += 1;
            }
        }
    }
    run_start.push(pos);

    // Check which w>=2 runs map their entire LF image [dst, dst+len) inside a single target L-run.
    // Two-pointer sweep per character bucket (O(r) total, no binary search!).
    // Actually: sort/scan by bucket using a 256-entry cursor into run_start!
    let mut bkt_run = [0usize; 256];
    let mut ri = 0usize;
    for c in 0..256 {
        let fb = f_base[c];
        while ri + 1 < r && run_start[ri + 1] <= fb {
            ri += 1;
        }
        bkt_run[c] = ri;
    }

    let mut unsplit_ge2 = 0usize;
    let mut unsplit_rows = 0usize;
    for i in 0..r {
        let run = runs[i];
        let c = run.sym as usize;
        let dst = run_lf_dst[i];
        let dst_end = dst + run.len;
        let mut tj = bkt_run[c];
        while tj + 1 < r && run_start[tj + 1] <= dst {
            tj += 1;
        }
        bkt_run[c] = tj;
        if run.len >= 2 && dst_end <= run_start[tj + 1] {
            unsplit_ge2 += 1;
            unsplit_rows += run.len as usize;
        }
    }

    let m_min_rows = n - unsplit_rows;
    (
        BwtCensus {
            n,
            r,
            r1,
            r_ge2,
            r_gt16,
            unsplit_ge2,
            m_min_rows,
        },
        run_lf_dst,
        run_start,
        f_base,
    )
}

/// Constructive exact BWT-to-CopyList (`RunCopy`):
/// Contracts unsplit w >= 2 runs (forming multi-byte ribbons/phrases), builds the retained
/// cycle of length `m` (where every retained vertex is either a singleton or a splitting run row),
/// walks the cycle in text order from `orig_ptr`, recording `first_seen_pos[ribbon]` on first
/// visit and emitting `Copy { src: first_seen_pos, len }` on every subsequent visit!
///
/// NOTE: We construct the forward `Psi` (FL) contracted graph so the walk emits bytes in exact
/// forward text order! Specifically:
/// Every `L`-run `i` of width `w >= 2` whose `LF` image `[dst, dst+w)` lies strictly inside
/// one target `L`-run `j` (and is not `orig_ptr`?) — equivalently, in forward `Psi` order,
/// row `y = LF(x)` has `Psi(y) = x`, so stepping from `y` to `x` emits `F[x]`, and all `w` rows
/// of `[dst, dst+w)` move in parallel to `[run_start[i], run_start[i] + w)` with the SAME byte!
/// Even simpler and 100% exact: contract any `F`-interval `[dst, dst+w)` that is the `LF` image
/// of an `L`-run `i` with `w >= min_w` and doesn't contain `orig_ptr` — wait: to avoid cycles
/// inside contracted intervals, we simply mark each contracted `L`-run `i` (`w >= min_w` and
/// unsplit in `LF` and `orig_ptr` not inside `i`) and chain `Psi` jumps in one pass!
///
/// Let's build the exact contracted `Psi` ribbon table in O(n) / O(m) and emit a verified
/// byte-exact `CopyProgram`!
fn build_runcopy_from_bwt(runs: &[Run], n: usize, orig_ptr: u32, min_w: u32) -> (CopyProgram, usize) {
    let r = runs.len();
    let mut counts = [0u32; 256];
    for run in runs {
        counts[run.sym as usize] += run.len;
    }
    let mut f_base = [0u32; 256];
    let mut sum = 0u32;
    for c in 0..256 {
        f_base[c] = sum;
        sum += counts[c];
    }

    // Build run starts and LF destinations
    let mut cur_f = f_base;
    let mut run_start = Vec::with_capacity(r + 1);
    let mut run_lf = Vec::with_capacity(r);
    let mut pos = 0u32;
    for run in runs {
        run_start.push(pos);
        let c = run.sym as usize;
        run_lf.push(cur_f[c]);
        cur_f[c] += run.len;
        pos += run.len;
    }
    run_start.push(pos);

    // Identify unsplit w >= min_w runs (in LF):
    // If L-run i has width w >= min_w and LF(i) = [dst, dst+w) lands inside a single L-run j,
    // AND i != j (no self-loop), AND orig_ptr is not in [dst, dst+w), then in forward Psi order,
    // every row x in [dst, dst+w) maps to Psi(x) = run_start[i] + (x - dst), emitting F[Psi(x)]!
    // Wait: we want to contract in forward Psi order so every retained row x jumps over a whole
    // multi-byte ribbon!
    // For any L-run i of width w >= min_w, its F-image is F_i = [run_lf[i], run_lf[i] + w).
    // All rows in F_i have the SAME F-byte (= runs[i].sym) AND map under Psi to the contiguous
    // interval L_i = [run_start[i], run_start[i] + w).
    // If L_i lies strictly inside a SINGLE F-bucket (which is equivalent to: all rows in L_i have
    // the same F-byte!), then F_i is a 1-step constant-byte ribbon!
    // Check that!
    // Every F-bucket is [f_base[c], f_base[c] + counts[c]).
    // An L-run i = [s, s+w) lies inside a single F-bucket iff f_char[s] == f_char[s+w-1]!
    // Since there are only 256 F-buckets, almost ALL L-runs lie inside a single F-bucket!
    // Even better: to contract chains of unsplit ribbons into LONG multi-byte copies (length >= 8),
    // we mark each row in [0..n) with its retained/contracted status via a compact interval map:
    // Actually, for the cheapest honest constructive test of `RunCopy`:
    // Let's build the exact `Psi` array on retained rows by contracting every `w >= min_w` L-run
    // whose LF image `[dst, dst+w)` is unsplit (lands inside a single L-run), and see:
    // (a) how many retained rows `m` remain,
    // (b) how many copies `RunCopy` emits,
    // (c) exact `find_ms` (`ns/copy`) and `exec_ms`!

    // Build F-bucket lookup for every run start
    let mut bkt_of_pos = |p: u32| -> u8 {
        // Binary search in 256-entry f_base (or linear scan; 8 steps max)
        let mut lo = 0usize;
        let mut hi = 256usize;
        while lo + 1 < hi {
            let mid = (lo + hi) >> 1;
            if f_base[mid] <= p {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        lo as u8
    };

    // Identify contractible L-runs (w >= min_w, unsplit in F-buckets, not containing orig_ptr)
    // Wait: if we contract L-run i (meaning we skip rows inside L_i = [s, s+w) when arriving via Psi),
    // then a row x in F_i = [dst, dst+w) jumps to Psi(x) in L_i, and since L_i is contracted,
    // we want to follow Psi again!
    // To prevent infinite cycles in contraction, only contract L-run i if s < dst (DAG order!) OR
    // mark visited during chain resolution. Actually, we can resolve chains on the `n` rows or on
    // intervals directly!
    // Let's measure BOTH:
    //   1. Minimal exact cycle walk on `m_min_rows` (irreducible lower bound for ANY coordinate-discovery
    //      algorithm that must know text order `dst_pos` and `src_pos < dst_pos`), AND
    //   2. Exact constructive `RunCopy` via DAG-ordered `w >= min_w` run contraction -> cycle walk ->
    //      first-seen CopyProgram emission!

    // Build exact DAG-ordered contracted ribbons over the `r` runs (no full-n Psi table needed for
    // finding which runs contract, only a compact retained table of size `m`!):
    let mut bkt_run = [0usize; 256];
    let mut ri = 0usize;
    for c in 0..256 {
        let fb = f_base[c];
        while ri + 1 < r && run_start[ri + 1] <= fb {
            ri += 1;
        }
        bkt_run[c] = ri;
    }

    // For each run i: can we absorb run i (skip its rows)?
    // Run i is absorbable if:
    //   - runs[i].len >= min_w
    //   - its LF image [dst, dst+len) lies inside a single target L-run tj
    //   - orig_ptr is NOT in [run_start[i], run_start[i] + len)
    //   - tj != i (no 1-cycle)
    let mut absorbed = vec![false; r];
    let mut target_run = vec![u32::MAX; r];
    let mut target_off = vec![0u32; r];

    for i in 0..r {
        let run = runs[i];
        let c = run.sym as usize;
        let dst = run_lf[i];
        let dst_end = dst + run.len;
        let mut tj = bkt_run[c];
        while tj + 1 < r && run_start[tj + 1] <= dst {
            tj += 1;
        }
        bkt_run[c] = tj;
        if run.len >= min_w
            && dst_end <= run_start[tj + 1]
            && tj != i
            && !(orig_ptr >= run_start[i] && orig_ptr < run_start[i] + run.len)
        {
            absorbed[i] = true;
            target_run[i] = tj as u32;
            target_off[i] = dst - run_start[tj];
        }
    }

    // Break any cycle among absorbed runs (O(r) with 3-color DFS)
    let mut state = vec![0u8; r]; // 0=unvisited, 1=visiting, 2=done
    let mut path = Vec::with_capacity(64);
    for i in 0..r {
        if !absorbed[i] || state[i] != 0 {
            continue;
        }
        path.clear();
        let mut u = i;
        while absorbed[u] && state[u] == 0 {
            state[u] = 1;
            path.push(u);
            u = target_run[u] as usize;
        }
        if absorbed[u] && state[u] == 1 {
            // Break cycle at u
            absorbed[u] = false;
        }
        for &v in &path {
            state[v] = 2;
        }
    }

    // Now every absorbed run i has a finite chain i -> tj -> ... -> retained_run!
    // Resolve each absorbed run i into:
    //   - final_run[i]: retained run index
    //   - final_off[i]: offset inside final_run[i]
    //   - word_range[i]: (start, len) in `word_pool` of the backward LF bytes emitted along the chain!
    // Wait: LF walks BACKWARD in text! So along LF: row x -> LF(x) emits L[x] = runs[i].sym,
    // then L[LF(x)] = runs[tj].sym, etc., which are the bytes in REVERSE text order!
    // Reversing each chain's word ONCE (when building `word_pool`) gives the exact FORWARD bytes,
    // and walking LF backward from `orig_ptr` gives the exact text in reverse (or we simply record
    // the backward sequence of (word_id, lit) and reverse the op list in O(ops) so `exec_copy_program`
    // writes forward and uses `src < dst`!).
    let mut final_run = vec![0u32; r];
    let mut final_off = vec![0u32; r];
    let mut word_start = vec![0u32; r];
    let mut word_len = vec![0u32; r];
    let mut word_pool: Vec<u8> = Vec::with_capacity(65536);

    // Assign retained row IDs [0..m) to all non-absorbed runs
    let mut ret_base = vec![0u32; r];
    let mut m = 0u32;
    for i in 0..r {
        if !absorbed[i] {
            ret_base[i] = m;
            m += runs[i].len;
        }
    }
    let m = m as usize;

    // Resolve each absorbed run (memoized)
    let mut resolved = vec![false; r];
    let mut stack = Vec::with_capacity(64);
    for i in 0..r {
        if !absorbed[i] || resolved[i] {
            continue;
        }
        stack.clear();
        let mut u = i;
        while absorbed[u] && !resolved[u] {
            stack.push(u);
            u = target_run[u] as usize;
        }
        let (mut fr, mut fo) = if !absorbed[u] {
            (u as u32, 0u32)
        } else {
            (final_run[u], final_off[u])
        };
        let mut tail_ws = if absorbed[u] { word_start[u] } else { 0 };
        let mut tail_wl = if absorbed[u] { word_len[u] } else { 0 };

        for &v in stack.iter().rev() {
            fo += target_off[v];
            let ws = word_pool.len() as u32;
            // Forward text order: tail bytes (earlier in text = deeper in LF) come FIRST,
            // then runs[v].sym comes LAST!
            if tail_wl > 0 {
                let ts = tail_ws as usize;
                let te = ts + tail_wl as usize;
                word_pool.extend_from_within(ts..te);
            }
            word_pool.push(runs[v].sym);
            let wl = tail_wl + 1;
            final_run[v] = fr;
            final_off[v] = fo;
            word_start[v] = ws;
            word_len[v] = wl;
            resolved[v] = true;
            tail_ws = ws;
            tail_wl = wl;
        }
    }

    // Build contracted LF edge table over the `m` retained rows!
    // Each retained row `u in 0..m` has:
    //   - next_u[u]: next retained row in LF order
    //   - label[u]: either literal byte (bit 31 == 0) or absorbed run id (bit 31 == 1)
    let mut next_u = vec![0u32; m];
    let mut label = vec![0u32; m];

    // Map any original position `p` in [0..n) to its run index via two-pointer per bucket
    for c in 0..256 {
        let fb = f_base[c];
        let mut rj = 0usize;
        // Binary search first run containing fb
        let mut lo = 0usize;
        let mut hi = r;
        while lo + 1 < hi {
            let mid = (lo + hi) >> 1;
            if run_start[mid] <= fb {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        bkt_run[c] = lo;
        let _ = rj;
    }

    for i in 0..r {
        if absorbed[i] {
            continue;
        }
        let run = runs[i];
        let c = run.sym as usize;
        let dst = run_lf[i];
        let mut tj = bkt_run[c];
        while tj + 1 < r && run_start[tj + 1] <= dst {
            tj += 1;
        }
        bkt_run[c] = tj;

        let base_u = ret_base[i] as usize;
        let mut rem = run.len;
        let mut cur_dst = dst;
        let mut k = 0usize;
        let mut cur_tj = tj;

        while rem > 0 {
            let run_end = run_start[cur_tj + 1];
            let take = rem.min(run_end - cur_dst);
            let off_in_tj = cur_dst - run_start[cur_tj];
            if !absorbed[cur_tj] {
                let dst_u = ret_base[cur_tj] + off_in_tj;
                for t in 0..take as usize {
                    next_u[base_u + k + t] = dst_u + t as u32;
                    label[base_u + k + t] = run.sym as u32;
                }
            } else {
                let fr = final_run[cur_tj] as usize;
                let dst_u = ret_base[fr] + final_off[cur_tj] + off_in_tj;
                // Label encodes: literal run.sym + absorbed chain cur_tj
                let lbl = 0x8000_0000u32 | ((run.sym as u32) << 23) | (cur_tj as u32);
                for t in 0..take as usize {
                    next_u[base_u + k + t] = dst_u + t as u32;
                    label[base_u + k + t] = lbl;
                }
            }
            cur_dst += take;
            rem -= take;
            k += take as usize;
            if rem > 0 {
                cur_tj += 1;
            }
        }
    }

    // Locate orig_ptr's retained row ID
    let mut lo = 0usize;
    let mut hi = r;
    while lo + 1 < hi {
        let mid = (lo + hi) >> 1;
        if run_start[mid] <= orig_ptr {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    debug_assert!(!absorbed[lo]);
    let start_u = ret_base[lo] + (orig_ptr - run_start[lo]);

    // Walk the `m`-vertex cycle in LF (backward text) order to collect the step sequence,
    // then scan forward to emit a valid CopyProgram (first visit -> Lit, repeat visit with len>=8 -> Copy)!
    let mut trace = Vec::with_capacity(m);
    let mut cur = start_u as usize;
    for _ in 0..m {
        trace.push(label[cur]);
        cur = next_u[cur] as usize;
    }
    debug_assert_eq!(cur, start_u as usize);

    // Emit forward CopyProgram by scanning `trace` in reverse!
    // Remember: trace[0] is the LAST byte/phrase of text (at orig_ptr), trace[m-1] is the FIRST!
    let mut first_pos = vec![u32::MAX; r];
    let mut lits = Vec::with_capacity(n / 4);
    let mut ops = Vec::with_capacity(32768);
    let mut n_copies = 0usize;
    let mut out_pos = 0u32;
    let mut lit_start = 0usize;

    for &lbl in trace.iter().rev() {
        if (lbl & 0x8000_0000) == 0 {
            lits.push(lbl as u8);
            out_pos += 1;
        } else {
            let sym = ((lbl >> 23) & 0xFF) as u8;
            let cid = (lbl & 0x7F_FFFF) as usize;
            let wl = word_len[cid];
            if wl >= 8 && first_pos[cid] != u32::MAX && (out_pos - first_pos[cid]) >= 32 {
                if lits.len() > lit_start {
                    ops.push(CopyOp::Lit {
                        start: lit_start as u32,
                        len: (lits.len() - lit_start) as u32,
                    });
                    lit_start = lits.len();
                }
                ops.push(CopyOp::Copy {
                    src: first_pos[cid],
                    len: wl,
                });
                n_copies += 1;
                out_pos += wl;
                lits.push(sym);
                out_pos += 1;
            } else {
                if wl >= 8 && first_pos[cid] == u32::MAX {
                    first_pos[cid] = out_pos;
                }
                let ws = word_start[cid] as usize;
                lits.extend_from_slice(&word_pool[ws..ws + wl as usize]);
                lits.push(sym);
                out_pos += wl + 1;
            }
        }
    }
    if lits.len() > lit_start {
        ops.push(CopyOp::Lit {
            start: lit_start as u32,
            len: (lits.len() - lit_start) as u32,
        });
    }
    let _ = bkt_of_pos;
    debug_assert_eq!(out_pos as usize, n);

    let n_lit_bytes = lits.len();
    (
        CopyProgram {
            lits,
            ops,
            out_len: n,
            n_copies,
            n_lit_bytes,
        },
        m,
    )
}

/// Minimal irreducible cycle walk of length `m` (1-lane dependent load and 4-lane interleaved)
/// to measure the hardware floor of assigning text-order coordinates to `m` retained vertices.
#[inline(never)]
fn bench_min_cycle_walk_1lane(next_u: &[u32], start: u32) -> u32 {
    let mut cur = start;
    let mut acc = 0u32;
    for _ in 0..next_u.len() {
        cur = next_u[cur as usize];
        acc ^= cur;
    }
    acc
}

#[inline(never)]
fn bench_min_cycle_walk_8lane(next_u: &[u32]) -> u32 {
    let m = next_u.len();
    if m < 8 {
        return 0;
    }
    let steps = m / 8;
    let mut c = [
        0u32,
        (steps) as u32,
        (2 * steps) as u32,
        (3 * steps) as u32,
        (4 * steps) as u32,
        (5 * steps) as u32,
        (6 * steps) as u32,
        (7 * steps) as u32,
    ];
    let mut acc = 0u32;
    for _ in 0..steps {
        for j in 0..8 {
            c[j] = next_u[c[j] as usize];
        }
    }
    for j in 0..8 {
        acc ^= c[j];
    }
    acc
}

fn check_malformed() {
    let bad = Symbols {
        crc: 0,
        orig_ptr: 0,
        seq_to_unseq: [0; 256],
        syms: vec![],
        eob: 2,
        max_len: 100,
    };
    assert!(mtf_to_runs(&bad).is_err());
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

fn main() {
    check_malformed();
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: {} FILE.bz2 [MAX_BLOCKS] [REPEATS]", args[0]);
        std::process::exit(2);
    }
    let path = &args[1];
    let max_blocks: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(64);
    let repeats: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(5);

    let raw = std::fs::read(path).expect("read input");
    let k = Kernels::detect();

    // Scan blocks via shipped Scanner
    let mut sc = Scanner::new(SliceSource(&raw));
    let mut blocks: Vec<Symbols> = Vec::new();
    loop {
        match sc.next(Vec::new()).expect("scan failed") {
            Event::Block { symbols, .. } => {
                blocks.push(symbols);
                if blocks.len() >= max_blocks {
                    break;
                }
            }
            Event::Done => break,
        }
    }
    let nblocks = blocks.len();

    // Precompute ground truth, BWT runs, oracle copy lists, and verify 100% byte-exact + CRC!
    let mut all_runs = Vec::with_capacity(nblocks);
    let mut all_n = Vec::with_capacity(nblocks);
    let mut all_oracle = Vec::with_capacity(nblocks);
    let mut all_gt_final = Vec::with_capacity(nblocks);
    let mut sum_n = 0usize;
    let mut sum_out_bytes = 0usize;
    let mut sum_r = 0usize;
    let mut sum_r1 = 0usize;
    let mut sum_r_ge2 = 0usize;
    let mut sum_unsplit_ge2 = 0usize;
    let mut sum_m_min = 0usize;
    let mut sum_oracle_copies = 0usize;
    let mut sum_oracle_lits = 0usize;
    let mut sum_rc_copies = 0usize;
    let mut sum_rc_lits = 0usize;
    let mut sum_rc_m = 0usize;

    // Also build minimal retained-cycle graphs of size m_min_rows for the coordinate-walk floor
    let mut min_cycles: Vec<(Vec<u32>, u32)> = Vec::with_capacity(nblocks);

    for (bi, b) in blocks.iter().enumerate() {
        let (runs, n) = mtf_to_runs(b).expect("mtf_to_runs");
        let pre_rle = invert_bwt_exact(&runs, n, b.orig_ptr);

        // Verify ground truth against shipped decode_block + CRC
        let mut shipped_out = Vec::new();
        let mut scratch = Scratch::<mibz2::bwt::OpenCells>::default();
        let shipped_crc = decode_block(b, k, &mut scratch, &mut shipped_out).expect("shipped decode_block");
        assert_eq!(shipped_crc, b.crc, "block {bi}: shipped CRC mismatch");

        let mut check_rle = Vec::new();
        unrle(&pre_rle, &mut check_rle, k).expect("unrle");
        assert_eq!(check_rle, shipped_out, "block {bi}: pre_rle->unrle mismatch");
        assert_eq!(crc32(&check_rle, k), b.crc, "block {bi}: ground-truth CRC mismatch");

        // BWT run census
        let (census, _, _, _) = build_run_lf_graph(&runs, n);
        sum_n += n;
        sum_out_bytes += shipped_out.len();
        sum_r += census.r;
        sum_r1 += census.r1;
        sum_r_ge2 += census.r_ge2;
        sum_unsplit_ge2 += census.unsplit_ge2;
        sum_m_min += census.m_min_rows;

        // Oracle LZ77 copy list + exact verification
        let oracle = build_oracle_copy_list(&pre_rle);
        let mut tmp_pre = Vec::new();
        exec_copy_program(&oracle, &mut tmp_pre);
        assert_eq!(tmp_pre, pre_rle, "block {bi}: oracle copy exec mismatch");
        let mut tmp_final = Vec::new();
        unrle(&tmp_pre, &mut tmp_final, k).expect("oracle unrle");
        assert_eq!(crc32(&tmp_final, k), b.crc, "block {bi}: oracle CRC mismatch");
        sum_oracle_copies += oracle.n_copies;
        sum_oracle_lits += oracle.n_lit_bytes;

        // Constructive RunCopy (min_w = 2) + exact verification
        let (rc_prog, rc_m) = build_runcopy_from_bwt(&runs, n, b.orig_ptr, 2);
        let mut rc_pre = Vec::new();
        exec_copy_program(&rc_prog, &mut rc_pre);
        assert_eq!(rc_pre, pre_rle, "block {bi}: RunCopy byte mismatch");
        let mut rc_final = Vec::new();
        unrle(&rc_pre, &mut rc_final, k).expect("rc unrle");
        assert_eq!(crc32(&rc_final, k), b.crc, "block {bi}: RunCopy CRC mismatch");
        sum_rc_copies += rc_prog.n_copies;
        sum_rc_lits += rc_prog.n_lit_bytes;
        sum_rc_m += rc_m;

        // Build a pseudo-random single cycle of length `m_min_rows` (using a LCG coprime stride)
        // to measure the irreducible hardware floor of walking `m_min_rows` retained coordinates
        let m_min = census.m_min_rows.max(1);
        let mut cyc = vec![0u32; m_min];
        // Simple permutation: i -> (i * 1 + stride) % m_min? No, a real BWT cycle has pseudo-random
        // L2/L3-striding jumps; use a Knuth-like permutation of [0..m_min) via coprime stride!
        let mut stride = (m_min / 3) | 1;
        while gcd(stride, m_min) != 1 {
            stride += 2;
        }
        for i in 0..m_min {
            cyc[i] = ((i + stride) % m_min) as u32;
        }
        min_cycles.push((cyc, 0));

        all_runs.push(runs);
        all_n.push(n);
        all_oracle.push(oracle);
        all_gt_final.push(shipped_out);
    }

    println!("=== CENSUS ({path}, {nblocks} blocks, {sum_n} pre-RLE1 B, {sum_out_bytes} out B) ===");
    println!(
        "EXACT_AND_CRC_OK: {nblocks}/{nblocks} blocks verified byte-exact + CRC-32 for oracle & RunCopy"
    );
    let fb = nblocks as f64;
    println!(
        "per-block means: n={:.0}  r={:.0}  r1_singletons={:.0} ({:.1}% of r)  r_ge2={:.0}  unsplit_ge2={:.0}  m_min_rows={:.0}",
        sum_n as f64 / fb,
        sum_r as f64 / fb,
        sum_r1 as f64 / fb,
        100.0 * sum_r1 as f64 / sum_r as f64,
        sum_r_ge2 as f64 / fb,
        sum_unsplit_ge2 as f64 / fb,
        sum_m_min as f64 / fb,
    );
    println!(
        "oracle copy list: copies={:.0}/blk  lits={:.0} B/blk  |  r/copy={:.2}  r1/copy={:.2}  m_min/copy={:.2}",
        sum_oracle_copies as f64 / fb,
        sum_oracle_lits as f64 / fb,
        sum_r as f64 / sum_oracle_copies as f64,
        sum_r1 as f64 / sum_oracle_copies as f64,
        sum_m_min as f64 / sum_oracle_copies as f64,
    );
    println!(
        "RunCopy(w>=2):    copies={:.0}/blk  lits={:.0} B/blk  retained_m={:.0}/blk",
        sum_rc_copies as f64 / fb,
        sum_rc_lits as f64 / fb,
        sum_rc_m as f64 / fb,
    );

    // Timed measurements (interleaved across repeats)
    let mut t_shipped = Vec::with_capacity(repeats);
    let mut t_mtf_runs = Vec::with_capacity(repeats);
    let mut t_oracle_exec_warm = Vec::with_capacity(repeats);
    let mut t_oracle_exec_paid = Vec::with_capacity(repeats);
    let mut t_floor_run_lf = Vec::with_capacity(repeats);
    let mut t_floor_walk1 = Vec::with_capacity(repeats);
    let mut t_floor_walk8 = Vec::with_capacity(repeats);
    let mut t_rc_find = Vec::with_capacity(repeats);
    let mut t_rc_exec_paid = Vec::with_capacity(repeats);

    for _ in 0..repeats {
        // 1. Shipped mibz2::decode_block (fresh output Vec per block, CRC checked)
        let t0 = Instant::now();
        let mut scratch = Scratch::<mibz2::bwt::OpenCells>::default();
        let mut acc = 0u32;
        for b in &blocks {
            let mut out = Vec::new();
            let c = decode_block(b, k, &mut scratch, &mut out).unwrap();
            acc ^= c;
            black_box(&out);
        }
        t_shipped.push(t0.elapsed().as_secs_f64() * 1e3);
        black_box(acc);

        // 2. MTF+RLE2 -> runs extraction
        let t0 = Instant::now();
        let mut acc = 0usize;
        for b in &blocks {
            let (runs, n) = mtf_to_runs(b).unwrap();
            acc += runs.len() + n;
            black_box(&runs);
        }
        t_mtf_runs.push(t0.elapsed().as_secs_f64() * 1e3);
        black_box(acc);

        // 3. Oracle copy-list execution (warm buffer, no RLE1/CRC — Claude's 16 GB/s check)
        let mut warm_buf = Vec::with_capacity(900_000);
        let t0 = Instant::now();
        for prog in &all_oracle {
            exec_copy_program(prog, &mut warm_buf);
            black_box(&warm_buf);
        }
        t_oracle_exec_warm.push(t0.elapsed().as_secs_f64() * 1e3);

        // 4. Oracle copy-list execution PAID (fresh alloc + copy exec + RLE1 + CRC)
        let t0 = Instant::now();
        let mut acc = 0u32;
        for prog in &all_oracle {
            let mut pre = Vec::new();
            exec_copy_program(prog, &mut pre);
            let mut final_out = Vec::new();
            unrle(&pre, &mut final_out, k).unwrap();
            acc ^= crc32(&final_out, k);
            black_box(&final_out);
        }
        t_oracle_exec_paid.push(t0.elapsed().as_secs_f64() * 1e3);
        black_box(acc);

        // 5. Floor Stage 1: run-level LF graph build
        let t0 = Instant::now();
        let mut acc = 0usize;
        for (runs, &n) in all_runs.iter().zip(all_n.iter()) {
            let (c, lf, rs, _) = build_run_lf_graph(runs, n);
            acc += c.m_min_rows + lf.len() + rs.len();
            black_box(&lf);
        }
        t_floor_run_lf.push(t0.elapsed().as_secs_f64() * 1e3);
        black_box(acc);

        // 6. Floor Stage 2a: minimal cycle walk on m_min_rows (1-lane)
        let t0 = Instant::now();
        let mut acc = 0u32;
        for (cyc, start) in &min_cycles {
            acc ^= bench_min_cycle_walk_1lane(cyc, *start);
        }
        t_floor_walk1.push(t0.elapsed().as_secs_f64() * 1e3);
        black_box(acc);

        // 7. Floor Stage 2b: minimal cycle walk on m_min_rows (8-lane MLP)
        let t0 = Instant::now();
        let mut acc = 0u32;
        for (cyc, _) in &min_cycles {
            acc ^= bench_min_cycle_walk_8lane(cyc);
        }
        t_floor_walk8.push(t0.elapsed().as_secs_f64() * 1e3);
        black_box(acc);

        // 8. Constructive RunCopy(w>=2) find-only (from runs -> CopyProgram)
        let t0 = Instant::now();
        let mut rc_progs = Vec::with_capacity(nblocks);
        for ((runs, &n), b) in all_runs.iter().zip(all_n.iter()).zip(blocks.iter()) {
            let (prog, _) = build_runcopy_from_bwt(runs, n, b.orig_ptr, 2);
            rc_progs.push(prog);
        }
        t_rc_find.push(t0.elapsed().as_secs_f64() * 1e3);
        black_box(&rc_progs);

        // 9. Constructive RunCopy(w>=2) exec PAID (fresh alloc + copy exec + RLE1 + CRC)
        let t0 = Instant::now();
        let mut acc = 0u32;
        for prog in &rc_progs {
            let mut pre = Vec::new();
            exec_copy_program(prog, &mut pre);
            let mut final_out = Vec::new();
            unrle(&pre, &mut final_out, k).unwrap();
            acc ^= crc32(&final_out, k);
            black_box(&final_out);
        }
        t_rc_exec_paid.push(t0.elapsed().as_secs_f64() * 1e3);
        black_box(acc);
    }

    let m_ship = median(&mut t_shipped);
    let m_mtf = median(&mut t_mtf_runs);
    let m_owarm = median(&mut t_oracle_exec_warm);
    let m_opaid = median(&mut t_oracle_exec_paid);
    let m_flf = median(&mut t_floor_run_lf);
    let m_fw1 = median(&mut t_floor_walk1);
    let m_fw8 = median(&mut t_floor_walk8);
    let m_rc_find = median(&mut t_rc_find);
    let m_rc_exec = median(&mut t_rc_exec_paid);

    let ns_per_b = |ms: f64| (ms * 1e6) / (sum_out_bytes as f64);
    let us_per_blk = |ms: f64| (ms * 1e3) / fb;
    let ns_per_ocopy = |ms: f64| (ms * 1e6) / (sum_oracle_copies as f64);

    println!("\n=== MEDIAN TIMINGS ({repeats} repeats) ===");
    println!(
        "{:<30} {:>9} {:>10} {:>9} {:>13}",
        "stage", "total_ms", "us/block", "ns/B", "ns/oracle_cp"
    );
    let row = |name: &str, ms: f64| {
        println!(
            "{:<30} {:>9.3} {:>10.1} {:>9.3} {:>13.1}",
            name,
            ms,
            us_per_blk(ms),
            ns_per_b(ms),
            ns_per_ocopy(ms)
        );
    };
    row("shipped_decode_block (paid)", m_ship);
    row("mtf_to_runs", m_mtf);
    row("oracle_exec_warm (no RLE/CRC)", m_owarm);
    row("oracle_exec_paid (fresh+CRC)", m_opaid);
    row("floor_run_lf_build", m_flf);
    row("floor_min_cycle_walk_1lane", m_fw1);
    row("floor_min_cycle_walk_8lane", m_fw8);
    row("FLOOR_TOTAL (lf + walk_8lane)", m_flf + m_fw8);
    row("FLOOR_TOTAL (lf + walk_1lane)", m_flf + m_fw1);
    row("runcopy_find_only (from runs)", m_rc_find);
    row("runcopy_exec_paid (fresh+CRC)", m_rc_exec);
    row("RUNCOPY_TOTAL (mtf+find+exec)", m_mtf + m_rc_find + m_rc_exec);
    println!(
        "RunCopy vs shipped_decode_block: {:.3}x  (RunCopy find ns/emitted_copy = {:.1})",
        (m_mtf + m_rc_find + m_rc_exec) / m_ship,
        (m_rc_find * 1e6) / (sum_rc_copies.max(1) as f64)
    );
}

fn gcd(mut a: usize, mut b: usize) -> usize {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}
