#!/usr/bin/env python3
"""cand_kernel.py COPY: the CSP body (class-split page spelling, tier L) for the kernel-level
replay harness (map/harness.md section 4), applied after map/harness-kit/kernel_patch.py.

A PATCH.py in the style of kernel_patch.py: one exact single-match edit to the staged copy COPY
(the directory holding Cargo.toml and src/). src/open/hole_replay/candidate.rs, the harness
template, becomes SOURCE below (its SHA-256 is checked, so STAGE.json's hash of this file pins the
whole body). No other file changes: every shipped item the body reads is visible to the
candidate module (descendants of `open` see its private fields; `spell_program_page` and
`interval_rle::edited_length` are `pub(super)`), and the out_tail_tour items it needs that are
private there (the page constants, `page_start`, the two chase kernels and their helpers) are
carried in SOURCE as marked copies. Specification: synth/INV1/spelling.md section 2, S1, and
synth/C/scripts/spell_csp_replay.py. Record: native/csp/BUILD.md.

    python3 research/explorations/paid-inversion-climb/harness/stage.py PIN OUT \\
      research/explorations/paid-inversion-climb/map/harness-kit/kernel_patch.py \\
      research/explorations/paid-inversion-climb/native/csp/cand_kernel.py
"""
import hashlib
import sys
from pathlib import Path

# the harness template (map/harness-kit/kernel/candidate.rs), replaced whole
TEMPLATE = """//! The round's candidate body: a round's patch replaces this file with a type implementing
//! `super::Hole` (it may wrap `super::Shipped` for the parts it keeps). The template is the
//! shipped body itself, so an unmodified tree times the shipped code against itself.
pub type Candidate = super::Shipped;
"""

SOURCE_SHA256 = "7e9dd3d7903e5fcc66e0f9d69651a5908ebb5f2672262dd76c36a3da33b98ff6"

SOURCE = r'''//! Class-split page spelling (CSP), a tier-L body: research/explorations/paid-inversion-climb/
//! synth/INV1/spelling.md section 2, S1, whose byte-level specification is
//! synth/C/scripts/spell_csp_replay.py (native record: native/csp/BUILD.md).
//!
//! - `construct` is the shipped one (`Shipped::construct`).
//! - `chase` is the shipped `Program::capture` line for line (entry checks, RLE1
//!   `edited_length`, the 96-segment page chase into the slot's tape, the dictionary swap) with
//!   two additions: the class tables, built here from the edited dictionary, and one table
//!   load a visit in the chase, which writes `pi[code]`, a signed, pre-scaled class code (`2i`;
//!   inline class indices `i >= 0`, LONG `i < 0`) to the tape instead of the code.
//! - `finish` spells each page with a test-free slot pass (pass 1: one 16 B slot store a code
//!   at its true offset, advancing by the true length, a checkpoint every four codes, each
//!   group's end checked against the slice before its stores); before every 4-page batch end
//!   and every 32 KiB CRC fold it fills the LONG holes (pass 2: the sign mask of each page's
//!   tape, each LONG's offset recovered from its group's checkpoint, the word's bytes past its
//!   16 B head copied into the hole). The tile CRC and the destination's first touch are the
//!   shipped ones. A failed guard sends the rest of the block to the shipped exact path (word
//!   bytes only, on the class tape); a dictionary the class tables cannot hold (a class above
//!   16,383 codes, a word above 65,535 B, or an entry outside the shipped dictionary's own
//!   invariants) takes the shipped chase (`pi` the identity) and the shipped page speller for
//!   the whole block.
//!
//! Test hooks, read once when the body is made (unset in timing runs): `CSP_FORCE_GUARD=SEED`
//! lowers each block's guard limit to a varied position, `CSP_FORCE_SHIPPED=K` sends every K-th
//! block to the shipped path (after building its class tables, which the identity `pi` then
//! replaces), `CSP_FORCE_PORTABLE=1` runs the portable (non-AVX2) body, `CSP_FORCE_GENERIC=1`
//! takes the generic chase for every `bits`, `CSP_STATS=1` prints the path counts to stderr when
//! the body is dropped.
use super::super::out_tail_tour::spell_program_page;
use super::super::{interval_rle, Kernel, INLINE, LONG};
use super::{Block, Hole, Shipped, Slot};
use crate::{crc, Kernels};

// out_tail_tour's and program's constants (private there)
const N: usize = 96;
const LANES: usize = 8;
const QUANTUM: usize = 32;
const PAGE_CODES: usize = 256;
const U16_PAGE_BYTES: usize = PAGE_CODES * 2;
const NONE_PAGE: u16 = u16::MAX;
const TILE: usize = 32 << 10;

/// pages a LONG fill covers at most
const BATCH: usize = 4;
/// checkpoint groups of four codes in a page
const GROUPS: usize = PAGE_CODES / 4;
/// `pi` covers every code a visit can name: `x >> bits` < 2^15 for the const-bits chases, and
/// the generic chase reads `(x >> bits) & 0xFFFF`
const PI_LEN: usize = 1 << 16;
/// the tape value of the segment stop: odd, so no class code (all even) equals it
const PI_STOP: u16 = 1;
/// the specification's class bound (`2i` fits an `i16`): at most 16,383 codes a class; the
/// inline class's entries add the zero-length dummy (`i = 0`)
const MAX_LONG: usize = (1 << 14) - 1;
const MAX_INLINE: usize = 1 << 14;

/// Phase 1 setup: the eight chase starts, the first run length, and three u16 page lanes.
type Phase1Setup = ([usize; N], usize, [u16; N], [u16; N], [u16; N]);

/// The test hooks (module doc)
#[derive(Default)]
struct Test {
    guard: Option<u64>,
    shipped: u64,
    portable: bool,
    generic: bool,
    stats: bool,
}

impl Test {
    fn from_env() -> Test {
        let num = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<u64>().ok());
        Test {
            guard: num("CSP_FORCE_GUARD"),
            shipped: num("CSP_FORCE_SHIPPED").unwrap_or(0),
            portable: num("CSP_FORCE_PORTABLE").is_some_and(|v| v != 0),
            generic: num("CSP_FORCE_GENERIC").is_some_and(|v| v != 0),
            stats: num("CSP_STATS").is_some_and(|v| v != 0),
        }
    }
}

/// splitmix64
fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// `CSP_FORCE_GUARD`'s guard limit for the `call`-th finish of a block of `limit` bytes: the
/// first group, the exact path from the start (`usize::MAX`, as for a block below 16 bytes),
/// near a CRC fold, within the first pages, no forced failure, or anywhere
fn forced(seed: u64, call: u64, limit: usize) -> usize {
    let h = mix(seed ^ mix(call));
    let x = (h >> 8) as usize;
    match h % 8 {
        0 => 0,
        1 => usize::MAX,
        2 => (x % (limit / TILE + 1)) * TILE + (h >> 48) as usize % 64,
        3 => x % 4096,
        4 => limit,
        _ => x % (limit + 1),
    }
}

/// Path counts (`CSP_STATS`): per block, never per code
#[derive(Default)]
struct Stats {
    chases: u64,
    /// chases by `bits` (17 and 18 take the const-bits chase, the rest the generic one)
    bits: [u64; 21],
    /// the largest LONG and inline class sizes seen
    max_long: usize,
    max_inline: usize,
    csp: u64,
    shipped: u64,
    forced_shipped: u64,
    finishes: u64,
    guard_fails: u64,
    /// by the failing page's position in its batch
    fail_slot: [u64; BATCH],
    /// by where in its page the failing group lies: first group, middle, the page's last group
    fail_at: [u64; 3],
    /// by the failure offset, in tenths of the block
    fail_tenth: [u64; 10],
    tail_codes: u64,
    portable: u64,
    /// finishes on the exact path from the start (a block below 16 bytes, or forced)
    exact_start: u64,
}

/// What one CSP finish did (for `Stats`)
#[derive(Default)]
struct Trace {
    /// the failed guard: (batch slot, codes the page placed, the page's codes, offset)
    fail: Option<(usize, usize, usize, usize)>,
    tail_codes: usize,
}

impl Stats {
    fn note(&mut self, tr: &Trace, limit: usize) {
        self.finishes += 1;
        self.tail_codes += tr.tail_codes as u64;
        if let Some((slot, placed, words, at)) = tr.fail {
            self.guard_fails += 1;
            self.fail_slot[slot] += 1;
            self.fail_at[if placed == 0 {
                0
            } else if words - placed <= 4 {
                2
            } else {
                1
            }] += 1;
            self.fail_tenth[(at * 10 / limit.max(1)).min(9)] += 1;
        }
    }
}

/// code -> tape value. Every entry is a tape value of the current block's tables: a class code,
/// 0 (the dummy) or `PI_STOP`; in the shipped mode a code below the dictionary size, 0 or the
/// stop code
struct Pi {
    v: Vec<u16>,
    /// entries at or above `hi` are 0, but `v[stop]`
    hi: usize,
    stop: usize,
}

impl Pi {
    /// Clears the previous block's entries from `codes` on (and its stop entry)
    fn begin(&mut self, codes: usize) {
        self.v[self.stop] = 0;
        if self.hi > codes {
            self.v[codes..self.hi].fill(0);
        }
        self.hi = codes;
    }

    fn end(&mut self, stop: usize, value: u16) {
        self.v[stop] = value;
        self.stop = stop;
    }
}

pub struct Candidate {
    inner: Shipped,
    pi: Pi,
    test: Test,
    stats: Stats,
}

impl Default for Candidate {
    fn default() -> Self {
        Candidate {
            inner: Shipped::default(),
            pi: Pi {
                v: vec![0; PI_LEN],
                hi: 0,
                stop: 0,
            },
            test: Test::from_env(),
            stats: Stats::default(),
        }
    }
}

impl Drop for Candidate {
    fn drop(&mut self) {
        if self.test.stats {
            let s = &self.stats;
            eprintln!(
                "# csp-stats chases {} by_bits[17..=20] {:?} other_bits {} max_long {} \
                 max_inline {} csp {} shipped {} (forced {}) finishes {} portable {} \
                 exact_start {} guard_fails {} by_batch_slot {:?} \
                 by_page_place[first,middle,last] {:?} by_tenth {:?} tail_codes {}",
                s.chases,
                &s.bits[17..],
                s.bits[..17].iter().sum::<u64>(),
                s.max_long,
                s.max_inline,
                s.csp,
                s.shipped,
                s.forced_shipped,
                s.finishes,
                s.portable,
                s.exact_start,
                s.guard_fails,
                s.fail_slot,
                s.fail_at,
                s.fail_tenth,
                s.tail_codes
            );
        }
    }
}

/// The slot: the shipped `Buffer`'s program and page tape, with the class tables.
///
/// Invariant (the fields are private to this module and only `Hole::chase` sets `csp`): when
/// `csp` is set, the tape's first `count` values of every page the segments chain (all 256 of
/// a page before a segment's last) were written by the chase from the `pi` that `classify`
/// built with this slot's tables, so each is a class code `2i` (`i` in `-nl..ni`, `ni >= 2`
/// entries above `nl`), 0 (the dummy) or `PI_STOP`; and every LONG entry's `src` and `adv`
/// give a range of `long` holding more than 16 bytes.
#[derive(Default)]
pub struct CSlot {
    /// the shipped slot: `Shipped::construct` resets its program; nothing else reads it
    ship: Slot,
    /// the output length (0 until a chase succeeds)
    len: usize,
    /// the tape holds class codes (else shipped codes: the shipped path for the whole block)
    csp: bool,
    /// the page tape (the shipped `Slot::pre`)
    pre: Vec<u8>,
    next_page: Vec<u16>,
    segments: Vec<(u16, u16, u16)>,
    /// the edited dictionary, swapped out of the kernel as `Program::capture` does
    slots: Vec<[u8; INLINE]>,
    widths: Vec<u8>,
    long: Vec<u8>,
    /// ClassDict: entry `nl + i` of `cslot` and `adv` is class index `i`, for `i` in
    /// `-nl..ni`; `cslot` holds an inline word or a LONG word's first 16 bytes, `adv` the true
    /// length; entry `nl` (index 0) is a zero-length dummy that no code maps to
    nl: usize,
    cslot: Vec<[u8; INLINE]>,
    adv: Vec<u16>,
    /// entry `nl + i` is LONG index `i`'s start in `long` (`i` in `-nl..0`)
    src: Vec<u32>,
}

impl CSlot {
    /// `Program::record`, line for line, with `pi`
    #[allow(clippy::too_many_arguments)]
    fn record(
        &mut self,
        links: &mut [u32],
        root: u32,
        bits: u32,
        stop: u32,
        n: usize,
        max_pages: usize,
        pi: &[u16],
        tape_stop: u16,
        generic: bool,
    ) -> Option<()> {
        self.segments.clear();
        let bytes = max_pages.checked_mul(U16_PAGE_BYTES)?;
        if bytes > n {
            return None;
        }
        if self.pre.len() < bytes {
            self.pre.reserve_exact(bytes - self.pre.len());
            self.pre.resize(bytes, 0);
        }
        let end = self.pre.len();
        let (path, _, head, tail, used) = chase_pages(
            &mut self.next_page,
            links,
            root,
            bits,
            stop,
            end,
            max_pages,
            &mut self.pre,
            pi,
            tape_stop,
            generic,
        )?;
        self.segments
            .extend(path.map(|s| (head[s], tail[s], used[s])));
        Some(())
    }
}

/// `pi` and the ClassDict of the edited dictionary `o`, into `s`; false (and `pi` partly
/// written) when the class code space cannot hold it
fn classify(pi: &mut Pi, o: &Kernel, s: &mut CSlot, stop: usize) -> bool {
    let (lens, words, spelling) = (&o.lens[..], &o.inline16[..], &o.spelling[..]);
    let codes = lens.len();
    pi.begin(codes);
    if words.len() != codes {
        return false;
    }
    let mut nl = 0usize;
    let mut wide = false;
    for &w in lens {
        nl += usize::from(w == LONG);
        wide |= w != LONG && usize::from(w) > INLINE;
    }
    // `ni` counts the dummy; a second inline entry (a literal) is needed for `PI_STOP`'s reads,
    // which span entries 0 and 1
    let ni = codes - nl + 1;
    if wide || nl > MAX_LONG || ni > MAX_INLINE || ni < 2 {
        return false;
    }
    let size = nl + ni;
    s.cslot.resize(size, [0; INLINE]);
    s.adv.resize(size, 0);
    s.src.resize(nl, 0);
    // LONG entries fill down from nl - 1, inline ones up from nl + 1; there are exactly nl LONG
    // codes, so every entry lies in 0..size
    let (mut il, mut ii) = (nl, nl + 1);
    for ((p, &w), word) in pi.v[..codes].iter_mut().zip(lens).zip(words) {
        let long = usize::from(w == LONG);
        il -= long;
        let e = if long != 0 { il } else { ii };
        ii += 1 - long;
        s.cslot[e] = *word;
        s.adv[e] = u16::from(w);
        *p = (2 * (e as isize - nl as isize)) as u16;
    }
    // a LONG entry's slot holds the word's offsets in `spelling` (`long_slot`): its head, true
    // length and start replace them, each word checked once here
    for e in 0..nl {
        let sl = s.cslot[e];
        let start = u32::from_le_bytes([sl[0], sl[1], sl[2], sl[3]]) as usize;
        let end = u32::from_le_bytes([sl[4], sl[5], sl[6], sl[7]]) as usize;
        let Some(word) = spelling.get(start..end) else {
            return false;
        };
        if word.len() <= INLINE || word.len() > usize::from(u16::MAX) {
            return false;
        }
        s.cslot[e].copy_from_slice(&word[..INLINE]);
        s.adv[e] = word.len() as u16;
        s.src[e] = start as u32;
    }
    s.cslot[nl] = [0; INLINE];
    s.adv[nl] = 0;
    s.nl = nl;
    pi.end(stop, PI_STOP);
    true
}

/// `pi` the identity: the shipped tape
fn identity(pi: &mut Pi, codes: usize, stop: usize) {
    pi.begin(codes);
    for (c, p) in pi.v[..codes].iter_mut().enumerate() {
        *p = c as u16;
    }
    pi.end(stop, stop as u16);
}

impl Hole for Candidate {
    type Slot = CSlot;

    fn construct(&mut self, b: &Block, s: &mut CSlot) -> Option<()> {
        // `Decoder::plan`'s `prog.reset()` (as `Shipped::construct`): a refused block leaves no
        // program for `finish`
        s.len = 0;
        s.csp = false;
        self.inner.construct(b, &mut s.ship)
    }

    // `Program::capture` (and `Shipped::chase`), line for line, with the class tables and `pi`
    fn chase(&mut self, b: &Block, s: &mut CSlot) -> Option<usize> {
        s.len = 0;
        s.csp = false;
        let (m, root, bits) = self.inner.built.take()?;
        let n = b.n;
        let o = &mut self.inner.inv.open;
        if m < N || m > n || n > 900_000 || root as usize >= m || !(1..=20).contains(&bits) {
            return None;
        }
        let pages = m / PAGE_CODES + N + 2;
        let stop = (u32::MAX >> bits).min(u16::MAX as u32);
        if m > (1usize << bits)
            || pages >= usize::from(NONE_PAGE)
            || pages * U16_PAGE_BYTES > n
            || o.lens.len() > stop as usize
        {
            return None;
        }
        let end = interval_rle::edited_length(o, n, m, root, bits)?;
        if end == 0 || end > 2 * n || o.lens.len() > stop as usize {
            return None;
        }
        self.stats.chases += 1;
        self.stats.bits[bits as usize] += 1;
        let forced = self.test.shipped != 0 && self.stats.chases % self.test.shipped == 0;
        let csp = classify(&mut self.pi, o, s, stop as usize) && !forced;
        if csp {
            self.stats.max_long = self.stats.max_long.max(s.nl);
            self.stats.max_inline = self.stats.max_inline.max(s.cslot.len() - s.nl - 1);
        }
        if !csp {
            identity(&mut self.pi, o.lens.len(), stop as usize);
        }
        let tape_stop = self.pi.v[stop as usize];
        s.record(
            &mut o.edges[..m],
            root,
            bits,
            stop,
            n,
            pages,
            &self.pi.v,
            tape_stop,
            self.test.generic,
        )?;
        // Reuse the previous job's vector allocations in this decoder.
        std::mem::swap(&mut s.slots, &mut o.inline16);
        std::mem::swap(&mut s.widths, &mut o.lens);
        std::mem::swap(&mut s.long, &mut o.spelling);
        s.len = end;
        s.csp = csp;
        if csp {
            self.stats.csp += 1;
        } else {
            self.stats.shipped += 1;
            self.stats.forced_shipped += u64::from(forced);
        }
        Some(end)
    }

    fn finish(&mut self, s: &CSlot, dst: &mut [u8]) -> Option<u32> {
        let k = self.inner.kernels();
        if s.len != dst.len() {
            return None;
        }
        if !s.csp {
            return emit_shipped(s, dst, k);
        }
        let limit = dst.len();
        // a group may end at most 16 bytes before the slice's end, so its slot stores stay in it
        let mut exact = limit < INLINE;
        let mut glim = limit.saturating_sub(INLINE);
        if let Some(seed) = self.test.guard {
            match forced(seed, self.stats.finishes, limit) {
                usize::MAX => exact = true,
                f => glim = glim.min(f),
            }
        }
        self.stats.exact_start += u64::from(exact);
        let mut tr = Trace::default();
        #[cfg(target_arch = "x86_64")]
        let got = if k.avx2 && !self.test.portable {
            // SAFETY: `k.avx2` is set only when the CPU has AVX2 (`Kernels::detect`)
            unsafe { emit_csp_avx2(s, dst, k, glim, exact, &mut tr) }
        } else {
            self.stats.portable += 1;
            emit_csp_portable(s, dst, k, glim, exact, &mut tr)
        };
        #[cfg(not(target_arch = "x86_64"))]
        let got = {
            self.stats.portable += 1;
            emit_csp_portable(s, dst, k, glim, exact, &mut tr)
        };
        self.stats.note(&tr, limit);
        got
    }
}

/// `Program::emit`, line for line: the shipped page speller over a shipped tape
#[inline(never)]
fn emit_shipped(s: &CSlot, dst: &mut [u8], k: Kernels) -> Option<u32> {
    let scratch = &s.pre[..];
    let mut d = 0;
    let mut at = 0;
    let mut sum = !0;
    for &(first, last, count) in &s.segments {
        let mut p = first;
        loop {
            let words = if p == last {
                count as usize
            } else {
                PAGE_CODES
            };
            let start = page_start(scratch.len(), p, U16_PAGE_BYTES);
            let raw = scratch.get(start..start + words * 2)?;
            d += spell_program_page(
                raw,
                dst.get_mut(d..)?,
                &s.slots,
                &s.widths,
                &s.long,
                k.avx2,
            )?;
            if d - at >= TILE {
                sum = crc::update_with(sum, &dst[at..d], k);
                at = d;
            }
            if p == last {
                break;
            }
            p = s.next_page[usize::from(p)];
        }
    }
    sum = crc::update_with(sum, &dst[at..d], k);
    (d == s.len).then_some(!sum)
}

/// Entry 0 (class index 0) of each ClassDict table, and the LONG bytes
#[derive(Clone, Copy)]
struct Tables {
    slot0: *const u8,
    adv0: *const u8,
    src0: *const u8,
    long: *const u8,
}

/// The pages pass 1 placed since the last fill
struct Batch {
    n: usize,
    /// each page's physical tape (512 B)
    tape: [*const u8; BATCH],
    /// the codes pass 1 placed in it
    placed: [usize; BATCH],
    /// where each placed group's first code starts in the output
    cp: [[*mut u8; GROUPS]; BATCH],
}

/// # Safety
/// `emit_csp`'s, with the CPU's AVX2
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[inline(never)]
unsafe fn emit_csp_avx2(
    s: &CSlot,
    dst: &mut [u8],
    k: Kernels,
    glim: usize,
    exact: bool,
    tr: &mut Trace,
) -> Option<u32> {
    // SAFETY: the caller's (the CPU has AVX2)
    unsafe { emit_csp::<true>(s, dst, k, glim, exact, tr) }
}

#[inline(never)]
fn emit_csp_portable(
    s: &CSlot,
    dst: &mut [u8],
    k: Kernels,
    glim: usize,
    exact: bool,
    tr: &mut Trace,
) -> Option<u32> {
    // SAFETY: the portable body (`AVX2 = false`) has no CPU requirement
    unsafe { emit_csp::<false>(s, dst, k, glim, exact, tr) }
}

/// CSP's `Program::emit`: pass 1 page by page, the LONG fill before every batch end, guard
/// failure and CRC fold, the shipped tile CRC; the shipped exact path after a failed guard.
/// Groups end at most at `glim` (the exact path from the start when `exact`, or when a group's
/// 16 B stores could leave `dst`). Every access to the output goes through `base`, derived
/// once from `dst`. Memory safety rests on `CSlot`'s invariant and the checks here.
///
/// # Safety
/// With `AVX2` the CPU has AVX2.
#[inline(always)]
unsafe fn emit_csp<const AVX2: bool>(
    s: &CSlot,
    dst: &mut [u8],
    k: Kernels,
    glim: usize,
    exact: bool,
    tr: &mut Trace,
) -> Option<u32> {
    let limit = dst.len();
    let nl = s.nl;
    if !s.csp
        || nl + 2 > s.cslot.len()
        || s.cslot.len() != s.adv.len()
        || s.src.len() != nl
    {
        return None;
    }
    let mut exact = exact || glim.checked_add(INLINE).map_or(true, |e| e > limit);
    let base = dst.as_mut_ptr();
    // a group may end at most here (its stores end 16 bytes later, inside `dst`)
    let gend = base.wrapping_add(glim);
    let tape = &s.pre[..];
    // SAFETY: `nl + 2 <= cslot.len() == adv.len()` and `nl == src.len()` (checked above), so
    // each pointer is in its table or one past its end; each keeps the whole table's provenance
    let tb = unsafe {
        Tables {
            slot0: s.cslot.as_ptr().add(nl).cast(),
            adv0: s.adv.as_ptr().add(nl).cast(),
            src0: s.src.as_ptr().add(nl).cast(),
            long: s.long.as_ptr(),
        }
    };
    let mut bt = Batch {
        n: 0,
        tape: [std::ptr::null(); BATCH],
        placed: [0; BATCH],
        cp: [[std::ptr::null_mut(); GROUPS]; BATCH],
    };
    let mut d = 0usize;
    let mut at = 0usize;
    let mut sum = !0u32;
    for &(first, last, count) in &s.segments {
        let mut p = first;
        loop {
            let words = if p == last {
                usize::from(count)
            } else {
                PAGE_CODES
            };
            let start = page_start(tape.len(), p, U16_PAGE_BYTES);
            // the whole physical page: the mask reads all of it, pass 1 its first `words` codes
            let page = tape.get(start..start.checked_add(U16_PAGE_BYTES)?)?;
            if words > PAGE_CODES {
                return None;
            }
            if !exact {
                let i = bt.n;
                // SAFETY: `page` is 512 readable bytes whose first `words` values are values of
                // the `pi` that built `tb`'s tables (`CSlot`'s invariant); `d <= glim`, and
                // `glim + 16 <= limit` (`!exact`), so pass 1's stores, below `gend + 16`, stay in
                // `dst`; `bt.cp[i]` has 64 entries
                let (pe, placed) = unsafe {
                    let at = base.add(d);
                    let cp = bt.cp[i].as_mut_ptr();
                    #[cfg(target_arch = "x86_64")]
                    let got = if AVX2 {
                        pass1_avx2(page.as_ptr(), words, at, gend, &tb, cp)
                    } else {
                        pass1_portable(page.as_ptr(), words, at, gend, &tb, cp)
                    };
                    #[cfg(not(target_arch = "x86_64"))]
                    let got = pass1_portable(page.as_ptr(), words, at, gend, &tb, cp);
                    got
                };
                bt.tape[i] = page.as_ptr();
                bt.placed[i] = placed;
                bt.n = i + 1;
                // SAFETY: pass 1 returns its start or a group end at or before `gend`, inside `dst`
                d = unsafe { pe.offset_from(base) } as usize;
                if placed < words {
                    // SAFETY: every page of the batch was placed by `pass1` with these tables
                    // into `dst`, and `AVX2` only with the CPU's AVX2 (the caller's)
                    unsafe { fill_batch::<AVX2>(&bt, &tb) };
                    bt.n = 0;
                    exact = true;
                    tr.fail = Some((i, placed, words, d));
                    tr.tail_codes += words - placed;
                    // SAFETY: `base` is `dst`'s `limit` bytes; no other access to them is live
                    let out = unsafe { std::slice::from_raw_parts_mut(base, limit) };
                    d = exact_codes(s, &page[placed * 2..words * 2], out, d)?;
                } else if bt.n == BATCH || d - at >= TILE {
                    // SAFETY: as above
                    unsafe { fill_batch::<AVX2>(&bt, &tb) };
                    bt.n = 0;
                }
            } else {
                tr.tail_codes += words;
                // SAFETY: as above
                let out = unsafe { std::slice::from_raw_parts_mut(base, limit) };
                d = exact_codes(s, &page[..words * 2], out, d)?;
            }
            if d - at >= TILE {
                // SAFETY: `at <= d <= limit`: initialized bytes of `dst`, no write live
                let tile = unsafe { std::slice::from_raw_parts(base.add(at), d - at) };
                sum = crc::update_with(sum, tile, k);
                at = d;
            }
            if p == last {
                break;
            }
            p = s.next_page[usize::from(p)];
        }
    }
    if bt.n > 0 {
        // SAFETY: as above
        unsafe { fill_batch::<AVX2>(&bt, &tb) };
    }
    // SAFETY: as above
    let tile = unsafe { std::slice::from_raw_parts(base.add(at), d - at) };
    sum = crc::update_with(sum, tile, k);
    (d == limit).then_some(!sum)
}

/// The shipped exact path on the class tape (`spell_program_page`'s tail loop): each code's
/// word copied exactly, nothing stored past it; bounds-checked
fn exact_codes(s: &CSlot, rest: &[u8], dst: &mut [u8], mut d: usize) -> Option<usize> {
    for pair in rest.chunks_exact(2) {
        let v = isize::from(i16::from_le_bytes([pair[0], pair[1]]));
        let e = s.nl.checked_add_signed(v >> 1)?;
        let len = usize::from(*s.adv.get(e)?);
        let word = if v < 0 {
            let from = *s.src.get(e)? as usize;
            s.long.get(from..from.checked_add(len)?)?
        } else {
            s.cslot.get(e)?.get(..len)?
        };
        dst.get_mut(d..d.checked_add(len)?)?.copy_from_slice(word);
        d += len;
    }
    Some(d)
}

/// The tape value of code `j` (sign-extended)
///
/// # Safety
/// `t + 2j .. t + 2j + 2` is readable
#[inline(always)]
unsafe fn code(t: *const u8, j: usize) -> isize {
    // SAFETY: the caller's
    isize::from(i16::from_le(unsafe { t.add(2 * j).cast::<i16>().read_unaligned() }))
}

/// The true advance of tape value `v` (`adv` entry `v / 2` for even `v`; `PI_STOP` reads the
/// two bytes between entries 0 and 1)
///
/// # Safety
/// `adv0 + v .. adv0 + v + 2` lies in the `adv` table
#[inline(always)]
unsafe fn adv(adv0: *const u8, v: isize) -> usize {
    // SAFETY: the caller's
    usize::from(u16::from_le(unsafe { adv0.offset(v).cast::<u16>().read_unaligned() }))
}

/// One 16 B slot store: the slot of tape value `v` at `p`
///
/// # Safety
/// `slot0 + 8v .. + 16` lies in `cslot`; `p .. p + 16` is writable and disjoint from it
#[inline(always)]
unsafe fn put(p: *mut u8, slot0: *const u8, v: isize) {
    // SAFETY: the caller's
    unsafe { std::ptr::copy_nonoverlapping(slot0.offset(v * 8), p, INLINE) };
}

/// Pass 1, outlined so that its loop keeps every operand in a register (AVX2 encoding)
///
/// # Safety
/// `pass1`'s; the CPU has AVX2
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[inline(never)]
unsafe fn pass1_avx2(
    t: *const u8,
    cnt: usize,
    p: *mut u8,
    gend: *mut u8,
    tb: &Tables,
    cp: *mut *mut u8,
) -> (*mut u8, usize) {
    // SAFETY: the caller's
    unsafe { pass1(t, cnt, p, gend, tb, cp) }
}

/// Pass 1, outlined (portable)
///
/// # Safety
/// `pass1`'s
#[inline(never)]
unsafe fn pass1_portable(
    t: *const u8,
    cnt: usize,
    p: *mut u8,
    gend: *mut u8,
    tb: &Tables,
    cp: *mut *mut u8,
) -> (*mut u8, usize) {
    // SAFETY: the caller's
    unsafe { pass1(t, cnt, p, gend, tb, cp) }
}

/// Pass 1 over one page: places codes `0..cnt` of the class tape `t` from `p`, four at a
/// time, every code's 16 B slot stored at its true offset; a group is placed only if it ends
/// at or before `gend`, so its stores end at or before `gend + 16`. Returns the address after
/// the last placed code and the codes placed (`cnt`, or the first code of the group that
/// failed).
///
/// # Safety
/// - `t` is readable for 512 bytes and its first `cnt <= 256` values are values of the `pi`
///   that built `tb`'s tables (each such value `v` is a class code `2i`, `i` in `-nl..ni`, 0 or
///   `PI_STOP`, so `slot0 + 8v .. + 16` and `adv0 + v .. + 2` lie in `cslot` and `adv`, entries
///   0 and 1 existing for `PI_STOP`);
/// - `p` and `gend` lie in one allocation whose bytes from `p` to `gend + 16` are writable
///   (none when `p > gend`) and disjoint from the tables and `t`;
/// - `cp` is writable for 64 entries.
#[inline(always)]
unsafe fn pass1(
    t: *const u8,
    cnt: usize,
    mut p: *mut u8,
    gend: *mut u8,
    tb: &Tables,
    cp: *mut *mut u8,
) -> (*mut u8, usize) {
    let (s0, a0) = (tb.slot0, tb.adv0);
    let mut j = 0usize;
    macro_rules! group {
        ($j:expr) => {{
            let j = $j;
            // SAFETY: `j + 4 <= cnt <= 256`: inside the page, values of the precondition's `pi`
            let (v0, v1, v2, v3) =
                unsafe { (code(t, j), code(t, j + 1), code(t, j + 2), code(t, j + 3)) };
            // SAFETY: each value's `adv` read lies in the table (the precondition); the
            // addresses are only compared until the group is known to end at or before `gend`
            let (p1, p2, p3, p4) = unsafe {
                let p1 = p.wrapping_add(adv(a0, v0));
                let p2 = p1.wrapping_add(adv(a0, v1));
                let p3 = p2.wrapping_add(adv(a0, v2));
                (p1, p2, p3, p3.wrapping_add(adv(a0, v3)))
            };
            if p4 > gend {
                return (p, j);
            }
            // SAFETY: `p <= p1 <= p2 <= p3 <= p4 <= gend`, so each 16 B store ends at or
            // before `gend + 16`, in the writable range; each slot read lies in `cslot` (the
            // precondition); `j >> 2 < 64` entries of `cp`
            unsafe {
                *cp.add(j >> 2) = p;
                put(p, s0, v0);
                put(p1, s0, v1);
                put(p2, s0, v2);
                put(p3, s0, v3);
            }
            p = p4;
        }};
    }
    while j + 8 <= cnt {
        group!(j);
        group!(j + 4);
        j += 8;
    }
    if j + 4 <= cnt {
        group!(j);
        j += 4;
    }
    if j < cnt {
        // the page's partial last group (1..=3 codes): absent codes read as the dummy (0: a
        // zero-length slot of zeros), whose stores land at the group's end, inside the guard,
        // where the next code's store (or the exact path) writes later
        let r = cnt - j;
        // SAFETY: `j` is a multiple of 4 below `cnt <= 256`, so `j + 2 < 256`: inside the page
        let (v0, w1, w2) = unsafe { (code(t, j), code(t, j + 1), code(t, j + 2)) };
        // a value past `cnt` (stale) is replaced by the dummy
        let v1 = if r > 1 { w1 } else { 0 };
        let v2 = if r > 2 { w2 } else { 0 };
        // SAFETY: `v0` and the kept values are below `cnt` (the precondition), 0 is the dummy
        let (p1, p2, p3) = unsafe {
            let p1 = p.wrapping_add(adv(a0, v0));
            let p2 = p1.wrapping_add(adv(a0, v1));
            (p1, p2, p2.wrapping_add(adv(a0, v2)))
        };
        if p3 > gend {
            return (p, j);
        }
        // SAFETY: as for a whole group, with `p3 <= gend`
        unsafe {
            *cp.add(j >> 2) = p;
            put(p, s0, v0);
            put(p1, s0, v1);
            put(p2, s0, v2);
        }
        p = p3;
    }
    (p, cnt)
}

/// The LONG bits of a mask word whose codes start at `lo`, for a page that placed `placed`
#[inline(always)]
fn keep(placed: usize, lo: usize) -> u64 {
    let r = placed.saturating_sub(lo);
    if r >= 64 {
        !0
    } else {
        (1u64 << r) - 1
    }
}

/// A page's LONG mask (bit `j` = sign of tape value `j`), four words of 64 codes
///
/// # Safety
/// `t` is readable for 512 bytes
#[inline(always)]
unsafe fn long_mask(t: *const u8) -> [u64; 4] {
    let mut m = [0u64; 4];
    for (q, w) in m.iter_mut().enumerate() {
        let mut x = 0u64;
        for b in 0..64 {
            // SAFETY: `64q + b < 256`
            x |= u64::from(unsafe { code(t, 64 * q + b) } < 0) << b;
        }
        *w = x;
    }
    m
}

/// `long_mask` with AVX2: 16 loads, signed packs to bytes, lane fix, byte sign masks
///
/// # Safety
/// `t` is readable for 512 bytes; the CPU has AVX2
#[cfg(target_arch = "x86_64")]
#[inline(always)]
unsafe fn long_mask_avx2(t: *const u8) -> [u64; 4] {
    use std::arch::x86_64::*;
    let mut m = [0u64; 4];
    for (q, w) in m.iter_mut().enumerate() {
        // SAFETY: the four 32-byte loads lie in `t[128q .. 128q + 128]`, inside the page; AVX2
        // is the caller's
        unsafe {
            let b = t.add(128 * q);
            let y0 = _mm256_loadu_si256(b.cast());
            let y1 = _mm256_loadu_si256(b.add(32).cast());
            let y2 = _mm256_loadu_si256(b.add(64).cast());
            let y3 = _mm256_loadu_si256(b.add(96).cast());
            // packs keeps each i16's sign in its i8; the 0xD8 permute restores code order
            let lo = _mm256_permute4x64_epi64::<0xD8>(_mm256_packs_epi16(y0, y1));
            let hi = _mm256_permute4x64_epi64::<0xD8>(_mm256_packs_epi16(y2, y3));
            *w = u64::from(_mm256_movemask_epi8(lo) as u32)
                | (u64::from(_mm256_movemask_epi8(hi) as u32) << 32);
        }
    }
    m
}

/// Pass 2 of a batch, outlined; AVX2 mask and copies when `AVX2`
///
/// # Safety
/// `pass2`'s
#[inline(always)]
unsafe fn fill_batch<const AVX2: bool>(bt: &Batch, tb: &Tables) {
    // SAFETY: the caller's
    #[cfg(target_arch = "x86_64")]
    unsafe {
        if AVX2 {
            pass2_avx2(bt, tb)
        } else {
            pass2_portable(bt, tb)
        }
    }
    #[cfg(not(target_arch = "x86_64"))]
    unsafe {
        pass2_portable(bt, tb)
    }
}

/// # Safety
/// `pass2`'s; the CPU has AVX2
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[inline(never)]
unsafe fn pass2_avx2(bt: &Batch, tb: &Tables) {
    // SAFETY: the caller's
    unsafe { pass2::<true>(bt, tb) }
}

/// # Safety
/// `pass2`'s
#[inline(never)]
unsafe fn pass2_portable(bt: &Batch, tb: &Tables) {
    // SAFETY: the caller's
    unsafe { pass2::<false>(bt, tb) }
}

/// Pass 2: fills the hole of every LONG code the batch's pages placed: the set bits of the
/// pages' masks (cut at what each placed), walked as one loop over the non-zero words.
///
/// # Safety
/// Every page `i < bt.n` was placed by `pass1` with `tb` (its tape `bt.tape[i]`, `bt.placed[i]`
/// codes, checkpoints `bt.cp[i]`), into an output no other access uses now; with `AVX2` the
/// CPU has AVX2.
#[inline(always)]
unsafe fn pass2<const AVX2: bool>(bt: &Batch, tb: &Tables) {
    let mut ws = [0u64; 4 * BATCH];
    let mut wt = [std::ptr::null::<u8>(); 4 * BATCH];
    let mut wc = [std::ptr::null::<*mut u8>(); 4 * BATCH];
    let mut nk = 0usize;
    for i in 0..bt.n {
        let t = bt.tape[i];
        // SAFETY: `t` is a 512-byte page (`pass1`'s precondition); AVX2 is the caller's
        #[cfg(target_arch = "x86_64")]
        let m = if AVX2 {
            unsafe { long_mask_avx2(t) }
        } else {
            unsafe { long_mask(t) }
        };
        #[cfg(not(target_arch = "x86_64"))]
        let m = unsafe { long_mask(t) };
        let placed = bt.placed[i];
        for (q, &mq) in m.iter().enumerate() {
            let w = mq & keep(placed, 64 * q);
            // non-zero words compacted without a branch: `nk <= 4i + q < 16`
            ws[nk] = w;
            // SAFETY: `128q < 512` and `16q < 64`: inside the page and its checkpoints
            wt[nk] = unsafe { t.add(128 * q) };
            wc[nk] = unsafe { bt.cp[i].as_ptr().add(16 * q) };
            nk += usize::from(w != 0);
        }
    }
    if nk == 0 {
        return;
    }
    let mut k = 0usize;
    let mut w = ws[0];
    loop {
        let jl = w.trailing_zeros() as usize;
        w &= w - 1;
        // SAFETY: bit `jl` of word `k` is a placed LONG code of its page (the mask is cut at
        // `placed`), so `fill`'s precondition holds
        unsafe { fill::<AVX2>(wt[k], wc[k], jl, tb) };
        let z = u64::from(w == 0);
        k += z as usize;
        if k == nk {
            break;
        }
        // the next non-zero word when this one is spent, without a branch
        w |= ws[k] & z.wrapping_neg();
    }
}

/// Fills the hole of the LONG code `jl` (0..64) of a 64-code tape chunk `t` whose 16 groups'
/// checkpoints are `cp`: its address is its group's checkpoint plus the advances of the
/// group's codes before it (the group read as one u64, later codes masked to the dummy).
///
/// # Safety
/// Code `jl` of `t` is a LONG code that `pass1` placed with `tb` (so the codes of its group
/// before it are placed values too and `cp[jl / 4]` is written); with `AVX2` the CPU has AVX2.
#[inline(always)]
unsafe fn fill<const AVX2: bool>(t: *const u8, cp: *const *mut u8, jl: usize, tb: &Tables) {
    let g = jl >> 2;
    let sh = 16 * (jl & 3) as u32;
    // SAFETY: the group's 8 bytes lie in the chunk; the masked values are placed values or 0
    // (the dummy), so their `adv` reads lie in the table; `v < 0` is a LONG class code `2i`,
    // `i` in `-nl..0`, so its `adv` and `src` entries exist; `pass1` placed the group only
    // with its end at or before its guard, so `[p, p + len)` lies in the output, and
    // `classify` checked that `[from, from + len)` lies in `long`, with `len > 16`
    unsafe {
        let gw = u64::from_le(t.add(8 * g).cast::<u64>().read_unaligned());
        let v = isize::from((gw >> sh) as u16 as i16);
        let gm = gw & ((1u64 << sh) - 1);
        let before = adv(tb.adv0, isize::from(gm as u16 as i16))
            + adv(tb.adv0, isize::from((gm >> 16) as u16 as i16))
            + adv(tb.adv0, isize::from((gm >> 32) as u16 as i16));
        let p = (*cp.add(g)).add(before);
        let len = adv(tb.adv0, v);
        let from = u32::from_le(tb.src0.offset(2 * v).cast::<u32>().read_unaligned()) as usize;
        copy_hole::<AVX2>(p, tb.long.add(from), len);
    }
}

/// Copies `[16, len)` of a LONG word (`len > 16`) whose first 16 bytes pass 1 stored: three
/// 16 B pieces at `min(16, len - 16)`, `min(32, len - 16)`, `len - 16` up to 64 B; above, the
/// shipped `copy_long_avx2_bl64` 64 B loop and overlapping tail
///
/// # Safety
/// `d .. d + len` is writable, `s .. s + len` readable, disjoint; `len > 16`; with `AVX2` the
/// CPU has AVX2
#[inline(always)]
unsafe fn copy_hole<const AVX2: bool>(d: *mut u8, s: *const u8, len: usize) {
    // SAFETY (all pieces): each lies in `[0, len)` of both words (`len > 16`)
    unsafe {
        if len <= 64 {
            let a = len.min(32) - 16;
            let b = len.min(48) - 16;
            let c = len - 16;
            let x = s.add(a).cast::<[u8; 16]>().read_unaligned();
            let y = s.add(b).cast::<[u8; 16]>().read_unaligned();
            let z = s.add(c).cast::<[u8; 16]>().read_unaligned();
            d.add(a).cast::<[u8; 16]>().write_unaligned(x);
            d.add(b).cast::<[u8; 16]>().write_unaligned(y);
            d.add(c).cast::<[u8; 16]>().write_unaligned(z);
            return;
        }
        #[cfg(target_arch = "x86_64")]
        if AVX2 {
            use std::arch::x86_64::*;
            let mut i = 0usize;
            while i + 64 <= len {
                let v0 = _mm256_loadu_si256(s.add(i).cast());
                let v1 = _mm256_loadu_si256(s.add(i + 32).cast());
                _mm256_storeu_si256(d.add(i).cast(), v0);
                _mm256_storeu_si256(d.add(i + 32).cast(), v1);
                i += 64;
            }
            let t0 = _mm256_loadu_si256(s.add(len - 64).cast());
            let t1 = _mm256_loadu_si256(s.add(len - 32).cast());
            _mm256_storeu_si256(d.add(len - 64).cast(), t0);
            _mm256_storeu_si256(d.add(len - 32).cast(), t1);
            return;
        }
        let mut i = 0usize;
        while i + 64 <= len {
            std::ptr::copy_nonoverlapping(s.add(i), d.add(i), 64);
            i += 64;
        }
        std::ptr::copy_nonoverlapping(s.add(len - 64), d.add(len - 64), 64);
    }
}

// ---- the shipped chase (out_tail_tour.rs `Arena::chase_pages` and its two kernels), line for
// ---- line, with each visit's tape value read from `pi` and the stop found as `tape_stop`

#[inline(always)]
fn page_start(n: usize, page_id: u16, page_bytes: usize) -> usize {
    n - (usize::from(page_id) + 1) * page_bytes
}

#[inline(always)]
fn write_u16_slice_le(dst: &mut [u8], src: &[u16]) {
    debug_assert_eq!(dst.len(), src.len() * 2);
    for (chunk, &val) in dst.chunks_exact_mut(2).zip(src.iter()) {
        let b = val.to_le_bytes();
        chunk[0] = b[0];
        chunk[1] = b[1];
    }
}

#[inline(always)]
fn write_u16_quantum32_fast(dst: &mut [u8; 64], src: &[u16; QUANTUM]) {
    #[cfg(target_endian = "little")]
    {
        // SAFETY: `src` is 32 initialized `u16`s (64 bytes) in little-endian layout, `dst` is
        // `[u8; 64]`, and `src` (`&`) is disjoint from `dst` (`&mut`).
        unsafe {
            std::ptr::copy_nonoverlapping(src.as_ptr() as *const u8, dst.as_mut_ptr(), 64);
        }
    }
    #[cfg(not(target_endian = "little"))]
    {
        write_u16_slice_le(dst, src);
    }
}

#[inline(always)]
fn trace_cycle(follower: &[usize; N]) -> Option<[usize; N]> {
    let mut path = [0usize; N];
    let mut visited = [false; N];
    let mut part = 0usize;
    for x in &mut path {
        if *visited.get(part)? {
            return None;
        }
        visited[part] = true;
        *x = part;
        part = follower[part];
    }
    (part == 0).then_some(path)
}

/// `Arena::chase_pages` with `pi` (`next_page` the arena's); `generic` (a test hook) takes the
/// generic chase for every `bits`
#[allow(clippy::too_many_arguments)]
fn chase_pages(
    next_page: &mut Vec<u16>,
    links: &mut [u32],
    root: u32,
    bits: u32,
    stop: u32,
    n: usize,
    max_pages: usize,
    out: &mut [u8],
    pi: &[u16],
    tape_stop: u16,
    generic: bool,
) -> Option<Phase1Setup> {
    let m = links.len();
    if pi.len() != PI_LEN {
        return None;
    }
    next_page.clear();
    let at: [usize; N] = std::array::from_fn(|i| (root as usize + i * m / N) % m);
    let initial: [u32; N] = std::array::from_fn(|i| {
        let a = at[i];
        std::mem::replace(&mut links[a], (stop << bits) | a as u32)
    });
    let mut seg_head = [NONE_PAGE; N];
    let mut seg_tail = [NONE_PAGE; N];
    let mut seg_tail_len = [0u16; N];
    // SAFETY: `Kernel::finish` wired all `m` entries of `links` with target ranks in
    // `0..m` from `OutQ16`, and the `N` anchor sentinels placed above have target `a < m`.
    // Thus every `(e & mask) < m` in `links` and `initial`. A deferred program's dictionary
    // edits (`interval_rle::edited_length`) change only the code half `e >> bits` of a link,
    // never `e & mask`, so the same holds there; every caller has checked `1 <= bits <= 20`
    // and `m <= 1 << bits`. (CSP) `pi.len() == PI_LEN == 1 << 16` (checked above) covers every
    // index the kernels read: `x >> BITS < 1 << 15` for BITS 17 and 18, `& 0xFFFF` otherwise.
    let phase1 = unsafe {
        #[cfg(feature = "chase-wide-const-bits")]
        {
            match bits {
                17 if !generic => run_out_u16_const_bits::<17, 12>(
                    next_page,
                    links,
                    &initial,
                    root,
                    stop,
                    n,
                    max_pages,
                    out,
                    &mut seg_head,
                    &mut seg_tail,
                    &mut seg_tail_len,
                    pi,
                    tape_stop,
                ),
                18 if !generic => run_out_u16_const_bits::<18, 12>(
                    next_page,
                    links,
                    &initial,
                    root,
                    stop,
                    n,
                    max_pages,
                    out,
                    &mut seg_head,
                    &mut seg_tail,
                    &mut seg_tail_len,
                    pi,
                    tape_stop,
                ),
                _ => run_out_u16_v2_fast(
                    next_page,
                    links,
                    &initial,
                    root,
                    bits,
                    stop,
                    n,
                    max_pages,
                    out,
                    &mut seg_head,
                    &mut seg_tail,
                    &mut seg_tail_len,
                    pi,
                    tape_stop,
                ),
            }
        }
        #[cfg(not(feature = "chase-wide-const-bits"))]
        {
            let _ = generic;
            run_out_u16_v2_fast(
                next_page,
                links,
                &initial,
                root,
                bits,
                stop,
                n,
                max_pages,
                out,
                &mut seg_head,
                &mut seg_tail,
                &mut seg_tail_len,
                pi,
                tape_stop,
            )
        }
    };
    for (a, e) in at.into_iter().zip(initial) {
        links[a] = e;
    }
    let (path, num_pages) = phase1?;
    Some((path, num_pages, seg_head, seg_tail, seg_tail_len))
}

/// `Arena::run_out_u16_v2_fast` with `pi`
///
/// # Safety (B5)
/// Every entry `e` in `links` and `initial` must satisfy `((e & ((1 << bits) - 1)) as usize) <
/// links.len()`; `pi.len() == 1 << 16`.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
unsafe fn run_out_u16_v2_fast(
    next_page: &mut Vec<u16>,
    links: &[u32],
    initial: &[u32; N],
    root: u32,
    bits: u32,
    stop: u32,
    n: usize,
    max_pages: usize,
    out: &mut [u8],
    seg_head: &mut [u16; N],
    seg_tail: &mut [u16; N],
    seg_tail_len: &mut [u16; N],
    pi: &[u16],
    tape_stop: u16,
) -> Option<([usize; N], usize)> {
    let mask = (1u32 << bits) - 1;
    let m = links.len();
    debug_assert!(links.iter().all(|&e| ((e & mask) as usize) < m));
    debug_assert!(initial.iter().all(|&e| ((e & mask) as usize) < m));
    debug_assert_eq!(pi.len(), PI_LEN);
    let links_ptr = links.as_ptr();
    let pi_ptr = pi.as_ptr();
    let mut follower = [N; N];
    let mut owner: [usize; LANES] = std::array::from_fn(|k| k);
    let mut state: [u32; LANES] = std::array::from_fn(|k| initial[k]);
    let mut batch = [[0u16; QUANTUM]; LANES];
    let mut next = LANES;
    let mut complete = 0;
    let mut taken = 0;
    let mut num_pages = 0usize;

    while complete < N {
        #[allow(clippy::needless_range_loop)]
        for step in 0..QUANTUM {
            for lane in 0..LANES {
                let x = state[lane];
                // SAFETY: `(x >> bits) & 0xFFFF < 1 << 16 == pi.len()`
                batch[lane][step] = unsafe { *pi_ptr.add(((x >> bits) & 0xFFFF) as usize) };
                let idx = (x & mask) as usize;
                debug_assert!(idx < m);
                // SAFETY: the precondition: `idx < m`
                state[lane] = unsafe { *links_ptr.add(idx) };
            }
        }
        for lane in 0..LANES {
            let part = owner[lane];
            if part == N {
                continue;
            }
            let done = (state[lane] >> bits) == stop;
            let len = if done {
                batch[lane]
                    .iter()
                    .position(|&x| x == tape_stop)
                    .unwrap_or(QUANTUM)
            } else {
                QUANTUM
            };
            taken += len;
            if taken > m || len == 0 {
                return None;
            }
            let mut tpage = seg_tail[part];
            let mut tlen = usize::from(seg_tail_len[part]);
            if tpage == NONE_PAGE || tlen == PAGE_CODES {
                if num_pages >= max_pages {
                    return None;
                }
                let p = num_pages as u16;
                num_pages += 1;
                next_page.push(NONE_PAGE);
                if tpage == NONE_PAGE {
                    seg_head[part] = p;
                } else {
                    next_page[usize::from(tpage)] = p;
                }
                seg_tail[part] = p;
                tpage = p;
                tlen = 0;
            }
            let base = page_start(n, tpage, U16_PAGE_BYTES) + tlen * 2;
            if len == QUANTUM {
                write_u16_quantum32_fast(
                    (&mut out[base..base + 64]).try_into().unwrap(),
                    &batch[lane],
                );
            } else {
                write_u16_slice_le(&mut out[base..base + len * 2], &batch[lane][..len]);
            }
            seg_tail_len[part] = (tlen + len) as u16;

            if done {
                let x = (state[lane] & mask) as usize;
                let offset = (x + m - root as usize) % m;
                let id = (offset * N).div_ceil(m);
                if id >= N || id * m / N != offset {
                    return None;
                }
                follower[part] = id;
                complete += 1;
                if next < N {
                    owner[lane] = next;
                    state[lane] = initial[next];
                    next += 1;
                } else {
                    owner[lane] = N;
                }
            }
        }
    }
    if taken != m {
        return None;
    }
    let path = trace_cycle(&follower)?;
    Some((path, num_pages))
}

/// `Arena::run_out_u16_const_bits` (Rank 7b, `L` lanes, `const BITS`) with `pi`
///
/// # Safety (B5)
/// Same preconditions as `run_out_u16_v2_fast`: every entry `e` in `links` and `initial` must
/// satisfy `((e & ((1 << BITS) - 1)) as usize) < links.len()`, `L <= N`, `pi.len() == 1 << 16`
/// and `BITS >= 16`.
#[cfg(feature = "chase-wide-const-bits")]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
unsafe fn run_out_u16_const_bits<const BITS: u32, const L: usize>(
    next_page: &mut Vec<u16>,
    links: &[u32],
    initial: &[u32; N],
    root: u32,
    stop: u32,
    n: usize,
    max_pages: usize,
    out: &mut [u8],
    seg_head: &mut [u16; N],
    seg_tail: &mut [u16; N],
    seg_tail_len: &mut [u16; N],
    pi: &[u16],
    tape_stop: u16,
) -> Option<([usize; N], usize)> {
    const { assert!(L > 0 && L <= N && BITS >= 16) };
    let mask: u32 = (1u32 << BITS) - 1;
    let m = links.len();
    debug_assert!(links.iter().all(|&e| ((e & mask) as usize) < m));
    debug_assert!(initial.iter().all(|&e| ((e & mask) as usize) < m));
    debug_assert_eq!(pi.len(), PI_LEN);
    let links_ptr = links.as_ptr();
    let pi_ptr = pi.as_ptr();
    let mut follower = [N; N];
    let mut owner: [usize; L] = std::array::from_fn(|k| k);
    let mut state: [u32; L] = std::array::from_fn(|k| initial[k]);
    let mut batch = [[0u16; QUANTUM]; L];
    let mut next = L;
    let mut complete = 0;
    let mut taken = 0;
    let mut num_pages = 0usize;

    while complete < N {
        // SAFETY: an assembler alignment directive (no instruction, memory or flag effect)
        #[cfg(all(target_arch = "x86_64", not(miri)))]
        unsafe {
            core::arch::asm!(".p2align 6", options(nomem, nostack, preserves_flags))
        };

        #[allow(clippy::needless_range_loop)]
        for step in 0..QUANTUM {
            for lane in 0..L {
                let x = state[lane];
                // SAFETY: `x >> BITS < 1 << (32 - BITS) <= 1 << 16 == pi.len()`
                batch[lane][step] = unsafe { *pi_ptr.add((x >> BITS) as usize) };
                let idx = (x & mask) as usize;
                debug_assert!(idx < m);
                // SAFETY: the precondition: `idx < m`
                state[lane] = unsafe { *links_ptr.add(idx) };
            }
        }
        for lane in 0..L {
            let part = owner[lane];
            if part == N {
                continue;
            }
            let done = (state[lane] >> BITS) == stop;
            let len = if done {
                batch[lane]
                    .iter()
                    .position(|&x| x == tape_stop)
                    .unwrap_or(QUANTUM)
            } else {
                QUANTUM
            };
            taken += len;
            if taken > m || len == 0 {
                return None;
            }
            let mut tpage = seg_tail[part];
            let mut tlen = usize::from(seg_tail_len[part]);
            if tpage == NONE_PAGE || tlen == PAGE_CODES {
                if num_pages >= max_pages {
                    return None;
                }
                let p = num_pages as u16;
                num_pages += 1;
                next_page.push(NONE_PAGE);
                if tpage == NONE_PAGE {
                    seg_head[part] = p;
                } else {
                    next_page[usize::from(tpage)] = p;
                }
                seg_tail[part] = p;
                tpage = p;
                tlen = 0;
            }
            let base = page_start(n, tpage, U16_PAGE_BYTES) + tlen * 2;
            if len == QUANTUM {
                write_u16_quantum32_fast(
                    (&mut out[base..base + 64]).try_into().unwrap(),
                    &batch[lane],
                );
            } else {
                write_u16_slice_le(&mut out[base..base + len * 2], &batch[lane][..len]);
            }
            seg_tail_len[part] = (tlen + len) as u16;

            if done {
                let x = (state[lane] & mask) as usize;
                let offset = (x + m - root as usize) % m;
                let id = (offset * N).div_ceil(m);
                if id >= N || id * m / N != offset {
                    return None;
                }
                follower[part] = id;
                complete += 1;
                if next < N {
                    owner[lane] = next;
                    state[lane] = initial[next];
                    next += 1;
                } else {
                    owner[lane] = N;
                }
            }
        }
    }
    if taken != m {
        return None;
    }
    let path = trace_cycle(&follower)?;
    Some((path, num_pages))
}
'''


def once(path: Path, old: str, new: str) -> None:
    text = path.read_text()
    if text.count(old) != 1:
        sys.exit(f"{path}: {text.count(old)} matches for {old[:80]!r}")
    path.write_text(text.replace(old, new))


def main() -> None:
    out = Path(sys.argv[1]).resolve()
    if hashlib.sha256(SOURCE.encode()).hexdigest() != SOURCE_SHA256:
        sys.exit("cand_kernel.py: SOURCE does not match SOURCE_SHA256")
    c = out / "src" / "open" / "hole_replay" / "candidate.rs"
    if c.read_text() != TEMPLATE:
        sys.exit(f"{c}: not the harness template (apply kernel_patch.py first, once)")
    once(c, TEMPLATE, SOURCE)


if __name__ == "__main__":
    main()
