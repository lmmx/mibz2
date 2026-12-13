//! Universal 5-state RLE1 coalescence prefix and L1d-hot zero-count / sparse-count slab processor.
//!
//! No unsafe code. Every function here is verified exhaustively against `mibz2::rle::unrle_scalar`
//! across all 5 incoming RLE1 equivalence classes and adversarial seam patterns.

#![forbid(unsafe_code)]

use crate::{crc, ErrorKind, Kernels};

/// Exact RLE1 decoder state:
/// - `run == 0`: clean state (fresh start or immediately after a consumed count byte).
/// - `run in 1..=3`: `run` identical copies of `prev` have just been emitted literally.
/// - `run == 4`: 4 identical copies of `prev` have just been emitted literally; the next raw byte
///   MUST be consumed as a repeat count `0..=255` (else `ErrorKind::RunUnfinished` at block EOF).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RleState {
    pub prev: u8,
    pub run: u8,
}

impl RleState {
    pub const CLEAN: Self = Self { prev: 0, run: 0 };

    #[inline(always)]
    pub fn step_state(self, x: u8) -> Self {
        if self.run == 4 {
            Self::CLEAN
        } else if self.run > 0 && self.prev == x {
            Self {
                prev: x,
                run: self.run + 1,
            }
        } else {
            Self { prev: x, run: 1 }
        }
    }

    /// Expand a raw byte slice `raw` starting from `self`, appending post-RLE1 bytes to `out`
    /// and returning the outgoing `RleState`. Does NOT check for EOF `run == 4` (call
    /// [`finish_block`] at block end).
    #[inline]
    pub fn expand_slice(mut self, raw: &[u8], out: &mut Vec<u8>) -> Self {
        for &x in raw {
            if self.run == 4 {
                if x > 0 {
                    let cur = out.len();
                    out.resize(cur + usize::from(x), self.prev);
                }
                self = Self::CLEAN;
            } else {
                out.push(x);
                if self.run > 0 && self.prev == x {
                    self.run += 1;
                } else {
                    self.prev = x;
                    self.run = 1;
                }
            }
        }
        self
    }

    #[inline(always)]
    pub fn finish_block(self) -> Result<(), ErrorKind> {
        if self.run == 4 {
            Err(ErrorKind::RunUnfinished)
        } else {
            Ok(())
        }
    }
}

/// Incremental universal 5-state coalescer for an independent segment `s > 0` whose incoming
/// `RleState` from segment `s - 1` is unknown.
///
/// Tracks the 5 equivalence classes of all possible incoming states:
/// - `CLEAN`: `run == 0` or (`run in 1..=3` and `prev != x0`)
/// - `MATCH_1`: `(x0, 1)`
/// - `MATCH_2`: `(x0, 2)`
/// - `MATCH_3`: `(x0, 3)`
/// - `EXPECT_COUNT`: `run == 4` (consumes `x0` as a count byte, reaching `CLEAN`)
///
/// Finds the earliest raw index `t` where ALL 5 equivalence classes either reach `CLEAN` or have
/// `run < 4 && prev != raw[t]`, proving that `raw[t..]` executes identically to starting from
/// `RleState::CLEAN` under every possible incoming state `(prev_in, run_in) in 0..=255 x 0..=4`.
#[derive(Clone, Debug)]
pub struct Coalescer {
    started: bool,
    pub coalesced: bool,
    st: [RleState; 5],
}

impl Default for Coalescer {
    fn default() -> Self {
        Self::new()
    }
}

impl Coalescer {
    pub fn new() -> Self {
        Self {
            started: false,
            coalesced: false,
            st: [RleState::CLEAN; 5],
        }
    }

    /// Already coalesced (used for segment 0, which begins at `primary` in known `CLEAN` state).
    pub fn clean() -> Self {
        Self {
            started: true,
            coalesced: true,
            st: [RleState::CLEAN; 5],
        }
    }

    #[inline(always)]
    fn is_clean_before(&self, next_byte: Option<u8>) -> bool {
        match next_byte {
            Some(nb) => self
                .st
                .iter()
                .all(|s| s.run == 0 || (s.run < 4 && s.prev != nb)),
            None => self.st.iter().all(|s| s.run == 0),
        }
    }

    /// Feed raw bytes of a segment into the coalescer.
    ///
    /// Returns `Some(t)` (`0 <= t <= raw.len()`) when coalescence succeeds at raw index `t`:
    /// bytes `raw[..t]` belong to the quarantined prefix `P_s`, and `raw[t..]` begins in
    /// provably `RleState::CLEAN` state.
    ///
    /// Returns `None` if all of `raw` was consumed without yet reaching a clean boundary (all of
    /// `raw` must be appended to `P_s`, and subsequent slabs continue feeding `self`).
    #[inline]
    pub fn feed(&mut self, raw: &[u8]) -> Option<usize> {
        if self.coalesced {
            return Some(0);
        }
        if raw.is_empty() {
            return None;
        }
        let mut i = 0usize;
        if !self.started {
            let x0 = raw[0];
            self.st = [
                RleState::CLEAN,
                RleState { prev: x0, run: 1 },
                RleState { prev: x0, run: 2 },
                RleState { prev: x0, run: 3 },
                RleState { prev: x0, run: 4 },
            ];
            self.started = true;
        } else if self.is_clean_before(Some(raw[0])) {
            self.coalesced = true;
            return Some(0);
        }

        while i < raw.len() {
            let x = raw[i];
            for s in &mut self.st {
                *s = s.step_state(x);
            }
            i += 1;
            let next = raw.get(i).copied();
            if self.is_clean_before(next) {
                self.coalesced = true;
                return Some(i);
            }
        }
        None
    }
}

/// Exact fast-scan for any 4 consecutive identical bytes in `data`.
///
/// Written in fixed 32-byte strides so LLVM autovectorizes to `vpcmpeqb` + `vpand` + `vpmovmskb`
/// without any unsafe code. Returns `Some(first_index)` or `None`.
#[inline]
pub fn find_first_quartet(data: &[u8]) -> Option<usize> {
    let n = data.len();
    if n < 4 {
        return None;
    }
    let limit = n - 3;
    let mut i = 0usize;
    while i + 32 <= limit {
        let w = &data[i..i + 35];
        let mut hit = 0u8;
        for k in 0..32 {
            hit |= u8::from((w[k] == w[k + 1]) & (w[k + 1] == w[k + 2]) & (w[k + 2] == w[k + 3]));
        }
        if hit != 0 {
            for k in 0..32 {
                if w[k] == w[k + 1] && w[k + 1] == w[k + 2] && w[k + 2] == w[k + 3] {
                    return Some(i + k);
                }
            }
        }
        i += 32;
    }
    while i < limit {
        let x = data[i];
        if data[i + 1] == x && data[i + 2] == x && data[i + 3] == x {
            return Some(i);
        }
        i += 1;
    }
    None
}

/// Statistics for slab processing (collected for the acquisition-to-delivery cost ledger).
#[derive(Clone, Copy, Debug, Default)]
pub struct SlabStats {
    pub slabs_zero_quartet: u64,
    pub slabs_with_quartet: u64,
    pub slabs_direct_unrle: u64,
    pub quartets_expanded: u64,
    pub bytes_zero_fastpath: u64,
    pub bytes_sparse_expanded: u64,
}

/// Count the trailing run of equal bytes at the end of `data`, capped at `max_cap` (3 or 4).
#[inline(always)]
fn trailing_run(data: &[u8], max_cap: usize) -> (u8, usize) {
    let n = data.len();
    if n == 0 {
        return (0, 0);
    }
    let b = data[n - 1];
    let mut r = 1usize;
    let cap = n.min(max_cap);
    while r < cap && data[n - 1 - r] == b {
        r += 1;
    }
    (b, r)
}

/// Process a clean-entry raw slice `raw` (typically an L1d-hot `<= 4096` B slab):
///
/// - If `is_final == false` (mid-segment slab): emits all finalized post-RLE1 bytes directly via
///   `emit(slice)` (updating `*crc` on each L1d-hot slice), and writes the `0..=4` unfinished
///   trailing raw bytes into `carry[..carry_len]`, returning `(carry_len, RleState::CLEAN)`.
///   The returned `carry[..carry_len]` is guaranteed to begin in clean state for the next slab.
/// - If `is_final == true` (segment end): emits ALL post-RLE1 bytes of `raw` (including any
///   trailing 1..=4 literal copies of `b`), updates `*crc`, and returns `(0, tail_state)` where
///   `tail_state` is the exact outgoing `RleState` (including `run == 4` if `raw` ended on `aaaa`).
///
/// When `use_fastpath == true`, slabs with zero `aaaa` quartets skip `scratch` entirely and emit
/// `&raw[..commit]` directly from L1d!
#[inline]
#[allow(clippy::too_many_arguments)]
pub fn process_clean_slab(
    raw: &[u8],
    scratch: &mut Vec<u8>,
    crc_acc: &mut u32,
    carry: &mut [u8; 4],
    is_final: bool,
    use_fastpath: bool,
    k: Kernels,
    stats: &mut SlabStats,
    mut emit: impl FnMut(&[u8]),
) -> (usize, RleState) {
    if raw.is_empty() {
        return (0, RleState::CLEAN);
    }

    if use_fastpath {
        if let Some(first_q) = find_first_quartet(raw) {
            stats.slabs_with_quartet += 1;
            return process_sparse_from(
                raw, first_q, scratch, crc_acc, carry, is_final, k, stats, emit,
            );
        }
        // ZERO-COUNT FAST PATH: no `aaaa` anywhere in `raw`!
        stats.slabs_zero_quartet += 1;
        let (last_b, trail) = trailing_run(raw, 3);
        if is_final {
            *crc_acc = crc::update_with(*crc_acc, raw, k);
            emit(raw);
            stats.bytes_zero_fastpath += raw.len() as u64;
            return (
                0,
                RleState {
                    prev: last_b,
                    run: trail as u8,
                },
            );
        }
        let commit = raw.len() - trail;
        if commit > 0 {
            let slice = &raw[..commit];
            *crc_acc = crc::update_with(*crc_acc, slice, k);
            emit(slice);
            stats.bytes_zero_fastpath += commit as u64;
        }
        carry[..trail].copy_from_slice(&raw[commit..]);
        return (trail, RleState::CLEAN);
    }

    // Ablation path (`use_fastpath == false`): always go through `scratch` expansion.
    match find_first_quartet(raw) {
        Some(first_q) => {
            stats.slabs_with_quartet += 1;
            process_sparse_from(
                raw, first_q, scratch, crc_acc, carry, is_final, k, stats, emit,
            )
        }
        None => {
            stats.slabs_zero_quartet += 1;
            let (last_b, trail) = trailing_run(raw, 3);
            let commit = if is_final {
                raw.len()
            } else {
                raw.len() - trail
            };
            scratch.clear();
            scratch.extend_from_slice(&raw[..commit]);
            if !scratch.is_empty() {
                *crc_acc = crc::update_with(*crc_acc, scratch, k);
                emit(scratch);
                stats.bytes_sparse_expanded += scratch.len() as u64;
            }
            if is_final {
                (
                    0,
                    RleState {
                        prev: last_b,
                        run: trail as u8,
                    },
                )
            } else {
                carry[..trail].copy_from_slice(&raw[commit..]);
                (trail, RleState::CLEAN)
            }
        }
    }
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn process_sparse_from(
    raw: &[u8],
    first_q: usize,
    scratch: &mut Vec<u8>,
    crc_acc: &mut u32,
    carry: &mut [u8; 4],
    is_final: bool,
    k: Kernels,
    stats: &mut SlabStats,
    mut emit: impl FnMut(&[u8]),
) -> (usize, RleState) {
    scratch.clear();
    let n = raw.len();
    let mut i = 0usize;
    let mut next_q = Some(first_q);
    let mut carry_len = 0usize;
    let mut tail_state = RleState::CLEAN;

    while let Some(q) = next_q {
        if q + 4 == n {
            // Quartet sits at the very end of `raw` with no count byte yet.
            if is_final {
                scratch.extend_from_slice(&raw[i..n]);
                tail_state = RleState {
                    prev: raw[q],
                    run: 4,
                };
            } else {
                scratch.extend_from_slice(&raw[i..q]);
                carry[..4].copy_from_slice(&raw[q..n]);
                carry_len = 4;
            }
            i = n;
            break;
        }
        // Complete quartet `raw[q..q+4]` + count byte `raw[q+4]`.
        let c = raw[q];
        let extra = usize::from(raw[q + 4]);
        scratch.extend_from_slice(&raw[i..q + 4]);
        if extra > 0 {
            let cur = scratch.len();
            scratch.resize(cur + extra, c);
        }
        stats.quartets_expanded += 1;
        i = q + 5;
        next_q = find_first_quartet(&raw[i..]).map(|rel| i + rel);
    }

    // Remainder `raw[i..n]` is guaranteed quartet-free.
    if i < n {
        let rem = &raw[i..n];
        let (last_b, trail) = trailing_run(rem, 3);
        if is_final {
            scratch.extend_from_slice(rem);
            tail_state = RleState {
                prev: last_b,
                run: trail as u8,
            };
        } else {
            let commit = rem.len() - trail;
            scratch.extend_from_slice(&rem[..commit]);
            carry[..trail].copy_from_slice(&rem[commit..]);
            carry_len = trail;
        }
    }

    if !scratch.is_empty() {
        *crc_acc = crc::update_with(*crc_acc, scratch, k);
        emit(scratch);
        stats.bytes_sparse_expanded += scratch.len() as u64;
    }

    (carry_len, tail_state)
}

/// Find the largest index `cut` in `raw.len()-4..=raw.len()-1` (`cut >= 4`, `1 <= raw.len()-cut <= 4`)
/// such that:
/// 1. `raw[..cut]` cannot end on an unfinished RLE1 quartet (`run == 4`), so `mibz2::rle::unrle`
///    is guaranteed to succeed with `Ok(())`; and
/// 2. `raw[cut..]` begins in provably `RleState::CLEAN` regardless of any history in `raw[..cut]`.
#[inline(always)]
pub fn find_clean_tail_cut(raw: &[u8]) -> Option<usize> {
    let n = raw.len();
    if n < 5 {
        return None;
    }
    let min_cut = n.saturating_sub(4).max(4);
    let mut cut = n - 1;
    while cut >= min_cut {
        let a = raw[cut - 1];
        if raw[cut] != a && !(raw[cut - 4] == a && raw[cut - 3] == a && raw[cut - 2] == a) {
            return Some(cut);
        }
        cut -= 1;
    }
    None
}

/// Single-pass direct AVX2 `mibz2::rle::unrle` + L1d-hot `crc::update_with` directly into `dst`.
///
/// Replaces the two-pass `find_first_quartet` + `extend_from_slice` scan with a single shipped
/// AVX2 2-load `rle::unrle` pass from the L1d slab straight into `dst`, followed immediately by
/// PCLMULQDQ CRC while the emitted chunk is hot in L1d. Falls back to exact [`process_clean_slab`]
/// on the `<1%` of slabs with no clean cut in the last 4 bytes.
///
/// Returns `(bytes_written, carry_len, tail_state)`.
#[inline]
#[allow(clippy::too_many_arguments)]
pub fn process_clean_slab_direct(
    raw: &[u8],
    dst: &mut Vec<u8>,
    scratch: &mut Vec<u8>,
    crc_acc: &mut u32,
    carry: &mut [u8; 4],
    is_final: bool,
    k: Kernels,
    stats: &mut SlabStats,
) -> (usize, usize, RleState) {
    if raw.is_empty() {
        return (0, 0, RleState::CLEAN);
    }
    let start = dst.len();
    if let Some(cut) = find_clean_tail_cut(raw) {
        crate::rle::unrle(&raw[..cut], dst, k)
            .expect("find_clean_tail_cut guarantees no trailing RunUnfinished");
        let tail_raw = &raw[cut..];
        let (carry_len, tail_state) = if is_final {
            let st = RleState::CLEAN.expand_slice(tail_raw, dst);
            (0, st)
        } else {
            let cl = tail_raw.len();
            carry[..cl].copy_from_slice(tail_raw);
            (cl, RleState::CLEAN)
        };
        let written = dst.len() - start;
        if written > 0 {
            *crc_acc = crc::update_with(*crc_acc, &dst[start..], k);
            stats.bytes_zero_fastpath += written as u64;
        }
        stats.slabs_direct_unrle += 1;
        return (written, carry_len, tail_state);
    }

    let (carry_len, tail_state) = process_clean_slab(
        raw,
        scratch,
        crc_acc,
        carry,
        is_final,
        true,
        k,
        stats,
        |out_bytes| dst.extend_from_slice(out_bytes),
    );
    (dst.len() - start, carry_len, tail_state)
}
