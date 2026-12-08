#![forbid(unsafe_code)]
#![allow(clippy::needless_range_loop, clippy::too_many_arguments)]

//! Pre-Wire Residual-Byte Literal Elimination (`PreWireResidualElim`).
//!
//! Directly exploits Stage 1A's discovery that 50.6% of `OpenCells(L=16)` navigation visits
//! sit on the 10 ASCII digits `'0'..'9'` (ranked by `f.thin[c]`, already computed for free
//! during `Pass 1`) and Stage 0's Model B theorem (exact first-return elimination has zero
//! bypassed starts, unlike Model A's 47%–67% bypassed-start waste).
//!
//! Operates strictly BEFORE `wire_fwd_edges` writes `edges[0..m]`:
//! 1. Keeps `Pass 1` and `endpoint::induced` unchanged (zero strip explosion).
//! 2. Selects top-`K` residual bytes from `f.thin[0..256]` and marks their literal bands
//!    (`b.code < 256`, excluding `f.mark`) in a compact L1d-resident 64-bit rank-bitmap
//!    (`~21 KiB` for `m = 111k`).
//! 3. Drains ONLY the `K` eliminated bytes' `OutQ16` queues via SIMD `ReaderOf::wire` into
//!    an L2-resident `elim_next[0..E]` array (`~100–220 KiB`, zero `edges` writes for `E`).
//! 4. Drains remaining `m' = m - E` kept rows through a `512`-entry stack buffer, resolving
//!    single-hop `(lit, elim_lit)` pairs via an L1d-resident `256 * K` direct-indexed LUT
//!    (zero hashing, zero `LONG` words) and multi-hop/word-prefixed chains via a small
//!    direct-mapped L1d cache.
//! 5. Runs verbatim 4-lane bounded-slab `lanes::walk` over the shrunken `edges[0..m']`.

use std::time::Instant;

use super::{lanes, long_slot, outq, walk_slices, BlockMetrics, Counts, Kernel, INLINE, LONG};

const CACHE_BITS: usize = 12; // 4096-slot L1d direct-mapped word dedup cache
const CACHE_MASK: usize = (1 << CACHE_BITS) - 1;
const MAX_K: usize = 16;

#[derive(Clone, Copy, Debug)]
pub struct PreWireConfig {
    pub limit: u32,
    pub fast_wide_outq: bool,
    pub k_elim: usize,
    /// Minimum fraction of `m` eliminated (in permille, e.g. 50 = 5%) to engage bypass;
    /// otherwise falls back cleanly to standard `phase_wire`.
    pub min_elim_permille: u32,
    /// If true, cap multi-hop chases so non-literal `b.code >= 256` bands that would spill
    /// into `LONG` still work cleanly; always Model B exact (every row in `E` is eliminated).
    pub allow_fallback_if_wide: bool,
}

#[derive(Default, Clone, Copy, Debug)]
pub struct PhaseTimesNs {
    pub pass1: u64,
    pub induced: u64,
    pub select_and_elim: u64,
    pub kept_wire: u64,
    pub walk: u64,
    pub engaged: bool,
    pub elim_rows: u64,
    pub kept_rows: u64,
    pub hops_1_lit: u64,
    pub hops_multi: u64,
    pub new_inline_codes: u64,
    pub new_long_codes: u64,
}

/// Reusable scratch for `PreWireResidualElim` (kept per-worker alongside `Kernel`).
pub struct PreWireScratch {
    bits_arr: Vec<u64>,
    prefix: Vec<u32>,
    elim_next: Vec<u32>,
    /// Direct-indexed `256 * MAX_K` LUT for 2-byte `(a, c_e)` literal pairs -> `inline16` code.
    /// `0` means unallocated (safe because code `0` is 1-byte literal `0x00`, never a 2-byte pair).
    digram_lut: [u16; 256 * MAX_K],
    /// Direct-mapped 4096-slot cache for `3..=16`-byte inline fused words: `(len_u8, bytes[16], code_u32)`.
    inline_cache_key: Vec<[u8; INLINE]>,
    inline_cache_len: Vec<u8>,
    inline_cache_code: Vec<u32>,
    inline_cache_gen: Vec<u16>,
    gen: u16,
    /// Reusable chunk buffer for `ReaderOf::wire` (512 u32s = 2 KiB L1d).
    chunk: [u32; 512],
    /// Kept bands for eliminated bytes (non-literal bands + single `mark` split row).
    kept_band_tmp: Vec<(u32, u32, u32)>, // (dst, span, code)
}

impl Default for PreWireScratch {
    fn default() -> Self {
        Self {
            bits_arr: Vec::new(),
            prefix: Vec::new(),
            elim_next: Vec::new(),
            digram_lut: [0u16; 256 * MAX_K],
            inline_cache_key: vec![[0u8; INLINE]; 1 << CACHE_BITS],
            inline_cache_len: vec![0u8; 1 << CACHE_BITS],
            inline_cache_code: vec![0u32; 1 << CACHE_BITS],
            inline_cache_gen: vec![0u16; 1 << CACHE_BITS],
            gen: 1,
            chunk: [0u32; 512],
            kept_band_tmp: Vec::new(),
        }
    }
}

impl PreWireScratch {
    pub fn scratch_bytes(&self) -> usize {
        self.bits_arr.capacity() * 8
            + self.prefix.capacity() * 4
            + self.elim_next.capacity() * 4
            + std::mem::size_of_val(&self.digram_lut)
            + self.inline_cache_key.capacity() * INLINE
            + self.inline_cache_len.capacity()
            + self.inline_cache_code.capacity() * 4
            + self.inline_cache_gen.capacity() * 2
            + self.kept_band_tmp.capacity() * 12
    }

    #[inline(always)]
    fn is_elim(&self, r: u32) -> bool {
        let idx = (r >> 6) as usize;
        ((self.bits_arr[idx] >> (r & 63)) & 1) != 0
    }

    /// Number of eliminated rows strictly `< r` (in `[0, E]`).
    #[inline(always)]
    fn elim_rank(&self, r: u32) -> u32 {
        let idx = (r >> 6) as usize;
        let bit = r & 63;
        let mask = (1u64 << bit).wrapping_sub(1);
        self.prefix[idx] + (self.bits_arr[idx] & mask).count_ones()
    }

    /// Set bits `[lo, hi)` in `bits_arr` word-at-a-time.
    #[inline]
    fn set_bit_range(&mut self, lo: u32, hi: u32) {
        if lo >= hi {
            return;
        }
        let w0 = (lo >> 6) as usize;
        let w1 = ((hi - 1) >> 6) as usize;
        let b0 = lo & 63;
        let b1 = (hi - 1) & 63;
        if w0 == w1 {
            let len = b1 - b0 + 1;
            let mask = if len == 64 {
                u64::MAX
            } else {
                ((1u64 << len) - 1) << b0
            };
            self.bits_arr[w0] |= mask;
        } else {
            self.bits_arr[w0] |= u64::MAX << b0;
            for w in (w0 + 1)..w1 {
                self.bits_arr[w] = u64::MAX;
            }
            let mask_end = if b1 == 63 {
                u64::MAX
            } else {
                (1u64 << (b1 + 1)) - 1
            };
            self.bits_arr[w1] |= mask_end;
        }
    }

    #[inline(always)]
    fn clear_bit(&mut self, r: u32) {
        let idx = (r >> 6) as usize;
        self.bits_arr[idx] &= !(1u64 << (r & 63));
    }

    #[inline]
    fn reset_cache(&mut self, k_elim: usize) {
        self.digram_lut[..256 * k_elim].fill(0);
        self.gen = self.gen.wrapping_add(1);
        if self.gen == 0 {
            self.inline_cache_gen.fill(0);
            self.gen = 1;
        }
    }

    #[inline]
    fn intern_inline_word(
        &mut self,
        word: &[u8],
        inline16: &mut Vec<[u8; INLINE]>,
        lens: &mut Vec<u8>,
        new_inline: &mut u64,
    ) -> u32 {
        let len = word.len();
        debug_assert!((2..=INLINE).contains(&len));
        let mut buf = [0u8; INLINE];
        buf[..len].copy_from_slice(word);
        let w0 = u64::from_le_bytes(buf[..8].try_into().unwrap());
        let w1 = u64::from_le_bytes(buf[8..16].try_into().unwrap());
        let h = w0
            .wrapping_mul(0x9E37_79B9_7F4A_7C15)
            .wrapping_add(w1.wrapping_mul(0xBF58_476D_1CE4_E5B9))
            .wrapping_add((len as u64).wrapping_mul(0x94D0_49BB_1331_11EB));
        let slot = ((h >> (64 - CACHE_BITS)) as usize) & CACHE_MASK;
        if self.inline_cache_gen[slot] == self.gen
            && self.inline_cache_len[slot] as usize == len
            && self.inline_cache_key[slot] == buf
        {
            return self.inline_cache_code[slot];
        }
        let code = inline16.len() as u32;
        inline16.push(buf);
        lens.push(len as u8);
        *new_inline += 1;
        self.inline_cache_gen[slot] = self.gen;
        self.inline_cache_len[slot] = len as u8;
        self.inline_cache_key[slot] = buf;
        self.inline_cache_code[slot] = code;
        code
    }
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn resolve_multi_hop(
    sc: &mut PreWireScratch,
    base_code: u32,
    first_byte: u8,
    mut cur_r: u32,
    inline16: &mut Vec<[u8; INLINE]>,
    lens: &mut Vec<u8>,
    spelling: &mut Vec<u8>,
    max_hops: u32,
    new_inline: &mut u64,
    new_long: &mut u64,
) -> (u32, u32) {
    // Collect eliminated bytes along the chain starting with `first_byte`.
    let mut tail_inline = [0u8; 64];
    tail_inline[0] = first_byte;
    let mut tlen = 1usize;
    let mut tail_vec: Vec<u8> = Vec::new();
    let mut hops = 1u32;

    while sc.is_elim(cur_r) {
        hops += 1;
        assert!(hops <= max_hops, "cycle inside eliminated set E");
        let ei = sc.elim_rank(cur_r) as usize;
        let entry = sc.elim_next[ei];
        let b = (entry >> 20) as u8;
        cur_r = entry & 0xF_FFFF;
        if tail_vec.is_empty() && tlen < tail_inline.len() {
            tail_inline[tlen] = b;
            tlen += 1;
        } else {
            if tail_vec.is_empty() {
                tail_vec.extend_from_slice(&tail_inline[..tlen]);
            }
            tail_vec.push(b);
        }
    }

    let tail_slice: &[u8] = if tail_vec.is_empty() {
        &tail_inline[..tlen]
    } else {
        &tail_vec[..]
    };

    let base_l = lens[base_code as usize];
    let code = if base_l != LONG && (base_l as usize) + tail_slice.len() <= INLINE {
        let bl = base_l as usize;
        let mut combined = [0u8; INLINE];
        combined[..bl].copy_from_slice(&inline16[base_code as usize][..bl]);
        combined[bl..bl + tail_slice.len()].copy_from_slice(tail_slice);
        sc.intern_inline_word(
            &combined[..bl + tail_slice.len()],
            inline16,
            lens,
            new_inline,
        )
    } else {
        let start = spelling.len() as u32;
        if base_l != LONG {
            spelling.extend_from_slice(&inline16[base_code as usize][..base_l as usize]);
        } else {
            let (s, e) = {
                let sl = &inline16[base_code as usize];
                (
                    u32::from_le_bytes(sl[..4].try_into().unwrap()) as usize,
                    u32::from_le_bytes(sl[4..8].try_into().unwrap()) as usize,
                )
            };
            spelling.extend_from_within(s..e);
        }
        spelling.extend_from_slice(tail_slice);
        let end = spelling.len() as u32;
        let code = inline16.len() as u32;
        inline16.push(long_slot(start, end));
        lens.push(LONG);
        *new_long += 1;
        code
    };

    let dest_new = cur_r - sc.elim_rank(cur_r);
    (code, dest_new)
}

impl Kernel {
    /// Full paid execution of `PreWireResidualElim` charging Pass 1 + endpoint::induced +
    /// residual selection + rank-bitmap + elim drain + kept wire + 4-lane walk.
    pub fn run_prewire_elim(
        &mut self,
        records: &[u16],
        n: usize,
        p: u32,
        cfg: &PreWireConfig,
        sc: &mut PreWireScratch,
        out: &mut Vec<u8>,
    ) -> (BlockMetrics, PhaseTimesNs) {
        assert!(n > 0 && n <= 900_000 && (p as usize) < n);
        let mut pt = PhaseTimesNs::default();

        let t0 = Instant::now();
        let (f, ns, heads) = if cfg.fast_wide_outq {
            self.phase_pass1_uniform::<true>(records, n as u32, p, cfg.limit, out)
        } else {
            self.phase_pass1_uniform::<false>(records, n as u32, p, cfg.limit, out)
        };
        let t1 = Instant::now();
        pt.pass1 = (t1 - t0).as_nanos() as u64;

        let mut stats = Counts {
            n,
            runs: f.runs,
            ..Counts::default()
        };
        let (cursors, used_wide_links) = self.phase_induced(&f, ns, n as u32, &mut stats);
        let t2 = Instant::now();
        pt.induced = (t2 - t1).as_nanos() as u64;

        let m = f.m;
        let k_elim = cfg.k_elim.min(MAX_K);

        // Select top-K residual bytes directly from `f.thin[0..256]` (zero extra pass!).
        let mut e_slot = [u8::MAX; 256];
        let mut elim_bytes = [0u8; MAX_K];
        let mut n_elim_bytes = 0usize;
        if k_elim > 0 && m >= 1024 {
            let mut top: [(u32, u8); MAX_K] = [(0, 0); MAX_K];
            for c in 0..256usize {
                let th = f.thin[c];
                if th == 0 {
                    continue;
                }
                if th > top[k_elim - 1].0 {
                    top[k_elim - 1] = (th, c as u8);
                    let mut j = k_elim - 1;
                    while j > 0 && top[j].0 > top[j - 1].0 {
                        top.swap(j, j - 1);
                        j -= 1;
                    }
                }
            }
            for &(th, c) in &top[..k_elim] {
                if th > 0 {
                    e_slot[c as usize] = n_elim_bytes as u8;
                    elim_bytes[n_elim_bytes] = c;
                    n_elim_bytes += 1;
                }
            }
        }

        // Build L1d rank-bitmap over `[0, m)` in O(bands_of_elim_bytes) time!
        let nwords = (m as usize / 64) + 1;
        sc.bits_arr.clear();
        sc.bits_arr.resize(nwords, 0);

        let mut est_elim = 0u32;
        if n_elim_bytes > 0 {
            for &c in &elim_bytes[..n_elim_bytes] {
                let a = c as usize;
                let b_start = cursors[a];
                let b_end = cursors.get(a + 1).copied().unwrap_or(self.bands.len());
                let mut k_pos = if b_start == 0 {
                    0
                } else {
                    self.bands[b_start - 1].end()
                };
                for &b in &self.bands[b_start..b_end] {
                    let bend = b.end();
                    let span = bend - k_pos;
                    if b.code() < 256 {
                        let dst = b.dst();
                        sc.set_bit_range(dst, dst + span);
                        est_elim += span;
                    }
                    k_pos = bend;
                }
            }
            // Never eliminate `f.mark`!
            if sc.is_elim(f.mark) {
                sc.clear_bit(f.mark);
                est_elim -= 1;
            }
        }

        let engage = n_elim_bytes > 0
            && est_elim > 0
            && m - est_elim >= 256
            && (est_elim as u64) * 1000 >= (m as u64) * (cfg.min_elim_permille as u64);

        if !engage {
            let t3 = Instant::now();
            pt.select_and_elim = (t3 - t2).as_nanos() as u64;
            let (bits, used_wide_edges) =
                self.phase_wire(&f, &out[..], &heads, &cursors, &mut stats);
            let t4 = Instant::now();
            pt.kept_wire = (t4 - t3).as_nanos() as u64;
            let used_lanes = self.phase_walk(n, stats.retained, f.mark, bits, out);
            let t5 = Instant::now();
            pt.walk = (t5 - t4).as_nanos() as u64;
            pt.kept_rows = m as u64;
            let long_words = self.lens[256..].iter().filter(|&&l| l == LONG).count();
            return (
                BlockMetrics {
                    counts: stats,
                    dict_len: self.lens.len(),
                    long_words,
                    spelling_bytes: self.spelling.len(),
                    edges_bytes: 4 * stats.retained,
                    extra_bytes: 4 * self.extra.len(),
                    used_lanes,
                    used_wide_links,
                    used_wide_edges,
                },
                pt,
            );
        }

        // Prefix-sum `bits_arr` -> `prefix` (`~1.5 us`!).
        sc.prefix.clear();
        sc.prefix.reserve(nwords + 1);
        let mut acc = 0u32;
        for &w in &sc.bits_arr {
            sc.prefix.push(acc);
            acc += w.count_ones();
        }
        sc.prefix.push(acc);
        let elim_total = acc;
        debug_assert_eq!(elim_total, est_elim);
        let new_m = m - elim_total;
        let new_mark = f.mark - sc.elim_rank(f.mark);
        let new_bits = (u32::BITS - (new_m - 1).leading_zeros()).max(1);
        let max_inline_code = ((u32::MAX >> 1) >> new_bits) as usize;

        // Drain ONLY the `n_elim_bytes` eliminated bytes' literal bands into L2-resident `elim_next[0..elim_total]`.
        sc.elim_next.clear();
        sc.elim_next.resize(elim_total as usize, 0);
        sc.reset_cache(n_elim_bytes);

        for &c in &elim_bytes[..n_elim_bytes] {
            let a = c as usize;
            let b_start = cursors[a];
            let b_end = cursors.get(a + 1).copied().unwrap_or(self.bands.len());
            if b_start == b_end {
                continue;
            }
            let mut k_pos = if b_start == 0 {
                0
            } else {
                self.bands[b_start - 1].end()
            };
            let mut queue = outq::ReaderOf::<{ outq::CHUNK }, { outq::STRIDE }>::new(
                &out[..],
                &self.spill,
                &heads,
                a,
            );
            let pack_byte = (c as u32) << 20;
            for &b in &self.bands[b_start..b_end] {
                let bend = b.end();
                let span = (bend - k_pos) as usize;
                let dst = b.dst();
                if b.code() < 256 {
                    // Literal band in eliminated byte `c`. Split ONLY if `f.mark` lies inside `[dst, dst+span)`.
                    if f.mark >= dst && f.mark < dst + span as u32 {
                        let before = (f.mark - dst) as usize;
                        if before > 0 {
                            let ei0 = sc.elim_rank(dst) as usize;
                            queue.wire(&mut sc.elim_next[ei0..ei0 + before], pack_byte);
                        }
                        // Drain single `f.mark` row into dummy (will be wired in kept pass via `kept_band_tmp`?
                        // Actually save its rank right here!).
                        let mut mark_rank_buf = [0u32; 1];
                        queue.wire(&mut mark_rank_buf, 0);
                        sc.kept_band_tmp.push((f.mark, mark_rank_buf[0], b.code()));
                        let after = span - before - 1;
                        if after > 0 {
                            let ei1 = sc.elim_rank(f.mark + 1) as usize;
                            queue.wire(&mut sc.elim_next[ei1..ei1 + after], pack_byte);
                        }
                    } else {
                        let ei = sc.elim_rank(dst) as usize;
                        queue.wire(&mut sc.elim_next[ei..ei + span], pack_byte);
                    }
                } else {
                    // Non-literal thick-strip band in F-bucket `c` (not eliminated): advance queue by draining
                    // into `chunk` (we'll wire these rare bands directly in Phase 3c by re-reading `Q[a]`?
                    // Better: only skip here by advancing `queue` via dummy chunk — wait: if we re-open
                    // `Q[a]` in Phase 3c for non-literal bands, we'd pay skipping literal bands! Instead,
                    // store their `(dst, span, code)`? Even better: wire them into `edges` RIGHT NOW?
                    // NO — `elim_next` isn't complete until ALL `n_elim_bytes` are drained!
                    // So just skip them here (`queue.wire` into `sc.chunk`), and in Phase 3c we only re-drain
                    // if there are any non-literal bands in `elim_bytes` — OR save their ranks!)
                    // Actually, let's check: how many non-literal rows exist in `elim_bytes`? ~18% of `E` (~5k rows).
                    // Advancing `queue` in Phase 3b and re-reading `Q[a]` in Phase 3c is tiny, or even cleaner:
                    // we just wire them in a quick pass after all `elim_next` are populated!
                    let mut rem = span;
                    while rem > 0 {
                        let take = rem.min(sc.chunk.len());
                        queue.wire(&mut sc.chunk[..take], 0);
                        rem -= take;
                    }
                }
                k_pos = bend;
            }
        }

        let t3 = Instant::now();
        pt.select_and_elim = (t3 - t2).as_nanos() as u64;

        // Phase 3c: Wire ONLY `new_m` kept rows into `self.edges[0..new_m]`!
        if self.edges.len() < new_m as usize {
            self.edges.resize(new_m as usize, 0);
        }
        self.extra.clear();
        let mut wide = false;
        self.predecessor = None;

        // Helper closure-free inline wire of a single kept slice `(new_dst, code, ranks[..take])`.
        let mut hops_1_lit = 0u64;
        let mut hops_multi = 0u64;
        let mut new_inline = 0u64;
        let mut new_long = 0u64;

        // First wire any single `f.mark` row that sat inside an eliminated literal band.
        for kt_i in 0..sc.kept_band_tmp.len() {
            let (orig_dst, r, bcode) = sc.kept_band_tmp[kt_i];
            let out_idx = (orig_dst - sc.elim_rank(orig_dst)) as usize;
            let (code, dest_new) = if !sc.is_elim(r) {
                (bcode, r - sc.elim_rank(r))
            } else {
                let ei = sc.elim_rank(r) as usize;
                let entry = sc.elim_next[ei];
                let c1 = (entry >> 20) as u8;
                let r1 = entry & 0xF_FFFF;
                if !sc.is_elim(r1) && bcode < 256 {
                    let lidx = ((bcode as usize) * n_elim_bytes) + (e_slot[c1 as usize] as usize);
                    let mut cd = sc.digram_lut[lidx] as u32;
                    if cd == 0 {
                        cd = self.inline16.len() as u32;
                        let mut buf = [0u8; INLINE];
                        buf[0] = bcode as u8;
                        buf[1] = c1;
                        self.inline16.push(buf);
                        self.lens.push(2);
                        sc.digram_lut[lidx] = cd as u16;
                        new_inline += 1;
                    }
                    hops_1_lit += 1;
                    (cd, r1 - sc.elim_rank(r1))
                } else {
                    hops_multi += 1;
                    resolve_multi_hop(
                        sc,
                        bcode,
                        c1,
                        r1,
                        &mut self.inline16,
                        &mut self.lens,
                        &mut self.spelling,
                        elim_total + 1,
                        &mut new_inline,
                        &mut new_long,
                    )
                }
            };
            if code as usize > max_inline_code && !wide {
                wide = true;
                self.extra.resize(new_m as usize, 0);
                // Unpack any previously written codes if wide triggered late
                let mask_b = (1u32 << new_bits) - 1;
                for j in 0..new_m as usize {
                    let e = self.edges[j];
                    self.extra[j] = e >> new_bits;
                    self.edges[j] = e & mask_b;
                }
            }
            if wide {
                self.edges[out_idx] = dest_new;
                self.extra[out_idx] = code;
            } else {
                self.edges[out_idx] = (code << new_bits) | dest_new;
            }
        }
        sc.kept_band_tmp.clear();

        // Now wire every non-eliminated band across all 256 F-buckets.
        let mut k_pos = 0u32;
        for a in 0..256usize {
            let b_start = cursors[a];
            let b_end = cursors.get(a + 1).copied().unwrap_or(self.bands.len());
            if b_start == b_end {
                continue;
            }
            let byte_is_elim = e_slot[a] != u8::MAX;
            // Fast skip if byte `a` is eliminated AND has zero non-literal bands!
            if byte_is_elim {
                let any_nonlit = self.bands[b_start..b_end].iter().any(|b| b.code() >= 256);
                if !any_nonlit {
                    k_pos = self.bands[b_end - 1].end();
                    continue;
                }
            }

            let mut queue = outq::ReaderOf::<{ outq::CHUNK }, { outq::STRIDE }>::new(
                &out[..],
                &self.spill,
                &heads,
                a,
            );
            for bi in b_start..b_end {
                let b = self.bands[bi];
                let bend = b.end();
                let span = (bend - k_pos) as usize;
                k_pos = bend;
                let bcode = b.code();
                if byte_is_elim && bcode < 256 {
                    // Already drained into `elim_next` (and `f.mark` handled above). Skip in `Q[a]`.
                    let mut rem = span;
                    while rem > 0 {
                        let take = rem.min(sc.chunk.len());
                        queue.wire(&mut sc.chunk[..take], 0);
                        rem -= take;
                    }
                    continue;
                }

                // Kept band! All `span` rows `[dst, dst+span)` are uneliminated, so their new
                // compact indices `[new_dst, new_dst+span)` are strictly contiguous!
                let dst = b.dst();
                let mut out_pos = (dst - sc.elim_rank(dst)) as usize;
                let mut rem = span;
                let is_lit_band = bcode < 256;
                let lut_row = if is_lit_band {
                    (bcode as usize) * n_elim_bytes
                } else {
                    0
                };
                let pack_base = bcode << new_bits;

                while rem > 0 {
                    let take = rem.min(sc.chunk.len());
                    queue.wire(&mut sc.chunk[..take], 0);

                    if !wide && self.lens.len() + take + 2 <= max_inline_code {
                        // Fast narrow path (99.9%+ of blocks: zero `wide` checks inside inner loop!).
                        let edges_slice = &mut self.edges[out_pos..out_pos + take];
                        for t in 0..take {
                            let r = sc.chunk[t];
                            if !sc.is_elim(r) {
                                let nr = r - sc.elim_rank(r);
                                edges_slice[t] = pack_base | nr;
                            } else {
                                let ei = sc.elim_rank(r) as usize;
                                let entry = sc.elim_next[ei];
                                let c1 = (entry >> 20) as u8;
                                let r1 = entry & 0xF_FFFF;
                                if is_lit_band && !sc.is_elim(r1) {
                                    let lidx = lut_row + (e_slot[c1 as usize] as usize);
                                    let mut cd = sc.digram_lut[lidx] as u32;
                                    if cd == 0 {
                                        cd = self.inline16.len() as u32;
                                        let mut buf = [0u8; INLINE];
                                        buf[0] = bcode as u8;
                                        buf[1] = c1;
                                        self.inline16.push(buf);
                                        self.lens.push(2);
                                        sc.digram_lut[lidx] = cd as u16;
                                        new_inline += 1;
                                    }
                                    hops_1_lit += 1;
                                    let nr1 = r1 - sc.elim_rank(r1);
                                    edges_slice[t] = (cd << new_bits) | nr1;
                                } else {
                                    hops_multi += 1;
                                    let (cd, dest_new) = resolve_multi_hop(
                                        sc,
                                        bcode,
                                        c1,
                                        r1,
                                        &mut self.inline16,
                                        &mut self.lens,
                                        &mut self.spelling,
                                        elim_total + 1,
                                        &mut new_inline,
                                        &mut new_long,
                                    );
                                    edges_slice[t] = (cd << new_bits) | dest_new;
                                }
                            }
                        }
                    } else {
                        // Safe general path (handles code-width overflow into `extra`).
                        for t in 0..take {
                            let r = sc.chunk[t];
                            let (cd, dest_new) = if !sc.is_elim(r) {
                                (bcode, r - sc.elim_rank(r))
                            } else {
                                let ei = sc.elim_rank(r) as usize;
                                let entry = sc.elim_next[ei];
                                let c1 = (entry >> 20) as u8;
                                let r1 = entry & 0xF_FFFF;
                                if is_lit_band && !sc.is_elim(r1) {
                                    let lidx = lut_row + (e_slot[c1 as usize] as usize);
                                    let mut cd = sc.digram_lut[lidx] as u32;
                                    if cd == 0 {
                                        cd = self.inline16.len() as u32;
                                        let mut buf = [0u8; INLINE];
                                        buf[0] = bcode as u8;
                                        buf[1] = c1;
                                        self.inline16.push(buf);
                                        self.lens.push(2);
                                        if cd <= u16::MAX as u32 {
                                            sc.digram_lut[lidx] = cd as u16;
                                        }
                                        new_inline += 1;
                                    }
                                    hops_1_lit += 1;
                                    (cd, r1 - sc.elim_rank(r1))
                                } else {
                                    hops_multi += 1;
                                    resolve_multi_hop(
                                        sc,
                                        bcode,
                                        c1,
                                        r1,
                                        &mut self.inline16,
                                        &mut self.lens,
                                        &mut self.spelling,
                                        elim_total + 1,
                                        &mut new_inline,
                                        &mut new_long,
                                    )
                                }
                            };
                            if cd as usize > max_inline_code && !wide {
                                wide = true;
                                self.extra.resize(new_m as usize, 0);
                                let mask_b = (1u32 << new_bits) - 1;
                                // Note: unpack all entries already written across `[0..new_m)`.
                                for j in 0..new_m as usize {
                                    let e = self.edges[j];
                                    self.extra[j] = e >> new_bits;
                                    self.edges[j] = e & mask_b;
                                }
                            }
                            if wide {
                                self.edges[out_pos + t] = dest_new;
                                self.extra[out_pos + t] = cd;
                            } else {
                                self.edges[out_pos + t] = (cd << new_bits) | dest_new;
                            }
                        }
                    }

                    out_pos += take;
                    rem -= take;
                }
            }
        }

        let t4 = Instant::now();
        pt.kept_wire = (t4 - t3).as_nanos() as u64;

        stats.retained = new_m as usize;
        stats.table_bytes = 4 * (new_m as usize + self.extra.len());

        // Phase 4: Verbatim 4-lane bounded-slab walk on shrunken `edges[0..new_m]`!
        let use_lanes = lanes::fits(wide, self.lens.len(), new_m, new_bits);
        if use_lanes {
            lanes::walk(
                &mut self.edges[..new_m as usize],
                &self.spelling,
                &self.inline16,
                &self.lens,
                n,
                new_mark,
                new_bits,
                &mut self.lanes,
                out,
            );
        } else {
            walk_slices(
                None,
                &self.edges[..new_m as usize],
                &self.extra,
                &self.spelling,
                &self.inline16,
                &self.lens,
                n,
                new_mark,
                new_bits,
                out,
            );
        }
        let t5 = Instant::now();
        pt.walk = (t5 - t4).as_nanos() as u64;
        pt.engaged = true;
        pt.elim_rows = elim_total as u64;
        pt.kept_rows = new_m as u64;
        pt.hops_1_lit = hops_1_lit;
        pt.hops_multi = hops_multi;
        pt.new_inline_codes = new_inline;
        pt.new_long_codes = new_long;

        let long_words = self.lens[256..].iter().filter(|&&l| l == LONG).count();
        let metrics = BlockMetrics {
            counts: stats,
            dict_len: self.lens.len(),
            long_words,
            spelling_bytes: self.spelling.len(),
            edges_bytes: 4 * new_m as usize,
            extra_bytes: 4 * self.extra.len(),
            used_lanes: use_lanes,
            used_wide_links,
            used_wide_edges: wide,
        };
        (metrics, pt)
    }

    /// Rescue V2 (`PreWireOneHopInplace`):
    /// - Keeps original `0..m` coordinates (ZERO `prefix`, ZERO `popcnt`, ZERO `elim_next`!).
    /// - Wires ALL `E` bands AND ALL non-literal bands (`b.code >= 256`) with 100% verbatim
    ///   SIMD `ReaderOf::wire` (ZERO `LONG` copies, ZERO `spelling` growth, ZERO hashing!).
    /// - For kept literal bands (`a ∉ E`, `b.code < 256`), fills via verbatim SIMD `queue.wire`,
    ///   then branchlessly collects `is_elim(r)` hits from the `14 KiB` L1d bitmap and patches
    ///   ONLY the hit indices in 4-way unrolled batches via the `2–8 KiB` L1d `digram_lut`.
    /// - Samples 16 non-eliminated anchors (guaranteed on the realised cycle since only rows in
    ///   `E` are ever skipped) and runs verbatim 4-lane bounded-slab `lanes::walk_with_anchors`.
    pub fn run_prewire_onehop(
        &mut self,
        records: &[u16],
        n: usize,
        p: u32,
        cfg: &PreWireConfig,
        sc: &mut PreWireScratch,
        out: &mut Vec<u8>,
    ) -> (BlockMetrics, PhaseTimesNs) {
        assert!(n > 0 && n <= 900_000 && (p as usize) < n);
        let mut pt = PhaseTimesNs::default();

        let t0 = Instant::now();
        let (f, ns, heads) = if cfg.fast_wide_outq {
            self.phase_pass1_uniform::<true>(records, n as u32, p, cfg.limit, out)
        } else {
            self.phase_pass1_uniform::<false>(records, n as u32, p, cfg.limit, out)
        };
        let t1 = Instant::now();
        pt.pass1 = (t1 - t0).as_nanos() as u64;

        let mut stats = Counts {
            n,
            runs: f.runs,
            ..Counts::default()
        };
        let (cursors, used_wide_links) = self.phase_induced(&f, ns, n as u32, &mut stats);
        let t2 = Instant::now();
        pt.induced = (t2 - t1).as_nanos() as u64;

        let m = f.m;
        let bits = (u32::BITS - (m - 1).leading_zeros()).max(1);
        let max_code = ((u32::MAX >> 1) >> bits) as usize;
        let mask = (1u32 << bits) - 1;

        // Choose largest `k_eff <= cfg.k_elim` that guarantees narrow `lanes::fits` with ZERO
        // inner-loop `wide` checks (`self.lens.len() + 256 * k_eff <= max_code`).
        let base_dict = self.lens.len();
        let room_k = max_code.saturating_sub(base_dict) / 256;
        let k_elim = cfg.k_elim.min(MAX_K).min(room_k);

        let mut e_slot = [u8::MAX; 256];
        let mut elim_bytes = [0u8; MAX_K];
        let mut n_elim_bytes = 0usize;
        if k_elim > 0 && m >= 1024 && lanes::fits(false, base_dict + 256 * k_elim, m, bits) {
            let mut top: [(u32, u8); MAX_K] = [(0, 0); MAX_K];
            for c in 0..256usize {
                let th = f.thin[c];
                if th == 0 {
                    continue;
                }
                if th > top[k_elim - 1].0 {
                    top[k_elim - 1] = (th, c as u8);
                    let mut j = k_elim - 1;
                    while j > 0 && top[j].0 > top[j - 1].0 {
                        top.swap(j, j - 1);
                        j -= 1;
                    }
                }
            }
            for &(th, c) in &top[..k_elim] {
                if th > 0 {
                    e_slot[c as usize] = n_elim_bytes as u8;
                    elim_bytes[n_elim_bytes] = c;
                    n_elim_bytes += 1;
                }
            }
        }

        let nwords = (m as usize / 64) + 1;
        sc.bits_arr.clear();
        sc.bits_arr.resize(nwords, 0);

        let mut est_elim = 0u32;
        if n_elim_bytes > 0 {
            for &c in &elim_bytes[..n_elim_bytes] {
                let a = c as usize;
                let b_start = cursors[a];
                let b_end = cursors.get(a + 1).copied().unwrap_or(self.bands.len());
                let mut k_pos = if b_start == 0 {
                    0
                } else {
                    self.bands[b_start - 1].end()
                };
                for &b in &self.bands[b_start..b_end] {
                    let bend = b.end();
                    let span = bend - k_pos;
                    if b.code() < 256 {
                        let dst = b.dst();
                        sc.set_bit_range(dst, dst + span);
                        est_elim += span;
                    }
                    k_pos = bend;
                }
            }
            if sc.is_elim(f.mark) {
                sc.clear_bit(f.mark);
                est_elim -= 1;
            }
        }

        let engage = n_elim_bytes > 0
            && est_elim > 0
            && m - est_elim >= 256
            && (est_elim as u64) * 1000 >= (m as u64) * (cfg.min_elim_permille as u64);

        if !engage {
            let t3 = Instant::now();
            pt.select_and_elim = (t3 - t2).as_nanos() as u64;
            let (b_out, used_wide_edges) =
                self.phase_wire(&f, &out[..], &heads, &cursors, &mut stats);
            let t4 = Instant::now();
            pt.kept_wire = (t4 - t3).as_nanos() as u64;
            let used_lanes = self.phase_walk(n, stats.retained, f.mark, b_out, out);
            let t5 = Instant::now();
            pt.walk = (t5 - t4).as_nanos() as u64;
            pt.kept_rows = m as u64;
            let long_words = self.lens[256..].iter().filter(|&&l| l == LONG).count();
            return (
                BlockMetrics {
                    counts: stats,
                    dict_len: self.lens.len(),
                    long_words,
                    spelling_bytes: self.spelling.len(),
                    edges_bytes: 4 * stats.retained,
                    extra_bytes: 4 * self.extra.len(),
                    used_lanes,
                    used_wide_links,
                    used_wide_edges,
                },
                pt,
            );
        }

        if self.edges.len() < m as usize {
            self.edges.resize(m as usize, 0);
        }
        self.extra.clear();
        self.predecessor = None;
        sc.digram_lut[..256 * n_elim_bytes].fill(0);

        // Step 1: Wire ALL bands of eliminated bytes `c in elim_bytes` directly into `self.edges`
        // with 100% verbatim SIMD `ReaderOf::wire`.
        for &c in &elim_bytes[..n_elim_bytes] {
            let a = c as usize;
            let b_start = cursors[a];
            let b_end = cursors.get(a + 1).copied().unwrap_or(self.bands.len());
            if b_start == b_end {
                continue;
            }
            let mut k_pos = if b_start == 0 {
                0
            } else {
                self.bands[b_start - 1].end()
            };
            let mut queue = outq::ReaderOf::<{ outq::CHUNK }, { outq::STRIDE }>::new(
                &out[..],
                &self.spill,
                &heads,
                a,
            );
            for &b in &self.bands[b_start..b_end] {
                let bend = b.end();
                let span = (bend - k_pos) as usize;
                let dst = b.dst() as usize;
                queue.wire(&mut self.edges[dst..dst + span], b.code() << bits);
                k_pos = bend;
            }
        }

        let t3 = Instant::now();
        pt.select_and_elim = (t3 - t2).as_nanos() as u64;

        // Step 2: Wire all non-eliminated bytes `a ∉ E`.
        // - Non-literal bands (`b.code >= 256`): verbatim SIMD `queue.wire` ONLY (0 extra work!).
        // - Kept literal bands (`b.code < 256`): SIMD `queue.wire`, then branchless collect + 4-way
        //   unrolled MLP patch on the `is_elim(r)` hits only!
        let mut hops_1_lit = 0u64;
        let mut new_inline = 0u64;
        let mut hits_t = [0u16; 513];
        let mut hits_r = [0u32; 513];
        let bits_arr = &sc.bits_arr;

        let mut k_pos = 0u32;
        for a in 0..256usize {
            let b_start = cursors[a];
            let b_end = cursors.get(a + 1).copied().unwrap_or(self.bands.len());
            if b_start == b_end {
                continue;
            }
            if e_slot[a] != u8::MAX {
                k_pos = self.bands[b_end - 1].end();
                continue;
            }
            let mut queue = outq::ReaderOf::<{ outq::CHUNK }, { outq::STRIDE }>::new(
                &out[..],
                &self.spill,
                &heads,
                a,
            );
            let lut_row = a * n_elim_bytes;
            for bi in b_start..b_end {
                let b = self.bands[bi];
                let bend = b.end();
                let span = (bend - k_pos) as usize;
                k_pos = bend;
                let dst = b.dst() as usize;
                let bcode = b.code();
                let pack = bcode << bits;
                queue.wire(&mut self.edges[dst..dst + span], pack);
                if bcode >= 256 {
                    continue;
                }

                // Scan `self.edges[dst..dst+span]` in 512-entry L1d chunks:
                // branchless collect of `is_elim(r)` hits + 4-way MLP patch!
                let mut off = 0usize;
                while off < span {
                    let take = (span - off).min(512);
                    let base = dst + off;
                    let mut nh = 0usize;
                    {
                        let sl = &self.edges[base..base + take];
                        for t in 0..take {
                            let r = sl[t] & mask;
                            let hit = ((bits_arr[(r >> 6) as usize] >> (r & 63)) & 1) as usize;
                            hits_t[nh] = t as u16;
                            hits_r[nh] = r;
                            nh += hit;
                        }
                    }
                    hops_1_lit += nh as u64;
                    let mut h = 0usize;
                    while h + 4 <= nh {
                        // Issue 4 independent loads from `self.edges[r]` before resolving codes!
                        let e0 = self.edges[hits_r[h] as usize];
                        let e1 = self.edges[hits_r[h + 1] as usize];
                        let e2 = self.edges[hits_r[h + 2] as usize];
                        let e3 = self.edges[hits_r[h + 3] as usize];
                        let es = [e0, e1, e2, e3];
                        for k in 0..4 {
                            let e = es[k];
                            let c1 = (e >> bits) as usize;
                            let r1 = e & mask;
                            let lidx = lut_row + (e_slot[c1] as usize);
                            let mut cd = sc.digram_lut[lidx] as u32;
                            if cd == 0 {
                                cd = self.inline16.len() as u32;
                                let mut buf = [0u8; INLINE];
                                buf[0] = a as u8;
                                buf[1] = c1 as u8;
                                self.inline16.push(buf);
                                self.lens.push(2);
                                sc.digram_lut[lidx] = cd as u16;
                                new_inline += 1;
                            }
                            self.edges[base + hits_t[h + k] as usize] = (cd << bits) | r1;
                        }
                        h += 4;
                    }
                    while h < nh {
                        let e = self.edges[hits_r[h] as usize];
                        let c1 = (e >> bits) as usize;
                        let r1 = e & mask;
                        let lidx = lut_row + (e_slot[c1] as usize);
                        let mut cd = sc.digram_lut[lidx] as u32;
                        if cd == 0 {
                            cd = self.inline16.len() as u32;
                            let mut buf = [0u8; INLINE];
                            buf[0] = a as u8;
                            buf[1] = c1 as u8;
                            self.inline16.push(buf);
                            self.lens.push(2);
                            sc.digram_lut[lidx] = cd as u16;
                            new_inline += 1;
                        }
                        self.edges[base + hits_t[h] as usize] = (cd << bits) | r1;
                        h += 1;
                    }
                    off += take;
                }
            }
        }

        let t4 = Instant::now();
        pt.kept_wire = (t4 - t3).as_nanos() as u64;

        // Sample 16 distinct non-eliminated anchors (all guaranteed on the realised cycle!).
        let mut anchors = [0u32; 16];
        let mut anchors_ok = lanes::fits(false, self.lens.len(), m, bits);
        if anchors_ok {
            for k in 0..16usize {
                let mut cand = ((f.mark as u64 + (k as u64 * m as u64) / 16) % (m as u64)) as u32;
                let mut tries = 0u32;
                while sc.is_elim(cand) {
                    cand += 1;
                    if cand == m {
                        cand = 0;
                    }
                    tries += 1;
                    if tries >= m {
                        anchors_ok = false;
                        break;
                    }
                }
                anchors[k] = cand;
            }
            if anchors_ok {
                for i in 0..16 {
                    for j in (i + 1)..16 {
                        if anchors[i] == anchors[j] {
                            anchors_ok = false;
                        }
                    }
                }
            }
        }

        stats.table_bytes = 4 * m as usize;
        if anchors_ok {
            lanes::walk_with_anchors(
                &mut self.edges[..m as usize],
                &self.spelling,
                &self.inline16,
                &self.lens,
                n,
                f.mark,
                bits,
                anchors,
                &mut self.lanes,
                out,
            );
        } else {
            walk_slices(
                None,
                &self.edges[..m as usize],
                &self.extra,
                &self.spelling,
                &self.inline16,
                &self.lens,
                n,
                f.mark,
                bits,
                out,
            );
        }
        let t5 = Instant::now();
        pt.walk = (t5 - t4).as_nanos() as u64;
        pt.engaged = true;
        pt.elim_rows = hops_1_lit;
        pt.kept_rows = (m as u64).saturating_sub(hops_1_lit);
        pt.hops_1_lit = hops_1_lit;
        pt.new_inline_codes = new_inline;

        let long_words = self.lens[256..].iter().filter(|&&l| l == LONG).count();
        let metrics = BlockMetrics {
            counts: stats,
            dict_len: self.lens.len(),
            long_words,
            spelling_bytes: self.spelling.len(),
            edges_bytes: 4 * m as usize,
            extra_bytes: 0,
            used_lanes: anchors_ok,
            used_wide_links,
            used_wide_edges: false,
        };
        (metrics, pt)
    }

    /// Rescue V3 (`PreWireSelective8Way`):
    /// Distinct mechanism addressing V2's remaining +19 ms overhead:
    /// 1. Adaptive 32-row per-band hit-rate gate (`min_probe_hits / 32`): skips `bits_arr`
    ///    scanning completely on kept literal bands whose targets rarely land in `E`.
    /// 2. Pre-allocated `digram_lut` per active kept byte `a` (`n_elim_bytes` entries):
    ///    eliminates the `if cd == 0` branch inside the hot patch loop completely.
    /// 3. 8-way unrolled MLP patching (`8` independent `self.edges[r]` loads issued together,
    ///    exceeding 4-lane `lanes::walk`'s 4-way MLP) + compact L2-resident `elim_next` optional.
    pub fn run_prewire_v3_selective(
        &mut self,
        records: &[u16],
        n: usize,
        p: u32,
        cfg: &PreWireConfig,
        min_probe_hits: usize,
        sc: &mut PreWireScratch,
        out: &mut Vec<u8>,
    ) -> (BlockMetrics, PhaseTimesNs) {
        assert!(n > 0 && n <= 900_000 && (p as usize) < n);
        let mut pt = PhaseTimesNs::default();

        let t0 = Instant::now();
        let (f, ns, heads) = if cfg.fast_wide_outq {
            self.phase_pass1_uniform::<true>(records, n as u32, p, cfg.limit, out)
        } else {
            self.phase_pass1_uniform::<false>(records, n as u32, p, cfg.limit, out)
        };
        let t1 = Instant::now();
        pt.pass1 = (t1 - t0).as_nanos() as u64;

        let mut stats = Counts {
            n,
            runs: f.runs,
            ..Counts::default()
        };
        let (cursors, used_wide_links) = self.phase_induced(&f, ns, n as u32, &mut stats);
        let t2 = Instant::now();
        pt.induced = (t2 - t1).as_nanos() as u64;

        let m = f.m;
        let bits = (u32::BITS - (m - 1).leading_zeros()).max(1);
        let max_code = ((u32::MAX >> 1) >> bits) as usize;
        let mask = (1u32 << bits) - 1;

        let base_dict = self.lens.len();
        let room_k = max_code.saturating_sub(base_dict) / 256;
        let k_elim = cfg.k_elim.min(MAX_K).min(room_k);

        let mut e_slot = [u8::MAX; 256];
        let mut elim_bytes = [0u8; MAX_K];
        let mut n_elim_bytes = 0usize;
        if k_elim > 0 && m >= 1024 && lanes::fits(false, base_dict + 256 * k_elim, m, bits) {
            let mut top: [(u32, u8); MAX_K] = [(0, 0); MAX_K];
            for c in 0..256usize {
                let th = f.thin[c];
                if th == 0 {
                    continue;
                }
                if th > top[k_elim - 1].0 {
                    top[k_elim - 1] = (th, c as u8);
                    let mut j = k_elim - 1;
                    while j > 0 && top[j].0 > top[j - 1].0 {
                        top.swap(j, j - 1);
                        j -= 1;
                    }
                }
            }
            for &(th, c) in &top[..k_elim] {
                if th > 0 {
                    e_slot[c as usize] = n_elim_bytes as u8;
                    elim_bytes[n_elim_bytes] = c;
                    n_elim_bytes += 1;
                }
            }
        }

        let nwords = (m as usize / 64) + 1;
        sc.bits_arr.clear();
        sc.bits_arr.resize(nwords, 0);

        let mut est_elim = 0u32;
        if n_elim_bytes > 0 {
            for &c in &elim_bytes[..n_elim_bytes] {
                let a = c as usize;
                let b_start = cursors[a];
                let b_end = cursors.get(a + 1).copied().unwrap_or(self.bands.len());
                let mut k_pos = if b_start == 0 {
                    0
                } else {
                    self.bands[b_start - 1].end()
                };
                for &b in &self.bands[b_start..b_end] {
                    let bend = b.end();
                    let span = bend - k_pos;
                    if b.code() < 256 {
                        let dst = b.dst();
                        sc.set_bit_range(dst, dst + span);
                        est_elim += span;
                    }
                    k_pos = bend;
                }
            }
            if sc.is_elim(f.mark) {
                sc.clear_bit(f.mark);
                est_elim -= 1;
            }
        }

        let engage = n_elim_bytes > 0
            && est_elim > 0
            && m - est_elim >= 256
            && (est_elim as u64) * 1000 >= (m as u64) * (cfg.min_elim_permille as u64);

        if !engage {
            let t3 = Instant::now();
            pt.select_and_elim = (t3 - t2).as_nanos() as u64;
            let (b_out, used_wide_edges) =
                self.phase_wire(&f, &out[..], &heads, &cursors, &mut stats);
            let t4 = Instant::now();
            pt.kept_wire = (t4 - t3).as_nanos() as u64;
            let used_lanes = self.phase_walk(n, stats.retained, f.mark, b_out, out);
            let t5 = Instant::now();
            pt.walk = (t5 - t4).as_nanos() as u64;
            pt.kept_rows = m as u64;
            let long_words = self.lens[256..].iter().filter(|&&l| l == LONG).count();
            return (
                BlockMetrics {
                    counts: stats,
                    dict_len: self.lens.len(),
                    long_words,
                    spelling_bytes: self.spelling.len(),
                    edges_bytes: 4 * stats.retained,
                    extra_bytes: 4 * self.extra.len(),
                    used_lanes,
                    used_wide_links,
                    used_wide_edges,
                },
                pt,
            );
        }

        if self.edges.len() < m as usize {
            self.edges.resize(m as usize, 0);
        }
        self.extra.clear();
        self.predecessor = None;

        // Step 1: Wire ALL bands of eliminated bytes `c in elim_bytes` via SIMD `queue.wire`.
        for &c in &elim_bytes[..n_elim_bytes] {
            let a = c as usize;
            let b_start = cursors[a];
            let b_end = cursors.get(a + 1).copied().unwrap_or(self.bands.len());
            if b_start == b_end {
                continue;
            }
            let mut k_pos = if b_start == 0 {
                0
            } else {
                self.bands[b_start - 1].end()
            };
            let mut queue = outq::ReaderOf::<{ outq::CHUNK }, { outq::STRIDE }>::new(
                &out[..],
                &self.spill,
                &heads,
                a,
            );
            for &b in &self.bands[b_start..b_end] {
                let bend = b.end();
                let span = (bend - k_pos) as usize;
                let dst = b.dst() as usize;
                queue.wire(&mut self.edges[dst..dst + span], b.code() << bits);
                k_pos = bend;
            }
        }

        let t3 = Instant::now();
        pt.select_and_elim = (t3 - t2).as_nanos() as u64;

        let mut hops_1_lit = 0u64;
        let mut new_inline = 0u64;
        let mut hits_t = [0u16; 513];
        let mut hits_r = [0u32; 513];
        let mut row_codes = [0u32; MAX_K];
        let bits_arr = &sc.bits_arr;

        let mut k_pos = 0u32;
        for a in 0..256usize {
            let b_start = cursors[a];
            let b_end = cursors.get(a + 1).copied().unwrap_or(self.bands.len());
            if b_start == b_end {
                continue;
            }
            if e_slot[a] != u8::MAX {
                k_pos = self.bands[b_end - 1].end();
                continue;
            }
            let mut queue = outq::ReaderOf::<{ outq::CHUNK }, { outq::STRIDE }>::new(
                &out[..],
                &self.spill,
                &heads,
                a,
            );
            let mut row_ready = false;

            for bi in b_start..b_end {
                let b = self.bands[bi];
                let bend = b.end();
                let span = (bend - k_pos) as usize;
                k_pos = bend;
                let dst = b.dst() as usize;
                let bcode = b.code();
                let pack = bcode << bits;
                queue.wire(&mut self.edges[dst..dst + span], pack);
                if bcode >= 256 || span < 32 {
                    continue;
                }

                // Adaptive 32-row probe: skip low-hit-rate bands completely!
                let mut probe_hits = 0usize;
                {
                    let sl = &self.edges[dst..dst + 32];
                    for t in 0..32 {
                        let r = sl[t] & mask;
                        probe_hits += ((bits_arr[(r >> 6) as usize] >> (r & 63)) & 1) as usize;
                    }
                }
                if probe_hits < min_probe_hits {
                    continue;
                }

                // Pre-populate all `n_elim_bytes` shifted codes for byte `a` ONCE!
                // Zero `if cd == 0` branch inside the 8-way patch loop!
                if !row_ready {
                    for s in 0..n_elim_bytes {
                        let cd = self.inline16.len() as u32;
                        let mut buf = [0u8; INLINE];
                        buf[0] = a as u8;
                        buf[1] = elim_bytes[s];
                        self.inline16.push(buf);
                        self.lens.push(2);
                        row_codes[s] = cd << bits;
                        new_inline += 1;
                    }
                    row_ready = true;
                }

                let mut off = 0usize;
                while off < span {
                    let take = (span - off).min(512);
                    let base = dst + off;
                    let mut nh = 0usize;
                    {
                        let sl = &self.edges[base..base + take];
                        for t in 0..take {
                            let r = sl[t] & mask;
                            let hit = ((bits_arr[(r >> 6) as usize] >> (r & 63)) & 1) as usize;
                            hits_t[nh] = t as u16;
                            hits_r[nh] = r;
                            nh += hit;
                        }
                    }
                    hops_1_lit += nh as u64;
                    let mut h = 0usize;
                    while h + 8 <= nh {
                        let e0 = self.edges[hits_r[h] as usize];
                        let e1 = self.edges[hits_r[h + 1] as usize];
                        let e2 = self.edges[hits_r[h + 2] as usize];
                        let e3 = self.edges[hits_r[h + 3] as usize];
                        let e4 = self.edges[hits_r[h + 4] as usize];
                        let e5 = self.edges[hits_r[h + 5] as usize];
                        let e6 = self.edges[hits_r[h + 6] as usize];
                        let e7 = self.edges[hits_r[h + 7] as usize];
                        let es = [e0, e1, e2, e3, e4, e5, e6, e7];
                        for k in 0..8 {
                            let e = es[k];
                            let c1 = (e >> bits) as usize;
                            let r1 = e & mask;
                            let cd_sh = row_codes[e_slot[c1] as usize];
                            self.edges[base + hits_t[h + k] as usize] = cd_sh | r1;
                        }
                        h += 8;
                    }
                    while h < nh {
                        let e = self.edges[hits_r[h] as usize];
                        let c1 = (e >> bits) as usize;
                        let r1 = e & mask;
                        let cd_sh = row_codes[e_slot[c1] as usize];
                        self.edges[base + hits_t[h] as usize] = cd_sh | r1;
                        h += 1;
                    }
                    off += take;
                }
            }
        }

        let t4 = Instant::now();
        pt.kept_wire = (t4 - t3).as_nanos() as u64;

        let mut anchors = [0u32; 16];
        let mut anchors_ok = lanes::fits(false, self.lens.len(), m, bits);
        if anchors_ok {
            for k in 0..16usize {
                let mut cand = ((f.mark as u64 + (k as u64 * m as u64) / 16) % (m as u64)) as u32;
                let mut tries = 0u32;
                while sc.is_elim(cand) {
                    cand += 1;
                    if cand == m {
                        cand = 0;
                    }
                    tries += 1;
                    if tries >= m {
                        anchors_ok = false;
                        break;
                    }
                }
                anchors[k] = cand;
            }
            if anchors_ok {
                for i in 0..16 {
                    for j in (i + 1)..16 {
                        if anchors[i] == anchors[j] {
                            anchors_ok = false;
                        }
                    }
                }
            }
        }

        stats.table_bytes = 4 * m as usize;
        if anchors_ok {
            lanes::walk_with_anchors(
                &mut self.edges[..m as usize],
                &self.spelling,
                &self.inline16,
                &self.lens,
                n,
                f.mark,
                bits,
                anchors,
                &mut self.lanes,
                out,
            );
        } else {
            walk_slices(
                None,
                &self.edges[..m as usize],
                &self.extra,
                &self.spelling,
                &self.inline16,
                &self.lens,
                n,
                f.mark,
                bits,
                out,
            );
        }
        let t5 = Instant::now();
        pt.walk = (t5 - t4).as_nanos() as u64;
        pt.engaged = true;
        pt.elim_rows = hops_1_lit;
        pt.kept_rows = (m as u64).saturating_sub(hops_1_lit);
        pt.hops_1_lit = hops_1_lit;
        pt.new_inline_codes = new_inline;

        let long_words = self.lens[256..].iter().filter(|&&l| l == LONG).count();
        let metrics = BlockMetrics {
            counts: stats,
            dict_len: self.lens.len(),
            long_words,
            spelling_bytes: self.spelling.len(),
            edges_bytes: 4 * m as usize,
            extra_bytes: 0,
            used_lanes: anchors_ok,
            used_wide_links,
            used_wide_edges: false,
        };
        (metrics, pt)
    }
}
