#![deny(unsafe_op_in_unsafe_fn)]

use std::hint::black_box;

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
const TAG: u32 = 1 << 31;
const ROW: u32 = 1 << 30;
const LEN_BITS: u32 = 22;

#[derive(Clone, Copy, Default)]
struct Layout {
    tops: usize,
    bots: usize,
    arena: usize,
    rules: usize,
    ends: [usize; 4],
}

#[derive(Clone, Copy)]
struct LazyState {
    tby: usize,
    bend: usize,
    nt: [u32; 256],
}

impl Default for LazyState {
    fn default() -> Self {
        Self {
            tby: 0,
            bend: 0,
            nt: [0; 256],
        }
    }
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
    // SAFETY: caller supplies an initialized top slot.
    unsafe { rd32(base, slot + 16) as usize }
}

#[inline(always)]
unsafe fn wr_other(base: *mut u8, slot: usize, other: usize) {
    // SAFETY: caller supplies an in-bounds top slot.
    unsafe { wr32(base, slot + 16, other as u32) }
}

#[inline(always)]
unsafe fn rd_bottom(base: *const u8, slot: usize) -> (usize, usize) {
    // SAFETY: caller supplies an initialized bottom slot.
    let v = unsafe { rd64(base, slot) };
    (v as u32 as usize, (v >> 32) as usize)
}

#[inline(always)]
fn prefetch(p: *const u8) {
    #[cfg(target_arch = "x86_64")]
    // SAFETY: prefetch is a non-faulting hint.
    unsafe {
        core::arch::x86_64::_mm_prefetch(p.cast(), core::arch::x86_64::_MM_HINT_T0);
    }
    let _ = p;
}

#[inline(always)]
unsafe fn copy16(dst: *mut u8, src: *const u8) {
    // SAFETY: caller provides 16 readable/writable bytes.
    unsafe {
        dst.cast::<[u8; 16]>()
            .write_unaligned(src.cast::<[u8; 16]>().read_unaligned());
    }
}

#[inline(always)]
unsafe fn rd16(src: *const u8) -> [u8; 16] {
    // SAFETY: caller provides 16 readable bytes.
    unsafe { src.cast::<[u8; 16]>().read_unaligned() }
}

#[inline(always)]
unsafe fn wr16(dst: *mut u8, v: [u8; 16]) {
    // SAFETY: caller provides 16 writable bytes.
    unsafe { dst.cast::<[u8; 16]>().write_unaligned(v) }
}

#[inline(always)]
unsafe fn copy_small(dst: *mut u8, src: *const u8, len: usize) {
    // SAFETY: caller provides non-overlapping initialized bytes.
    unsafe { core::ptr::copy_nonoverlapping(src, dst, len) }
}

#[inline(always)]
unsafe fn copy_long(dst: *mut u8, src: *const u8, len: usize) {
    // SAFETY: caller provides initialized output bytes.
    unsafe { core::ptr::copy(src, dst, len) }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EagerArm {
    /// Control: exact copy of shipped `src/cells.rs::induce_cells`
    E0Control,
    /// Phase-hoisted geometry: split T-phase and B-phase loops with hoisted outer link
    E1PhaseOuter,
    /// E1 + winner word/branch hoist (zero `small` branch when winner > 16B; 16B XMM load once per short phase)
    E2PhaseWinner,
    /// E2 + zero-hash physical-handle equal-loser inline reuse inside short-winner T-phases
    E3PhaseEqInline,
    /// E1 + zero-hash physical-handle equal-loser inline reuse (no 4-way winner-split code bloat)
    E4OuterEqInline,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LazyArm {
    /// Control: exact copy of shipped `src/cells_lazy_induce.rs`
    L0Control,
    /// Single-loop boundary forwarding with `prev_dir` state (tests register/branch cost)
    L1OuterOnly,
    /// Phase-hoisted geometry + 4-way winner word/branch hoist in lazy induction
    L2PhaseWinner,
    /// Exact E1 mirror on Lazy: dedicated T-phase and B-phase loops with hoisted outer link (no prev_dir, no 4-way split)
    L3PhaseOuter,
}

#[derive(Default)]
pub struct ProtoKernel {
    buf: Vec<u8>,
    lay: Layout,
    rule_end: usize,
    letters: usize,
    lz: LazyState,
    pos: Vec<u32>,
}

impl ProtoKernel {
    fn slots_eager(&mut self, recs: &[u16], n: usize, p: u32, budget: usize, out: &mut Vec<u8>) {
        let mut cnt = [0u32; 257];
        let (mut prev, mut row, mut start) = (256usize, 0u32, 0u32);
        let (mut at, mut at_start) = (0usize, 0u32);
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
            row += len;
        }
        assert_eq!(row as usize, n);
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
        let arena = tops + cap;
        let rules = arena + BYTES as usize + 256 + 16 + 16 * budget + 32;
        let allocation = rules + 16 * budget + 16;

        let lay = Layout {
            tops,
            bots,
            arena,
            rules,
            ends: [tops + cap, bots + bcap, rules, allocation],
        };
        if self.buf.len() < allocation {
            self.buf = Vec::new();
            self.buf = vec![0; allocation];
        }
        if out.len() < bots + bcap {
            out.resize(bots + bcap, 0);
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
        // SAFETY: exact mirror of `src/cells.rs::slots`.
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
    }

    fn slots_lazy(&mut self, recs: &[u16], n: usize, p: u32, budget: usize, out: &mut Vec<u8>) {
        let mut cnt = [0u32; 257];
        let (mut prev, mut row, mut start) = (256usize, 0u32, 0u32);
        let (mut at, mut at_start) = (0usize, 0u32);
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
            row += len;
        }
        assert_eq!(row as usize, n);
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
        let arena = tops + cap;
        let rules = arena + BYTES as usize + 256 + 16 + 16 * budget + 32;
        let allocation = rules + 16 * budget + 16;
        let tby = BPAD + 4 * letters;
        let streams = tby + letters;
        let bots = streams;
        let bend = bots + letters * BSLOT;

        let lay = Layout {
            tops,
            bots,
            arena,
            rules,
            ends: [tops + cap, streams, rules, allocation],
        };
        if self.buf.len() < allocation {
            self.buf = Vec::new();
            self.buf = vec![0; allocation];
        }
        if out.len() < bend {
            out.resize(bend, 0);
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
        // SAFETY: exact mirror of `src/cells_lazy.rs::slots_lazy`.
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
        self.lz = LazyState { tby, bend, nt };
    }

    /// E0: Exact unmodified copy of `src/cells.rs::induce_cells`.
    #[inline(never)]
    fn induce_e0(&mut self, budget: usize, out: &mut Vec<u8>) -> (u32, u32, usize) {
        const M: u64 = 0xFFFF_FFFF;
        let rr = self.letters;
        let lay = self.lay;
        let base = self.buf.as_mut_ptr();
        let bb = out.as_mut_ptr();
        // SAFETY: exact mirror of `src/cells.rs::induce_cells`.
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
            let last_top = ft0 - SLOT;
            macro_rules! ahead {
                ($s:expr) => {{
                    let far = $s - FAR * SLOT;
                    prefetch(bb.wrapping_add(rd32(base, far + 16) as usize));
                    prefetch(base.wrapping_add(rd32(base, far + 12) as usize));
                }};
            }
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
                        self.rule_end = rp;
                        return ((aw >> 32) as u32, aw as u32, cells);
                    }
                    (sa, sb) = (na, nb);
                    continue 'fresh;
                }
                loop {
                    assert!(cells < budget);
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

    /// E1 / E4: Phase-hoisted geometry (outer-link boundary forwarding in dedicated T-phase & B-phase loops),
    /// with optional zero-hash physical-handle equal-loser inline reuse (`EQ_INLINE`).
    #[inline(never)]
    fn induce_e1<const EQ_INLINE: bool>(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> (u32, u32, usize) {
        const M: u64 = 0xFFFF_FFFF;
        let rr = self.letters;
        let lay = self.lay;
        let base = self.buf.as_mut_ptr();
        let bb = out.as_mut_ptr();
        // SAFETY: exact same slot bounds as `induce_e0`; outer link `outer_b`/`outer_t` is invariant
        // across consecutive strict cuts of the same winner and flushed to the final promised slot
        // before any equal/opposite cut exits the phase.
        unsafe {
            let mut top = lay.arena + BYTES as usize + 256 + 16;
            let mut rp = lay.rules;
            let (ft0, fb0) = (lay.tops + rr * SLOT, lay.bots + rr * BSLOT);
            let mut cells = 0usize;
            let (mut sa, mut sb) = (ft0 - SLOT, fb0 - BSLOT);
            let last_top = ft0 - SLOT;
            macro_rules! ahead {
                ($s:expr) => {{
                    let far = $s - FAR * SLOT;
                    prefetch(bb.wrapping_add(rd32(base, far + 16) as usize));
                    prefetch(base.wrapping_add(rd32(base, far + 12) as usize));
                }};
            }
            macro_rules! ahead_bottom {
                ($s:expr) => {{
                    let far = $s - FAR * BSLOT;
                    prefetch(base.wrapping_add(rd32(bb, far + 4) as usize));
                    let near = (rd32(bb, $s - NEAR * BSLOT + 4) as usize).min(last_top);
                    prefetch(base.wrapping_add(rd32(base, near + 12) as usize));
                }};
            }
            macro_rules! make_word {
                ($aw:expr, $bw:expr) => {{
                    let (la, lb) = ($aw & M, $bw & M);
                    let len = la + lb;
                    let small = len <= SMALL as u64;
                    if small {
                        copy16(base.add(top), base.add(($aw >> 32) as usize));
                        copy16(
                            base.add(top + la.min(16) as usize),
                            base.add(($bw >> 32) as usize),
                        );
                    } else {
                        wr64(base, rp, $aw);
                        wr64(base, rp + 8, $bw);
                    }
                    let word = if small { top } else { rp };
                    top += if small { len as usize } else { 0 };
                    rp += if small { 0 } else { 16 };
                    len | (word as u64) << 32
                }};
            }

            'fresh: loop {
                let mut na = rd32(base, sa) as usize;
                let mut ra = rd32(base, sa + 4) as u64;
                let mut aw = rd64(base, sa + 8);
                let mut bs = rd_other(base, sa);
                let (mut nb, mut ts) = rd_bottom(bb, sb);
                let mut rb = rd32(base, ts + 4) as u64;
                let mut bw = rd64(base, ts + 8);
                let (mut fa, mut fb) = (sa, sb);
                ahead!(sa);
                ahead_bottom!(sb);
                if bs == sb {
                    if aw as u32 & MARK != 0 {
                        self.rule_end = rp;
                        return ((aw >> 32) as u32, aw as u32, cells);
                    }
                    (sa, sb) = (na, nb);
                    continue 'fresh;
                }
                loop {
                    if ra == rb {
                        assert!(cells < budget);
                        cells += 1;
                        let cw = make_word!(aw, bw);
                        wr32(base, ts + 4, ra as u32);
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        wr32(bb, bs + 4, ts as u32);
                        (sa, sb) = (na, nb);
                        continue 'fresh;
                    } else if ra > rb {
                        // T-phase: hoist outer_b once for the entire strict T-streak!
                        let outer_b = rd32(bb, bs);
                        let mut prev_bw = u64::MAX;
                        let mut prev_cw = 0u64;
                        loop {
                            assert!(cells < budget);
                            cells += 1;
                            let cw = if EQ_INLINE && bw == prev_bw {
                                prev_cw
                            } else {
                                let (la, lb) = (aw & M, bw & M);
                                let len = la + lb;
                                let small = len <= SMALL as u64;
                                if small {
                                    copy16(base.add(top), base.add((aw >> 32) as usize));
                                    copy16(
                                        base.add(top + la.min(16) as usize),
                                        base.add((bw >> 32) as usize),
                                    );
                                    let w = len | (top as u64) << 32;
                                    top += len as usize;
                                    if EQ_INLINE {
                                        prev_bw = bw;
                                        prev_cw = w;
                                    }
                                    w
                                } else {
                                    wr64(base, rp, aw);
                                    wr64(base, rp + 8, bw);
                                    let w = len | (rp as u64) << 32;
                                    rp += 16;
                                    w
                                }
                            };
                            wr32(base, ts + 4, rb as u32);
                            wr64(base, ts + 8, cw);
                            wr_other(base, ts, bs);
                            wr64(bb, bs, fb as u64 | (ts as u64) << 32);
                            bs = fb;
                            ra -= rb;
                            let s = nb;
                            fb = s;
                            ahead_bottom!(s);
                            (nb, ts) = rd_bottom(bb, s);
                            rb = rd32(base, ts + 4) as u64;
                            bw = rd64(base, ts + 8);
                            if ra <= rb {
                                wr32(bb, bs, outer_b);
                                break;
                            }
                        }
                    } else {
                        // B-phase: hoist outer_t once for the entire strict B-streak!
                        let outer_t = rd32(base, ts);
                        loop {
                            assert!(cells < budget);
                            cells += 1;
                            let cw = make_word!(aw, bw);
                            wr32(bb, bs + 4, ts as u32);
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
                            if rb <= ra {
                                wr32(base, ts, outer_t);
                                break;
                            }
                        }
                    }
                }
            }
        }
    }

    /// E2 / E3: Phase-hoisted geometry + winner word/branch hoist (+ optional equal-loser physical-handle inline reuse).
    #[inline(never)]
    fn induce_e2_e3<const EQ_INLINE: bool>(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> (u32, u32, usize) {
        const M: u64 = 0xFFFF_FFFF;
        let rr = self.letters;
        let lay = self.lay;
        let base = self.buf.as_mut_ptr();
        let bb = out.as_mut_ptr();
        // SAFETY: exact same slot bounds as `induce_e1`; winner bytes loaded once for short-winner phases;
        // when `EQ_INLINE` is true, reusing an earlier arena offset for identical `(aw, bw)` when `small`
        // preserves exact spelling and leaves all long rules and one-scan writer ownership unchanged.
        unsafe {
            let mut top = lay.arena + BYTES as usize + 256 + 16;
            let mut rp = lay.rules;
            let (ft0, fb0) = (lay.tops + rr * SLOT, lay.bots + rr * BSLOT);
            let mut cells = 0usize;
            let (mut sa, mut sb) = (ft0 - SLOT, fb0 - BSLOT);
            let last_top = ft0 - SLOT;
            macro_rules! ahead {
                ($s:expr) => {{
                    let far = $s - FAR * SLOT;
                    prefetch(bb.wrapping_add(rd32(base, far + 16) as usize));
                    prefetch(base.wrapping_add(rd32(base, far + 12) as usize));
                }};
            }
            macro_rules! ahead_bottom {
                ($s:expr) => {{
                    let far = $s - FAR * BSLOT;
                    prefetch(base.wrapping_add(rd32(bb, far + 4) as usize));
                    let near = (rd32(bb, $s - NEAR * BSLOT + 4) as usize).min(last_top);
                    prefetch(base.wrapping_add(rd32(base, near + 12) as usize));
                }};
            }

            'fresh: loop {
                let mut na = rd32(base, sa) as usize;
                let mut ra = rd32(base, sa + 4) as u64;
                let mut aw = rd64(base, sa + 8);
                let mut bs = rd_other(base, sa);
                let (mut nb, mut ts) = rd_bottom(bb, sb);
                let mut rb = rd32(base, ts + 4) as u64;
                let mut bw = rd64(base, ts + 8);
                let (mut fa, mut fb) = (sa, sb);
                ahead!(sa);
                ahead_bottom!(sb);
                if bs == sb {
                    if aw as u32 & MARK != 0 {
                        self.rule_end = rp;
                        return ((aw >> 32) as u32, aw as u32, cells);
                    }
                    (sa, sb) = (na, nb);
                    continue 'fresh;
                }
                loop {
                    if ra == rb {
                        assert!(cells < budget);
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
                        wr32(base, ts + 4, ra as u32);
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        wr32(bb, bs + 4, ts as u32);
                        (sa, sb) = (na, nb);
                        continue 'fresh;
                    } else if ra > rb {
                        let outer_b = rd32(bb, bs);
                        let la = aw & M;
                        if la > SMALL as u64 {
                            // Long or marked winner A: EVERY cut in this T-phase is guaranteed LONG!
                            loop {
                                assert!(cells < budget);
                                cells += 1;
                                let len = la + (bw & M);
                                wr64(base, rp, aw);
                                wr64(base, rp + 8, bw);
                                let cw = len | (rp as u64) << 32;
                                rp += 16;
                                wr32(base, ts + 4, rb as u32);
                                wr64(base, ts + 8, cw);
                                wr_other(base, ts, bs);
                                wr64(bb, bs, fb as u64 | (ts as u64) << 32);
                                bs = fb;
                                ra -= rb;
                                let s = nb;
                                fb = s;
                                ahead_bottom!(s);
                                (nb, ts) = rd_bottom(bb, s);
                                rb = rd32(base, ts + 4) as u64;
                                bw = rd64(base, ts + 8);
                                if ra <= rb {
                                    wr32(bb, bs, outer_b);
                                    break;
                                }
                            }
                        } else {
                            // Short unmarked winner A: load A's 16 bytes ONCE into an XMM register!
                            let abytes = rd16(base.add((aw >> 32) as usize));
                            let la_u = la as usize;
                            let mut prev_bw = u64::MAX;
                            let mut prev_cw = 0u64;
                            loop {
                                assert!(cells < budget);
                                cells += 1;
                                let cw = if EQ_INLINE && bw == prev_bw {
                                    prev_cw
                                } else {
                                    let len = la + (bw & M);
                                    if len <= SMALL as u64 {
                                        wr16(base.add(top), abytes);
                                        copy16(base.add(top + la_u), base.add((bw >> 32) as usize));
                                        let w = len | (top as u64) << 32;
                                        top += len as usize;
                                        if EQ_INLINE {
                                            prev_bw = bw;
                                            prev_cw = w;
                                        }
                                        w
                                    } else {
                                        wr64(base, rp, aw);
                                        wr64(base, rp + 8, bw);
                                        let w = len | (rp as u64) << 32;
                                        rp += 16;
                                        w
                                    }
                                };
                                wr32(base, ts + 4, rb as u32);
                                wr64(base, ts + 8, cw);
                                wr_other(base, ts, bs);
                                wr64(bb, bs, fb as u64 | (ts as u64) << 32);
                                bs = fb;
                                ra -= rb;
                                let s = nb;
                                fb = s;
                                ahead_bottom!(s);
                                (nb, ts) = rd_bottom(bb, s);
                                rb = rd32(base, ts + 4) as u64;
                                bw = rd64(base, ts + 8);
                                if ra <= rb {
                                    wr32(bb, bs, outer_b);
                                    break;
                                }
                            }
                        }
                    } else {
                        let outer_t = rd32(base, ts);
                        let lb = bw & M;
                        if lb > SMALL as u64 {
                            // Long or marked winner B: EVERY cut in this B-phase is guaranteed LONG!
                            loop {
                                assert!(cells < budget);
                                cells += 1;
                                let len = (aw & M) + lb;
                                wr64(base, rp, aw);
                                wr64(base, rp + 8, bw);
                                let cw = len | (rp as u64) << 32;
                                rp += 16;
                                wr32(bb, bs + 4, ts as u32);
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
                                if rb <= ra {
                                    wr32(base, ts, outer_t);
                                    break;
                                }
                            }
                        } else {
                            // Short unmarked winner B: load B's 16 bytes ONCE into an XMM register!
                            let bbytes = rd16(base.add((bw >> 32) as usize));
                            loop {
                                assert!(cells < budget);
                                cells += 1;
                                let la = aw & M;
                                let len = la + lb;
                                let cw = if len <= SMALL as u64 {
                                    copy16(base.add(top), base.add((aw >> 32) as usize));
                                    wr16(base.add(top + la as usize), bbytes);
                                    let w = len | (top as u64) << 32;
                                    top += len as usize;
                                    w
                                } else {
                                    wr64(base, rp, aw);
                                    wr64(base, rp + 8, bw);
                                    let w = len | (rp as u64) << 32;
                                    rp += 16;
                                    w
                                };
                                wr32(bb, bs + 4, ts as u32);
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
                                if rb <= ra {
                                    wr32(base, ts, outer_t);
                                    break;
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    /// L0: Exact unmodified copy of `src/cells_lazy_induce.rs` (R12 = false).
    #[inline(never)]
    fn induce_l0(&mut self, budget: usize, out: &mut Vec<u8>) -> (u32, u32, usize) {
        const M: u64 = 0xFFFF_FFFF;
        const ENTRY: usize = 1 << 31;
        let rr = self.letters;
        let lay = self.lay;
        let LazyState { tby, bend, mut nt } = self.lz;
        let tend = lay.ends[0];
        let base = self.buf.as_mut_ptr();
        let bb = out.as_mut_ptr();
        // SAFETY: exact mirror of `src/cells_lazy_induce.rs`.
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
                        assert!(tnew + SLOT <= tend && bnew + BSLOT <= bend);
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
            'fresh: loop {
                read_top!(na, false);
                read_bottom!(nb, false);
                if bs == fb {
                    if aw as u32 & MARK != 0 {
                        self.rule_end = rp;
                        return ((aw >> 32) as u32, aw as u32, budget - left);
                    }
                    if bs & ENTRY == 0 {
                        give!(fa, fb);
                    }
                    continue 'fresh;
                }
                if bs & ENTRY != 0 {
                    let k = bs ^ ENTRY;
                    (fa, bs) = take!();
                    wr32(bb, bs, 0);
                    wr32(bb, BPAD + 4 * k, TAG | bs as u32);
                }
                if fb & ENTRY != 0 {
                    let k = fb ^ ENTRY;
                    (ts, fb) = take!();
                    wr32(base, ts, 0);
                    wr32(bb, BPAD + 4 * k, TAG | ts as u32);
                }
                loop {
                    assert!(left > 0);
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
                        wr32(base, ts + 4, rb as u32);
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        wr32(bb, fb, rd32(bb, bs));
                        wr64(bb, bs, fb as u64 | (ts as u64) << 32);
                        bs = fb;
                        ra -= rb;
                        read_bottom!(nb, true);
                    } else {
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

    /// L1: Lazy induction with phase-hoisted outer-link forwarding + winner word/branch hoist.
    #[inline(never)]
    fn induce_l1(&mut self, budget: usize, out: &mut Vec<u8>) -> (u32, u32, usize) {
        const M: u64 = 0xFFFF_FFFF;
        const ENTRY: usize = 1 << 31;
        let rr = self.letters;
        let lay = self.lay;
        let LazyState { tby, bend, mut nt } = self.lz;
        let tend = lay.ends[0];
        let base = self.buf.as_mut_ptr();
        let bb = out.as_mut_ptr();
        // SAFETY: exact same slot & pool invariants as `induce_l0`; hoisted outer link flushed on phase exit.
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
                        assert!(tnew + SLOT <= tend && bnew + BSLOT <= bend);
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
            'fresh: loop {
                read_top!(na, false);
                read_bottom!(nb, false);
                if bs == fb {
                    if aw as u32 & MARK != 0 {
                        self.rule_end = rp;
                        return ((aw >> 32) as u32, aw as u32, budget - left);
                    }
                    if bs & ENTRY == 0 {
                        give!(fa, fb);
                    }
                    continue 'fresh;
                }
                if bs & ENTRY != 0 {
                    let k = bs ^ ENTRY;
                    (fa, bs) = take!();
                    wr32(bb, bs, 0);
                    wr32(bb, BPAD + 4 * k, TAG | bs as u32);
                }
                if fb & ENTRY != 0 {
                    let k = fb ^ ENTRY;
                    (ts, fb) = take!();
                    wr32(base, ts, 0);
                    wr32(bb, BPAD + 4 * k, TAG | ts as u32);
                }
                loop {
                    if ra == rb {
                        assert!(left > 0);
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
                        wr32(base, ts + 4, ra as u32);
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        wr32(bb, bs + 4, ts as u32);
                        give!(fa, fb);
                        continue 'fresh;
                    } else if ra > rb {
                        let outer_b = rd32(bb, bs);
                        let la = aw & M;
                        if la > SMALL as u64 {
                            loop {
                                assert!(left > 0);
                                left -= 1;
                                let len = la + (bw & M);
                                wr64(base, rp, aw);
                                wr64(base, rp + 8, bw);
                                let cw = len | (rp as u64) << 32;
                                rp += 16;
                                wr32(base, ts + 4, rb as u32);
                                wr64(base, ts + 8, cw);
                                wr_other(base, ts, bs);
                                wr64(bb, bs, fb as u64 | (ts as u64) << 32);
                                bs = fb;
                                ra -= rb;
                                read_bottom!(nb, true);
                                if ra <= rb {
                                    wr32(bb, bs, outer_b);
                                    break;
                                }
                            }
                        } else {
                            let abytes = rd16(base.add((aw >> 32) as usize));
                            let la_u = la as usize;
                            loop {
                                assert!(left > 0);
                                left -= 1;
                                let len = la + (bw & M);
                                let cw = if len <= SMALL as u64 {
                                    wr16(base.add(top), abytes);
                                    copy16(base.add(top + la_u), base.add((bw >> 32) as usize));
                                    let w = len | (top as u64) << 32;
                                    top += len as usize;
                                    w
                                } else {
                                    wr64(base, rp, aw);
                                    wr64(base, rp + 8, bw);
                                    let w = len | (rp as u64) << 32;
                                    rp += 16;
                                    w
                                };
                                wr32(base, ts + 4, rb as u32);
                                wr64(base, ts + 8, cw);
                                wr_other(base, ts, bs);
                                wr64(bb, bs, fb as u64 | (ts as u64) << 32);
                                bs = fb;
                                ra -= rb;
                                read_bottom!(nb, true);
                                if ra <= rb {
                                    wr32(bb, bs, outer_b);
                                    break;
                                }
                            }
                        }
                    } else {
                        let outer_t = rd32(base, ts);
                        let lb = bw & M;
                        if lb > SMALL as u64 {
                            loop {
                                assert!(left > 0);
                                left -= 1;
                                let len = (aw & M) + lb;
                                wr64(base, rp, aw);
                                wr64(base, rp + 8, bw);
                                let cw = len | (rp as u64) << 32;
                                rp += 16;
                                wr32(bb, bs + 4, ts as u32);
                                wr32(base, ts, fa as u32);
                                wr32(base, ts + 4, ra as u32);
                                wr64(base, ts + 8, cw);
                                wr_other(base, ts, bs);
                                ts = fa;
                                rb -= ra;
                                read_top!(na, true);
                                if rb <= ra {
                                    wr32(base, ts, outer_t);
                                    break;
                                }
                            }
                        } else {
                            let bbytes = rd16(base.add((bw >> 32) as usize));
                            loop {
                                assert!(left > 0);
                                left -= 1;
                                let la = aw & M;
                                let len = la + lb;
                                let cw = if len <= SMALL as u64 {
                                    copy16(base.add(top), base.add((aw >> 32) as usize));
                                    wr16(base.add(top + la as usize), bbytes);
                                    let w = len | (top as u64) << 32;
                                    top += len as usize;
                                    w
                                } else {
                                    wr64(base, rp, aw);
                                    wr64(base, rp + 8, bw);
                                    let w = len | (rp as u64) << 32;
                                    rp += 16;
                                    w
                                };
                                wr32(bb, bs + 4, ts as u32);
                                wr32(base, ts, fa as u32);
                                wr32(base, ts + 4, ra as u32);
                                wr64(base, ts + 8, cw);
                                wr_other(base, ts, bs);
                                ts = fa;
                                rb -= ra;
                                read_top!(na, true);
                                if rb <= ra {
                                    wr32(base, ts, outer_t);
                                    break;
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    /// L1: Lazy induction with pure boundary forwarding (keeps single unified loop — ZERO code duplication!
    /// Tracks `outer` in a single register across consecutive T-wins or B-wins, writing it only on direction switch or E-cut).
    #[inline(never)]
    fn induce_l1_outer(&mut self, budget: usize, out: &mut Vec<u8>) -> (u32, u32, usize) {
        const M: u64 = 0xFFFF_FFFF;
        const ENTRY: usize = 1 << 31;
        let rr = self.letters;
        let lay = self.lay;
        let LazyState { tby, bend, mut nt } = self.lz;
        let tend = lay.ends[0];
        let base = self.buf.as_mut_ptr();
        let bb = out.as_mut_ptr();
        // SAFETY: exact mirror of `induce_l0`; single-register outer-link forwarding (`dir`: 0=none, 1=T, 2=B)
        // keeps `outer` in a register across consecutive T or B cuts and flushes it on phase end without duplicating read macros.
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
                        assert!(tnew + SLOT <= tend && bnew + BSLOT <= bend);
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
            'fresh: loop {
                read_top!(na, false);
                read_bottom!(nb, false);
                if bs == fb {
                    if aw as u32 & MARK != 0 {
                        self.rule_end = rp;
                        return ((aw >> 32) as u32, aw as u32, budget - left);
                    }
                    if bs & ENTRY == 0 {
                        give!(fa, fb);
                    }
                    continue 'fresh;
                }
                if bs & ENTRY != 0 {
                    let k = bs ^ ENTRY;
                    (fa, bs) = take!();
                    wr32(bb, bs, 0);
                    wr32(bb, BPAD + 4 * k, TAG | bs as u32);
                }
                if fb & ENTRY != 0 {
                    let k = fb ^ ENTRY;
                    (ts, fb) = take!();
                    wr32(base, ts, 0);
                    wr32(bb, BPAD + 4 * k, TAG | ts as u32);
                }
                // prev_dir: 0 = fresh, 1 = T-phase (outer_link is bs's prev), 2 = B-phase (outer_link is ts's prev)
                let mut prev_dir = 0u8;
                let mut outer = 0u32;
                loop {
                    assert!(left > 0);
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
                        if prev_dir == 1 {
                            wr32(bb, bs, outer);
                        } else if prev_dir == 2 {
                            wr32(base, ts, outer);
                        }
                        wr32(base, ts + 4, ra as u32);
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        wr32(bb, bs + 4, ts as u32);
                        give!(fa, fb);
                        continue 'fresh;
                    } else if ra > rb {
                        if prev_dir != 1 {
                            if prev_dir == 2 {
                                wr32(base, ts, outer);
                            }
                            outer = rd32(bb, bs);
                            prev_dir = 1;
                        }
                        wr32(base, ts + 4, rb as u32);
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        wr64(bb, bs, fb as u64 | (ts as u64) << 32);
                        bs = fb;
                        ra -= rb;
                        read_bottom!(nb, true);
                    } else {
                        if prev_dir != 2 {
                            if prev_dir == 1 {
                                wr32(bb, bs, outer);
                            }
                            outer = rd32(base, ts);
                            prev_dir = 2;
                        }
                        wr32(bb, bs + 4, ts as u32);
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

    #[inline(never)]
    fn write_owned(&mut self, word: u32, len: u32, n: usize, out: &mut Vec<u8>) {
        let p = (len & !MARK) as usize;
        let ro = self.lay.rules;
        let nr = (self.rule_end - ro) / 16;
        assert!(
            p == n && nr > 0 && word as usize == self.rule_end - 16,
            "expected full-period Wikidata block"
        );
        out.resize(n + 32, 0);
        let dst = out.as_mut_ptr();
        let base = self.buf.as_mut_ptr();
        let pos = {
            // SAFETY: identical to `src/cells_owned.rs::positions_table`.
            unsafe {
                let skip = base.add(self.lay.tops).align_offset(4);
                let in_tops = skip < 4 && skip + 4 * nr <= self.lay.ends[0] - self.lay.tops;
                if in_tops {
                    let pos = base.add(self.lay.tops + skip) as *mut u32;
                    core::ptr::write_bytes(pos, 0xFF, nr);
                    pos
                } else {
                    if self.pos.capacity() < nr {
                        self.pos = vec![NIL; nr];
                    } else {
                        self.pos.resize(nr, NIL);
                        self.pos.fill(NIL);
                    }
                    self.pos.as_mut_ptr()
                }
            }
        };
        // SAFETY: exact mirror of `src/cells_owned.rs::write_owned`.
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
            for jj in (0..nr).rev() {
                let at = ro + 16 * jj;
                let (a, b) = (rd64(base, at), rd64(base, at + 8));
                let q = *pos.add(jj);
                if q < p as u32 {
                    let mut right = q + (a as u32 & !MARK);
                    if right >= p as u32 {
                        right -= p as u32;
                    }
                    for (ww, later, d) in [(a, na, q), (b, nb, right)] {
                        let r = (ww >> 32) as usize;
                        if r < ro {
                            copy_small(
                                dst.add(d as usize),
                                base.add(r),
                                (ww as u32 & !MARK) as usize,
                            );
                        } else if ww == later {
                            if tail > jj {
                                tail -= 1;
                                wr64(base, ro + 16 * tail, ww);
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
                let (ww, d) = (rd64(base, at), rd64(base, at + 8) as usize);
                let f = *pos.add(((ww >> 32) as usize - ro) / 16) as usize;
                let l = ww as u32 as usize;
                if f <= p && l <= p - f && d <= p && l <= p - d {
                    copy_long(dst.add(d), dst.add(f), l);
                }
            }
        }
        out.truncate(n);
    }

    pub fn run_eager(
        &mut self,
        arm: EagerArm,
        recs: &[u16],
        n: usize,
        p: u32,
        out: &mut Vec<u8>,
    ) -> usize {
        let budget = n / 25 * 4 + n % 25 * 4 / 25;
        self.slots_eager(recs, n, p, budget, out);
        let (word, len, cells) = match arm {
            EagerArm::E0Control => self.induce_e0(budget, out),
            EagerArm::E1PhaseOuter => self.induce_e1::<false>(budget, out),
            EagerArm::E2PhaseWinner => self.induce_e2_e3::<false>(budget, out),
            EagerArm::E3PhaseEqInline => self.induce_e2_e3::<true>(budget, out),
            EagerArm::E4OuterEqInline => self.induce_e1::<true>(budget, out),
        };
        self.write_owned(word, len, n, out);
        cells
    }

    pub fn run_eager_induce_only(
        &mut self,
        arm: EagerArm,
        recs: &[u16],
        n: usize,
        p: u32,
        out: &mut Vec<u8>,
    ) -> (u32, u32, usize) {
        let budget = n / 25 * 4 + n % 25 * 4 / 25;
        self.slots_eager(recs, n, p, budget, out);
        let res = match arm {
            EagerArm::E0Control => self.induce_e0(budget, out),
            EagerArm::E1PhaseOuter => self.induce_e1::<false>(budget, out),
            EagerArm::E2PhaseWinner => self.induce_e2_e3::<false>(budget, out),
            EagerArm::E3PhaseEqInline => self.induce_e2_e3::<true>(budget, out),
            EagerArm::E4OuterEqInline => self.induce_e1::<true>(budget, out),
        };
        black_box(res)
    }

    /// L3: Exact E1 mirror for Lazy — dedicated T-phase (`ra > rb`) and B-phase (`rb > ra`)
    /// inner loops with hoisted outer link (`outer_b`/`outer_t`), zero `prev_dir` flag, and no 4-way winner split.
    #[inline(never)]
    fn induce_l3_phase_outer(&mut self, budget: usize, out: &mut Vec<u8>) -> (u32, u32, usize) {
        const M: u64 = 0xFFFF_FFFF;
        const ENTRY: usize = 1 << 31;
        let rr = self.letters;
        let lay = self.lay;
        let LazyState { tby, bend, mut nt } = self.lz;
        let tend = lay.ends[0];
        let base = self.buf.as_mut_ptr();
        let bb = out.as_mut_ptr();
        // SAFETY: exact mirror of `induce_l0`; outer_b / outer_t flushed on phase exit.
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
                        assert!(tnew + SLOT <= tend && bnew + BSLOT <= bend);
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
            macro_rules! make_word {
                () => {{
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
                    len | (word as u64) << 32
                }};
            }
            'fresh: loop {
                read_top!(na, false);
                read_bottom!(nb, false);
                if bs == fb {
                    if aw as u32 & MARK != 0 {
                        self.rule_end = rp;
                        return ((aw >> 32) as u32, aw as u32, budget - left);
                    }
                    if bs & ENTRY == 0 {
                        give!(fa, fb);
                    }
                    continue 'fresh;
                }
                if bs & ENTRY != 0 {
                    let k = bs ^ ENTRY;
                    (fa, bs) = take!();
                    wr32(bb, bs, 0);
                    wr32(bb, BPAD + 4 * k, TAG | bs as u32);
                }
                if fb & ENTRY != 0 {
                    let k = fb ^ ENTRY;
                    (ts, fb) = take!();
                    wr32(base, ts, 0);
                    wr32(bb, BPAD + 4 * k, TAG | ts as u32);
                }
                loop {
                    if ra == rb {
                        assert!(left > 0);
                        left -= 1;
                        let cw = make_word!();
                        wr32(base, ts + 4, ra as u32);
                        wr64(base, ts + 8, cw);
                        wr_other(base, ts, bs);
                        wr32(bb, bs + 4, ts as u32);
                        give!(fa, fb);
                        continue 'fresh;
                    } else if ra > rb {
                        let outer_b = rd32(bb, bs);
                        loop {
                            assert!(left > 0);
                            left -= 1;
                            let cw = make_word!();
                            wr32(base, ts + 4, rb as u32);
                            wr64(base, ts + 8, cw);
                            wr_other(base, ts, bs);
                            wr64(bb, bs, fb as u64 | (ts as u64) << 32);
                            bs = fb;
                            ra -= rb;
                            read_bottom!(nb, true);
                            if ra <= rb {
                                wr32(bb, bs, outer_b);
                                break;
                            }
                        }
                    } else {
                        let outer_t = rd32(base, ts);
                        loop {
                            assert!(left > 0);
                            left -= 1;
                            let cw = make_word!();
                            wr32(bb, bs + 4, ts as u32);
                            wr32(base, ts, fa as u32);
                            wr32(base, ts + 4, ra as u32);
                            wr64(base, ts + 8, cw);
                            wr_other(base, ts, bs);
                            ts = fa;
                            rb -= ra;
                            read_top!(na, true);
                            if rb <= ra {
                                wr32(base, ts, outer_t);
                                break;
                            }
                        }
                    }
                }
            }
        }
    }

    pub fn run_lazy(
        &mut self,
        arm: LazyArm,
        recs: &[u16],
        n: usize,
        p: u32,
        out: &mut Vec<u8>,
    ) -> usize {
        let budget = n / 25 * 8 + n % 25 * 8 / 25;
        self.slots_lazy(recs, n, p, budget, out);
        let (word, len, cells) = match arm {
            LazyArm::L0Control => self.induce_l0(budget, out),
            LazyArm::L1OuterOnly => self.induce_l1_outer(budget, out),
            LazyArm::L2PhaseWinner => self.induce_l1(budget, out),
            LazyArm::L3PhaseOuter => self.induce_l3_phase_outer(budget, out),
        };
        self.write_owned(word, len, n, out);
        cells
    }
}
