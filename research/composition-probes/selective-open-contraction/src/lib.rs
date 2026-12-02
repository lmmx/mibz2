//! Selective partial contraction composed with OpenCells run-skipping fallback
//! (`decoder-composition--selective-open-contraction`, `#![forbid(unsafe_code)]`).

#![forbid(unsafe_code)]

pub mod open_base;
pub mod trie;

use mibz2::bwt::{InverseBwt, OpenCells, Segmented};
use mibz2::runs::Runs;
use mibz2::{crc, rle, Kernels};
pub use open_base::thread_cpu_ns;
use open_base::{emit_1lane, emit_4lane_anchored, LaneArena, OpenRKernel, OpenRMeta, INLINE, LONG};
use trie::{discover_top_3gram_bnb, overlay_pruned_trie, TrieScratch};

#[derive(Clone, Copy, Debug)]
pub struct SelectiveConfig {
    /// Reuse threshold `tau >= 2` (every shortcut word reused >= `tau` times, `U_1 = 0%`).
    /// `tau == 0` disables trie overlay (pure `OpenR` baseline).
    pub tau: u32,
    /// `OpenR` thick-strip elimination threshold (`16` = shipped `OpenCells`, `32`/`48`/`64` = co-designed fallback).
    pub open_limit: u32,
    /// Use V2 fast single-segment-collapsed backward trie.
    pub fast_single_seg: bool,
    /// Use 4-lane anchored slab walk (`true`) or 1-lane walk (`false`).
    pub use_lanes4: bool,
    /// Enforce top-3-gram density guard `len3 * 200 >= n` (declined blocks fall back cleanly).
    pub enforce_guard: bool,
}

impl SelectiveConfig {
    pub const fn new(
        tau: u32,
        open_limit: u32,
        fast_single_seg: bool,
        use_lanes4: bool,
        enforce_guard: bool,
    ) -> Self {
        Self {
            tau,
            open_limit,
            fast_single_seg,
            use_lanes4,
            enforce_guard,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct BlockMetrics {
    pub disc_ns: u64,
    pub open_pass1_ns: u64,
    pub open_endpoint_ns: u64,
    pub open_wire_ns: u64,
    pub trie_table_ns: u64,
    pub trie_ns: u64,
    pub emit_ns: u64,
    pub rle_crc_ns: u64,
    pub m: usize,
    pub ns: usize,
    pub open_words: usize,
    pub shortcut_words: u64,
    pub shortcut_rows: u64,
    pub trie_nodes: u64,
    pub fast_single_steps: u64,
    pub rep_bytes: usize,
    pub peak_scratch_bytes: usize,
    pub used_lanes4: bool,
    pub declined: bool,
    pub wide_edges: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct VisitBreakdown {
    pub total_visits: u64,
    pub short_hits: u64,
    pub short_bytes: u64,
    pub open_fallback_visits: u64,
    pub open_fallback_bytes: u64,
    /// Fallback visits originating inside `A \ S_tau` (skipped anchor rows).
    pub a_fallback_visits: u64,
    /// Fallback visits originating in `R_open \ A` (genuine OpenCells thin rows outside `A`).
    pub r_open_fallback_visits: u64,
    pub total_bytes: u64,
}

/// Convert an L-column byte slice to bzip2 cap-127 run records (`(byte << 8) | len`).
pub fn records_of(l: &[u8]) -> Vec<u16> {
    let mut recs: Vec<u16> = Vec::with_capacity(l.len() / 4 + 16);
    for &b in l {
        if let Some(rec) = recs.last_mut() {
            if (*rec >> 8) as u8 == b && (*rec & 255) < 127 {
                *rec += 1;
                continue;
            }
        }
        recs.push((u16::from(b) << 8) | 1);
    }
    recs
}

/// Prebuilt per-block representation for Stage 1 consumer-only measurements.
pub struct PrebuiltOverlay {
    pub edges: Vec<u32>,
    pub extra: Vec<u32>,
    pub spelling: Vec<u8>,
    pub inline16: Vec<[u8; INLINE]>,
    pub lens: Vec<u8>,
    pub meta: OpenRMeta,
    pub open_word_limit: usize,
    pub rep_bytes: usize,
    pub shortcut_words: u64,
    pub shortcut_rows: u64,
    pub trie_nodes: u64,
    pub fast_single_steps: u64,
    pub declined: bool,
}

impl PrebuiltOverlay {
    pub fn emit_into(
        &mut self,
        use_lanes4: bool,
        arena: &mut LaneArena,
        out: &mut Vec<u8>,
    ) -> bool {
        if use_lanes4 {
            let (a_base, a_len) = if self.meta.r3 > self.meta.l3 {
                (self.meta.a_base_rank, self.meta.r3 - self.meta.l3)
            } else {
                (0, self.meta.m as u32)
            };
            emit_4lane_anchored(
                &mut self.edges,
                &self.extra,
                &self.spelling,
                &self.inline16,
                &self.lens,
                self.meta.n,
                self.meta.mark,
                self.meta.bits,
                a_base,
                a_len,
                arena,
                out,
            )
        } else {
            emit_1lane(
                &self.edges,
                &self.extra,
                &self.spelling,
                &self.inline16,
                &self.lens,
                self.meta.n,
                self.meta.mark,
                self.meta.bits,
                out,
            );
            false
        }
    }

    /// Count exact shortcut hits vs Open fallback visits (splitting `A \ S_tau` vs `R_open \ A`).
    pub fn count_visits(&self) -> VisitBreakdown {
        let mut vb = VisitBreakdown::default();
        let mask = (1u32 << self.meta.bits) - 1;
        let a_lo = self.meta.a_base_rank;
        let a_hi = a_lo + (self.meta.r3 - self.meta.l3);
        let mut j = self.meta.mark;
        let mut at = 0usize;
        let n = self.meta.n;
        for _ in 0..self.edges.len() {
            let cur_j = j;
            let edge = self.edges[j as usize];
            let code = if self.extra.is_empty() {
                (edge >> self.meta.bits) as usize
            } else {
                self.extra[j as usize] as usize
            };
            j = edge & mask;
            let wlen = if self.lens[code] != LONG {
                usize::from(self.lens[code])
            } else {
                open_base::long_word(&self.inline16[code], &self.spelling).len()
            };
            let take = wlen.min(n - at);
            vb.total_visits += 1;
            if code >= self.open_word_limit {
                vb.short_hits += 1;
                vb.short_bytes += take as u64;
            } else {
                vb.open_fallback_visits += 1;
                vb.open_fallback_bytes += take as u64;
                if self.meta.r3 > self.meta.l3 && (cur_j >= a_lo && cur_j < a_hi) {
                    vb.a_fallback_visits += 1;
                } else {
                    vb.r_open_fallback_visits += 1;
                }
            }
            at += take;
            if j == self.meta.mark || at >= n {
                break;
            }
        }
        vb.total_bytes = at as u64;
        vb
    }
}

/// Build a `PrebuiltOverlay` for one block's run records (used for Stage 0/1 exactness & census).
pub fn build_prebuilt(
    records: &[u16],
    n: usize,
    orig_ptr: u32,
    cfg: SelectiveConfig,
    scratch: &mut TrieScratch,
    kernel: &mut OpenRKernel,
) -> Result<PrebuiltOverlay, &'static str> {
    if cfg.tau == 0 {
        if n == 0 || n > trie::MAX_BLOCK_N || (orig_ptr as usize) >= n {
            return Err("invalid n or orig_ptr");
        }
        scratch.run_pos.clear();
        scratch.run_byte.clear();
        let mut total_pos = 0u32;
        open_base::maximal(records, |c, pos, width| {
            scratch.run_pos.push(pos);
            scratch.run_byte.push(c);
            total_pos = pos + width;
        });
        scratch.run_pos.push(total_pos);
        let (meta, _) = kernel.build_from_runs(
            &scratch.run_pos,
            &scratch.run_byte,
            n,
            orig_ptr,
            0,
            0,
            cfg.open_limit,
            false,
        );
        let open_word_limit = kernel.inline16.len();
        return Ok(PrebuiltOverlay {
            edges: kernel.edges.clone(),
            extra: kernel.extra.clone(),
            spelling: kernel.spelling.clone(),
            inline16: kernel.inline16.clone(),
            lens: kernel.lens.clone(),
            meta,
            open_word_limit,
            rep_bytes: kernel.rep_bytes(),
            shortcut_words: 0,
            shortcut_rows: 0,
            trie_nodes: 0,
            fast_single_steps: 0,
            declined: false,
        });
    }

    let disc_opt = discover_top_3gram_bnb(records, n, orig_ptr, cfg.enforce_guard, scratch)?;
    let (l3, r3, disc) = match disc_opt {
        Some(d) => (d.l3, d.r3, Some(d)),
        None => (0, 0, None),
    };
    let (mut meta, _) = kernel.build_from_runs(
        &scratch.run_pos,
        &scratch.run_byte,
        n,
        orig_ptr,
        l3,
        r3,
        cfg.open_limit,
        false,
    );
    let open_word_limit = kernel.inline16.len();
    let mut tstats = trie::TrieStats::default();
    if let Some(d) = disc {
        tstats = if cfg.fast_single_seg {
            overlay_pruned_trie::<true>(&d, orig_ptr, cfg.tau, &mut meta, scratch, kernel, false)
        } else {
            overlay_pruned_trie::<false>(&d, orig_ptr, cfg.tau, &mut meta, scratch, kernel, false)
        };
    }
    Ok(PrebuiltOverlay {
        edges: kernel.edges.clone(),
        extra: kernel.extra.clone(),
        spelling: kernel.spelling.clone(),
        inline16: kernel.inline16.clone(),
        lens: kernel.lens.clone(),
        meta,
        open_word_limit,
        rep_bytes: kernel.rep_bytes(),
        shortcut_words: tstats.shortcut_words,
        shortcut_rows: tstats.shortcut_rows,
        trie_nodes: tstats.trie_nodes,
        fast_single_steps: tstats.fast_single_steps,
        declined: disc.is_none(),
    })
}

/// Paid decoder executing discovery + OpenR + pruned trie overlay + emission + optional RLE1+CRC32.
pub struct SelectiveOpenDecoder {
    pub cfg: SelectiveConfig,
    pub scratch: TrieScratch,
    pub kernel: OpenRKernel,
    pub open_fallback: OpenCells,
    pub seg_fallback: Segmented,
}

impl SelectiveOpenDecoder {
    pub fn new(cfg: SelectiveConfig) -> Self {
        Self {
            cfg,
            scratch: TrieScratch::default(),
            kernel: OpenRKernel::default(),
            open_fallback: OpenCells::default(),
            seg_fallback: Segmented::default(),
        }
    }

    /// Run paid BWT inversion from run records (falling back to shipped `mibz2::bwt::OpenCells`
    /// via `runs_fallback` when the block is declined by the density guard).
    #[allow(clippy::too_many_arguments)]
    pub fn invert_block_paid(
        &mut self,
        recs: &[u16],
        runs_fallback: Option<&Runs>,
        n: usize,
        p: u32,
        out: &mut Vec<u8>,
        k: Kernels,
        forced: bool,
        measure_phases: bool,
    ) -> Result<BlockMetrics, &'static str> {
        if n == 0 || n > trie::MAX_BLOCK_N || (p as usize) >= n {
            return Err("invalid block n or orig_ptr");
        }
        let mut bm = BlockMetrics::default();

        if self.cfg.tau == 0 {
            let t0 = if measure_phases { thread_cpu_ns() } else { 0 };
            self.scratch.run_pos.clear();
            self.scratch.run_byte.clear();
            let mut total_pos = 0u32;
            open_base::maximal(recs, |c, pos, width| {
                self.scratch.run_pos.push(pos);
                self.scratch.run_byte.push(c);
                total_pos = pos + width;
            });
            self.scratch.run_pos.push(total_pos);
            if measure_phases {
                bm.disc_ns = thread_cpu_ns().saturating_sub(t0);
            }

            let (meta, open_t) = self.kernel.build_from_runs(
                &self.scratch.run_pos,
                &self.scratch.run_byte,
                n,
                p,
                0,
                0,
                self.cfg.open_limit,
                measure_phases,
            );
            bm.open_pass1_ns = open_t.pass1_ns;
            bm.open_endpoint_ns = open_t.endpoint_ns;
            bm.open_wire_ns = open_t.wire_ns;
            bm.m = meta.m;
            bm.ns = meta.ns;
            bm.open_words = meta.open_words;
            bm.wide_edges = meta.wide_edges;
            bm.rep_bytes = self.kernel.rep_bytes();
            bm.peak_scratch_bytes = self.kernel.scratch_bytes() + self.scratch.scratch_bytes();

            let te = if measure_phases { thread_cpu_ns() } else { 0 };
            if self.cfg.use_lanes4 {
                bm.used_lanes4 = emit_4lane_anchored(
                    &mut self.kernel.edges,
                    &self.kernel.extra,
                    &self.kernel.spelling,
                    &self.kernel.inline16,
                    &self.kernel.lens,
                    meta.n,
                    meta.mark,
                    meta.bits,
                    0,
                    meta.m as u32,
                    &mut self.kernel.lane_arena,
                    out,
                );
            } else {
                emit_1lane(
                    &self.kernel.edges,
                    &self.kernel.extra,
                    &self.kernel.spelling,
                    &self.kernel.inline16,
                    &self.kernel.lens,
                    meta.n,
                    meta.mark,
                    meta.bits,
                    out,
                );
            }
            if measure_phases {
                bm.emit_ns = thread_cpu_ns().saturating_sub(te);
            }
            return Ok(bm);
        }

        if !forced && (n < 90_000 || recs.len() * 100 >= n * 21) {
            if let Some(rf) = runs_fallback {
                let t0 = if measure_phases { thread_cpu_ns() } else { 0 };
                let _ = self.open_fallback.invert_runs(rf, n, p, out, k);
                if measure_phases {
                    bm.emit_ns = thread_cpu_ns().saturating_sub(t0);
                }
                bm.declined = true;
                return Ok(bm);
            }
        }

        let t0 = if measure_phases { thread_cpu_ns() } else { 0 };
        let disc_opt =
            discover_top_3gram_bnb(recs, n, p, self.cfg.enforce_guard, &mut self.scratch)?;
        if measure_phases {
            bm.disc_ns = thread_cpu_ns().saturating_sub(t0);
        }

        let Some(disc) = disc_opt else {
            bm.declined = true;
            if let Some(rf) = runs_fallback {
                let tf = if measure_phases { thread_cpu_ns() } else { 0 };
                let _ = self.open_fallback.invert_runs(rf, n, p, out, k);
                if measure_phases {
                    bm.emit_ns = thread_cpu_ns().saturating_sub(tf);
                }
                bm.peak_scratch_bytes = self.scratch.scratch_bytes();
                return Ok(bm);
            }
            let (meta, open_t) = self.kernel.build_from_runs(
                &self.scratch.run_pos,
                &self.scratch.run_byte,
                n,
                p,
                0,
                0,
                open_base::PROD_LIMIT,
                measure_phases,
            );
            bm.open_pass1_ns = open_t.pass1_ns;
            bm.open_endpoint_ns = open_t.endpoint_ns;
            bm.open_wire_ns = open_t.wire_ns;
            let te = if measure_phases { thread_cpu_ns() } else { 0 };
            bm.used_lanes4 = emit_4lane_anchored(
                &mut self.kernel.edges,
                &self.kernel.extra,
                &self.kernel.spelling,
                &self.kernel.inline16,
                &self.kernel.lens,
                meta.n,
                meta.mark,
                meta.bits,
                0,
                meta.m as u32,
                &mut self.kernel.lane_arena,
                out,
            );
            if measure_phases {
                bm.emit_ns = thread_cpu_ns().saturating_sub(te);
            }
            bm.peak_scratch_bytes = self.kernel.scratch_bytes() + self.scratch.scratch_bytes();
            return Ok(bm);
        };

        let (mut meta, open_t) = self.kernel.build_from_runs(
            &self.scratch.run_pos,
            &self.scratch.run_byte,
            n,
            p,
            disc.l3,
            disc.r3,
            self.cfg.open_limit,
            measure_phases,
        );
        bm.open_pass1_ns = open_t.pass1_ns;
        bm.open_endpoint_ns = open_t.endpoint_ns;
        bm.open_wire_ns = open_t.wire_ns;
        bm.m = meta.m;
        bm.ns = meta.ns;
        bm.open_words = meta.open_words;

        let tstats = if self.cfg.fast_single_seg {
            overlay_pruned_trie::<true>(
                &disc,
                p,
                self.cfg.tau,
                &mut meta,
                &mut self.scratch,
                &mut self.kernel,
                measure_phases,
            )
        } else {
            overlay_pruned_trie::<false>(
                &disc,
                p,
                self.cfg.tau,
                &mut meta,
                &mut self.scratch,
                &mut self.kernel,
                measure_phases,
            )
        };
        bm.trie_table_ns = tstats.table_ns;
        bm.trie_ns = tstats.trie_ns;
        bm.shortcut_words = tstats.shortcut_words;
        bm.shortcut_rows = tstats.shortcut_rows;
        bm.trie_nodes = tstats.trie_nodes;
        bm.fast_single_steps = tstats.fast_single_steps;

        bm.wide_edges = meta.wide_edges;
        bm.rep_bytes = self.kernel.rep_bytes();
        bm.peak_scratch_bytes = self.kernel.scratch_bytes() + self.scratch.scratch_bytes();

        let te = if measure_phases { thread_cpu_ns() } else { 0 };
        if self.cfg.use_lanes4 {
            bm.used_lanes4 = emit_4lane_anchored(
                &mut self.kernel.edges,
                &self.kernel.extra,
                &self.kernel.spelling,
                &self.kernel.inline16,
                &self.kernel.lens,
                meta.n,
                meta.mark,
                meta.bits,
                meta.a_base_rank,
                meta.r3 - meta.l3,
                &mut self.kernel.lane_arena,
                out,
            );
        } else {
            emit_1lane(
                &self.kernel.edges,
                &self.kernel.extra,
                &self.kernel.spelling,
                &self.kernel.inline16,
                &self.kernel.lens,
                meta.n,
                meta.mark,
                meta.bits,
                out,
            );
        }
        if measure_phases {
            bm.emit_ns = thread_cpu_ns().saturating_sub(te);
        }
        Ok(bm)
    }

    /// Run real `mibz2` RLE1 decode + CRC32 verification on the BWT output buffer.
    pub fn finish_rle_crc(
        bwt_out: &[u8],
        expected_crc: u32,
        k: Kernels,
        decoded: &mut Vec<u8>,
        measure_phases: bool,
    ) -> Result<(u32, u64), &'static str> {
        let t0 = if measure_phases { thread_cpu_ns() } else { 0 };
        decoded.clear();
        rle::unrle(bwt_out, decoded, k).map_err(|_| "rle1 decode error")?;
        let got_crc = crc::crc32(decoded, k);
        let ns = if measure_phases {
            thread_cpu_ns().saturating_sub(t0)
        } else {
            0
        };
        if got_crc != expected_crc {
            return Err("block CRC mismatch");
        }
        Ok((got_crc, ns))
    }
}

/// Reference inverse BWT (straightforward FL walk for exactness testing).
pub fn reference_bwt_inverse(l: &[u8], orig_ptr: usize) -> Vec<u8> {
    let n = l.len();
    if n == 0 {
        return Vec::new();
    }
    let mut counts = [0usize; 256];
    for &b in l {
        counts[usize::from(b)] += 1;
    }
    let mut starts = [0usize; 256];
    let mut acc = 0usize;
    for c in 0..256 {
        starts[c] = acc;
        acc += counts[c];
    }
    let mut fl = vec![0usize; n];
    let mut f_byte = vec![0u8; n];
    for c in 0..256 {
        f_byte[starts[c]..starts[c] + counts[c]].fill(c as u8);
    }
    let mut cur = starts;
    for (i, &b) in l.iter().enumerate() {
        let f_pos = cur[usize::from(b)];
        fl[f_pos] = i;
        cur[usize::from(b)] += 1;
    }
    let mut out = Vec::with_capacity(n);
    let mut x = orig_ptr;
    for _ in 0..n {
        out.push(f_byte[x]);
        x = fl[x];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn verify_column(l: &[u8], orig_ptr: u32) {
        let want = reference_bwt_inverse(l, orig_ptr as usize);
        let recs = records_of(l);
        let mut scratch = TrieScratch::default();
        let mut kernel = OpenRKernel::default();
        let mut out = Vec::new();
        let mut arena = LaneArena::default();

        for &limit in &[1u32, 2, 4, 16] {
            for &tau in &[0u32, 2, 4, 8] {
                for &fast in &[false, true] {
                    let cfg = SelectiveConfig::new(tau, limit, fast, true, false);
                    let mut pb =
                        build_prebuilt(&recs, l.len(), orig_ptr, cfg, &mut scratch, &mut kernel)
                            .expect("build_prebuilt");
                    pb.emit_into(false, &mut arena, &mut out);
                    assert_eq!(
                        out,
                        want,
                        "1-lane mismatch n={} p={} limit={} tau={} fast={} l={:?}",
                        l.len(),
                        orig_ptr,
                        limit,
                        tau,
                        fast,
                        l
                    );
                    pb.emit_into(true, &mut arena, &mut out);
                    assert_eq!(
                        out,
                        want,
                        "4-lane mismatch n={} p={} limit={} tau={} fast={} l={:?}",
                        l.len(),
                        orig_ptr,
                        limit,
                        tau,
                        fast,
                        l
                    );
                }
            }
        }
    }

    #[test]
    fn exhaustive_binary_columns_n1_to_6() {
        let mut checked = 0usize;
        for n in 1..=6usize {
            for mask in 0..(1u32 << n) {
                let l: Vec<u8> = (0..n).map(|i| ((mask >> i) & 1) as u8).collect();
                for p in 0..n as u32 {
                    verify_column(&l, p);
                    checked += 1;
                }
            }
        }
        assert_eq!(checked, 642);
    }

    #[test]
    fn exhaustive_permutations_and_ternary_n1_to_6() {
        let mut count = 0usize;
        fn permute(arr: &mut [u8], k: usize, count: &mut usize) {
            if k == arr.len() {
                verify_column(arr, 0);
                if arr.len() > 1 {
                    verify_column(arr, (arr.len() - 1) as u32);
                }
                *count += 1;
                return;
            }
            for i in k..arr.len() {
                arr.swap(k, i);
                permute(arr, k + 1, count);
                arr.swap(k, i);
            }
        }
        for n in 1..=6usize {
            let mut arr: Vec<u8> = (0..n as u8).collect();
            permute(&mut arr, 0, &mut count);
        }
        assert_eq!(count, 1 + 2 + 6 + 24 + 120 + 720);

        // Exhaustive ternary columns n=1..=5
        let mut tern = 0usize;
        for n in 1..=5usize {
            let total = 3usize.pow(n as u32);
            for mut code in 0..total {
                let mut l = Vec::with_capacity(n);
                for _ in 0..n {
                    l.push((code % 3) as u8);
                    code /= 3;
                }
                verify_column(&l, 0);
                if n > 1 {
                    verify_column(&l, (n / 2) as u32);
                }
                tern += 1;
            }
        }
        assert_eq!(tern, 3 + 9 + 27 + 81 + 243);
    }

    #[test]
    fn synthetic_large_4lane_and_periodic_and_malformed() {
        // Large synthetic BWT-like repetitive column engaging 4-lane anchored walk
        let mut l = Vec::with_capacity(4096);
        let pat = b"aaabbbcccabcabcabcddddeeeeffffgggg";
        while l.len() < 4096 {
            let take = (4096 - l.len()).min(pat.len());
            l.extend_from_slice(&pat[..take]);
        }
        for &p in &[0u32, 1, 17, 512, 2048, 4095] {
            verify_column(&l, p);
        }

        // Periodic multi-cycle column (period < n)
        let mut per = Vec::with_capacity(1024);
        for _ in 0..128 {
            per.extend_from_slice(b"abbbccaa");
        }
        verify_column(&per, 0);
        verify_column(&per, 511);

        // Malformed inputs rejected cleanly
        let recs = records_of(&l);
        let mut scratch = TrieScratch::default();
        let mut kernel = OpenRKernel::default();
        let cfg = SelectiveConfig::new(2, 16, true, true, false);
        assert!(build_prebuilt(
            &recs,
            l.len(),
            l.len() as u32,
            cfg,
            &mut scratch,
            &mut kernel
        )
        .is_err());
        assert!(build_prebuilt(&recs, 0, 0, cfg, &mut scratch, &mut kernel).is_err());
    }
}
