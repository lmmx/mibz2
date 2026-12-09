#![deny(unsafe_op_in_unsafe_fn)]

//! Standalone probe for in-place slot-chain splicing during same-winner phases in W16 Cells
//! (`grothendieckian-synthesis--cells-phase-chain-splice`, pinned to `5a0146ee`).
//!
//! Mirrors `src/cells.rs`, `src/cells_lazy.rs`, `src/cells_lazy_induce.rs`, and `src/cells_owned.rs`
//! verbatim as the control arms, and compares against in-place phase chain splicing without
//! touching any production file in `src/`.

const SLOT: usize = 20;
const BSLOT: usize = 8;
const FAR: usize = 12;
const NEAR: usize = 6;
const PAD: usize = 4096;
const BPAD: usize = 128;
const MARK: u32 = 1 << 31;
const SHIFT: usize = 1;
const SMALL: u32 = 16;
const BYTES: u32 = 16;
const NIL: u32 = u32::MAX;
const GAP: usize = if cfg!(any(miri, debug_assertions)) {
    64
} else {
    0
};

const TAG: u32 = 1 << 31;
const ROW: u32 = 1 << 30;
const LEN_BITS: u32 = 22;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Density,
    Sparse,
    Floor,
    Budget,
    Invalid,
}

#[derive(Clone, Copy, Default)]
struct Layout {
    tops: usize,
    bots: usize,
    arena: usize,
    rules: usize,
    ends: [usize; 4],
}

#[derive(Clone, Copy)]
struct Lazy {
    tby: usize,
    bend: usize,
    nt: [u32; 256],
    peak: usize,
}

impl Default for Lazy {
    fn default() -> Self {
        Self {
            tby: 0,
            bend: 0,
            nt: [0; 256],
            peak: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct EagerCensus {
    pub letters: u64,
    pub cells: u64,
    pub rules: u64,
    pub small_words: u64,
    pub equal_cuts: u64,
    pub top_phases_ge2: u64,
    pub bot_phases_ge2: u64,
    pub top_interior_cuts: u64,
    pub bot_interior_cuts: u64,
    pub top_alias_breaks: u64,
    pub bot_alias_breaks: u64,
    pub loser1_stale_top: u64,
    pub loser1_stale_bot: u64,
    pub max_phase_len: u64,
    /// Phase length histogram: [k==1, 2..=3, 4..=7, 8..=31, k>=32]
    pub phase_hist: [u64; 5],
    /// Consecutive same-loser inline (len <= 16, unmarked) hits inside phases (physical descriptor eq)
    pub phys_inline_hits: u64,
    /// Consecutive same-loser inline (len <= 16, unmarked) hits by exact byte content
    pub val_inline_hits: u64,
    /// Consecutive same-loser long (len > 16 or marked) hits by physical descriptor eq
    pub phys_long_hits: u64,
    /// Arena bytes saved by physical inline hits
    pub phys_inline_bytes_saved: u64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct LazyCensus {
    pub cells: u64,
    pub top_interior_total: u64,
    pub top_interior_slot: u64,
    pub top_interior_stream: u64,
    pub top_interior_slot_to_slot: u64,
    pub bot_interior_total: u64,
    pub bot_interior_slot: u64,
    pub bot_interior_stream: u64,
    pub bot_interior_slot_to_slot: u64,
    pub top_alias_breaks: u64,
    pub bot_alias_breaks: u64,
}

#[inline(always)]
fn prefetch(p: *const u8) {
    #[cfg(all(target_arch = "x86_64", not(miri)))]
    // SAFETY: prefetch is only a non-faulting hint; no pointed-to value is accessed.
    unsafe {
        core::arch::x86_64::_mm_prefetch(p.cast(), core::arch::x86_64::_MM_HINT_T0);
    }
    let _ = p;
}

#[inline(always)]
unsafe fn rd64(base: *const u8, at: usize) -> u64 {
    // SAFETY: caller supplies an initialized in-bounds integer field.
    unsafe { (base.add(at) as *const u64).read_unaligned() }
}

#[inline(always)]
unsafe fn rd32(base: *const u8, at: usize) -> u32 {
    // SAFETY: caller supplies an initialized in-bounds integer field.
    unsafe { (base.add(at) as *const u32).read_unaligned() }
}

#[inline(always)]
unsafe fn wr64(base: *mut u8, at: usize, v: u64) {
    // SAFETY: caller supplies an in-bounds integer field.
    unsafe { (base.add(at) as *mut u64).write_unaligned(v) }
}

#[inline(always)]
unsafe fn wr32(base: *mut u8, at: usize, v: u32) {
    // SAFETY: caller supplies an in-bounds integer field.
    unsafe { (base.add(at) as *mut u32).write_unaligned(v) }
}

#[inline(always)]
unsafe fn rd_other(base: *const u8, slot: usize) -> usize {
    // SAFETY: caller supplies an initialized in-bounds top slot.
    unsafe { rd32(base, slot + 16) as usize }
}

#[inline(always)]
unsafe fn wr_other(base: *mut u8, slot: usize, other: usize) {
    debug_assert!(other < u32::MAX as usize);
    // SAFETY: caller supplies an in-bounds top slot.
    unsafe { wr32(base, slot + 16, other as u32) }
}

#[inline(always)]
unsafe fn rd_bottom(base: *const u8, slot: usize) -> (usize, usize) {
    // SAFETY: caller supplies an initialized in-bounds bottom slot.
    let v = unsafe { rd64(base, slot) };
    (v as u32 as usize, (v >> 32) as usize)
}

#[inline(always)]
unsafe fn copy16(dst: *mut u8, src: *const u8) {
    // SAFETY: caller provides 16 initialized readable/writable bytes.
    unsafe {
        dst.cast::<[u8; 16]>()
            .write_unaligned(src.cast::<[u8; 16]>().read_unaligned());
    }
}

#[inline(always)]
unsafe fn rd128(src: *const u8) -> [u8; 16] {
    // SAFETY: caller provides 16 initialized readable bytes.
    unsafe { src.cast::<[u8; 16]>().read_unaligned() }
}

#[inline(always)]
unsafe fn wr128(dst: *mut u8, val: [u8; 16]) {
    // SAFETY: caller provides 16 writable bytes.
    unsafe { dst.cast::<[u8; 16]>().write_unaligned(val) }
}

#[inline(always)]
unsafe fn copy_small(dst: *mut u8, src: *const u8, len: usize) {
    // SAFETY: caller provides len initialized bytes in distinct allocations.
    unsafe {
        core::ptr::copy_nonoverlapping(src, dst, len);
    }
}

#[inline(always)]
unsafe fn copy_long(dst: *mut u8, src: *const u8, len: usize) {
    // SAFETY: caller provides len initialized bytes of output on each side.
    unsafe {
        core::ptr::copy(src, dst, len);
    }
}

#[derive(Default)]
pub struct ProbeKernel {
    buf: Vec<u8>,
    lay: Layout,
    rule_end: usize,
    arena_end: usize,
    letters: usize,
    lz: Lazy,
    pos: Vec<u32>,
}

impl ProbeKernel {
    pub fn rule_bytes(&self) -> &[u8] {
        &self.buf[self.lay.rules..self.rule_end]
    }

    pub fn arena_bytes(&self) -> &[u8] {
        let start = self.lay.arena + BYTES as usize + 256 + 16;
        &self.buf[start..self.arena_end]
    }

    pub fn letters(&self) -> usize {
        self.letters
    }

    /// Verbatim `slots` from `src/cells.rs`.
    #[inline(never)]
    pub fn slots(
        &mut self,
        n: usize,
        recs: &[u16],
        p: u32,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(), Refusal> {
        if n == 0 || n >= 1 << 24 || p as usize >= n {
            return Err(Refusal::Invalid);
        }
        let mut cnt = [0u32; 257];
        let (mut prev, mut row, mut start) = (256usize, 0u32, 0u32);
        let (mut at, mut at_start) = (0usize, 0u32);
        let mut empty = false;
        for (i, &rec) in recs.iter().enumerate() {
            let (c, len) = ((rec >> 8) as usize, (rec & 0xFF) as u32);
            if c != prev {
                cnt[c + 1] += 1;
                start = row;
            }
            prev = c;
            if p.wrapping_sub(row) < len {
                (at, at_start) = (i, start);
            }
            empty |= len == 0 || len > 127;
            row = row.checked_add(len).ok_or(Refusal::Invalid)?;
        }
        if row as usize != n || empty {
            return Err(Refusal::Invalid);
        }
        let cz = (recs[at] >> 8) as usize;
        let (mut ia, mut ib) = (at, at + 1);
        while ia > 0 && (recs[ia - 1] >> 8) as usize == cz {
            ia -= 1;
        }
        while ib < recs.len() && (recs[ib] >> 8) as usize == cz {
            ib += 1;
        }
        let total: u32 = recs[ia..ib].iter().map(|&x| (x & 0xFF) as u32).sum();
        let off = p - at_start;
        cnt[cz + 1] += (off > 0) as u32 + (total - off > 1) as u32;
        let letters = cnt.iter().map(|&v| v as usize).sum::<usize>();
        let cap = letters * SLOT;
        let bcap = letters * BSLOT;
        let tops = PAD;
        let bots = BPAD;
        let arena = tops + cap + GAP;
        let rules = arena + BYTES as usize + 256 + 16 + 16 * budget + 32 + GAP;
        let allocation = rules + 16 * budget + 16 + GAP;
        if allocation >= u32::MAX as usize {
            return Err(Refusal::Invalid);
        }
        if letters - 1 > budget {
            return Err(Refusal::Floor);
        }
        let lay = Layout {
            tops,
            bots,
            arena,
            rules,
            ends: [tops + cap, bots + bcap, rules - GAP, allocation - GAP],
        };
        if self.buf.len() < allocation {
            self.buf = Vec::new();
            self.buf = vec![0; allocation];
        }
        if out.len() < bots + bcap + GAP {
            out.resize(bots + bcap + GAP, 0);
        }
        self.lay = lay;
        self.letters = letters;
        for b in 0..256 {
            self.buf[arena + BYTES as usize + b] = b as u8;
        }
        for k in 0..256 {
            cnt[k + 1] += cnt[k];
            cnt[k] = (lay.bots + cnt[k] as usize * BSLOT) as u32;
        }
        let base = self.buf.as_mut_ptr();
        let bb = out.as_mut_ptr();
        let first = lay.arena as u64 + BYTES as u64;
        let mut t = PAD;
        // SAFETY: `letters` fits inside [tops, tops+cap) and [bots, bots+bcap).
        unsafe {
            macro_rules! letter {
                ($lam:expr, $c:expr) => {{
                    let (lam, c): (u64, usize) = ($lam as u64, $c);
                    let k = *cnt.get_unchecked(c) as usize;
                    *cnt.get_unchecked_mut(c) = (k + BSLOT) as u32;
                    let lw = 1 | (first + c as u64) << 32;
                    wr64(base, t, t.wrapping_sub(SLOT) as u32 as u64 | lam << 32);
                    wr64(base, t + 8, lw);
                    wr_other(base, t, k);
                    wr64(
                        bb,
                        k,
                        k.wrapping_sub(BSLOT) as u32 as u64 | (t as u64) << 32,
                    );
                    t += SLOT;
                }};
            }
            let nrec = recs.len();
            let mut i = 0;
            while i < nrec {
                if i == ia {
                    if off > 0 {
                        letter!(off, cz);
                    }
                    let tz = t;
                    letter!(1u32, cz);
                    wr32(base, tz + 8, 1 | MARK);
                    if total - off > 1 {
                        letter!(total - off - 1, cz);
                    }
                    i = ib;
                    continue;
                }
                let rec = *recs.get_unchecked(i);
                let c = (rec >> 8) as usize;
                let mut lam = (rec & 0xFF) as u32;
                i += 1;
                while i < nrec && (*recs.get_unchecked(i) >> 8) as usize == c {
                    lam += (*recs.get_unchecked(i) & 0xFF) as u32;
                    i += 1;
                }
                letter!(lam, c);
            }
            wr32(base, PAD, PAD as u32);
            wr32(bb, lay.bots, lay.bots as u32);
        }
        Ok(())
    }

    /// Arm 0: Verbatim `induce_cells` from `src/cells.rs`.
    #[inline(never)]
    pub fn induce_cells_control(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        const M: u64 = 0xFFFF_FFFF;
        let rr = self.letters;
        let lay = self.lay;
        if rr == 0 || self.buf.len() < lay.rules + 16 || out.len() < lay.ends[1] + GAP {
            return Err(Refusal::Invalid);
        }
        let base = self.buf.as_mut_ptr();
        let bb = out.as_mut_ptr();
        // SAFETY: `slots` sized all regions for `budget` cells and laid out all `rr` slots.
        unsafe {
            let mut top = lay.arena + BYTES as usize + 256 + 16;
            let mut rp = lay.rules;
            let (ft0, fb0) = (lay.tops + rr * SLOT, lay.bots + rr * BSLOT);
            let mut cells = 0usize;
            let (mut na, mut nb);
            let (mut ra, mut rb);
            let (mut aw, mut bw);
            let (mut bs, mut ts);
            let (mut sa, mut sb) = (ft0 - SLOT, fb0 - BSLOT);
            let (mut fa, mut fb);
            macro_rules! ahead {
                ($s:expr) => {{
                    let far = $s - FAR * SLOT;
                    prefetch(bb.wrapping_add(rd32(base, far + 16) as usize));
                    prefetch(base.wrapping_add(rd32(base, far + 12) as usize));
                }};
            }
            let last_top = ft0 - SLOT;
            macro_rules! ahead_bottom {
                ($s:expr) => {{
                    let far = $s - FAR * BSLOT;
                    prefetch(base.wrapping_add(rd32(bb, far + 4) as usize));
                    let near = (rd32(bb, $s - NEAR * BSLOT + 4) as usize).min(last_top);
                    prefetch(base.wrapping_add(rd32(base, near + 12) as usize));
                }};
            }
            'fresh: loop {
                na = rd32(base, sa) as usize;
                ra = rd32(base, sa + 4) as u64;
                aw = rd64(base, sa + 8);
                bs = rd_other(base, sa);
                (nb, ts) = rd_bottom(bb, sb);
                rb = rd32(base, ts + 4) as u64;
                bw = rd64(base, ts + 8);
                (fa, fb) = (sa, sb);

                ahead!(sa);
                ahead_bottom!(sb);
                if bs == sb {
                    if aw as u32 & MARK != 0 {
                        if top + 32 > lay.ends[2] || rp + 16 > lay.ends[3] {
                            return Err(Refusal::Invalid);
                        }
                        self.arena_end = top;
                        self.rule_end = rp;
                        return Ok(((aw >> 32) as u32, aw as u32, cells));
                    }
                    (sa, sb) = (na, nb);
                    continue 'fresh;
                }
                loop {
                    if cells == budget {
                        return Err(Refusal::Budget);
                    }
                    cells += 1;
                    let (la, lb) = (aw & M, bw & M);
                    let len = la + lb;
                    let small = len <= SMALL as u64;
                    if small {
                        copy16(base.add(top), base.add((aw >> 32) as usize));
                        copy16(
                            base.add(top + la.min(16) as usize),
                            base.add((bw >> 32) as usize),
                        );
                    } else {
                        wr64(base, rp, aw);
                        wr64(base, rp + 8, bw);
                    }
                    let word = if small { top } else { rp };
                    top += if small { len as usize } else { 0 };
                    rp += if small { 0 } else { 16 };
                    let cw = len | (word as u64) << 32;
                    if ra == rb {
                        wr32(base, ts + 4, ra as u32);
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        wr32(bb, bs + 4, ts as u32);
                        (sa, sb) = (na, nb);
                        continue 'fresh;
                    } else if ra > rb {
                        debug_assert!(fb != bs && fb != nb);
                        wr32(base, ts + 4, rb as u32);
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        wr32(bb, fb, rd32(bb, bs));
                        wr64(bb, bs, fb as u64 | (ts as u64) << 32);
                        bs = fb;
                        ra -= rb;
                        let s = nb;
                        fb = s;
                        ahead_bottom!(s);
                        (nb, ts) = rd_bottom(bb, s);
                        rb = rd32(base, ts + 4) as u64;
                        bw = rd64(base, ts + 8);
                    } else {
                        debug_assert!(fa != ts && fa != na);
                        wr32(bb, bs + 4, ts as u32);
                        wr32(base, fa, rd32(base, ts));
                        wr32(base, ts, fa as u32);
                        wr32(base, ts + 4, ra as u32);
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        ts = fa;
                        rb -= ra;
                        let s = na;
                        fa = s;
                        ahead!(s);
                        na = rd32(base, s) as usize;
                        ra = rd32(base, s + 4) as u64;
                        aw = rd64(base, s + 8);
                        bs = rd_other(base, s);
                    }
                }
            }
        }
    }

    /// Arm 1: In-place slot-chain splicing for non-aliasing same-winner phases (`ra > rb` and
    /// `rb > ra`). Emits bit-for-bit identical arena bytes and rule records to `induce_cells_control`
    /// and preserves `write_owned` unchanged.
    #[inline(never)]
    pub fn induce_cells_splice_geo(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        const M: u64 = 0xFFFF_FFFF;
        let rr = self.letters;
        let lay = self.lay;
        if rr == 0 || self.buf.len() < lay.rules + 16 || out.len() < lay.ends[1] + GAP {
            return Err(Refusal::Invalid);
        }
        let base = self.buf.as_mut_ptr();
        let bb = out.as_mut_ptr();
        // SAFETY: Identical region bounds to `induce_cells_control`. In-place chain splicing
        // preserves the top/bottom singly-linked order and bijection invariants whenever no
        // interior loser slot aliases the winner's opposite-order slot (`nb != bs0` in `ra > rb`;
        // `na != ts0` in `rb > ra`), and commits the chain before reading an aliased slot.
        unsafe {
            let mut top = lay.arena + BYTES as usize + 256 + 16;
            let mut rp = lay.rules;
            let (ft0, fb0) = (lay.tops + rr * SLOT, lay.bots + rr * BSLOT);
            let mut cells = 0usize;
            let (mut na, mut nb);
            let (mut ra, mut rb);
            let (mut aw, mut bw);
            let (mut bs, mut ts);
            let (mut sa, mut sb) = (ft0 - SLOT, fb0 - BSLOT);
            let (mut fa, mut fb);
            macro_rules! ahead {
                ($s:expr) => {{
                    let far = $s - FAR * SLOT;
                    prefetch(bb.wrapping_add(rd32(base, far + 16) as usize));
                    prefetch(base.wrapping_add(rd32(base, far + 12) as usize));
                }};
            }
            macro_rules! ahead_top_word_only {
                ($s:expr) => {{
                    let far = $s - FAR * SLOT;
                    prefetch(base.wrapping_add(rd32(base, far + 12) as usize));
                }};
            }
            let last_top = ft0 - SLOT;
            macro_rules! ahead_bottom {
                ($s:expr) => {{
                    let far = $s - FAR * BSLOT;
                    prefetch(base.wrapping_add(rd32(bb, far + 4) as usize));
                    let near = (rd32(bb, $s - NEAR * BSLOT + 4) as usize).min(last_top);
                    prefetch(base.wrapping_add(rd32(base, near + 12) as usize));
                }};
            }
            macro_rules! make_word {
                ($a:expr, $b:expr) => {{
                    if cells == budget {
                        return Err(Refusal::Budget);
                    }
                    cells += 1;
                    let (la, lb) = ($a & M, $b & M);
                    let len = la + lb;
                    let small = len <= SMALL as u64;
                    if small {
                        copy16(base.add(top), base.add(($a >> 32) as usize));
                        copy16(
                            base.add(top + la.min(16) as usize),
                            base.add(($b >> 32) as usize),
                        );
                    } else {
                        wr64(base, rp, $a);
                        wr64(base, rp + 8, $b);
                    }
                    let word = if small { top } else { rp };
                    top += if small { len as usize } else { 0 };
                    rp += if small { 0 } else { 16 };
                    len | (word as u64) << 32
                }};
            }
            'fresh: loop {
                na = rd32(base, sa) as usize;
                ra = rd32(base, sa + 4) as u64;
                aw = rd64(base, sa + 8);
                bs = rd_other(base, sa);
                (nb, ts) = rd_bottom(bb, sb);
                rb = rd32(base, ts + 4) as u64;
                bw = rd64(base, ts + 8);
                (fa, fb) = (sa, sb);

                ahead!(sa);
                ahead_bottom!(sb);
                if bs == sb {
                    if aw as u32 & MARK != 0 {
                        if top + 32 > lay.ends[2] || rp + 16 > lay.ends[3] {
                            return Err(Refusal::Invalid);
                        }
                        self.arena_end = top;
                        self.rule_end = rp;
                        return Ok(((aw >> 32) as u32, aw as u32, cells));
                    }
                    (sa, sb) = (na, nb);
                    continue 'fresh;
                }
                loop {
                    if ra == rb {
                        let cw = make_word!(aw, bw);
                        wr32(base, ts + 4, ra as u32);
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        wr32(bb, bs + 4, ts as u32);
                        (sa, sb) = (na, nb);
                        continue 'fresh;
                    } else if ra > rb {
                        // Top-winner phase: A (bs0) beats loser 1 (fb1, ts1) and possibly
                        // interior losers 2..k in place.
                        debug_assert!(fb != bs && fb != nb);
                        let bs0 = bs;
                        let fb1 = fb;
                        let p_bs = rd32(bb, bs0);
                        let cw1 = make_word!(aw, bw);
                        // Loser 1 MUST write width + word + other (it may have survived an
                        // immediately preceding rb > ra phase with stale ts1+4 / ts1.other).
                        wr32(base, ts + 4, rb as u32);
                        wr64(base, ts + 8, cw1);
                        wr_other(base, ts, bs0);
                        ra -= rb;

                        let s = nb;
                        if s == bs0 {
                            // Exact aliasing boundary at k = 1: commit before reading bs0.
                            wr32(bb, fb1, p_bs);
                            wr64(bb, bs0, fb1 as u64 | (ts as u64) << 32);
                            bs = fb1;
                            fb = s;
                            ahead_bottom!(s);
                            (nb, ts) = rd_bottom(bb, s);
                            rb = rd32(base, ts + 4) as u64;
                            bw = rd64(base, ts + 8);
                            continue;
                        }
                        ahead_bottom!(s);
                        let (mut cur_nb, mut cur_ts) = rd_bottom(bb, s);
                        let mut cur_rb = rd32(base, cur_ts + 4) as u64;
                        let mut cur_bw = rd64(base, cur_ts + 8);
                        if ra <= cur_rb {
                            // Phase length k = 1: commit as scalar step.
                            wr32(bb, fb1, p_bs);
                            wr64(bb, bs0, fb1 as u64 | (ts as u64) << 32);
                            bs = fb1;
                            fb = s;
                            nb = cur_nb;
                            ts = cur_ts;
                            rb = cur_rb;
                            bw = cur_bw;
                            continue;
                        }
                        // Multi-cut phase (k >= 2): stitch bs0 -> fb2 and fb1 -> p_bs once.
                        wr64(bb, bs0, s as u64 | (ts as u64) << 32);
                        wr32(bb, fb1, p_bs);
                        let mut cur_fb = s;
                        loop {
                            // Interior loser i >= 2: cur_ts+4 == cur_rb, cur_ts.other == cur_fb,
                            // bb[cur_fb].top == cur_ts, bb[cur_fb].prev == cur_nb already hold.
                            let cw = make_word!(aw, cur_bw);
                            wr64(base, cur_ts + 8, cw);
                            ra -= cur_rb;
                            let next_s = cur_nb;
                            if next_s == bs0 {
                                // Exact aliasing boundary at k >= 2: close chain before reading bs0.
                                wr32(bb, cur_fb, fb1 as u32);
                                bs = fb1;
                                fb = next_s;
                                ahead_bottom!(next_s);
                                (nb, ts) = rd_bottom(bb, next_s);
                                rb = rd32(base, ts + 4) as u64;
                                bw = rd64(base, ts + 8);
                                break;
                            }
                            ahead_bottom!(next_s);
                            let (next_nb, next_ts) = rd_bottom(bb, next_s);
                            let next_rb = rd32(base, next_ts + 4) as u64;
                            let next_bw = rd64(base, next_ts + 8);
                            if ra > next_rb {
                                cur_fb = next_s;
                                cur_nb = next_nb;
                                cur_ts = next_ts;
                                cur_rb = next_rb;
                                cur_bw = next_bw;
                            } else {
                                // Close chain: link fb_k.prev = fb1, promise fb1 to A's remainder.
                                wr32(bb, cur_fb, fb1 as u32);
                                bs = fb1;
                                fb = next_s;
                                nb = next_nb;
                                ts = next_ts;
                                rb = next_rb;
                                bw = next_bw;
                                break;
                            }
                        }
                    } else {
                        // Bottom-winner phase: B (ts0) beats loser 1 (fa1, bs1) and possibly
                        // interior losers 2..k in place without touching `bb` (`out` buffer).
                        debug_assert!(fa != ts && fa != na);
                        let ts0 = ts;
                        let fa1 = fa;
                        let q_ts = rd32(base, ts0);
                        let cw1 = make_word!(aw, bw);
                        wr32(bb, bs + 4, ts0 as u32);
                        wr32(base, ts0 + 4, ra as u32);
                        wr64(base, ts0 + 8, cw1);
                        wr_other(base, ts0, bs);
                        rb -= ra;

                        let s = na;
                        if s == ts0 {
                            // Exact aliasing boundary at k = 1: commit before reading ts0.
                            wr32(base, fa1, q_ts);
                            wr32(base, ts0, fa1 as u32);
                            ts = fa1;
                            fa = s;
                            ahead!(s);
                            na = rd32(base, s) as usize;
                            ra = rd32(base, s + 4) as u64;
                            aw = rd64(base, s + 8);
                            bs = rd_other(base, s);
                            continue;
                        }
                        ahead_top_word_only!(s);
                        let mut cur_na = rd32(base, s) as usize;
                        let mut cur_ra = rd32(base, s + 4) as u64;
                        let mut cur_aw = rd64(base, s + 8);
                        if rb <= cur_ra {
                            // Phase length k = 1: commit as scalar step.
                            wr32(base, fa1, q_ts);
                            wr32(base, ts0, fa1 as u32);
                            ts = fa1;
                            fa = s;
                            na = cur_na;
                            ra = cur_ra;
                            aw = cur_aw;
                            bs = rd_other(base, s);
                            continue;
                        }
                        // Multi-cut phase (k >= 2): stitch ts0.prev = fa2 and fa1.prev = q_ts once.
                        wr32(base, ts0, s as u32);
                        wr32(base, fa1, q_ts);
                        let mut cur_fa = s;
                        loop {
                            // Interior loser i >= 2: cur_fa.prev == cur_na, cur_fa+4 == cur_ra,
                            // cur_fa.other == bs_i, bb[bs_i].top == cur_fa already hold.
                            // ZERO reads of `bs_i`, ZERO scatter writes to `bb`!
                            let cw = make_word!(cur_aw, bw);
                            wr64(base, cur_fa + 8, cw);
                            rb -= cur_ra;
                            let next_s = cur_na;
                            if next_s == ts0 {
                                // Exact aliasing boundary at k >= 2: close chain before reading ts0.
                                wr32(base, cur_fa, fa1 as u32);
                                ts = fa1;
                                fa = next_s;
                                ahead!(next_s);
                                na = rd32(base, next_s) as usize;
                                ra = rd32(base, next_s + 4) as u64;
                                aw = rd64(base, next_s + 8);
                                bs = rd_other(base, next_s);
                                break;
                            }
                            ahead_top_word_only!(next_s);
                            let next_na = rd32(base, next_s) as usize;
                            let next_ra = rd32(base, next_s + 4) as u64;
                            let next_aw = rd64(base, next_s + 8);
                            if rb > next_ra {
                                cur_fa = next_s;
                                cur_na = next_na;
                                cur_ra = next_ra;
                                cur_aw = next_aw;
                            } else {
                                // Close chain: link fa_k.prev = fa1, promise fa1 to B's remainder.
                                wr32(base, cur_fa, fa1 as u32);
                                ts = fa1;
                                fa = next_s;
                                na = next_na;
                                ra = next_ra;
                                aw = next_aw;
                                bs = rd_other(base, next_s);
                                break;
                            }
                        }
                    }
                }
            }
        }
    }

    /// Arm 2: `splice_geo` + winner-invariant register caching (when winner is short and unmarked,
    /// hoist its 16 bytes into a register once per multi-cut phase) + consecutive same-loser
    /// inline-word (`len <= 16` unmarked) reuse inside a phase. Preserves unmodified `write_owned`.
    #[inline(never)]
    pub fn induce_cells_splice_winreg(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        const M: u64 = 0xFFFF_FFFF;
        let rr = self.letters;
        let lay = self.lay;
        if rr == 0 || self.buf.len() < lay.rules + 16 || out.len() < lay.ends[1] + GAP {
            return Err(Refusal::Invalid);
        }
        let base = self.buf.as_mut_ptr();
        let bb = out.as_mut_ptr();
        // SAFETY: Same slot invariants as `induce_cells_splice_geo`. Inline reuse only reuses
        // `prev_cw` when `small` (`len <= 16`, unmarked) and the physical loser descriptor equals
        // the immediately preceding loser descriptor in the same phase; `write_owned` treats all
        // arena descriptors identically via `copy_small`.
        unsafe {
            let mut top = lay.arena + BYTES as usize + 256 + 16;
            let mut rp = lay.rules;
            let (ft0, fb0) = (lay.tops + rr * SLOT, lay.bots + rr * BSLOT);
            let mut cells = 0usize;
            let (mut na, mut nb);
            let (mut ra, mut rb);
            let (mut aw, mut bw);
            let (mut bs, mut ts);
            let (mut sa, mut sb) = (ft0 - SLOT, fb0 - BSLOT);
            let (mut fa, mut fb);
            macro_rules! ahead {
                ($s:expr) => {{
                    let far = $s - FAR * SLOT;
                    prefetch(bb.wrapping_add(rd32(base, far + 16) as usize));
                    prefetch(base.wrapping_add(rd32(base, far + 12) as usize));
                }};
            }
            macro_rules! ahead_top_word_only {
                ($s:expr) => {{
                    let far = $s - FAR * SLOT;
                    prefetch(base.wrapping_add(rd32(base, far + 12) as usize));
                }};
            }
            let last_top = ft0 - SLOT;
            macro_rules! ahead_bottom {
                ($s:expr) => {{
                    let far = $s - FAR * BSLOT;
                    prefetch(base.wrapping_add(rd32(bb, far + 4) as usize));
                    let near = (rd32(bb, $s - NEAR * BSLOT + 4) as usize).min(last_top);
                    prefetch(base.wrapping_add(rd32(base, near + 12) as usize));
                }};
            }
            macro_rules! make_word {
                ($a:expr, $b:expr) => {{
                    if cells == budget {
                        return Err(Refusal::Budget);
                    }
                    cells += 1;
                    let (la, lb) = ($a & M, $b & M);
                    let len = la + lb;
                    let small = len <= SMALL as u64;
                    if small {
                        copy16(base.add(top), base.add(($a >> 32) as usize));
                        copy16(
                            base.add(top + la.min(16) as usize),
                            base.add(($b >> 32) as usize),
                        );
                    } else {
                        wr64(base, rp, $a);
                        wr64(base, rp + 8, $b);
                    }
                    let word = if small { top } else { rp };
                    top += if small { len as usize } else { 0 };
                    rp += if small { 0 } else { 16 };
                    len | (word as u64) << 32
                }};
            }
            'fresh: loop {
                na = rd32(base, sa) as usize;
                ra = rd32(base, sa + 4) as u64;
                aw = rd64(base, sa + 8);
                bs = rd_other(base, sa);
                (nb, ts) = rd_bottom(bb, sb);
                rb = rd32(base, ts + 4) as u64;
                bw = rd64(base, ts + 8);
                (fa, fb) = (sa, sb);

                ahead!(sa);
                ahead_bottom!(sb);
                if bs == sb {
                    if aw as u32 & MARK != 0 {
                        if top + 32 > lay.ends[2] || rp + 16 > lay.ends[3] {
                            return Err(Refusal::Invalid);
                        }
                        self.arena_end = top;
                        self.rule_end = rp;
                        return Ok(((aw >> 32) as u32, aw as u32, cells));
                    }
                    (sa, sb) = (na, nb);
                    continue 'fresh;
                }
                loop {
                    if ra == rb {
                        let cw = make_word!(aw, bw);
                        wr32(base, ts + 4, ra as u32);
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        wr32(bb, bs + 4, ts as u32);
                        (sa, sb) = (na, nb);
                        continue 'fresh;
                    } else if ra > rb {
                        debug_assert!(fb != bs && fb != nb);
                        let bs0 = bs;
                        let fb1 = fb;
                        let p_bs = rd32(bb, bs0);
                        let cw1 = make_word!(aw, bw);
                        wr32(base, ts + 4, rb as u32);
                        wr64(base, ts + 8, cw1);
                        wr_other(base, ts, bs0);
                        ra -= rb;

                        let s = nb;
                        if s == bs0 {
                            wr32(bb, fb1, p_bs);
                            wr64(bb, bs0, fb1 as u64 | (ts as u64) << 32);
                            bs = fb1;
                            fb = s;
                            ahead_bottom!(s);
                            (nb, ts) = rd_bottom(bb, s);
                            rb = rd32(base, ts + 4) as u64;
                            bw = rd64(base, ts + 8);
                            continue;
                        }
                        ahead_bottom!(s);
                        let (mut cur_nb, mut cur_ts) = rd_bottom(bb, s);
                        let mut cur_rb = rd32(base, cur_ts + 4) as u64;
                        let mut cur_bw = rd64(base, cur_ts + 8);
                        if ra <= cur_rb {
                            wr32(bb, fb1, p_bs);
                            wr64(bb, bs0, fb1 as u64 | (ts as u64) << 32);
                            bs = fb1;
                            fb = s;
                            nb = cur_nb;
                            ts = cur_ts;
                            rb = cur_rb;
                            bw = cur_bw;
                            continue;
                        }
                        wr64(bb, bs0, s as u64 | (ts as u64) << 32);
                        wr32(bb, fb1, p_bs);
                        let la = aw & M;
                        let a_short = la < SMALL as u64;
                        let a_bytes = if a_short {
                            rd128(base.add((aw >> 32) as usize))
                        } else {
                            [0u8; 16]
                        };
                        let mut prev_bw = bw;
                        let mut prev_cw = cw1;
                        let mut cur_fb = s;
                        loop {
                            if cells == budget {
                                return Err(Refusal::Budget);
                            }
                            cells += 1;
                            let lb = cur_bw & M;
                            let len = la + lb;
                            let cw = if len <= SMALL as u64 {
                                if cur_bw == prev_bw {
                                    prev_cw
                                } else {
                                    wr128(base.add(top), a_bytes);
                                    copy16(
                                        base.add(top + la as usize),
                                        base.add((cur_bw >> 32) as usize),
                                    );
                                    let word = top;
                                    top += len as usize;
                                    len | (word as u64) << 32
                                }
                            } else {
                                wr64(base, rp, aw);
                                wr64(base, rp + 8, cur_bw);
                                let word = rp;
                                rp += 16;
                                len | (word as u64) << 32
                            };
                            prev_bw = cur_bw;
                            prev_cw = cw;
                            wr64(base, cur_ts + 8, cw);
                            ra -= cur_rb;
                            let next_s = cur_nb;
                            if next_s == bs0 {
                                wr32(bb, cur_fb, fb1 as u32);
                                bs = fb1;
                                fb = next_s;
                                ahead_bottom!(next_s);
                                (nb, ts) = rd_bottom(bb, next_s);
                                rb = rd32(base, ts + 4) as u64;
                                bw = rd64(base, ts + 8);
                                break;
                            }
                            ahead_bottom!(next_s);
                            let (next_nb, next_ts) = rd_bottom(bb, next_s);
                            let next_rb = rd32(base, next_ts + 4) as u64;
                            let next_bw = rd64(base, next_ts + 8);
                            if ra > next_rb {
                                cur_fb = next_s;
                                cur_nb = next_nb;
                                cur_ts = next_ts;
                                cur_rb = next_rb;
                                cur_bw = next_bw;
                            } else {
                                wr32(bb, cur_fb, fb1 as u32);
                                bs = fb1;
                                fb = next_s;
                                nb = next_nb;
                                ts = next_ts;
                                rb = next_rb;
                                bw = next_bw;
                                break;
                            }
                        }
                    } else {
                        debug_assert!(fa != ts && fa != na);
                        let ts0 = ts;
                        let fa1 = fa;
                        let q_ts = rd32(base, ts0);
                        let cw1 = make_word!(aw, bw);
                        wr32(bb, bs + 4, ts0 as u32);
                        wr32(base, ts0 + 4, ra as u32);
                        wr64(base, ts0 + 8, cw1);
                        wr_other(base, ts0, bs);
                        rb -= ra;

                        let s = na;
                        if s == ts0 {
                            wr32(base, fa1, q_ts);
                            wr32(base, ts0, fa1 as u32);
                            ts = fa1;
                            fa = s;
                            ahead!(s);
                            na = rd32(base, s) as usize;
                            ra = rd32(base, s + 4) as u64;
                            aw = rd64(base, s + 8);
                            bs = rd_other(base, s);
                            continue;
                        }
                        ahead_top_word_only!(s);
                        let mut cur_na = rd32(base, s) as usize;
                        let mut cur_ra = rd32(base, s + 4) as u64;
                        let mut cur_aw = rd64(base, s + 8);
                        if rb <= cur_ra {
                            wr32(base, fa1, q_ts);
                            wr32(base, ts0, fa1 as u32);
                            ts = fa1;
                            fa = s;
                            na = cur_na;
                            ra = cur_ra;
                            aw = cur_aw;
                            bs = rd_other(base, s);
                            continue;
                        }
                        wr32(base, ts0, s as u32);
                        wr32(base, fa1, q_ts);
                        let lb = bw & M;
                        let b_short = lb < SMALL as u64;
                        let b_bytes = if b_short {
                            rd128(base.add((bw >> 32) as usize))
                        } else {
                            [0u8; 16]
                        };
                        let mut prev_aw = aw;
                        let mut prev_cw = cw1;
                        let mut cur_fa = s;
                        loop {
                            if cells == budget {
                                return Err(Refusal::Budget);
                            }
                            cells += 1;
                            let la = cur_aw & M;
                            let len = la + lb;
                            let cw = if len <= SMALL as u64 {
                                if cur_aw == prev_aw {
                                    prev_cw
                                } else {
                                    copy16(base.add(top), base.add((cur_aw >> 32) as usize));
                                    wr128(base.add(top + la as usize), b_bytes);
                                    let word = top;
                                    top += len as usize;
                                    len | (word as u64) << 32
                                }
                            } else {
                                wr64(base, rp, cur_aw);
                                wr64(base, rp + 8, bw);
                                let word = rp;
                                rp += 16;
                                len | (word as u64) << 32
                            };
                            prev_aw = cur_aw;
                            prev_cw = cw;
                            wr64(base, cur_fa + 8, cw);
                            rb -= cur_ra;
                            let next_s = cur_na;
                            if next_s == ts0 {
                                wr32(base, cur_fa, fa1 as u32);
                                ts = fa1;
                                fa = next_s;
                                ahead!(next_s);
                                na = rd32(base, next_s) as usize;
                                ra = rd32(base, next_s + 4) as u64;
                                aw = rd64(base, next_s + 8);
                                bs = rd_other(base, next_s);
                                break;
                            }
                            ahead_top_word_only!(next_s);
                            let next_na = rd32(base, next_s) as usize;
                            let next_ra = rd32(base, next_s + 4) as u64;
                            let next_aw = rd64(base, next_s + 8);
                            if rb > next_ra {
                                cur_fa = next_s;
                                cur_na = next_na;
                                cur_ra = next_ra;
                                cur_aw = next_aw;
                            } else {
                                wr32(base, cur_fa, fa1 as u32);
                                ts = fa1;
                                fa = next_s;
                                na = next_na;
                                ra = next_ra;
                                aw = next_aw;
                                bs = rd_other(base, next_s);
                                break;
                            }
                        }
                    }
                }
            }
        }
    }

    /// Instrumented eager census: measures exact same-winner phase counts, alias-forced breaks,
    /// loser-1 stale-slot occurrences, eliminated loads/stores, and inline vs long same-loser hits.
    #[inline(never)]
    pub fn census_eager(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<EagerCensus, Refusal> {
        const M: u64 = 0xFFFF_FFFF;
        let rr = self.letters;
        let lay = self.lay;
        if rr == 0 || self.buf.len() < lay.rules + 16 || out.len() < lay.ends[1] + GAP {
            return Err(Refusal::Invalid);
        }
        let mut st = EagerCensus {
            letters: rr as u64,
            ..Default::default()
        };
        let record_phase = |st: &mut EagerCensus, len: u64| {
            if len == 0 {
                return;
            }
            if len > st.max_phase_len {
                st.max_phase_len = len;
            }
            let bin = match len {
                1 => 0,
                2..=3 => 1,
                4..=7 => 2,
                8..=31 => 3,
                _ => 4,
            };
            st.phase_hist[bin] += 1;
        };
        let base = self.buf.as_mut_ptr();
        let bb = out.as_mut_ptr();
        // SAFETY: Same bounds as `induce_cells_splice_geo`.
        unsafe {
            let mut top = lay.arena + BYTES as usize + 256 + 16;
            let mut rp = lay.rules;
            let (ft0, fb0) = (lay.tops + rr * SLOT, lay.bots + rr * BSLOT);
            let mut cells = 0usize;
            let (mut na, mut nb);
            let (mut ra, mut rb);
            let (mut aw, mut bw);
            let (mut bs, mut ts);
            let (mut sa, mut sb) = (ft0 - SLOT, fb0 - BSLOT);
            let (mut fa, mut fb);
            // Track whether the previous cut was an opposite-direction phase (so loser 1's slot is stale).
            // 0 = fresh, 1 = last was top-winner (A survived), 2 = last was bot-winner (B survived).
            let mut last_dir: u8;

            macro_rules! make_word_counted {
                ($a:expr, $b:expr) => {{
                    if cells == budget {
                        return Err(Refusal::Budget);
                    }
                    cells += 1;
                    let (la, lb) = ($a & M, $b & M);
                    let len = la + lb;
                    let small = len <= SMALL as u64;
                    if small {
                        st.small_words += 1;
                        copy16(base.add(top), base.add(($a >> 32) as usize));
                        copy16(
                            base.add(top + la.min(16) as usize),
                            base.add(($b >> 32) as usize),
                        );
                    } else {
                        st.rules += 1;
                        wr64(base, rp, $a);
                        wr64(base, rp + 8, $b);
                    }
                    let word = if small { top } else { rp };
                    top += if small { len as usize } else { 0 };
                    rp += if small { 0 } else { 16 };
                    len | (word as u64) << 32
                }};
            }

            let small_bytes_eq = |w1: u64, w2: u64| -> bool {
                let l1 = w1 & M;
                let l2 = w2 & M;
                if l1 != l2 || l1 > SMALL as u64 {
                    return false;
                }
                if w1 == w2 {
                    return true;
                }
                let p1 = core::slice::from_raw_parts(base.add((w1 >> 32) as usize), l1 as usize);
                let p2 = core::slice::from_raw_parts(base.add((w2 >> 32) as usize), l2 as usize);
                p1 == p2
            };

            'fresh: loop {
                na = rd32(base, sa) as usize;
                ra = rd32(base, sa + 4) as u64;
                aw = rd64(base, sa + 8);
                bs = rd_other(base, sa);
                (nb, ts) = rd_bottom(bb, sb);
                rb = rd32(base, ts + 4) as u64;
                bw = rd64(base, ts + 8);
                (fa, fb) = (sa, sb);
                last_dir = 0;

                if bs == sb {
                    if aw as u32 & MARK != 0 {
                        if top + 32 > lay.ends[2] || rp + 16 > lay.ends[3] {
                            return Err(Refusal::Invalid);
                        }
                        self.arena_end = top;
                        self.rule_end = rp;
                        st.cells = cells as u64;
                        return Ok(st);
                    }
                    (sa, sb) = (na, nb);
                    continue 'fresh;
                }
                loop {
                    if ra == rb {
                        st.equal_cuts += 1;
                        let cw = make_word_counted!(aw, bw);
                        wr32(base, ts + 4, ra as u32);
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        wr32(bb, bs + 4, ts as u32);
                        (sa, sb) = (na, nb);
                        continue 'fresh;
                    } else if ra > rb {
                        if last_dir == 2 {
                            st.loser1_stale_top += 1;
                        }
                        let bs0 = bs;
                        let fb1 = fb;
                        let p_bs = rd32(bb, bs0);
                        let cw1 = make_word_counted!(aw, bw);
                        wr32(base, ts + 4, rb as u32);
                        wr64(base, ts + 8, cw1);
                        wr_other(base, ts, bs0);
                        ra -= rb;

                        let s = nb;
                        if s == bs0 {
                            st.top_alias_breaks += 1;
                            record_phase(&mut st, 1);
                            wr32(bb, fb1, p_bs);
                            wr64(bb, bs0, fb1 as u64 | (ts as u64) << 32);
                            bs = fb1;
                            fb = s;
                            (nb, ts) = rd_bottom(bb, s);
                            rb = rd32(base, ts + 4) as u64;
                            bw = rd64(base, ts + 8);
                            last_dir = 1;
                            continue;
                        }
                        let (mut cur_nb, mut cur_ts) = rd_bottom(bb, s);
                        let mut cur_rb = rd32(base, cur_ts + 4) as u64;
                        let mut cur_bw = rd64(base, cur_ts + 8);
                        if ra <= cur_rb {
                            record_phase(&mut st, 1);
                            wr32(bb, fb1, p_bs);
                            wr64(bb, bs0, fb1 as u64 | (ts as u64) << 32);
                            bs = fb1;
                            fb = s;
                            nb = cur_nb;
                            ts = cur_ts;
                            rb = cur_rb;
                            bw = cur_bw;
                            last_dir = 1;
                            continue;
                        }
                        st.top_phases_ge2 += 1;
                        let mut plen = 1u64;
                        let mut prev_bw = bw;
                        wr64(bb, bs0, s as u64 | (ts as u64) << 32);
                        wr32(bb, fb1, p_bs);
                        let mut cur_fb = s;
                        loop {
                            plen += 1;
                            st.top_interior_cuts += 1;
                            let len = (aw & M) + (cur_bw & M);
                            if len <= SMALL as u64 {
                                if cur_bw == prev_bw {
                                    st.phys_inline_hits += 1;
                                    st.phys_inline_bytes_saved += len;
                                    st.val_inline_hits += 1;
                                } else if small_bytes_eq(cur_bw, prev_bw) {
                                    st.val_inline_hits += 1;
                                }
                            } else if cur_bw == prev_bw {
                                st.phys_long_hits += 1;
                            }
                            prev_bw = cur_bw;
                            let cw = make_word_counted!(aw, cur_bw);
                            wr64(base, cur_ts + 8, cw);
                            ra -= cur_rb;
                            let next_s = cur_nb;
                            if next_s == bs0 {
                                st.top_alias_breaks += 1;
                                record_phase(&mut st, plen);
                                wr32(bb, cur_fb, fb1 as u32);
                                bs = fb1;
                                fb = next_s;
                                (nb, ts) = rd_bottom(bb, next_s);
                                rb = rd32(base, ts + 4) as u64;
                                bw = rd64(base, ts + 8);
                                last_dir = 1;
                                break;
                            }
                            let (next_nb, next_ts) = rd_bottom(bb, next_s);
                            let next_rb = rd32(base, next_ts + 4) as u64;
                            let next_bw = rd64(base, next_ts + 8);
                            if ra > next_rb {
                                cur_fb = next_s;
                                cur_nb = next_nb;
                                cur_ts = next_ts;
                                cur_rb = next_rb;
                                cur_bw = next_bw;
                            } else {
                                record_phase(&mut st, plen);
                                wr32(bb, cur_fb, fb1 as u32);
                                bs = fb1;
                                fb = next_s;
                                nb = next_nb;
                                ts = next_ts;
                                rb = next_rb;
                                bw = next_bw;
                                last_dir = 1;
                                break;
                            }
                        }
                    } else {
                        if last_dir == 1 {
                            st.loser1_stale_bot += 1;
                        }
                        let ts0 = ts;
                        let fa1 = fa;
                        let q_ts = rd32(base, ts0);
                        let cw1 = make_word_counted!(aw, bw);
                        wr32(bb, bs + 4, ts0 as u32);
                        wr32(base, ts0 + 4, ra as u32);
                        wr64(base, ts0 + 8, cw1);
                        wr_other(base, ts0, bs);
                        rb -= ra;

                        let s = na;
                        if s == ts0 {
                            st.bot_alias_breaks += 1;
                            record_phase(&mut st, 1);
                            wr32(base, fa1, q_ts);
                            wr32(base, ts0, fa1 as u32);
                            ts = fa1;
                            fa = s;
                            na = rd32(base, s) as usize;
                            ra = rd32(base, s + 4) as u64;
                            aw = rd64(base, s + 8);
                            bs = rd_other(base, s);
                            last_dir = 2;
                            continue;
                        }
                        let mut cur_na = rd32(base, s) as usize;
                        let mut cur_ra = rd32(base, s + 4) as u64;
                        let mut cur_aw = rd64(base, s + 8);
                        if rb <= cur_ra {
                            record_phase(&mut st, 1);
                            wr32(base, fa1, q_ts);
                            wr32(base, ts0, fa1 as u32);
                            ts = fa1;
                            fa = s;
                            na = cur_na;
                            ra = cur_ra;
                            aw = cur_aw;
                            bs = rd_other(base, s);
                            last_dir = 2;
                            continue;
                        }
                        st.bot_phases_ge2 += 1;
                        let mut plen = 1u64;
                        let mut prev_aw = aw;
                        wr32(base, ts0, s as u32);
                        wr32(base, fa1, q_ts);
                        let mut cur_fa = s;
                        loop {
                            plen += 1;
                            st.bot_interior_cuts += 1;
                            let len = (cur_aw & M) + (bw & M);
                            if len <= SMALL as u64 {
                                if cur_aw == prev_aw {
                                    st.phys_inline_hits += 1;
                                    st.phys_inline_bytes_saved += len;
                                    st.val_inline_hits += 1;
                                } else if small_bytes_eq(cur_aw, prev_aw) {
                                    st.val_inline_hits += 1;
                                }
                            } else if cur_aw == prev_aw {
                                st.phys_long_hits += 1;
                            }
                            prev_aw = cur_aw;
                            let cw = make_word_counted!(cur_aw, bw);
                            wr64(base, cur_fa + 8, cw);
                            rb -= cur_ra;
                            let next_s = cur_na;
                            if next_s == ts0 {
                                st.bot_alias_breaks += 1;
                                record_phase(&mut st, plen);
                                wr32(base, cur_fa, fa1 as u32);
                                ts = fa1;
                                fa = next_s;
                                na = rd32(base, next_s) as usize;
                                ra = rd32(base, next_s + 4) as u64;
                                aw = rd64(base, next_s + 8);
                                bs = rd_other(base, next_s);
                                last_dir = 2;
                                break;
                            }
                            let next_na = rd32(base, next_s) as usize;
                            let next_ra = rd32(base, next_s + 4) as u64;
                            let next_aw = rd64(base, next_s + 8);
                            if rb > next_ra {
                                cur_fa = next_s;
                                cur_na = next_na;
                                cur_ra = next_ra;
                                cur_aw = next_aw;
                            } else {
                                record_phase(&mut st, plen);
                                wr32(base, cur_fa, fa1 as u32);
                                ts = fa1;
                                fa = next_s;
                                na = next_na;
                                ra = next_ra;
                                aw = next_aw;
                                bs = rd_other(base, next_s);
                                last_dir = 2;
                                break;
                            }
                        }
                    }
                }
            }
        }
    }

    /// Verbatim `slots_lazy` from `src/cells_lazy.rs`.
    #[inline(never)]
    pub fn slots_lazy(
        &mut self,
        n: usize,
        recs: &[u16],
        p: u32,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(), Refusal> {
        if n == 0 || n >= 1 << LEN_BITS || p as usize >= n {
            return Err(Refusal::Invalid);
        }
        let mut cnt = [0u32; 257];
        let (mut prev, mut row, mut start) = (256usize, 0u32, 0u32);
        let (mut at, mut at_start) = (0usize, 0u32);
        let mut empty = false;
        for (i, &rec) in recs.iter().enumerate() {
            let (c, len) = ((rec >> 8) as usize, (rec & 0xFF) as u32);
            if c != prev {
                cnt[c + 1] += 1;
                start = row;
            }
            prev = c;
            if p.wrapping_sub(row) < len {
                (at, at_start) = (i, start);
            }
            empty |= len == 0 || len > 127;
            row = row.checked_add(len).ok_or(Refusal::Invalid)?;
        }
        if row as usize != n || empty {
            return Err(Refusal::Invalid);
        }
        let cz = (recs[at] >> 8) as usize;
        let (mut ia, mut ib) = (at, at + 1);
        while ia > 0 && (recs[ia - 1] >> 8) as usize == cz {
            ia -= 1;
        }
        while ib < recs.len() && (recs[ib] >> 8) as usize == cz {
            ib += 1;
        }
        let total: u32 = recs[ia..ib].iter().map(|&x| (x & 0xFF) as u32).sum();
        let off = p - at_start;
        cnt[cz + 1] += (off > 0) as u32 + (total - off > 1) as u32;
        let letters = cnt.iter().map(|&v| v as usize).sum::<usize>();
        let cap = letters * SLOT;
        let tops = PAD;
        let arena = tops + cap + GAP;
        let rules = arena + BYTES as usize + 256 + 16 + 16 * budget + 32 + GAP;
        let allocation = rules + 16 * budget + 16 + GAP;
        let tby = BPAD + 4 * letters;
        let streams = tby + letters;
        let bots = streams + GAP;
        let bend = bots + letters * BSLOT;
        if allocation >= 1 << 31 || bend + GAP >= 1 << 31 {
            return Err(Refusal::Invalid);
        }
        if letters - 1 > budget {
            return Err(Refusal::Floor);
        }
        let lay = Layout {
            tops,
            bots,
            arena,
            rules,
            ends: [tops + cap, streams, rules - GAP, allocation - GAP],
        };
        if self.buf.len() < allocation {
            self.buf = Vec::new();
            self.buf = vec![0; allocation];
        }
        if out.len() < bend + GAP {
            out.resize(bend + GAP, 0);
        }
        self.lay = lay;
        self.letters = letters;
        for b in 0..256 {
            self.buf[arena + BYTES as usize + b] = b as u8;
        }
        for k in 0..256 {
            cnt[k + 1] += cnt[k];
        }
        let bb = out.as_mut_ptr();
        let mut t = 0usize;
        // SAFETY: Identical to `src/cells_lazy.rs`.
        unsafe {
            macro_rules! letter {
                ($lam:expr, $c:expr, $row:expr) => {{
                    let (lam, c): (u32, usize) = ($lam, $c);
                    let k = *cnt.get_unchecked(c) as usize;
                    *cnt.get_unchecked_mut(c) = k as u32 + 1;
                    wr32(bb, BPAD + 4 * k, lam | (c as u32) << LEN_BITS | $row);
                    *bb.add(tby + t) = c as u8;
                    t += 1;
                }};
            }
            let nrec = recs.len();
            let mut i = 0;
            while i < nrec {
                if i == ia {
                    if off > 0 {
                        letter!(off, cz, 0);
                    }
                    letter!(1u32, cz, ROW);
                    if total - off > 1 {
                        letter!(total - off - 1, cz, 0);
                    }
                    i = ib;
                    continue;
                }
                let rec = *recs.get_unchecked(i);
                let c = (rec >> 8) as usize;
                let mut lam = (rec & 0xFF) as u32;
                i += 1;
                while i < nrec && (*recs.get_unchecked(i) >> 8) as usize == c {
                    lam += (*recs.get_unchecked(i) & 0xFF) as u32;
                    i += 1;
                }
                letter!(lam, c, 0);
            }
        }
        let mut nt = [0u32; 256];
        for (c, last) in nt.iter_mut().enumerate() {
            *last = cnt[c].wrapping_sub(1);
        }
        self.lz = Lazy {
            tby,
            bend,
            nt,
            peak: 0,
        };
        Ok(())
    }

    /// Arm 3: Verbatim `induce_lazy` from `src/cells_lazy_induce.rs` (R12 = false), plus optional
    /// census recording of slot-born vs stream-born interior phase cuts.
    #[inline(never)]
    pub fn induce_lazy_control(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        self.induce_lazy_impl::<false>(budget, out).map(|(w, l, c, _)| (w, l, c))
    }

    #[inline(never)]
    pub fn census_lazy(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<LazyCensus, Refusal> {
        self.induce_lazy_impl::<true>(budget, out).map(|(_, _, _, st)| st)
    }

    /// Arm 4: In-place slot-chain splicing for slot-born same-winner phases in `induce_lazy`.
    /// Whenever an active winner consumes consecutive settled (`s != 0`) losers without aliasing
    /// its own opposite-order slot (`s != bs0` / `s != ts0`), splices interior losers 2..k in
    /// place with a single 8-byte `wr64(cw)` per interior cut, eliminating opposite-order writes,
    /// `rd_other` reads, `prev` ping-ponging, and stream-branch checks. Preserves peak pool size,
    /// arena bytes, rule records, and unmodified `write_owned` bit-for-bit.
    #[inline(never)]
    pub fn induce_lazy_splice(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        const M: u64 = 0xFFFF_FFFF;
        const ENTRY: usize = 1 << 31;
        let rr = self.letters;
        let lay = self.lay;
        let Lazy {
            tby, bend, mut nt, ..
        } = self.lz;
        if rr == 0
            || bend == 0
            || tby != BPAD + 4 * rr
            || self.buf.len() < lay.rules + 16
            || out.len() < bend + GAP
        {
            return Err(Refusal::Invalid);
        }
        let tend = lay.ends[0];
        let base = self.buf.as_mut_ptr();
        let bb = out.as_mut_ptr();
        // SAFETY: Same region and pool invariants as `induce_lazy_control`. In-place chain
        // splicing runs only over settled slots (`s != 0`) that do not alias the winner's
        // opposite-order slot (`s != bs0` / `s != ts0`), and commits before reading `0` or
        // an aliased slot.
        unsafe {
            let first1 = (lay.arena as u64 + BYTES as u64) << 32 | 1;
            let mut top = lay.arena + BYTES as usize + 256 + 16;
            let mut rp = lay.rules;
            let mut left = budget;
            let mut free = 0usize;
            let (mut tnew, mut bnew) = (lay.tops, lay.bots);
            let (mut ti, mut kb) = (rr, rr);
            let (mut na, mut nb) = (0usize, 0usize);
            let (mut ra, mut rb) = (0u64, 0u64);
            let (mut aw, mut bw) = (0u64, 0u64);
            let (mut bs, mut ts) = (0usize, 0usize);
            let (mut fa, mut fb) = (0usize, 0usize);

            macro_rules! take {
                () => {{
                    let (t, b);
                    if free != 0 {
                        t = free;
                        free = rd32(base, t) as usize;
                        b = rd32(base, t + 4) as usize;
                    } else {
                        if tnew + SLOT > tend || bnew + BSLOT > bend {
                            return Err(Refusal::Invalid);
                        }
                        (t, b) = (tnew, bnew);
                        tnew += SLOT;
                        bnew += BSLOT;
                    }
                    (t, b)
                }};
            }
            macro_rules! give {
                ($t:expr, $b:expr) => {{
                    let (t, b): (usize, usize) = ($t, $b);
                    wr32(base, t, free as u32);
                    wr32(base, t + 4, b as u32);
                    free = t;
                }};
            }
            macro_rules! make_word {
                ($a:expr, $b:expr) => {{
                    if left == 0 {
                        return Err(Refusal::Budget);
                    }
                    left -= 1;
                    let (la, lb) = ($a & M, $b & M);
                    let len = la + lb;
                    let small = len <= SMALL as u64;
                    if small {
                        copy16(base.add(top), base.add(($a >> 32) as usize));
                        copy16(
                            base.add(top + la.min(16) as usize),
                            base.add(($b >> 32) as usize),
                        );
                    } else {
                        wr64(base, rp, $a);
                        wr64(base, rp + 8, $b);
                    }
                    let word = if small { top } else { rp };
                    top += if small { len as usize } else { 0 };
                    rp += if small { 0 } else { 16 };
                    len | (word as u64) << 32
                }};
            }
            macro_rules! read_top {
                ($s:expr, $settle:literal) => {{
                    let mut s: usize = $s;
                    if s == 0 {
                        if ti == 0 {
                            return Err(Refusal::Invalid);
                        }
                        ti -= 1;
                        let c = *bb.add(tby + ti) as usize;
                        let k = *nt.get_unchecked(c) as usize;
                        *nt.get_unchecked_mut(c) = (k as u32).wrapping_sub(1);
                        let e = rd32(bb, BPAD + 4 * k);
                        if e & TAG != 0 {
                            s = (e ^ TAG) as usize;
                        } else {
                            na = 0;
                            ra = (e & ((1 << LEN_BITS) - 1)) as u64;
                            aw = first1 + ((c as u64) << 32) + (((e & ROW) as u64) << 1);
                            if $settle {
                                (fa, bs) = take!();
                                wr32(bb, bs, 0);
                                wr32(bb, BPAD + 4 * k, TAG | bs as u32);
                            } else {
                                bs = ENTRY | k;
                            }
                        }
                    }
                    if s != 0 {
                        na = rd32(base, s) as usize;
                        ra = rd32(base, s + 4) as u64;
                        aw = rd64(base, s + 8);
                        bs = rd_other(base, s);
                        fa = s;
                    }
                }};
            }
            macro_rules! read_bottom {
                ($s:expr, $settle:literal) => {{
                    let mut s: usize = $s;
                    if s == 0 {
                        if kb == 0 {
                            return Err(Refusal::Invalid);
                        }
                        kb -= 1;
                        let e = rd32(bb, BPAD + 4 * kb);
                        if e & TAG != 0 {
                            s = (e ^ TAG) as usize;
                        } else {
                            nb = 0;
                            rb = (e & ((1 << LEN_BITS) - 1)) as u64;
                            let c = (e >> LEN_BITS & 255) as u64;
                            bw = first1 + (c << 32) + (((e & ROW) as u64) << 1);
                            if $settle {
                                (ts, fb) = take!();
                                wr32(base, ts, 0);
                                wr32(bb, BPAD + 4 * kb, TAG | ts as u32);
                            } else {
                                fb = ENTRY | kb;
                            }
                        }
                    }
                    if s != 0 {
                        (nb, ts) = rd_bottom(bb, s);
                        rb = rd32(base, ts + 4) as u64;
                        bw = rd64(base, ts + 8);
                        fb = s;
                    }
                }};
            }
            macro_rules! settle_top {
                () => {{
                    if bs & ENTRY != 0 {
                        let k = bs ^ ENTRY;
                        (fa, bs) = take!();
                        wr32(bb, bs, 0);
                        wr32(bb, BPAD + 4 * k, TAG | bs as u32);
                    }
                }};
            }
            macro_rules! settle_bottom {
                () => {{
                    if fb & ENTRY != 0 {
                        let k = fb ^ ENTRY;
                        (ts, fb) = take!();
                        wr32(base, ts, 0);
                        wr32(bb, BPAD + 4 * k, TAG | ts as u32);
                    }
                }};
            }
            'fresh: loop {
                read_top!(na, false);
                read_bottom!(nb, false);
                if bs == fb {
                    if aw as u32 & MARK != 0 {
                        if top + 32 > lay.ends[2] || rp + 16 > lay.ends[3] {
                            return Err(Refusal::Invalid);
                        }
                        self.arena_end = top;
                        self.rule_end = rp;
                        self.lz.peak = (tnew - lay.tops) / SLOT;
                        return Ok(((aw >> 32) as u32, aw as u32, budget - left));
                    }
                    if bs & ENTRY == 0 {
                        give!(fa, fb);
                    }
                    continue 'fresh;
                }
                settle_top!();
                settle_bottom!();
                loop {
                    if ra == rb {
                        let cw = make_word!(aw, bw);
                        wr32(base, ts + 4, ra as u32);
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        wr32(bb, bs + 4, ts as u32);
                        give!(fa, fb);
                        continue 'fresh;
                    } else if ra > rb {
                        let bs0 = bs;
                        let fb1 = fb;
                        let p_bs = rd32(bb, bs0);
                        let cw1 = make_word!(aw, bw);
                        wr32(base, ts + 4, rb as u32);
                        wr64(base, ts + 8, cw1);
                        wr_other(base, ts, bs0);
                        ra -= rb;

                        let s = nb;
                        if s == 0 || s == bs0 {
                            wr32(bb, fb1, p_bs);
                            wr64(bb, bs0, fb1 as u64 | (ts as u64) << 32);
                            bs = fb1;
                            read_bottom!(s, true);
                            continue;
                        }
                        let (mut cur_nb, mut cur_ts) = rd_bottom(bb, s);
                        let mut cur_rb = rd32(base, cur_ts + 4) as u64;
                        let mut cur_bw = rd64(base, cur_ts + 8);
                        if ra <= cur_rb {
                            wr32(bb, fb1, p_bs);
                            wr64(bb, bs0, fb1 as u64 | (ts as u64) << 32);
                            bs = fb1;
                            fb = s;
                            nb = cur_nb;
                            ts = cur_ts;
                            rb = cur_rb;
                            bw = cur_bw;
                            continue;
                        }
                        wr64(bb, bs0, s as u64 | (ts as u64) << 32);
                        wr32(bb, fb1, p_bs);
                        let mut cur_fb = s;
                        loop {
                            let cw = make_word!(aw, cur_bw);
                            wr64(base, cur_ts + 8, cw);
                            ra -= cur_rb;
                            let next_s = cur_nb;
                            if next_s == 0 || next_s == bs0 {
                                wr32(bb, cur_fb, fb1 as u32);
                                bs = fb1;
                                read_bottom!(next_s, true);
                                break;
                            }
                            let (next_nb, next_ts) = rd_bottom(bb, next_s);
                            let next_rb = rd32(base, next_ts + 4) as u64;
                            let next_bw = rd64(base, next_ts + 8);
                            if ra > next_rb {
                                cur_fb = next_s;
                                cur_nb = next_nb;
                                cur_ts = next_ts;
                                cur_rb = next_rb;
                                cur_bw = next_bw;
                            } else {
                                wr32(bb, cur_fb, fb1 as u32);
                                bs = fb1;
                                fb = next_s;
                                nb = next_nb;
                                ts = next_ts;
                                rb = next_rb;
                                bw = next_bw;
                                break;
                            }
                        }
                    } else {
                        let ts0 = ts;
                        let fa1 = fa;
                        let q_ts = rd32(base, ts0);
                        let cw1 = make_word!(aw, bw);
                        wr32(bb, bs + 4, ts0 as u32);
                        wr32(base, ts0 + 4, ra as u32);
                        wr64(base, ts0 + 8, cw1);
                        wr_other(base, ts0, bs);
                        rb -= ra;

                        let s = na;
                        if s == 0 || s == ts0 {
                            wr32(base, fa1, q_ts);
                            wr32(base, ts0, fa1 as u32);
                            ts = fa1;
                            read_top!(s, true);
                            continue;
                        }
                        let mut cur_na = rd32(base, s) as usize;
                        let mut cur_ra = rd32(base, s + 4) as u64;
                        let mut cur_aw = rd64(base, s + 8);
                        if rb <= cur_ra {
                            wr32(base, fa1, q_ts);
                            wr32(base, ts0, fa1 as u32);
                            ts = fa1;
                            fa = s;
                            na = cur_na;
                            ra = cur_ra;
                            aw = cur_aw;
                            bs = rd_other(base, s);
                            continue;
                        }
                        wr32(base, ts0, s as u32);
                        wr32(base, fa1, q_ts);
                        let mut cur_fa = s;
                        loop {
                            let cw = make_word!(cur_aw, bw);
                            wr64(base, cur_fa + 8, cw);
                            rb -= cur_ra;
                            let next_s = cur_na;
                            if next_s == 0 || next_s == ts0 {
                                wr32(base, cur_fa, fa1 as u32);
                                ts = fa1;
                                read_top!(next_s, true);
                                break;
                            }
                            let next_na = rd32(base, next_s) as usize;
                            let next_ra = rd32(base, next_s + 4) as u64;
                            let next_aw = rd64(base, next_s + 8);
                            if rb > next_ra {
                                cur_fa = next_s;
                                cur_na = next_na;
                                cur_ra = next_ra;
                                cur_aw = next_aw;
                            } else {
                                wr32(base, cur_fa, fa1 as u32);
                                ts = fa1;
                                fa = next_s;
                                na = next_na;
                                ra = next_ra;
                                aw = next_aw;
                                bs = rd_other(base, next_s);
                                break;
                            }
                        }
                    }
                }
            }
        }
    }

    #[inline(always)]
    fn induce_lazy_impl<const COUNT: bool>(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize, LazyCensus), Refusal> {
        const M: u64 = 0xFFFF_FFFF;
        const ENTRY: usize = 1 << 31;
        let rr = self.letters;
        let lay = self.lay;
        let Lazy {
            tby, bend, mut nt, ..
        } = self.lz;
        if rr == 0 || bend == 0 || tby != BPAD + 4 * rr || self.buf.len() < lay.rules + 16 || out.len() < bend + GAP {
            return Err(Refusal::Invalid);
        }
        let tend = lay.ends[0];
        let base = self.buf.as_mut_ptr();
        let bb = out.as_mut_ptr();
        let mut st = LazyCensus::default();
        // SAFETY: Identical to `src/cells_lazy_induce.rs`.
        unsafe {
            let first1 = (lay.arena as u64 + BYTES as u64) << 32 | 1;
            let mut top = lay.arena + BYTES as usize + 256 + 16;
            let mut rp = lay.rules;
            let mut left = budget;
            let mut free = 0usize;
            let (mut tnew, mut bnew) = (lay.tops, lay.bots);
            let (mut ti, mut kb) = (rr, rr);
            let (mut na, mut nb) = (0usize, 0usize);
            let (mut ra, mut rb) = (0u64, 0u64);
            let (mut aw, mut bw) = (0u64, 0u64);
            let (mut bs, mut ts) = (0usize, 0usize);
            let (mut fa, mut fb) = (0usize, 0usize);
            // Census-only tracking of whether current top/bottom front came from a pre-existing slot.
            let (mut top_from_slot, mut bot_from_slot) = (false, false);
            let (mut phase_dir, mut prev_loser_slot) = (0u8, false);

            macro_rules! take {
                () => {{
                    let (t, b);
                    if free != 0 {
                        t = free;
                        free = rd32(base, t) as usize;
                        b = rd32(base, t + 4) as usize;
                    } else {
                        if tnew + SLOT > tend || bnew + BSLOT > bend {
                            return Err(Refusal::Invalid);
                        }
                        (t, b) = (tnew, bnew);
                        tnew += SLOT;
                        bnew += BSLOT;
                    }
                    (t, b)
                }};
            }
            macro_rules! give {
                ($t:expr, $b:expr) => {{
                    let (t, b): (usize, usize) = ($t, $b);
                    wr32(base, t, free as u32);
                    wr32(base, t + 4, b as u32);
                    free = t;
                }};
            }
            macro_rules! read_top {
                ($s:expr, $settle:literal) => {{
                    let mut s: usize = $s;
                    if s == 0 {
                        if ti == 0 {
                            return Err(Refusal::Invalid);
                        }
                        ti -= 1;
                        let c = *bb.add(tby + ti) as usize;
                        let k = *nt.get_unchecked(c) as usize;
                        *nt.get_unchecked_mut(c) = (k as u32).wrapping_sub(1);
                        let e = rd32(bb, BPAD + 4 * k);
                        if e & TAG != 0 {
                            s = (e ^ TAG) as usize;
                        } else {
                            if COUNT {
                                top_from_slot = false;
                            }
                            na = 0;
                            ra = (e & ((1 << LEN_BITS) - 1)) as u64;
                            aw = first1 + ((c as u64) << 32) + (((e & ROW) as u64) << 1);
                            if $settle {
                                (fa, bs) = take!();
                                wr32(bb, bs, 0);
                                wr32(bb, BPAD + 4 * k, TAG | bs as u32);
                            } else {
                                bs = ENTRY | k;
                            }
                        }
                    }
                    if s != 0 {
                        if COUNT {
                            top_from_slot = true;
                        }
                        na = rd32(base, s) as usize;
                        ra = rd32(base, s + 4) as u64;
                        aw = rd64(base, s + 8);
                        bs = rd_other(base, s);
                        fa = s;
                    }
                }};
            }
            macro_rules! read_bottom {
                ($s:expr, $settle:literal) => {{
                    let mut s: usize = $s;
                    if s == 0 {
                        if kb == 0 {
                            return Err(Refusal::Invalid);
                        }
                        kb -= 1;
                        let e = rd32(bb, BPAD + 4 * kb);
                        if e & TAG != 0 {
                            s = (e ^ TAG) as usize;
                        } else {
                            if COUNT {
                                bot_from_slot = false;
                            }
                            nb = 0;
                            rb = (e & ((1 << LEN_BITS) - 1)) as u64;
                            let c = (e >> LEN_BITS & 255) as u64;
                            bw = first1 + (c << 32) + (((e & ROW) as u64) << 1);
                            if $settle {
                                (ts, fb) = take!();
                                wr32(base, ts, 0);
                                wr32(bb, BPAD + 4 * kb, TAG | ts as u32);
                            } else {
                                fb = ENTRY | kb;
                            }
                        }
                    }
                    if s != 0 {
                        if COUNT {
                            bot_from_slot = true;
                        }
                        (nb, ts) = rd_bottom(bb, s);
                        rb = rd32(base, ts + 4) as u64;
                        bw = rd64(base, ts + 8);
                        fb = s;
                    }
                }};
            }
            macro_rules! settle_top {
                () => {{
                    if bs & ENTRY != 0 {
                        let k = bs ^ ENTRY;
                        (fa, bs) = take!();
                        wr32(bb, bs, 0);
                        wr32(bb, BPAD + 4 * k, TAG | bs as u32);
                    }
                }};
            }
            macro_rules! settle_bottom {
                () => {{
                    if fb & ENTRY != 0 {
                        let k = fb ^ ENTRY;
                        (ts, fb) = take!();
                        wr32(base, ts, 0);
                        wr32(bb, BPAD + 4 * k, TAG | ts as u32);
                    }
                }};
            }
            'fresh: loop {
                read_top!(na, false);
                read_bottom!(nb, false);
                if COUNT {
                    phase_dir = 0;
                    prev_loser_slot = false;
                }
                if bs == fb {
                    if aw as u32 & MARK != 0 {
                        if top + 32 > lay.ends[2] || rp + 16 > lay.ends[3] {
                            return Err(Refusal::Invalid);
                        }
                        self.arena_end = top;
                        self.rule_end = rp;
                        self.lz.peak = (tnew - lay.tops) / SLOT;
                        if COUNT {
                            st.cells = (budget - left) as u64;
                        }
                        return Ok(((aw >> 32) as u32, aw as u32, budget - left, st));
                    }
                    if bs & ENTRY == 0 {
                        give!(fa, fb);
                    }
                    continue 'fresh;
                }
                settle_top!();
                settle_bottom!();
                loop {
                    if left == 0 {
                        return Err(Refusal::Budget);
                    }
                    left -= 1;
                    let (la, lb) = (aw & M, bw & M);
                    let len = la + lb;
                    let small = len <= SMALL as u64;
                    if small {
                        copy16(base.add(top), base.add((aw >> 32) as usize));
                        copy16(
                            base.add(top + la.min(16) as usize),
                            base.add((bw >> 32) as usize),
                        );
                    } else {
                        wr64(base, rp, aw);
                        wr64(base, rp + 8, bw);
                    }
                    let word = if small { top } else { rp };
                    top += if small { len as usize } else { 0 };
                    rp += if small { 0 } else { 16 };
                    let cw = len | (word as u64) << 32;
                    if ra == rb {
                        wr32(base, ts + 4, ra as u32);
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        wr32(bb, bs + 4, ts as u32);
                        give!(fa, fb);
                        continue 'fresh;
                    } else if ra > rb {
                        if COUNT {
                            if phase_dir == 1 {
                                st.top_interior_total += 1;
                                if bot_from_slot {
                                    st.top_interior_slot += 1;
                                    if prev_loser_slot {
                                        st.top_interior_slot_to_slot += 1;
                                    }
                                } else {
                                    st.top_interior_stream += 1;
                                }
                            }
                            if nb == bs {
                                st.top_alias_breaks += 1;
                            }
                            prev_loser_slot = bot_from_slot && nb != bs;
                            phase_dir = if nb == bs { 0 } else { 1 };
                        }
                        wr32(base, ts + 4, rb as u32);
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        wr32(bb, fb, rd32(bb, bs));
                        wr64(bb, bs, fb as u64 | (ts as u64) << 32);
                        bs = fb;
                        ra -= rb;
                        read_bottom!(nb, true);
                    } else {
                        if COUNT {
                            if phase_dir == 2 {
                                st.bot_interior_total += 1;
                                if top_from_slot {
                                    st.bot_interior_slot += 1;
                                    if prev_loser_slot {
                                        st.bot_interior_slot_to_slot += 1;
                                    }
                                } else {
                                    st.bot_interior_stream += 1;
                                }
                            }
                            if na == ts {
                                st.bot_alias_breaks += 1;
                            }
                            prev_loser_slot = top_from_slot && na != ts;
                            phase_dir = if na == ts { 0 } else { 2 };
                        }
                        wr32(bb, bs + 4, ts as u32);
                        wr32(base, fa, rd32(base, ts));
                        wr32(base, ts, fa as u32);
                        wr32(base, ts + 4, ra as u32);
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        ts = fa;
                        rb -= ra;
                        read_top!(na, true);
                    }
                }
            }
        }
    }

    /// Verbatim one-scan writer (`src/cells_owned.rs`), with `write_cells` fallback on short cycles.
    #[inline(never)]
    pub fn write_owned(&mut self, word: u32, len: u32, n: usize, out: &mut Vec<u8>) {
        let p = (len & !MARK) as usize;
        let ro = self.lay.rules;
        let nr = (self.rule_end - ro) / 16;
        if p != n || nr == 0 || word as usize != self.rule_end - 16 {
            return self.write_cells(word, len, n, out);
        }
        out.resize(n + 32, 0);
        let dst = out.as_mut_ptr();
        let base = self.buf.as_mut_ptr();
        let pos = self.positions_table(nr);
        // SAFETY: Identical to `src/cells_owned.rs`.
        unsafe {
            let rule = |w: usize| (rd64(base, w), rd64(base, w + 8));
            let (mut w, mut j) = (word as usize, 0usize);
            while w >= ro {
                let (a, b) = rule(w);
                if a as u32 & MARK != 0 {
                    w = (a >> 32) as usize;
                } else {
                    j += a as u32 as usize;
                    w = (b >> 32) as usize;
                }
            }
            let start = (j + SHIFT) % p;
            *pos.add(nr - 1) = ((p - start) % p) as u32;
            let mut tail = nr;
            let (mut na, mut nb) = (u64::MAX, u64::MAX);
            for idx in (0..nr).rev() {
                let at = ro + 16 * idx;
                let (a, b) = (rd64(base, at), rd64(base, at + 8));
                let q = *pos.add(idx);
                if q < p as u32 {
                    let mut right = q + (a as u32 & !MARK);
                    if right >= p as u32 {
                        right -= p as u32;
                    }
                    for (cw, later, d) in [(a, na, q), (b, nb, right)] {
                        let r = (cw >> 32) as usize;
                        if r < ro {
                            copy_small(dst.add(d as usize), base.add(r), (cw as u32 & !MARK) as usize);
                        } else if cw == later {
                            if tail > idx {
                                tail -= 1;
                                wr64(base, ro + 16 * tail, cw);
                                wr64(base, ro + 16 * tail + 8, d as u64);
                            }
                        } else {
                            *pos.add((r - ro) / 16) = d;
                        }
                    }
                }
                (na, nb) = (a, b);
            }
            for i in tail..nr {
                let at = ro + 16 * i;
                let (cw, d) = (rd64(base, at), rd64(base, at + 8) as usize);
                let f = *pos.add(((cw >> 32) as usize - ro) / 16) as usize;
                let l = cw as u32 as usize;
                if f <= p && l <= p - f && d <= p && l <= p - d {
                    copy_long(dst.add(d), dst.add(f), l);
                }
            }
        }
        out.truncate(n);
    }

    fn positions_table(&mut self, nr: usize) -> *mut u32 {
        let base = self.buf.as_mut_ptr();
        // SAFETY: Same top-slot reuse as `src/cells_owned.rs`.
        unsafe {
            let skip = base.add(self.lay.tops).align_offset(4);
            let in_tops = skip < 4 && skip + 4 * nr <= self.lay.ends[0] - self.lay.tops;
            if in_tops {
                let pos = base.add(self.lay.tops + skip) as *mut u32;
                core::ptr::write_bytes(pos, 0xFF, nr);
                pos
            } else {
                if self.pos.capacity() < nr {
                    self.pos = Vec::new();
                    self.pos = vec![NIL; nr];
                } else {
                    self.pos.resize(nr, NIL);
                    self.pos.fill(NIL);
                }
                self.pos.as_mut_ptr()
            }
        }
    }

    /// Verbatim fallback writer (`write_cells` from `src/cells.rs`).
    #[inline(never)]
    pub fn write_cells(&mut self, word: u32, len: u32, n: usize, out: &mut Vec<u8>) {
        let p = (len & !MARK) as usize;
        out.resize(p + 32, 0);
        let ro = self.lay.rules;
        let nr = (self.rule_end - ro) / 16;
        let dst = out.as_mut_ptr();
        let base = self.buf.as_mut_ptr();
        let pos = self.positions_table(nr);
        // SAFETY: Identical to `src/cells.rs::write_cells`.
        unsafe {
            let rule = |w: usize| (rd64(base, w), rd64(base, w + 8));
            let (mut w, mut j) = (word as usize, 0usize);
            while w >= ro {
                let (a, b) = rule(w);
                if a as u32 & MARK != 0 {
                    w = (a >> 32) as usize;
                } else {
                    j += a as u32 as usize;
                    w = (b >> 32) as usize;
                }
            }
            let start = (j + SHIFT) % p;
            let (mut w, mut q) = (word as usize, 0usize);
            while w >= ro {
                let (a, b) = rule(w);
                let la = (a as u32 & !MARK) as usize;
                let (plain, at, next) = if a as u32 & MARK != 0 {
                    (b, q + la, a)
                } else {
                    (a, q, b)
                };
                let d = (at + p - start) % p;
                let lx = plain as u32 as usize;
                if lx <= SMALL as usize {
                    copy_small(dst.add(d), base.add((plain >> 32) as usize), lx);
                } else {
                    let slot = pos.add(((plain >> 32) as usize - ro) / 16);
                    if (d as u32) < *slot {
                        *slot = d as u32;
                    }
                }
                if a as u32 & MARK == 0 {
                    q += la;
                }
                w = (next >> 32) as usize;
            }
            if word as usize >= ro {
                *dst.add((j + p - start) % p) = *base.add(w);
            } else {
                *dst.add((p - start) % p) = *base.add(word as usize);
            }
            for idx in (0..nr).rev() {
                let q = *pos.add(idx);
                if q == NIL {
                    continue;
                }
                let (a, b) = rule(ro + 16 * idx);
                let la = a as u32;
                if la > SMALL {
                    let slot = pos.add(((a >> 32) as usize - ro) / 16);
                    if q < *slot {
                        *slot = q;
                    }
                }
                if b as u32 > SMALL {
                    let slot = pos.add(((b >> 32) as usize - ro) / 16);
                    if q + la < *slot {
                        *slot = q + la;
                    }
                }
            }
            for idx in 0..nr {
                let q = *pos.add(idx);
                if q == NIL {
                    continue;
                }
                let (a, b) = rule(ro + 16 * idx);
                let d = dst.add(q as usize);
                let (ll, rr) = (a as u32 as usize, b as u32 as usize);
                if ll <= SMALL as usize {
                    copy_small(d, base.add((a >> 32) as usize), ll);
                } else {
                    let f = *pos.add(((a >> 32) as usize - ro) / 16);
                    if f != q {
                        copy_long(d, dst.add(f as usize), ll);
                    }
                }
                let d = d.add(ll);
                if rr <= SMALL as usize {
                    copy_small(d, base.add((b >> 32) as usize), rr);
                } else {
                    let f = *pos.add(((b >> 32) as usize - ro) / 16);
                    if f != q + ll as u32 {
                        copy_long(d, dst.add(f as usize), rr);
                    }
                }
            }
            let (mut w, mut q) = (word as usize, 0usize);
            while w >= ro {
                let (a, b) = rule(w);
                let la = (a as u32 & !MARK) as usize;
                let (plain, at, next) = if a as u32 & MARK != 0 {
                    (b, q + la, a)
                } else {
                    (a, q, b)
                };
                let d = (at + p - start) % p;
                let lx = plain as u32 as usize;
                if lx > SMALL as usize {
                    let f = *pos.add(((plain >> 32) as usize - ro) / 16) as usize;
                    if f != d {
                        copy_long(dst.add(d), dst.add(f), lx);
                    }
                }
                if a as u32 & MARK == 0 {
                    q += la;
                }
                w = (next >> 32) as usize;
            }
        }
        let mut have = p.min(n);
        while have < n {
            let more = have.min(n - have);
            out.copy_within(..more, have);
            have += more;
        }
        out.truncate(n);
    }
}

/// Encode a BWT column `ll` into `runs::front` u16 records (`byte << 8 | len`, len in 1..=127).
pub fn column_to_recs(ll: &[u8]) -> Vec<u16> {
    let mut recs = Vec::new();
    let mut i = 0;
    while i < ll.len() {
        let c = ll[i];
        let mut j = i + 1;
        while j < ll.len() && ll[j] == c {
            j += 1;
        }
        let mut rem = j - i;
        while rem > 0 {
            let chunk = rem.min(127);
            recs.push(((c as u16) << 8) | chunk as u16);
            rem -= chunk;
        }
        i = j;
    }
    recs
}

/// Direct LF walk oracle for exact byte verification.
pub fn lf_walk_oracle(ll: &[u8], p: u32) -> Vec<u8> {
    let n = ll.len();
    let mut counts = [0u32; 256];
    for &c in ll {
        counts[c as usize] += 1;
    }
    let mut base = [0u32; 256];
    let mut sum = 0u32;
    for c in 0..256 {
        base[c] = sum;
        sum += counts[c];
    }
    let mut lf = vec![0u32; n];
    for (i, &c) in ll.iter().enumerate() {
        let idx = base[c as usize] as usize;
        base[c as usize] += 1;
        lf[idx] = i as u32;
    }
    let mut out = Vec::with_capacity(n);
    let mut row = lf[p as usize] as usize;
    for _ in 0..n {
        out.push(ll[row]);
        row = lf[row] as usize;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn verify_column(k_ctrl: &mut ProbeKernel, k_geo: &mut ProbeKernel, k_win: &mut ProbeKernel, ll: &[u8], p: u32) {
        let recs = column_to_recs(ll);
        let n = ll.len();
        let want = lf_walk_oracle(ll, p);

        let mut out_ctrl: Vec<u8> = want.iter().map(|b| !b).collect();
        k_ctrl.slots(n, &recs, p, n, &mut out_ctrl).unwrap();
        let (w0, l0, c0) = k_ctrl.induce_cells_control(n, &mut out_ctrl).unwrap();
        let rules_ctrl = k_ctrl.rule_bytes().to_vec();
        let arena_ctrl = k_ctrl.arena_bytes().to_vec();
        k_ctrl.write_owned(w0, l0, n, &mut out_ctrl);
        assert_eq!(out_ctrl, want, "control failed on {ll:?} p={p}");

        let mut out_geo: Vec<u8> = want.iter().map(|b| !b).collect();
        k_geo.slots(n, &recs, p, n, &mut out_geo).unwrap();
        let (w1, l1, c1) = k_geo.induce_cells_splice_geo(n, &mut out_geo).unwrap();
        assert_eq!((w1, l1, c1), (w0, l0, c0), "splice_geo header mismatch on {ll:?} p={p}");
        assert_eq!(k_geo.rule_bytes(), rules_ctrl.as_slice(), "splice_geo rule stream mismatch on {ll:?} p={p}");
        assert_eq!(k_geo.arena_bytes(), arena_ctrl.as_slice(), "splice_geo arena bytes mismatch on {ll:?} p={p}");
        k_geo.write_owned(w1, l1, n, &mut out_geo);
        assert_eq!(out_geo, want, "splice_geo bytes failed on {ll:?} p={p}");

        let mut out_win: Vec<u8> = want.iter().map(|b| !b).collect();
        k_win.slots(n, &recs, p, n, &mut out_win).unwrap();
        let (w2, l2, c2) = k_win.induce_cells_splice_winreg(n, &mut out_win).unwrap();
        assert_eq!((l2, c2), (l0, c0), "splice_winreg len/cells mismatch on {ll:?} p={p}");
        k_win.write_owned(w2, l2, n, &mut out_win);
        assert_eq!(out_win, want, "splice_winreg bytes failed on {ll:?} p={p}");

        // Lazy control vs lazy_splice (bit-exact rules + arena + peak pool)
        let mut out_lc: Vec<u8> = want.iter().map(|b| !b).collect();
        k_ctrl.slots_lazy(n, &recs, p, n, &mut out_lc).unwrap();
        let (w3, l3, c3) = k_ctrl.induce_lazy_control(n, &mut out_lc).unwrap();
        let rules_lc = k_ctrl.rule_bytes().to_vec();
        let arena_lc = k_ctrl.arena_bytes().to_vec();
        let peak_lc = k_ctrl.lz.peak;
        k_ctrl.write_owned(w3, l3, n, &mut out_lc);
        assert_eq!(out_lc, want, "lazy_control bytes failed on {ll:?} p={p}");

        let mut out_ls: Vec<u8> = want.iter().map(|b| !b).collect();
        k_geo.slots_lazy(n, &recs, p, n, &mut out_ls).unwrap();
        let (w4, l4, c4) = k_geo.induce_lazy_splice(n, &mut out_ls).unwrap();
        assert_eq!((w4, l4, c4), (w3, l3, c3), "lazy_splice header mismatch on {ll:?} p={p}");
        assert_eq!(k_geo.lz.peak, peak_lc, "lazy_splice peak pool mismatch on {ll:?} p={p}");
        assert_eq!(k_geo.rule_bytes(), rules_lc.as_slice(), "lazy_splice rule stream mismatch on {ll:?} p={p}");
        assert_eq!(k_geo.arena_bytes(), arena_lc.as_slice(), "lazy_splice arena bytes mismatch on {ll:?} p={p}");
        k_geo.write_owned(w4, l4, n, &mut out_ls);
        assert_eq!(out_ls, want, "lazy_splice bytes failed on {ll:?} p={p}");
    }

    #[test]
    fn exhaustive_binary_through_10() {
        let mut k0 = ProbeKernel::default();
        let mut k1 = ProbeKernel::default();
        let mut k2 = ProbeKernel::default();
        let mut cases = 0usize;
        for n in 1..=10 {
            for bits in 0..(1usize << n) {
                let ll: Vec<u8> = (0..n).map(|i| ((bits >> i) & 1) as u8).collect();
                for p in 0..n as u32 {
                    verify_column(&mut k0, &mut k1, &mut k2, &ll, p);
                    cases += 1;
                }
            }
        }
        assert_eq!(cases, 18434);
    }

    #[test]
    fn exhaustive_ternary_through_7() {
        let mut k0 = ProbeKernel::default();
        let mut k1 = ProbeKernel::default();
        let mut k2 = ProbeKernel::default();
        let mut cases = 0usize;
        for n in 1..=7 {
            let total = 3usize.pow(n as u32);
            for mut code in 0..total {
                let mut ll = Vec::with_capacity(n);
                for _ in 0..n {
                    ll.push((code % 3) as u8);
                    code /= 3;
                }
                for p in 0..n as u32 {
                    verify_column(&mut k0, &mut k1, &mut k2, &ll, p);
                    cases += 1;
                }
            }
        }
        assert_eq!(cases, 21324);
    }

    /// Deliberately weaker splice omitting the `s == bs0` / `s == ts0` alias guard to prove
    /// the aliasing boundary counterexample constructively.
    unsafe fn induce_unguarded_alias_top(k: &mut ProbeKernel, budget: usize, out: &mut Vec<u8>) -> Result<(u32, u32, usize), Refusal> {
        const M: u64 = 0xFFFF_FFFF;
        let rr = k.letters;
        let lay = k.lay;
        let base = k.buf.as_mut_ptr();
        let bb = out.as_mut_ptr();
        // SAFETY: Test-only reproduction of the tempting weaker invariant without `s == bs0`.
        unsafe {
            let mut top = lay.arena + BYTES as usize + 256 + 16;
            let mut rp = lay.rules;
            let (ft0, fb0) = (lay.tops + rr * SLOT, lay.bots + rr * BSLOT);
            let mut cells = 0usize;
            let (mut sa, mut sb) = (ft0 - SLOT, fb0 - BSLOT);
            'fresh: loop {
                let na = rd32(base, sa) as usize;
                let mut ra = rd32(base, sa + 4) as u64;
                let aw = rd64(base, sa + 8);
                let mut bs = rd_other(base, sa);
                let (mut nb, mut ts) = rd_bottom(bb, sb);
                let mut rb = rd32(base, ts + 4) as u64;
                let mut bw = rd64(base, ts + 8);
                let mut fb = sb;
                if bs == sb {
                    if aw as u32 & MARK != 0 {
                        k.arena_end = top;
                        k.rule_end = rp;
                        return Ok(((aw >> 32) as u32, aw as u32, cells));
                    }
                    (sa, sb) = (na, nb);
                    continue 'fresh;
                }
                loop {
                    if cells == budget {
                        return Err(Refusal::Budget);
                    }
                    cells += 1;
                    let (la, lb) = (aw & M, bw & M);
                    let len = la + lb;
                    let small = len <= SMALL as u64;
                    if small {
                        copy16(base.add(top), base.add((aw >> 32) as usize));
                        copy16(base.add(top + la.min(16) as usize), base.add((bw >> 32) as usize));
                    } else {
                        wr64(base, rp, aw);
                        wr64(base, rp + 8, bw);
                    }
                    let word = if small { top } else { rp };
                    top += if small { len as usize } else { 0 };
                    rp += if small { 0 } else { 16 };
                    let cw = len | (word as u64) << 32;
                    if ra == rb {
                        wr32(base, ts + 4, ra as u32);
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        wr32(bb, bs + 4, ts as u32);
                        (sa, sb) = (na, nb);
                        continue 'fresh;
                    } else if ra > rb {
                        // BUGGY WEAKER INVARIANT: peek `s = nb` BEFORE committing `bb[bs0]`,
                        // assuming `nb != bs0`! When `nb == bs0`, `rd_bottom(bb, s)` reads the
                        // stale pre-cut `A` instead of the newly cut cell 1!
                        let bs0 = bs;
                        let fb1 = fb;
                        let p_bs = rd32(bb, bs0);
                        wr32(base, ts + 4, rb as u32);
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs0);
                        ra -= rb;
                        let s = nb;
                        let (cur_nb, cur_ts) = rd_bottom(bb, s);
                        let cur_rb = rd32(base, cur_ts + 4) as u64;
                        let cur_bw = rd64(base, cur_ts + 8);
                        wr32(bb, fb1, p_bs);
                        wr64(bb, bs0, fb1 as u64 | (ts as u64) << 32);
                        bs = fb1;
                        fb = s;
                        nb = cur_nb;
                        ts = cur_ts;
                        rb = cur_rb;
                        bw = cur_bw;
                    } else {
                        return Err(Refusal::Invalid);
                    }
                }
            }
        }
    }

    #[test]
    fn counterexamples_to_weaker_invariants() {
        // Counterexample 1: Self-adjacent aliasing (`nb == bs0` and `na == ts0`).
        // Column [1, 0, 0, 0, 0, 0] with p = 0 has top [1(1,mark), 0(5)] and bottom [0(5), 1(1,mark)].
        // Step 1 has ra = 5 > rb = 1 and nb == bs0 immediately.
        let ll_alias_top = vec![1, 0, 0, 0, 0, 0];
        let recs = column_to_recs(&ll_alias_top);
        let want = lf_walk_oracle(&ll_alias_top, 0);
        let mut k = ProbeKernel::default();
        let mut out = Vec::new();
        k.slots(6, &recs, 0, 6, &mut out).unwrap();
        let st = k.census_eager(6, &mut out).unwrap();
        assert_eq!(st.top_alias_breaks, 4, "exact 4 self-adjacent wraps on [1,0,0,0,0,0]: {st:?}");

        // Prove constructively that the unguarded weaker splice fails on this witness:
        k.slots(6, &recs, 0, 6, &mut out).unwrap();
        // SAFETY: `slots` initialized all regions for n = 6.
        let buggy = unsafe { induce_unguarded_alias_top(&mut k, 6, &mut out) };
        let buggy_failed = match buggy {
            Err(_) => true,
            Ok((w, l, _)) => {
                k.write_owned(w, l, 6, &mut out);
                out != want
            }
        };
        assert!(buggy_failed, "unguarded alias peek must fail on [1,0,0,0,0,0]");

        // Symmetric bottom-winner aliasing (`na == ts0`):
        let ll_alias_bot = vec![1, 1, 1, 1, 1, 0];
        let recs_b = column_to_recs(&ll_alias_bot);
        k.slots(6, &recs_b, 5, 6, &mut out).unwrap();
        let st_b = k.census_eager(6, &mut out).unwrap();
        assert_eq!(st_b.bot_alias_breaks, 4, "exact 4 bottom self-adjacent wraps on [1,1,1,1,1,0]: {st_b:?}");

        // Counterexample 2: Loser-1 stale slot width/other after an opposite-direction phase.
        // Column [0, 1, 1, 1, 0, 0] with p = 0 has top [0(1,m), 1(3), 0(2)] and bottom
        // [0(1,m), 0(2), 1(3)]: step 1 is ra=2 < rb=3 (bot wins, rb->1 in register only, ts1
        // is promised fa1 whose memory still holds old width 2), step 2 is ra=3 > rb=1 so
        // loser 1's slot ts1+4 is STALE (holds 2, not 1)!
        let ll_flip_top = vec![0, 1, 1, 1, 0, 0];
        let recs_ft = column_to_recs(&ll_flip_top);
        k.slots(6, &recs_ft, 0, 6, &mut out).unwrap();
        let st_ft = k.census_eager(6, &mut out).unwrap();
        assert!(
            st_ft.loser1_stale_top > 0,
            "expected loser1_stale_top > 0 on {ll_flip_top:?}: {st_ft:?}"
        );
        // Verify directly on the raw slot buffer that after step 1 (rb=3 > ra=2), the promised
        // slot `fa1` still holds width 2 in memory while register `rb` is 1, so omitting
        // `wr32(base, ts + 4, rb)` on step 2 leaves width 2 (wrong!) in the new cell's slot.
        k.slots(6, &recs_ft, 0, 6, &mut out).unwrap();
        // SAFETY: `slots` initialized all 3 top slots at [PAD, PAD + 3*SLOT).
        unsafe {
            let base = k.buf.as_mut_ptr();
            let fa1 = k.lay.tops + 2 * SLOT; // last top slot: letter 0(2)
            assert_eq!(rd32(base, fa1 + 4), 2, "fa1 initially holds width 2");
        }

        // Symmetric [0, 1, 1, 0, 0, 0] with p = 0: step 1 is ra=3 > rb=2 (top wins, ra->1 in
        // register only), step 2 is ra=1 < rb=3 so loser 1's fa1+4 is STALE!
        let ll_flip_bot = vec![0, 1, 1, 0, 0, 0];
        let recs_fb = column_to_recs(&ll_flip_bot);
        k.slots(6, &recs_fb, 0, 6, &mut out).unwrap();
        let st_fb = k.census_eager(6, &mut out).unwrap();
        assert!(
            st_fb.loser1_stale_bot > 0,
            "expected loser1_stale_bot > 0 on {ll_flip_bot:?}: {st_fb:?}"
        );
    }

    #[test]
    fn counterexample_unmodified_write_owned_breaks_on_long_rule_sharing() {
        // Constructive proof that sharing a long (>16 B) rule ID breaks unmodified `write_owned`,
        // whereas `splice_geo` keeps distinct physical rule IDs and stays 100% byte-exact:
        // Build a synthetic full-period 3-rule grammar:
        //   r0 = (10-byte arena A, 10-byte arena B)         [len 20, long]
        //   r1 = (r0, 5-byte arena C)                       [len 25, long, uses r0 on left]
        //   r2 = (1-byte marked X, r0)                      [len 21|MARK, uses r0 on right]
        //   r3 = (r1, r2)                                   [len 46|MARK, root: r0 appears in r1 (left) and r2 (right)!]
        // Because r0 is shared between r1 (left) and r2 (right), `owned_scan`'s consecutive
        // same-side test (`w == later`) sees `r0` at r2 (right) and sets `pos[r0] = pos_in_r2`,
        // then at r1 (left) `r0 != na` (since `na` was `1|MARK`, not `r0`), so r1 OVERWRITES
        // `pos[r0] = pos_in_r1` without enqueuing a copy for r2! Thus r2's copy of r0 is left
        // unwritten (all zeros) by unmodified `write_owned`, while `write_cells` writes it exactly!
        let mut k = ProbeKernel::default();
        let arena_base = PAD + 16 * SLOT + GAP;
        let rules_base = arena_base + BYTES as usize + 256 + 16 + 1024 + GAP;
        let total = rules_base + 16 * 16 + GAP;
        k.buf = vec![0u8; total];
        k.lay = Layout {
            tops: PAD,
            bots: BPAD,
            arena: arena_base,
            rules: rules_base,
            ends: [PAD + 16 * SLOT, BPAD + 16 * BSLOT, rules_base - GAP, total - GAP],
        };
        let a_off = arena_base + BYTES as usize + 256 + 16;
        let b_off = a_off + 32;
        let c_off = b_off + 32;
        let x_off = arena_base + BYTES as usize + b'X' as usize;
        k.buf[a_off..a_off + 10].copy_from_slice(b"0123456789");
        k.buf[b_off..b_off + 10].copy_from_slice(b"abcdefghij");
        k.buf[c_off..c_off + 5].copy_from_slice(b"ZZZZZ");
        k.buf[x_off] = b'X';
        let wa = 10u64 | ((a_off as u64) << 32);
        let wb = 10u64 | ((b_off as u64) << 32);
        let wc = 5u64 | ((c_off as u64) << 32);
        let wx = (1u64 | MARK as u64) | ((x_off as u64) << 32);

        let r0 = rules_base;
        let r1 = rules_base + 16;
        let r2 = rules_base + 32;
        let r3 = rules_base + 48;
        let wr0 = 20u64 | ((r0 as u64) << 32);
        let wr1 = 25u64 | ((r1 as u64) << 32);
        let wr2 = (21u64 | MARK as u64) | ((r2 as u64) << 32);
        // SAFETY: `k.buf` was allocated with `total` bytes covering `r0..r3+16`.
        unsafe {
            let base = k.buf.as_mut_ptr();
            wr64(base, r0, wa);
            wr64(base, r0 + 8, wb);
            wr64(base, r1, wr0);
            wr64(base, r1 + 8, wc);
            wr64(base, r2, wx);
            wr64(base, r2 + 8, wr0);
            wr64(base, r3, wr1);
            wr64(base, r3 + 8, wr2);
        }
        k.rule_end = rules_base + 64;

        let mut out_cells = vec![0xAAu8; 46];
        k.write_cells(r3 as u32, 46 | MARK, 46, &mut out_cells);
        // Expected rotated cyclic word starting SHIFT=1 after 'X':
        // Full word = r1(0123456789abcdefghijZZZZZ) + r2(X + 0123456789abcdefghij)
        // Starting after X: 0123456789abcdefghij + 0123456789abcdefghijZZZZZ + X
        let expected = b"0123456789abcdefghij0123456789abcdefghijZZZZZX";
        assert_eq!(out_cells.as_slice(), expected, "write_cells expands shared DAG exactly");

        let mut out_owned = vec![0xAAu8; 46];
        k.write_owned(r3 as u32, 46 | MARK, 46, &mut out_owned);
        assert_ne!(
            out_owned.as_slice(),
            expected,
            "unmodified write_owned MUST fail when a long (>16 B) rule ID is shared across non-consecutive/opposite sides"
        );
    }
}
