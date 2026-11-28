//! Research only (`mtf-fold`): the MTF-into-construction fold
//! (`docs/journal/2026-11-24-algorithm-level/mtf-fold/registration.md`, frozen before this code).
//!
//! **What it removes.** On a run-route block for the open kernel, the shipped decoder runs two
//! passes back to back: `runs::front` writes the block's run records (`runs: Vec<u16>`, each run
//! cut at 127 rows, with `counts` and `per`), then the open kernel's first pass
//! (`open::Kernel::construct_capped`) reads them back, re-merges the cut runs into maximal ones
//! (`maximal`) and queues or strips them. Here the front's MTF/RLE2 loop hands each run straight
//! to a [`Sink`], the open kernel's first pass (`open::FoldSink`), which merges adjacent runs of
//! one byte exactly as `maximal` does. There are no records, no cut at 127, no re-merge and no
//! `counts`/`per`. The record count that the open kernel's admission reads
//! (`OpenCells::cap`) is counted as the records would have been: one a run of at most 127
//! rows, `total.div_ceil(127)` a longer one.
//!
//! **Exactness.** The fronts here are `runs::front_scalar` and `runs::front_avx2` with their
//! record writes replaced by the sink, and every check kept. Each of them gives up (`None`)
//! wherever its original errs or gives up, and wherever it could not finish the block. The
//! caller then takes the shipped path from the start (`runs::front` and `invert_runs` on the
//! same block), which gives the block's bytes or its error. So the fold's output is the
//! shipped output wherever it finishes, and the shipped path's otherwise.
//!
//! **Its run-time switch** ([`set_enabled`]) lets one binary run a bench's arms with and
//! without it. Its counters ([`take_counts`]) give the blocks folded, those given up before the
//! open kernel's admission was known ([`Counts::bailed`]: the shipped front then ran), and
//! those its admission refused ([`Counts::not_open`]: the shipped path then ran, as it runs on
//! every such block).

use super::{Runs, CAP, MAX_RUN_WEIGHT};
use crate::block::Symbols;
use crate::Kernels;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// Where the fold sends a block's runs, in L order: each run's byte and its rows (at least
/// one). Adjacent runs may share a byte (the sink merges them, as `open::maximal` merges
/// records).
pub(crate) trait Sink {
    fn run(&mut self, c: u8, total: u32);

    /// Process a batch of packed `(c << 24) | total` runs (`1 <= total < 2^24`), whose sum of
    /// run lengths is `brows`, returning the total rows processed. `injective` holds only when
    /// `seq_to_unseq` over all accessed MTF indices is injective (guaranteeing adjacent emitted
    /// runs have distinct bytes).
    #[inline]
    fn batch(&mut self, runs: &[u32], _brows: u32, _injective: bool) -> u64 {
        let mut sum = 0u64;
        for &packed in runs {
            let w = packed & 0x00FF_FFFF;
            self.run((packed >> 24) as u8, w);
            sum += u64::from(w);
        }
        sum
    }

    /// Checked once per batch (and periodically on the scalar path) to abort Pass 2 early with
    /// `Outcome::NotOpen` once a dense-band block has exceeded its structural cap.
    #[inline]
    fn over_cap(&self) -> bool {
        false
    }
}

/// What a fold attempt came to
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// the block inverted, its `n` rows' bytes in the output buffer
    Done(usize),
    /// given up before the open kernel's admission was known: the shipped front decides
    Bailed,
    /// the open kernel's admission refused the block (as the shipped path's refuses it)
    NotOpen,
}

/// Blocks of fewer symbols than this go the shipped way without an attempt: the fold takes
/// the block's output buffer before its rows are known (a pooled one, sized by the block's
/// bound), which a small block should not hold. (Wikidata's 198 runts have under 1,000
/// symbols; its 233 full blocks, at 0.05 to 0.22 symbols a row, at least 45,000.)
pub(crate) const MIN_SYMS: usize = 4096;

/// The open kernel's largest block (`OpenCells::cap`'s entry condition): the fold sizes its
/// buffer by the block's bound, so a larger bound goes the shipped way
pub(crate) const MAX_LEN: usize = 900_000;

static ENABLED: AtomicBool = AtomicBool::new(true);
static FOLDED: AtomicU64 = AtomicU64::new(0);
static BAILED: AtomicU64 = AtomicU64::new(0);
static NOT_OPEN: AtomicU64 = AtomicU64::new(0);

/// Turn the fold on or off for the blocks decoded from now on (on by default in a build with
/// the feature): one binary, the bench's arms with and without it
pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::SeqCst);
}

/// Whether the fold is on
pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

/// The fold's outcomes since the last call
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub folded: u64,
    pub bailed: u64,
    pub not_open: u64,
}

/// The outcomes counted since the last call, and zeroed
pub fn take_counts() -> Counts {
    Counts {
        folded: FOLDED.swap(0, Ordering::Relaxed),
        bailed: BAILED.swap(0, Ordering::Relaxed),
        not_open: NOT_OPEN.swap(0, Ordering::Relaxed),
    }
}

pub(crate) fn count(o: Outcome) {
    let c = match o {
        Outcome::Done(_) => &FOLDED,
        Outcome::Bailed => &BAILED,
        Outcome::NotOpen => &NOT_OPEN,
    };
    c.fetch_add(1, Ordering::Relaxed);
}

/// Whether to attempt the fold on `b` (the kernel and the route are the caller's to check):
/// on, a bound the open kernel takes, enough symbols, and no ideal-parts oracle replacing a
/// part the fold fuses
pub(crate) fn wants(b: &Symbols) -> bool {
    #[cfg(feature = "ideal-mtf")]
    if crate::ideal::mtf::mode() != crate::ideal::Mode::Real {
        return false;
    }
    #[cfg(feature = "ideal-construction")]
    if crate::ideal::construction::mode() != crate::ideal::Mode::Real {
        return false;
    }
    #[cfg(feature = "ideal-rle1")]
    if crate::ideal::rle1::mode() != crate::ideal::Mode::Real {
        return false;
    }
    let syms_len = {
        #[cfg(feature = "scan-oracle")]
        {
            crate::scan_oracle::with_syms(b, |syms| syms.len())
        }
        #[cfg(not(feature = "scan-oracle"))]
        {
            b.syms.len()
        }
    };
    enabled() && b.max_len <= MAX_LEN && syms_len >= MIN_SYMS
}

/// The least literals with which a block of bound `max_len` is refused by the open kernel's
/// admission whatever its rows (`OpenCells::cap`, unforced). Every literal opens a record, so
/// a block has at least as many records as literals, and `cap` admits `r` records in `n` rows
/// only below its dense line, `100 r < 21 n` (its outright line, `10 r < n`, is inside it),
/// with `n <= max_len`. So `lits >= refused(max_len)` is refused.
pub(crate) fn refused(max_len: usize) -> usize {
    (21 * max_len).div_ceil(100)
}

/// The block's runs into `sink`: its rows and the records `runs::front` would have written.
/// Or `Bailed` where the shipped front must decide (its errors, and what its AVX2 kernel
/// leaves to its scalar one); or `NotOpen` once its literals reach `lits_refused`
/// ([`refused`]), before any run is sent (the shipped path then decides, as it decides every
/// block the admission refuses). `f` lends the AVX2 kernel its bitmaps.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn front<S: Sink>(
    b: &Symbols,
    f: &mut Runs,
    k: Kernels,
    sink: &mut S,
    lits_refused: usize,
) -> Result<(usize, usize), Outcome> {
    struct RefSink<'a, S>(&'a mut S);
    impl<S: Sink> Sink for RefSink<'_, S> {
        #[inline(always)]
        fn run(&mut self, c: u8, total: u32) {
            self.0.run(c, total);
        }
        #[inline(always)]
        fn batch(&mut self, runs: &[u32], brows: u32, injective: bool) -> u64 {
            self.0.batch(runs, brows, injective)
        }
        #[inline(always)]
        fn over_cap(&self) -> bool {
            self.0.over_cap()
        }
    }
    let (n, recs, _) = front_lazy(b, f, k, lits_refused, None, |_| RefSink(sink))?;
    Ok((n, recs))
}

/// Dense-band structural cap checked before allocating the fold sink (`lits >= lits_min`
/// guarantees `OpenCells::cap` cannot admit outright, so `m <= max_m` and `ns <= max_strips`
/// are necessary conditions for `OpenCells` admission).
#[derive(Clone, Copy, Debug)]
pub(crate) struct DenseCap {
    pub(crate) lits_min: usize,
    pub(crate) limit: u32,
    pub(crate) max_m: u32,
    pub(crate) max_strips: usize,
    pub(crate) outright_num: usize,
    pub(crate) outright_den: usize,
    pub(crate) band_num: usize,
    pub(crate) band_den: usize,
    pub(crate) m_num: u64,
    pub(crate) m_den: u64,
}

/// Deferred-sink variant of [`front`]: runs Pass 1 (and, for dense-band blocks with
/// `lits >= dense_cap.lits_min`, a 100% safe bitmap-only `m`/`strips` prescan) *before*
/// invoking `make_sink(in_dense)`, so refused blocks never allocate or zero the sink's output
/// buffer and never enter Pass 2.
pub(crate) fn front_lazy<S: Sink, F: FnOnce(bool) -> S>(
    b: &Symbols,
    f: &mut Runs,
    k: Kernels,
    lits_refused: usize,
    dense_cap: Option<DenseCap>,
    make_sink: F,
) -> Result<(usize, usize, S), Outcome> {
    #[cfg(feature = "scan-oracle")]
    {
        crate::scan_oracle::with_syms(b, |syms| {
            front_with_syms(b, syms, f, k, lits_refused, dense_cap, make_sink)
        })
    }
    #[cfg(not(feature = "scan-oracle"))]
    {
        front_with_syms(b, &b.syms, f, k, lits_refused, dense_cap, make_sink)
    }
}

fn front_with_syms<S: Sink, F: FnOnce(bool) -> S>(
    b: &Symbols,
    syms: &[u16],
    f: &mut Runs,
    k: Kernels,
    lits_refused: usize,
    dense_cap: Option<DenseCap>,
    make_sink: F,
) -> Result<(usize, usize, S), Outcome> {
    #[cfg(target_arch = "x86_64")]
    if super::front_fast(k) {
        // SAFETY: `front_fast` holds only when AVX2, BMI1, BMI2, LZCNT and POPCNT were
        // detected (`Kernels::avx2` is set only when AVX2 and BMI1 were)
        return unsafe { front_avx2(b, syms, f, lits_refused, dense_cap, make_sink) };
    }
    let _ = (k, f);
    front_scalar_with_syms(b, syms, lits_refused, dense_cap, make_sink)
}

/// `runs::front_scalar`'s loop with each record group sent to the sink: `Bailed` wherever it
/// errs, `NotOpen` (before any run is sent) once the literals before the first end-of-block
/// symbol reach `lits_refused`
#[allow(dead_code)]
pub(crate) fn front_scalar<S: Sink>(
    b: &Symbols,
    sink: &mut S,
    lits_refused: usize,
) -> Result<(usize, usize), Outcome> {
    struct RefSink<'a, S>(&'a mut S);
    impl<S: Sink> Sink for RefSink<'_, S> {
        #[inline(always)]
        fn run(&mut self, c: u8, total: u32) {
            self.0.run(c, total);
        }
        #[inline(always)]
        fn over_cap(&self) -> bool {
            self.0.over_cap()
        }
    }
    let (n, recs, _) = {
        #[cfg(feature = "scan-oracle")]
        {
            crate::scan_oracle::with_syms(b, |syms| {
                front_scalar_with_syms(b, syms, lits_refused, None, |_| RefSink(sink))
            })
        }
        #[cfg(not(feature = "scan-oracle"))]
        {
            front_scalar_with_syms(b, &b.syms, lits_refused, None, |_| RefSink(sink))
        }
    }?;
    Ok((n, recs))
}

fn front_scalar_with_syms<S: Sink, F: FnOnce(bool) -> S>(
    b: &Symbols,
    syms: &[u16],
    lits_refused: usize,
    dense_cap: Option<DenseCap>,
    make_sink: F,
) -> Result<(usize, usize, S), Outcome> {
    if b.eob <= 1 {
        return Err(Outcome::Bailed);
    }
    let mut in_dense = false;
    if lits_refused < syms.len() || dense_cap.is_some() {
        let lits = syms
            .iter()
            .take_while(|&&s| s != b.eob || s <= 1)
            .filter(|&&s| s > 1)
            .count();
        if lits >= lits_refused {
            return Err(Outcome::NotOpen);
        }
        if let Some(cap) = dense_cap {
            in_dense = lits >= cap.lits_min;
        }
    }
    let mut sink = make_sink(in_dense);
    let mut recs = 0usize;
    let mut close = |open: (u8, u32), sink: &mut S| {
        if open.1 > 0 {
            sink.run(open.0, open.1);
            recs += open.1.div_ceil(CAP) as usize;
        }
    };
    let mut list: [u8; 256] = std::array::from_fn(|i| i as u8);
    let (mut run, mut weight) = (0u32, 1u32);
    let mut n = 0usize;
    let mut open = (0u8, 0u32);
    let mut runs_since_check = 0u32;
    for &s in syms {
        if s <= 1 {
            if weight >= MAX_RUN_WEIGHT {
                return Err(Outcome::Bailed);
            }
            run += (s as u32 + 1) * weight;
            weight <<= 1;
            continue;
        }
        if run != 0 {
            if n + run as usize > b.max_len {
                return Err(Outcome::Bailed);
            }
            let c = b.seq_to_unseq[list[0] as usize];
            open = (c, open.1 + run);
            n += run as usize;
            (run, weight) = (0, 1);
        }
        if s == b.eob {
            break;
        }
        if n >= b.max_len {
            return Err(Outcome::Bailed);
        }
        let nn = ((s - 1) as usize).min(255);
        let v = list[nn];
        list.copy_within(0..nn, 1);
        list[0] = v;
        let c = b.seq_to_unseq[v as usize];
        close(open, &mut sink);
        if in_dense {
            runs_since_check += 1;
            if runs_since_check >= 512 {
                runs_since_check = 0;
                if sink.over_cap() {
                    return Err(Outcome::NotOpen);
                }
            }
        }
        open = (c, 1);
        n += 1;
    }
    close(open, &mut sink);
    Ok((n, recs, sink))
}

/// L1d-resident packed maximal-run batch size (`512 * 4 = 2 KiB`, well inside 32 KiB L1d;
/// selected by `docs/journal/2026-11-27-explore/mtf-l1-batch-rescue-probe.md` as the sweet spot
/// on both baseline x86-64 and `-C target-cpu=native`).
#[cfg(target_arch = "x86_64")]
const BATCH: usize = 512;

/// Maximum run length representable in a packed `(c << 24) | total` batch entry. Any longer run
/// (> 16M rows, possible only in synthetic `Symbols` with lifted bounds) escapes via `BatchState::huge`.
#[cfg(target_arch = "x86_64")]
const MAX_PACKED_RUN: u64 = (1 << 24) - 1;

#[cfg(target_arch = "x86_64")]
#[repr(align(64))]
struct MtfRows([u8; 224]);

/// The AVX2 front's state between batches. `repr(C)` fixes `front` at offset 0 of a 64-aligned
/// struct, which `fill_batch_avx2`'s aligned 16-byte loads and stores of it rely on (under the
/// default layout the compiler may place it anywhere); `rows` is 64-aligned by its own type.
#[cfg(target_arch = "x86_64")]
#[repr(C, align(64))]
struct BatchState {
    front: [u8; 32],
    rows: MtfRows,
    wi: usize,
    w: u64,
    tz: usize,
    last: usize,
    end: usize,
    slack: usize,
    big: u64,
    extra_recs: usize,
    done: bool,
    huge: Option<(u8, u64)>,
}

/// Whether `s2u[..used]` contains all distinct bytes. When true and every literal accesses an
/// index `1 <= nn < used`, the MTF list's first `used` entries remain a permutation of distinct
/// bytes, so every literal moves a byte strictly distinct from the previous front (`c != prev_c`).
#[cfg(target_arch = "x86_64")]
fn s2u_injective(s2u: &[u8; 256], used: usize) -> bool {
    let mut seen = [0u64; 4];
    for &b in &s2u[..used] {
        let word = (b >> 6) as usize;
        let bit = 1u64 << (b & 63);
        if seen[word] & bit != 0 {
            return false;
        }
        seen[word] |= bit;
    }
    true
}

/// Cold out-of-line second-level MTF helper (`s >= 33`, ~1.5% of Wikidata literals). Keeping this
/// out-of-line prevents LLVM from hoisting five YMM constant loads into `fill_batch_avx2`'s
/// prologue and keeps `fill_batch_avx2` pure 128-bit XMM with zero `vzeroupper` instructions.
///
/// # Safety
///
/// AVX2 must be available; `tail` is 64-aligned and holds 224 bytes; `t < 224`.
#[cfg(target_arch = "x86_64")]
#[cold]
#[inline(never)]
#[target_feature(enable = "avx2")]
unsafe fn second_cold(tail: *mut u8, t: usize, f1: std::arch::x86_64::__m128i) -> u8 {
    use std::arch::x86_64::*;
    let idx = _mm256_setr_epi8(
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24,
        25, 26, 27, 28, 29, 30, 31,
    );
    super::second(tail, t, f1, idx)
}

/// Pass 1: build `lit` and `one` bitmaps from `syms` 64 symbols at a time using `#1274`'s
/// `u64 vptest` fast path (writing only 2 trailing zero `u64` words instead of zeroing the tail),
/// record `f.prebuilt_end` for zero-rebuild `NotOpen` fallback, count literals in-flight for the
/// early `lits_refused` check, and detect any symbol strictly above `b.eob` via
/// `_mm256_subs_epu16(x, b.eob - 1)` with zero extra hot-loop instructions or YMM spills so
/// `s2u_injective` is exact for arbitrary `Symbols`.
///
/// # Safety
///
/// AVX2, BMI1, BMI2, LZCNT and POPCNT must be available.
#[cfg(target_arch = "x86_64")]
#[inline(never)]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe fn build_bitmaps_avx2(
    b: &Symbols,
    syms: &[u16],
    f: &mut Runs,
    lits_refused: usize,
) -> Result<(usize, usize, bool), Outcome> {
    use std::arch::x86_64::*;
    f.prebuilt_end = None;
    let m = syms.len();
    let sp = syms.as_ptr();
    if b.max_len >= 1 << 31 || m >= 1 << 24 || b.eob <= 1 {
        return Err(Outcome::Bailed);
    }

    let words = m / 64 + 3;
    f.lit.clear();
    f.lit.reserve(words);
    f.one.clear();
    f.one.reserve(words);
    let lit_base = f.lit.as_mut_ptr();
    let one_base = f.one.as_mut_ptr();
    let v0 = _mm256_setzero_si256();
    // Unsigned saturating `x - (eob - 1)` is 0 iff `x < eob` (`b.eob >= 2`), so a single `vptest`
    // proves both no EOB and `s < b.eob` for all 64 symbols without keeping `x0..y1` live.
    let ve_m1 = _mm256_set1_epi16((b.eob - 1) as i16);
    macro_rules! bits {
        ($x:expr, $y:expr) => {
            _mm256_movemask_epi8(_mm256_permute4x64_epi64::<0xd8>(_mm256_packs_epi16($x, $y)))
                as u32
        };
    }
    let mut end = m;
    let mut found_eob = false;
    let mut seen_above_eob = false;
    let mut lits = 0usize;
    let mut wi = 0usize;
    let n64 = m >> 6;
    while wi < n64 {
        // SAFETY: `wi < m >> 6`, so `wi * 64 + 64 <= m`; all four 32-byte unaligned loads
        // (`0..16`, `16..32`, `32..48`, `48..64` `u16`s) are within `syms[..m]`.
        let p0 = unsafe { sp.add(wi * 64) };
        let x0 = unsafe { _mm256_loadu_si256(p0 as *const __m256i) };
        let y0 = unsafe { _mm256_loadu_si256(p0.add(16) as *const __m256i) };
        let x1 = unsafe { _mm256_loadu_si256(p0.add(32) as *const __m256i) };
        let y1 = unsafe { _mm256_loadu_si256(p0.add(48) as *const __m256i) };

        // Unsigned `s <= 1` iff `(s >> 1) == 0` (exact across all `u16`, including `>= 0x8000`)
        let r0 = bits!(
            _mm256_cmpeq_epi16(_mm256_srli_epi16::<1>(x0), v0),
            _mm256_cmpeq_epi16(_mm256_srli_epi16::<1>(y0), v0)
        );
        let r1 = bits!(
            _mm256_cmpeq_epi16(_mm256_srli_epi16::<1>(x1), v0),
            _mm256_cmpeq_epi16(_mm256_srli_epi16::<1>(y1), v0)
        );
        let a0 = bits!(_mm256_cmpeq_epi16(x0, v0), _mm256_cmpeq_epi16(y0, v0));
        let a1 = bits!(_mm256_cmpeq_epi16(x1, v0), _mm256_cmpeq_epi16(y1, v0));

        let ge0 = _mm256_subs_epu16(x0, ve_m1);
        let ge1 = _mm256_subs_epu16(y0, ve_m1);
        let ge2 = _mm256_subs_epu16(x1, ve_m1);
        let ge3 = _mm256_subs_epu16(y1, ve_m1);
        let ge_any = _mm256_or_si256(_mm256_or_si256(ge0, ge1), _mm256_or_si256(ge2, ge3));

        let run64 = (r0 as u64) | ((r1 as u64) << 32);
        let runa64 = (a0 as u64) | ((a1 as u64) << 32);
        let mut l64 = !run64;
        let mut o64 = !runa64;

        if _mm256_testz_si256(ge_any, ge_any) == 0 {
            // Cold path: executes once per block on the EOB word (or on synthetic `s > b.eob`).
            for t in 0..64 {
                // SAFETY: `wi * 64 + 64 <= m`
                let s = unsafe { *p0.add(t) };
                if s == b.eob {
                    end = wi * 64 + t;
                    found_eob = true;
                    let keep = if t == 63 { u64::MAX } else { (2u64 << t) - 1 };
                    l64 &= keep >> 1;
                    o64 &= keep;
                    break;
                }
                if s > b.eob {
                    seen_above_eob = true;
                }
            }
            if found_eob {
                lits += l64.count_ones() as usize;
                // SAFETY: `wi < n64 <= m / 64 < words`
                unsafe {
                    *lit_base.add(wi) = l64;
                    *one_base.add(wi) = o64;
                }
                wi += 1;
                break;
            }
        }
        lits += l64.count_ones() as usize;
        // SAFETY: `wi < n64 <= m / 64 < words`
        unsafe {
            *lit_base.add(wi) = l64;
            *one_base.add(wi) = o64;
        }
        wi += 1;
    }
    if !found_eob && (wi * 64) < m {
        let (mut l64, mut o64) = (0u64, 0u64);
        let rem = m - wi * 64;
        // SAFETY: `wi * 64 + rem == m`, so `tail_p.add(t)` is within `syms[..m]` for `t < rem`
        let tail_p = unsafe { sp.add(wi * 64) };
        for t in 0..rem {
            let s = unsafe { *tail_p.add(t) };
            o64 |= ((s != 0) as u64) << t;
            if s > 1 {
                if s == b.eob {
                    end = wi * 64 + t;
                    found_eob = true;
                    break;
                }
                if s > b.eob {
                    seen_above_eob = true;
                }
                l64 |= 1u64 << t;
            }
        }
        lits += l64.count_ones() as usize;
        // SAFETY: here `wi == n64 == m / 64 < words`
        unsafe {
            *lit_base.add(wi) = l64;
            *one_base.add(wi) = o64;
        }
        wi += 1;
    }
    // Two trailing zero words for unaligned 8-byte `count!` reads past `end` (no `memset` tail).
    // SAFETY: `wi <= m / 64 + 1` (exact multiple of 64 skips tail so `wi <= m / 64`), hence
    // `wi + 1 <= m / 64 + 2 < words = m / 64 + 3`, and `wi + 2 <= words` reserved capacity.
    unsafe {
        *lit_base.add(wi) = 0;
        *one_base.add(wi) = 0;
        *lit_base.add(wi + 1) = 0;
        *one_base.add(wi + 1) = 0;
        f.lit.set_len(wi + 2);
        f.one.set_len(wi + 2);
    }
    if !found_eob {
        return Err(Outcome::Bailed);
    }
    f.prebuilt_end = Some(end);
    if lits_refused < m && lits >= lits_refused {
        return Err(Outcome::NotOpen);
    }
    Ok((end, lits, seen_above_eob))
}

/// Pass 2: pure 128-bit XMM hot loop emitting up to `BATCH` packed `(c << 24) | total` runs into
/// the L1d-resident stack batch and returning `(count, batch_rows)` so `FoldSink` can hoist
/// `NO_MARK` once per batch. `f0` and `f1` live permanently in XMM registers on the 98.5%
/// `s < 33` fast path with zero `FoldSink` state, zero `cnt[256]`, zero `CAP=127` writes, and
/// zero `vzeroupper` instructions in the entire function.
///
/// # Safety
///
/// AVX2, BMI1, BMI2, LZCNT and POPCNT must be available. `sp`, `litp`, `onep`, and `st` must
/// come from a successful `build_bitmaps_avx2` call on the same block.
#[cfg(target_arch = "x86_64")]
#[inline(never)]
#[target_feature(enable = "avx2,bmi1,bmi2,lzcnt,popcnt")]
unsafe fn fill_batch_avx2(
    st: &mut BatchState,
    sp: *const u16,
    litp: *const u64,
    onep: *const u64,
    max_len: u64,
    batch: &mut [u32; BATCH],
) -> Result<(usize, u32), Outcome> {
    use super::STEPS;
    use std::arch::x86_64::*;

    // SAFETY: `BatchState` is `repr(C, align(64))` with `front` first, so `front` is at offset 0
    // of a 64-aligned value and both its halves are 16-byte aligned
    let mut f0 = unsafe { _mm_load_si128(st.front.as_ptr() as *const __m128i) };
    let mut f1 = unsafe { _mm_load_si128(st.front.as_ptr().add(16) as *const __m128i) };
    let tail = st.rows.0.as_mut_ptr();
    let steps = STEPS.as_ptr();

    let mut wi = st.wi;
    let mut w = st.w;
    let mut tz = st.tz;
    let last = st.last;
    let end = st.end;
    let mut after = unsafe { *onep.add(wi) } >> 1;
    let mut spw = unsafe { sp.add(wi * 64) };

    let out0 = batch.as_mut_ptr();
    let mut out = out0;
    let out_end = unsafe { out0.add(BATCH) };
    let mut brows = 0u32;

    macro_rules! seek {
        () => {{
            loop {
                if w != 0 {
                    let t = w.trailing_zeros() as usize;
                    w &= w - 1;
                    break Some(t);
                }
                if wi == last {
                    break None;
                }
                wi += 1;
                // SAFETY: wi <= last = end / 64 < words
                w = unsafe { *litp.add(wi) };
            }
        }};
    }
    macro_rules! count {
        ($q:expr, $q2:expr) => {{
            let from = $q + 1;
            // SAFETY: from <= end + 1, so the 8 bytes from byte from / 8 are inside the
            // initialized bitmap (`end / 64 + 2 < lit.len()`, the last two words zero)
            let bits =
                unsafe { ((onep as *const u8).add(from >> 3) as *const u64).read_unaligned() }
                    >> (from & 7);
            _bzhi_u64(bits, ($q2 - $q) as u32)
        }};
    }
    macro_rules! emit_long {
        ($c:expr, $total:expr, $span:expr, $finished:expr) => {{
            if $span > 22 {
                return Err(Outcome::Bailed);
            }
            let r = $total.div_ceil(CAP as u64);
            let more = r.saturating_sub(1) as usize;
            st.big += $total;
            if more > st.slack || st.big > max_len {
                return Err(Outcome::Bailed);
            }
            st.slack -= more;
            st.extra_recs += more;
            if $total <= MAX_PACKED_RUN {
                // SAFETY: `out < out_end` holds at the start of every iteration
                unsafe {
                    *out = (($c << 24) | $total) as u32;
                    out = out.add(1);
                }
                brows = brows.wrapping_add($total as u32);
            } else {
                st.huge = Some(($c as u8, $total));
                st.done = $finished;
                break;
            }
        }};
    }

    loop {
        // SAFETY: its bit is set in `lit`, so it is below `end` < m
        let s = unsafe { *spw.add(tz) } as usize;
        if s < 33 {
            // SAFETY: s - 1 < 32 rows of STEPS
            let t = unsafe { steps.add(s - 1) };
            let a = unsafe { _mm_load_si128((*t).a.as_ptr() as *const __m128i) };
            let bb = unsafe { _mm_load_si128((*t).b.as_ptr() as *const __m128i) };
            let cc = unsafe { _mm_load_si128((*t).c.as_ptr() as *const __m128i) };
            let dd = unsafe { _mm_load_si128((*t).d.as_ptr() as *const __m128i) };
            let g0 = _mm_or_si128(_mm_shuffle_epi8(f0, a), _mm_shuffle_epi8(f1, bb));
            f1 = _mm_or_si128(_mm_shuffle_epi8(f1, cc), _mm_shuffle_epi8(f0, dd));
            f0 = g0;
        } else {
            // SAFETY: (s - 1).min(255) - 32 < 224; `tail` 64-aligned, 224 bytes
            let v = unsafe { second_cold(tail, (s - 1).min(255) - 32, f1) };
            f1 = _mm_alignr_epi8::<15>(f1, f0);
            f0 = _mm_or_si128(_mm_slli_si128::<1>(f0), _mm_cvtsi32_si128(v as i32));
        }
        let c = _mm_cvtsi128_si32(f0) as u8 as u64;

        if w != 0 {
            let t2 = w.trailing_zeros() as usize;
            w &= w - 1;
            let total = _bzhi_u64(after, t2 as u32) >> tz;
            let span = t2 - tz;
            tz = t2;
            if total <= CAP as u64 {
                // SAFETY: `out < out_end` holds at the start of every iteration
                unsafe {
                    *out = ((c << 24) | total) as u32;
                    out = out.add(1);
                }
                brows = brows.wrapping_add(total as u32);
            } else {
                emit_long!(c, total, span, false);
            }
            if out == out_end {
                break;
            }
        } else {
            let q = wi * 64 + tz;
            let next = seek!();
            let q2 = next.map_or(end, |t| wi * 64 + t);
            let span = q2 - q;
            if span > 22 {
                return Err(Outcome::Bailed);
            }
            let total = count!(q, q2);
            let finished = match next {
                Some(t) => {
                    tz = t;
                    // SAFETY: `wi <= last = end / 64 < words` and `wi * 64 <= end < m`
                    after = unsafe { *onep.add(wi) } >> 1;
                    spw = unsafe { sp.add(wi * 64) };
                    false
                }
                None => true,
            };
            if total <= CAP as u64 {
                // SAFETY: `out < out_end` holds at the start of every iteration
                unsafe {
                    *out = ((c << 24) | total) as u32;
                    out = out.add(1);
                }
                brows = brows.wrapping_add(total as u32);
            } else {
                emit_long!(c, total, span, finished);
            }
            if finished {
                st.done = true;
                break;
            }
            if out == out_end {
                break;
            }
        }
    }

    // SAFETY: `st.front` is 64-aligned and holds 32 bytes
    unsafe {
        _mm_store_si128(st.front.as_mut_ptr() as *mut __m128i, f0);
        _mm_store_si128(st.front.as_mut_ptr().add(16) as *mut __m128i, f1);
    }
    st.wi = wi;
    st.w = w;
    st.tz = tz;
    // SAFETY: `out` stays within `batch[..=BATCH]`
    let cnt = unsafe { out.offset_from(out0) } as usize;
    Ok((cnt, brows))
}

/// BMI1/BMI2/LZCNT bitmap-only prescan over Pass 1's `(lit, one)` bitmaps for injective blocks
/// (`0 vzeroupper`, `0 ymm`, `0` stack stores):
/// - Dense-band blocks (`lits >= cap.lits_min`, `check_early_m = true`): `OpenCells::cap` cannot
///   admit outright, so per-word early abort `m > cap.max_m || ns > cap.max_strips` is sound.
/// - Sparse / sub-bound blocks (`lits * 64 < max_len || end * 14 < max_len`, `check_early_m = false`):
///   computes exact `(n, records)` and lower-bound `(m, ns)` before allocating `buf` or running
///   Pass 2, catching `records * 64 < n` (e.g. `runs.bz2`) and `n << max_len` dense refusals.
///
/// # Safety
///
/// BMI1, BMI2 and LZCNT must be available. `lit` and `one` must come from `build_bitmaps_avx2`
/// on the same block (`end / 64 == last`, `last + 2 < lit.len()`, `last + 2 < one.len()`, with
/// two trailing zero words past `last`), and `wi <= last`.
#[cfg(target_arch = "x86_64")]
#[cold]
#[inline(never)]
#[target_feature(enable = "bmi1,bmi2,lzcnt")]
#[allow(clippy::too_many_arguments)]
unsafe fn bitmap_prescan_bmi2(
    lit: &[u64],
    one: &[u64],
    mut wi: usize,
    mut w: u64,
    mut tz: usize,
    last: usize,
    end: usize,
    open_len: u64,
    open_recs: u64,
    lits: usize,
    max_len: usize,
    cap: DenseCap,
    check_early_m: bool,
) -> Result<bool, Outcome> {
    use std::arch::x86_64::_bzhi_u64;
    let litp = lit.as_ptr();
    let onep = one.as_ptr();
    debug_assert!(last + 2 < lit.len() && last + 2 < one.len() && end / 64 == last);
    let limit = u64::from(cap.limit);
    let mut n = open_len;
    let mut extra_recs = 0usize;
    let mut m = 0u32;
    let mut ns = 0usize;
    if open_len != 0 {
        if open_len <= limit {
            m += open_len as u32;
        } else {
            ns += 1;
        }
        if check_early_m && (m > cap.max_m || ns > cap.max_strips) {
            return Ok(false);
        }
    }
    // SAFETY: `wi <= last < one.len()`
    let mut after = unsafe { *onep.add(wi) } >> 1;
    loop {
        while w != 0 {
            let t2 = w.trailing_zeros() as usize;
            w &= w - 1;
            let total = _bzhi_u64(after, t2 as u32) >> tz;
            let span = t2 - tz;
            tz = t2;
            n += total;
            if total <= limit {
                m += total as u32;
            } else {
                if span > 22 {
                    return Err(Outcome::Bailed);
                }
                ns += 1;
                if total > u64::from(CAP) {
                    extra_recs += total.div_ceil(u64::from(CAP)) as usize - 1;
                }
            }
        }
        if check_early_m && (m > cap.max_m || ns > cap.max_strips) {
            return Ok(false);
        }
        let q = wi * 64 + tz;
        let next = loop {
            if wi == last {
                break None;
            }
            wi += 1;
            // SAFETY: `wi <= last < lit.len()`
            w = unsafe { *litp.add(wi) };
            if w != 0 {
                let t = w.trailing_zeros() as usize;
                w &= w - 1;
                break Some(t);
            }
        };
        let q2 = next.map_or(end, |t| wi * 64 + t);
        let span = q2 - q;
        if span > 22 {
            return Err(Outcome::Bailed);
        }
        let from = q + 1;
        // SAFETY: `from <= end + 1`, so bytes `(from >> 3)..(from >> 3) + 8` lie within
        // `one[..last + 3]` (two trailing zero words past `last`).
        let bits = unsafe { ((onep as *const u8).add(from >> 3) as *const u64).read_unaligned() }
            >> (from & 7);
        let total = _bzhi_u64(bits, span as u32);
        n += total;
        if total <= limit {
            m += total as u32;
        } else {
            ns += 1;
            if total > u64::from(CAP) {
                extra_recs += total.div_ceil(u64::from(CAP)) as usize - 1;
            }
        }
        match next {
            Some(t) => {
                tz = t;
                // SAFETY: `wi <= last < one.len()`
                after = unsafe { *onep.add(wi) } >> 1;
            }
            None => break,
        }
    }
    if n > max_len as u64 {
        return Err(Outcome::Bailed);
    }
    let n_usize = n as usize;
    let records = open_recs as usize + lits + extra_recs;
    if n_usize == 0 || records * 64 < n_usize || records * cap.band_den >= n_usize * cap.band_num {
        return Ok(false);
    }
    if records * cap.outright_den < n_usize * cap.outright_num {
        return Ok(true);
    }
    let exact_max_m = cap.max_m.min((n * cap.m_num / cap.m_den) as u32);
    Ok(m <= exact_max_m && ns <= cap.max_strips)
}

/// Decoupled L1d-batched AVX2 front: Pass 1 (`build_bitmaps_avx2`) builds the bitmaps and checks
/// `lits_refused`; dense-band, sparse, and sub-bound injective blocks run the BMI1/BMI2/LZCNT
/// `bitmap_prescan_bmi2` prescan before `make_sink` acquires the OutQ16 buffer; Pass 2
/// (`fill_batch_avx2`, `#[inline(never)]`, pure 128-bit XMM) fills a 2 KiB `[u32; 512]` stack
/// batch of packed maximal runs `(c << 24) | total`, flushing into `sink.batch` (which runs
/// outside `#[target_feature]` with all 15 GPRs dedicated to `FoldSink + OutQ16`).
/// `Bailed` wherever shipped `runs::front_avx2` returns `None`, and only there.
///
/// # Safety
///
/// AVX2, BMI1, BMI2, LZCNT and POPCNT must be available.
#[cfg(target_arch = "x86_64")]
unsafe fn front_avx2<S: Sink, F: FnOnce(bool) -> S>(
    b: &Symbols,
    syms: &[u16],
    f: &mut Runs,
    lits_refused: usize,
    dense_cap: Option<DenseCap>,
    make_sink: F,
) -> Result<(usize, usize, S), Outcome> {
    // SAFETY: caller guarantees AVX2, BMI1, BMI2, LZCNT and POPCNT
    let (end, lits, seen_above_eob) = unsafe { build_bitmaps_avx2(b, syms, f, lits_refused) }?;
    let used = if seen_above_eob {
        256
    } else {
        usize::from(b.eob - 1).min(256)
    };
    let injective = s2u_injective(&b.seq_to_unseq, used);

    let last = end / 64;
    let litp = f.lit.as_ptr();
    let onep = f.one.as_ptr();
    let mut wi = 0usize;
    let mut w = f.lit[0];
    let first = loop {
        if w != 0 {
            let t = w.trailing_zeros() as usize;
            w &= w - 1;
            break Some(t);
        }
        if wi == last {
            break None;
        }
        wi += 1;
        w = f.lit[wi];
    };

    let q = first.map_or(end, |t| wi * 64 + t);
    if q > 21 {
        return Err(Outcome::Bailed);
    }
    // Portable bit mask (q <= 21 => q + 1 <= 22 < 64): avoids BMI2 outside `#[target_feature]`
    let open_len = (f.one[0] & ((1u64 << (q + 1)) - 1)) - 1;
    let mut slack = b.max_len / CAP as usize + 1;
    let open_recs = open_len.div_ceil(CAP as u64);
    let open_more = open_recs.saturating_sub(1) as usize;
    if open_more > slack || open_len > b.max_len as u64 {
        return Err(Outcome::Bailed);
    }
    slack -= open_more;

    let mut in_dense = false;
    if let Some(cap) = dense_cap {
        let is_dense = lits >= cap.lits_min;
        let is_sparse_or_short = !is_dense && (lits * 64 < b.max_len || end * 14 < b.max_len);
        if is_dense {
            in_dense = true;
        }
        if (is_dense || is_sparse_or_short) && injective {
            let within = match first {
                // SAFETY: caller guarantees BMI1/BMI2/LZCNT; `f.lit` and `f.one` come from
                // `build_bitmaps_avx2` with `len == last + 3` and two trailing zero words.
                Some(tz) => unsafe {
                    bitmap_prescan_bmi2(
                        &f.lit, &f.one, wi, w, tz, last, end, open_len, open_recs, lits, b.max_len,
                        cap, is_dense,
                    )
                }?,
                None => {
                    let (m, ns) = if open_len == 0 {
                        (0, 0)
                    } else if open_len <= u64::from(cap.limit) {
                        (open_len as u32, 0)
                    } else {
                        (0, 1)
                    };
                    let n_usize = open_len as usize;
                    let recs = open_recs as usize;
                    if n_usize == 0
                        || recs * 64 < n_usize
                        || recs * cap.band_den >= n_usize * cap.band_num
                    {
                        false
                    } else if recs * cap.outright_den < n_usize * cap.outright_num {
                        true
                    } else {
                        let exact_max_m = cap.max_m.min((open_len * cap.m_num / cap.m_den) as u32);
                        m <= exact_max_m && ns <= cap.max_strips
                    }
                }
            };
            if !within {
                return Err(Outcome::NotOpen);
            }
        }
    }

    let mut sink = make_sink(in_dense);
    let mut n = open_len;
    if open_len != 0 {
        sink.run(b.seq_to_unseq[0], open_len as u32);
    }

    let mut extra_recs = 0usize;
    if let Some(tz) = first {
        let mut front = [0u8; 32];
        front.copy_from_slice(&b.seq_to_unseq[..32]);
        let mut rows = MtfRows([0u8; 224]);
        rows.0.copy_from_slice(&b.seq_to_unseq[32..]);
        let mut st = BatchState {
            front,
            rows,
            wi,
            w,
            tz,
            last,
            end,
            slack,
            big: open_len,
            extra_recs: 0,
            done: false,
            huge: None,
        };
        let mut batch = [0u32; BATCH];
        let sp = syms.as_ptr();
        let max_len = b.max_len as u64;
        while !st.done {
            // SAFETY: caller guarantees AVX2/BMI1/BMI2/LZCNT/POPCNT; pointers and `st` come from
            // `build_bitmaps_avx2` on this block
            let (blen, brows) =
                unsafe { fill_batch_avx2(&mut st, sp, litp, onep, max_len, &mut batch) }?;
            if blen != 0 {
                n += sink.batch(&batch[..blen], brows, injective);
            }
            if let Some((hc, htot)) = st.huge.take() {
                sink.run(hc, htot as u32);
                n += htot;
            }
            if in_dense && sink.over_cap() {
                return Err(Outcome::NotOpen);
            }
        }
        extra_recs = st.extra_recs;
    }

    if n > b.max_len as u64 {
        return Err(Outcome::Bailed);
    }
    Ok((n as usize, open_recs as usize + lits + extra_recs, sink))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Collect(Vec<(u8, u32)>);

    impl Sink for Collect {
        fn run(&mut self, c: u8, total: u32) {
            if let Some(last) = self.0.last_mut() {
                if last.0 == c {
                    last.1 += total;
                    return;
                }
            }
            self.0.push((c, total));
        }

        fn batch(&mut self, runs: &[u32], brows: u32, injective: bool) -> u64 {
            let mut sum = 0u32;
            let mut prev = self.0.last().map(|&(c, _)| c);
            for &packed in runs {
                let c = (packed >> 24) as u8;
                let w = packed & 0x00FF_FFFF;
                if injective {
                    assert!(
                        prev != Some(c),
                        "injective=true emitted adjacent identical byte {c}"
                    );
                }
                self.run(c, w);
                prev = Some(c);
                sum = sum.wrapping_add(w);
            }
            assert_eq!(sum, brows, "brows mismatch");
            u64::from(sum)
        }
    }

    /// Plain scalar reference for `bitmap_prescan_bmi2` parity checks (including under Miri).
    #[cfg(target_arch = "x86_64")]
    #[allow(clippy::too_many_arguments)]
    fn bitmap_prescan_scalar_ref(
        lit: &[u64],
        one: &[u64],
        mut wi: usize,
        mut w: u64,
        mut tz: usize,
        last: usize,
        end: usize,
        open_len: u64,
        open_recs: u64,
        lits: usize,
        max_len: usize,
        cap: DenseCap,
        check_early_m: bool,
    ) -> Result<bool, Outcome> {
        let limit = u64::from(cap.limit);
        let mut n = open_len;
        let mut extra_recs = 0usize;
        let mut m = 0u32;
        let mut ns = 0usize;
        if open_len != 0 {
            if open_len <= limit {
                m += open_len as u32;
            } else {
                ns += 1;
            }
            if check_early_m && (m > cap.max_m || ns > cap.max_strips) {
                return Ok(false);
            }
        }
        let mut after = one[wi] >> 1;
        loop {
            if w != 0 {
                let t2 = w.trailing_zeros() as usize;
                w &= w - 1;
                let span = t2 - tz;
                let total = (after >> tz) & ((1u64 << span) - 1);
                tz = t2;
                n += total;
                if total <= limit {
                    m += total as u32;
                } else {
                    if span > 22 {
                        return Err(Outcome::Bailed);
                    }
                    ns += 1;
                    if total > u64::from(CAP) {
                        extra_recs += total.div_ceil(u64::from(CAP)) as usize - 1;
                    }
                }
            } else {
                if check_early_m && (m > cap.max_m || ns > cap.max_strips) {
                    return Ok(false);
                }
                let q = wi * 64 + tz;
                let next = loop {
                    if wi == last {
                        break None;
                    }
                    wi += 1;
                    w = lit[wi];
                    if w != 0 {
                        let t = w.trailing_zeros() as usize;
                        w &= w - 1;
                        break Some(t);
                    }
                };
                let q2 = next.map_or(end, |t| wi * 64 + t);
                let span = q2 - q;
                if span > 22 {
                    return Err(Outcome::Bailed);
                }
                let from = q + 1;
                let word = from >> 6;
                let shift = from & 63;
                let mut bits = one[word] >> shift;
                if shift + span > 64 {
                    bits |= one[word + 1] << (64 - shift);
                }
                let total = bits & ((1u64 << span) - 1);
                n += total;
                if total <= limit {
                    m += total as u32;
                } else {
                    ns += 1;
                    if total > u64::from(CAP) {
                        extra_recs += total.div_ceil(u64::from(CAP)) as usize - 1;
                    }
                }
                match next {
                    Some(t) => {
                        tz = t;
                        after = one[wi] >> 1;
                    }
                    None => break,
                }
            }
        }
        if n > max_len as u64 {
            return Err(Outcome::Bailed);
        }
        let n_usize = n as usize;
        let records = open_recs as usize + lits + extra_recs;
        if n_usize == 0
            || records * 64 < n_usize
            || records * cap.band_den >= n_usize * cap.band_num
        {
            return Ok(false);
        }
        if records * cap.outright_den < n_usize * cap.outright_num {
            return Ok(true);
        }
        let exact_max_m = cap.max_m.min((n * cap.m_num / cap.m_den) as u32);
        Ok(m <= exact_max_m && ns <= cap.max_strips)
    }

    #[test]
    fn miri_fold_above_eob_and_eob_le_1() {
        let mut s2u = [0u8; 256];
        for (i, b) in s2u.iter_mut().enumerate() {
            *b = i as u8;
        }
        // Make s2u[..9] injective, but duplicate s2u[0] at index 199 (accessed via s = 200 > eob = 10)
        s2u[199] = s2u[0];
        let mut syms = vec![2u16; 70];
        syms[5] = 200; // > eob = 10 in the first 64-symbol word
        syms[66] = 10; // eob in tail
        let b = Symbols {
            crc: 0,
            orig_ptr: 0,
            seq_to_unseq: s2u,
            syms,
            eob: 10,
            max_len: 1000,
        };
        let mut scratch = Runs::default();
        let mut got = Collect::default();
        let res = front(&b, &mut scratch, Kernels::detect(), &mut got, usize::MAX);
        assert!(res.is_ok(), "above-eob synthetic block failed: {res:?}");

        // eob <= 1 must bail cleanly
        let b_eob1 = Symbols {
            crc: 0,
            orig_ptr: 0,
            seq_to_unseq: s2u,
            syms: vec![0, 1, 2, 3],
            eob: 1,
            max_len: 1000,
        };
        let mut got1 = Collect::default();
        assert_eq!(
            front(
                &b_eob1,
                &mut scratch,
                Kernels::detect(),
                &mut got1,
                usize::MAX
            ),
            Err(Outcome::Bailed)
        );
    }

    #[cfg(target_arch = "x86_64")]
    #[test]
    fn miri_bitmap_prescan_bmi2_matches_scalar() {
        let k = Kernels::detect();
        if !super::super::front_fast(k) {
            return;
        }
        let mut s2u = [0u8; 256];
        for (i, b) in s2u.iter_mut().enumerate() {
            *b = i as u8;
        }
        let cap = DenseCap {
            lits_min: 10,
            limit: 16,
            max_m: 120,
            max_strips: 64,
            outright_num: 1,
            outright_den: 10,
            band_num: 21,
            band_den: 100,
            m_num: 27,
            m_den: 100,
        };
        // Mix of short thin runs, thick runs across 64-bit word boundaries, >127 runs,
        // span == 22, span == 23 (Bailed), sparse/sub-bound (runs.bz2-like), and dense refusal.
        let cases: &[(&str, Vec<u16>, usize)] = &[
            (
                "dense_refuse",
                vec![2, 3, 2, 3, 2, 3, 2, 3, 0, 2, 3, 0, 1, 2, 3, 2, 3, 2, 3, 257],
                200,
            ),
            (
                "cross_word_thick",
                {
                    let mut v = vec![2u16; 60];
                    v.extend([0, 1, 0, 1, 0, 1, 0, 1, 2, 0, 0, 0, 0, 0, 0, 0, 3, 257]);
                    v
                },
                5000,
            ),
            (
                "runs_subbound",
                {
                    let mut v = vec![0u16; 10];
                    v.push(2);
                    v.extend([1u16; 9]);
                    v.push(3);
                    v.extend([0u16; 8]);
                    v.push(257);
                    v
                },
                900_000,
            ),
            (
                "span23_bail",
                {
                    let mut v = vec![2u16];
                    v.extend([0u16; 22]);
                    v.push(3);
                    v.push(257);
                    v
                },
                900_000,
            ),
            (
                "over_max_len",
                {
                    let mut v = vec![2u16];
                    v.extend([1u16; 10]);
                    v.push(257);
                    v
                },
                100,
            ),
        ];
        let mut f = Runs::default();
        for &(name, ref syms, max_len) in cases {
            let b = Symbols {
                crc: 0,
                orig_ptr: 0,
                seq_to_unseq: s2u,
                syms: syms.clone(),
                eob: 257,
                max_len,
            };
            // SAFETY: `front_fast(k)` checked above
            let (end, lits, _) =
                unsafe { build_bitmaps_avx2(&b, syms, &mut f, usize::MAX) }.expect(name);
            let last = end / 64;
            let mut wi = 0usize;
            let mut w = f.lit[0];
            let first = loop {
                if w != 0 {
                    let t = w.trailing_zeros() as usize;
                    w &= w - 1;
                    break Some(t);
                }
                if wi == last {
                    break None;
                }
                wi += 1;
                w = f.lit[wi];
            };
            let tz = first.expect(name);
            let q = wi * 64 + tz;
            let open_len = (f.one[0] & ((1u64 << (q + 1)) - 1)) - 1;
            let open_recs = open_len.div_ceil(CAP as u64);
            for check_early_m in [false, true] {
                let want = bitmap_prescan_scalar_ref(
                    &f.lit,
                    &f.one,
                    wi,
                    w,
                    tz,
                    last,
                    end,
                    open_len,
                    open_recs,
                    lits,
                    max_len,
                    cap,
                    check_early_m,
                );
                // SAFETY: `front_fast(k)` holds and `f.lit`/`f.one` came from `build_bitmaps_avx2`
                let got = unsafe {
                    bitmap_prescan_bmi2(
                        &f.lit,
                        &f.one,
                        wi,
                        w,
                        tz,
                        last,
                        end,
                        open_len,
                        open_recs,
                        lits,
                        max_len,
                        cap,
                        check_early_m,
                    )
                };
                assert_eq!(
                    got, want,
                    "prescan mismatch on {name} early={check_early_m}"
                );
            }
        }
    }
}
