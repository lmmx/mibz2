//! Standalone W16 Cells baseline (verbatim from `src/cells*.rs` at 5a0146ee) and
//! W7 immediate value-packed short-word kernels (`w7`, `w7_prev`, eager and lazy).
#![deny(unsafe_op_in_unsafe_fn)]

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
const GAP: usize = if cfg!(any(miri, debug_assertions)) { 64 } else { 0 };

const LAZY_DENSITY: (usize, usize) = (3, 20);
const LAZY_BUDGET: (usize, usize) = (8, 25);
const TAG: u32 = 1 << 31;
const ROW: u32 = 1 << 30;
const LEN_BITS: u32 = 22;

/// Bit 63 = 1 marks an immediate value-packed short word (unmarked, len in 1..=7):
///   bits 0..56:  len bytes little-endian, strictly zero-padded in bits (8*len)..56
///   bits 56..63: 0x80 | (8 * len)   (so `(w >> 56) & 0x7F == 8 * len`, `(w >> 59) & 7 == len`)
/// Pointer descriptors have allocation < 1 << 31, so bit 63 is ALWAYS 0.
const IMM_ONE_PREFIX: u64 = 0x88u64 << 56; // bit 63 = 1, sh = 8 (len = 1)
const SH_MASK_HI: u64 = 0x7Fu64 << 56;
const MAX_IMM_SH_HI: u64 = 56u64 << 56;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Density,
    Sparse,
    Floor,
    Budget,
    Invalid,
}

#[derive(Clone, Copy, Debug, Default)]
#[allow(dead_code)]
pub struct RunStats {
    pub cells: usize,
    pub period: usize,
    pub rules: usize,
    pub arena_bytes: usize,
    pub peak_pool_slots: usize,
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

struct Census {
    cnt: [u32; 257],
    letters: usize,
    ia: usize,
    ib: usize,
    cz: usize,
    off: u32,
    total: u32,
}

#[inline(always)]
unsafe fn rd64(base: *const u8, at: usize) -> u64 {
    unsafe { (base.add(at) as *const u64).read_unaligned() }
}
#[inline(always)]
unsafe fn rd32(base: *const u8, at: usize) -> u32 {
    unsafe { (base.add(at) as *const u32).read_unaligned() }
}
#[inline(always)]
unsafe fn wr64(base: *mut u8, at: usize, v: u64) {
    unsafe { (base.add(at) as *mut u64).write_unaligned(v) }
}
#[inline(always)]
unsafe fn wr32(base: *mut u8, at: usize, v: u32) {
    unsafe { (base.add(at) as *mut u32).write_unaligned(v) }
}
#[inline(always)]
unsafe fn rd_other(base: *const u8, slot: usize) -> usize {
    unsafe { rd32(base, slot + 16) as usize }
}
#[inline(always)]
unsafe fn wr_other(base: *mut u8, slot: usize, other: usize) {
    debug_assert!(other < u32::MAX as usize);
    unsafe { wr32(base, slot + 16, other as u32) }
}
#[inline(always)]
unsafe fn rd_bottom(base: *const u8, slot: usize) -> (usize, usize) {
    let v = unsafe { rd64(base, slot) };
    (v as u32 as usize, (v >> 32) as usize)
}
#[inline(always)]
fn prefetch(p: *const u8) {
    #[cfg(all(target_arch = "x86_64", not(miri)))]
    unsafe {
        core::arch::x86_64::_mm_prefetch(p.cast(), core::arch::x86_64::_MM_HINT_T0);
    }
    let _ = p;
}
#[inline(always)]
unsafe fn copy16(dst: *mut u8, src: *const u8) {
    unsafe {
        dst.cast::<[u8; 16]>()
            .write_unaligned(src.cast::<[u8; 16]>().read_unaligned());
    }
}
#[inline(always)]
unsafe fn copy_small(dst: *mut u8, src: *const u8, len: usize) {
    unsafe {
        core::ptr::copy_nonoverlapping(src, dst, len);
    }
}
#[inline(always)]
unsafe fn copy_long(dst: *mut u8, src: *const u8, len: usize) {
    unsafe {
        core::ptr::copy(src, dst, len);
    }
}

/// Write `len` (1..=7) bytes from immediate descriptor `w` to `dst` without reading `base`
/// and without writing past `dst + len` (safe under out-of-order writes in `owned_scan`).
#[inline(always)]
unsafe fn write_imm(dst: *mut u8, w: u64, len: usize) {
    debug_assert!((1..=7).contains(&len));
    unsafe {
        if len >= 4 {
            (dst as *mut u32).write_unaligned(w as u32);
            (dst.add(len - 4) as *mut u32).write_unaligned((w >> ((len - 4) * 8)) as u32);
        } else if len >= 2 {
            (dst as *mut u16).write_unaligned(w as u16);
            *dst.add(len - 1) = (w >> ((len - 1) * 8)) as u8;
        } else {
            *dst = w as u8;
        }
    }
}

pub fn eager_budget(n: usize) -> usize {
    n / 25 * 4 + n % 25 * 4 / 25
}
pub fn lazy_budget(n: usize) -> usize {
    n / LAZY_BUDGET.1 * LAZY_BUDGET.0 + n % LAZY_BUDGET.1 * LAZY_BUDGET.0 / LAZY_BUDGET.1
}

fn census_common(
    n: usize,
    recs: &[u16],
    p: u32,
    forced: bool,
    lazy_gate: bool,
) -> Result<Census, Refusal> {
    if n == 0 || n >= 1 << 24 || p as usize >= n {
        return Err(Refusal::Invalid);
    }
    if !forced {
        if lazy_gate {
            if recs.len() * LAZY_DENSITY.1 >= n * LAZY_DENSITY.0 {
                return Err(Refusal::Density);
            }
        } else if recs.len() * 10 >= n {
            return Err(Refusal::Density);
        }
        if recs.len() * 64 < n {
            return Err(Refusal::Sparse);
        }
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
    Ok(Census {
        cnt,
        letters,
        ia,
        ib,
        cz,
        off,
        total,
    })
}

#[derive(Default)]
pub struct Kernel {
    buf: Vec<u8>,
    lay: Layout,
    rule_end: usize,
    arena_end: usize,
    letters: usize,
    lz: Lazy,
    pos: Vec<u32>,
}

impl Kernel {
    fn positions_table(&mut self, nr: usize) -> *mut u32 {
        let base = self.buf.as_mut_ptr();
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

    // ==================== VERBATIM BASELINE (EAGER & LAZY) ====================

    pub fn run_eager_base(
        &mut self,
        recs: &[u16],
        n: usize,
        p: u32,
        forced: bool,
        out: &mut Vec<u8>,
    ) -> Result<RunStats, Refusal> {
        let budget = if forced { n } else { eager_budget(n) };
        if budget > n || n >= 1 << 24 || recs.len() > n {
            return Err(Refusal::Invalid);
        }
        self.slots_eager::<false>(n, recs, p, budget, forced, out)?;
        let (word, len, cells) = self.induce_eager_base(budget, out)?;
        let period = (len & !MARK) as usize;
        if len & MARK == 0 || period == 0 || period > n {
            return Err(Refusal::Invalid);
        }
        self.write_owned_base(word, len, n, out);
        Ok(RunStats {
            cells,
            period,
            rules: (self.rule_end - self.lay.rules) / 16,
            arena_bytes: self.arena_end - (self.lay.arena + BYTES as usize + 256 + 16),
            peak_pool_slots: self.letters,
        })
    }

    pub fn run_lazy_base(
        &mut self,
        recs: &[u16],
        n: usize,
        p: u32,
        forced: bool,
        out: &mut Vec<u8>,
    ) -> Result<RunStats, Refusal> {
        let budget = if forced { n } else { lazy_budget(n) };
        if budget > n || n >= 1 << 24 || recs.len() > n {
            return Err(Refusal::Invalid);
        }
        self.slots_lazy(n, recs, p, budget, forced, out)?;
        let (word, len, cells) = self.induce_lazy_base(budget, out)?;
        let period = (len & !MARK) as usize;
        if len & MARK == 0 || period == 0 || period > n {
            return Err(Refusal::Invalid);
        }
        self.write_owned_base(word, len, n, out);
        Ok(RunStats {
            cells,
            period,
            rules: (self.rule_end - self.lay.rules) / 16,
            arena_bytes: self.arena_end - (self.lay.arena + BYTES as usize + 256 + 16),
            peak_pool_slots: self.lz.peak,
        })
    }

    // ==================== W7 VARIANTS (EAGER & LAZY) ====================

    pub fn run_eager_w7<const PREV: bool, const GUARD_PREFETCH: bool>(
        &mut self,
        recs: &[u16],
        n: usize,
        p: u32,
        forced: bool,
        out: &mut Vec<u8>,
    ) -> Result<RunStats, Refusal> {
        let budget = if forced { n } else { eager_budget(n) };
        if budget > n || n >= 1 << 24 || recs.len() > n {
            return Err(Refusal::Invalid);
        }
        self.slots_eager::<true>(n, recs, p, budget, forced, out)?;
        let (word, len, cells) = self.induce_eager_w7::<PREV, GUARD_PREFETCH>(budget, out)?;
        let period = (len & !MARK) as usize;
        if len & MARK == 0 || period == 0 || period > n {
            return Err(Refusal::Invalid);
        }
        self.write_owned_w7(word, len, n, out);
        Ok(RunStats {
            cells,
            period,
            rules: (self.rule_end - self.lay.rules) / 16,
            arena_bytes: self.arena_end - (self.lay.arena + BYTES as usize + 256 + 16),
            peak_pool_slots: self.letters,
        })
    }

    pub fn run_lazy_w7<const PREV: bool>(
        &mut self,
        recs: &[u16],
        n: usize,
        p: u32,
        forced: bool,
        out: &mut Vec<u8>,
    ) -> Result<RunStats, Refusal> {
        let budget = if forced { n } else { lazy_budget(n) };
        if budget > n || n >= 1 << 24 || recs.len() > n {
            return Err(Refusal::Invalid);
        }
        self.slots_lazy(n, recs, p, budget, forced, out)?;
        let (word, len, cells) = self.induce_lazy_w7::<PREV>(budget, out)?;
        let period = (len & !MARK) as usize;
        if len & MARK == 0 || period == 0 || period > n {
            return Err(Refusal::Invalid);
        }
        self.write_owned_w7(word, len, n, out);
        Ok(RunStats {
            cells,
            period,
            rules: (self.rule_end - self.lay.rules) / 16,
            arena_bytes: self.arena_end - (self.lay.arena + BYTES as usize + 256 + 16),
            peak_pool_slots: self.lz.peak,
        })
    }

    // ==================== FIRST STAGES ====================

    #[inline(never)]
    fn slots_eager<const W7: bool>(
        &mut self,
        n: usize,
        recs: &[u16],
        p: u32,
        budget: usize,
        forced: bool,
        out: &mut Vec<u8>,
    ) -> Result<(), Refusal> {
        let Census {
            mut cnt,
            letters,
            ia,
            ib,
            cz,
            off,
            total,
        } = census_common(n, recs, p, forced, false)?;
        let cap = letters * SLOT;
        let bcap = letters * BSLOT;
        let tops = PAD;
        let bots = BPAD;
        let arena = tops + cap + GAP;
        let rules = arena + BYTES as usize + 256 + 16 + 16 * budget + 32 + GAP;
        let allocation = rules + 16 * budget + 16 + GAP;
        // W7 requires bit 63 == 0 on all pointer offsets => allocation < 1 << 31
        let max_alloc = if W7 { 1usize << 31 } else { u32::MAX as usize };
        if allocation >= max_alloc {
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
        unsafe {
            macro_rules! letter {
                ($lam:expr, $c:expr, $marked:expr) => {{
                    let (lam, c): (u64, usize) = ($lam as u64, $c);
                    let k = *cnt.get_unchecked(c) as usize;
                    *cnt.get_unchecked_mut(c) = (k + BSLOT) as u32;
                    let lw = if W7 && !$marked {
                        IMM_ONE_PREFIX | (c as u64)
                    } else {
                        (1 | if $marked { MARK as u64 } else { 0 }) | (first + c as u64) << 32
                    };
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
                        letter!(off, cz, false);
                    }
                    letter!(1u32, cz, true);
                    if total - off > 1 {
                        letter!(total - off - 1, cz, false);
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
                letter!(lam, c, false);
            }
            wr32(base, PAD, PAD as u32);
            wr32(bb, lay.bots, lay.bots as u32);
        }
        Ok(())
    }

    #[inline(never)]
    fn slots_lazy(
        &mut self,
        n: usize,
        recs: &[u16],
        p: u32,
        budget: usize,
        forced: bool,
        out: &mut Vec<u8>,
    ) -> Result<(), Refusal> {
        let Census {
            mut cnt,
            letters,
            ia,
            ib,
            cz,
            off,
            total,
        } = census_common(n, recs, p, forced, true)?;
        if n >= 1 << LEN_BITS {
            return Err(Refusal::Invalid);
        }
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

    // ==================== INDUCTION: VERBATIM EAGER BASE ====================

    #[inline(never)]
    fn induce_eager_base(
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
                        self.rule_end = rp;
                        self.arena_end = top;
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

    // ==================== INDUCTION: EAGER W7 & W7+PREV ====================

    #[inline(never)]
    fn induce_eager_w7<const PREV: bool, const GUARD_PREFETCH: bool>(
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
            // Step-before 8..=16 B arena cache (only touched on 8..=16 arena joins)
            let (mut prev_aw, mut prev_bw, mut prev_cw) = (0u64, 0u64, 0u64);

            macro_rules! ahead {
                ($s:expr) => {{
                    let far = $s - FAR * SLOT;
                    prefetch(bb.wrapping_add(rd32(base, far + 16) as usize));
                    if GUARD_PREFETCH {
                        let w_hi = rd32(base, far + 12);
                        if (w_hi as i32) >= 0 {
                            prefetch(base.wrapping_add(w_hi as usize));
                        }
                    } else {
                        prefetch(base.wrapping_add(rd32(base, far + 12) as usize));
                    }
                }};
            }
            let last_top = ft0 - SLOT;
            macro_rules! ahead_bottom {
                ($s:expr) => {{
                    let far = $s - FAR * BSLOT;
                    prefetch(base.wrapping_add(rd32(bb, far + 4) as usize));
                    let near = (rd32(bb, $s - NEAR * BSLOT + 4) as usize).min(last_top);
                    if GUARD_PREFETCH {
                        let w_hi = rd32(base, near + 12);
                        if (w_hi as i32) >= 0 {
                            prefetch(base.wrapping_add(w_hi as usize));
                        }
                    } else {
                        prefetch(base.wrapping_add(rd32(base, near + 12) as usize));
                    }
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
                    // Marked word is never immediate (bit 63 == 0, MARK in bit 31).
                    if (aw as i64) >= 0 && (aw as u32 & MARK) != 0 {
                        if top + 32 > lay.ends[2] || rp + 16 > lay.ends[3] {
                            return Err(Refusal::Invalid);
                        }
                        self.rule_end = rp;
                        self.arena_end = top;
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

                    let cw: u64;
                    if ((aw & bw) as i64) < 0 {
                        // BOTH operands are immediate (1..=7 B unmarked)
                        let sh_a_hi = aw & SH_MASK_HI;
                        let sh_b_hi = bw & SH_MASK_HI;
                        let sh_sum_hi = sh_a_hi + sh_b_hi;
                        if sh_sum_hi <= MAX_IMM_SH_HI {
                            // Pure register concatenation: ZERO memory loads, ZERO stores, ZERO arena bump!
                            cw = (aw + sh_b_hi) | bw.wrapping_shl((aw >> 56) as u32);
                        } else if PREV && aw == prev_aw && bw == prev_bw {
                            cw = prev_cw;
                        } else {
                            // 8 <= la + lb <= 14: write directly from registers (ZERO arena loads!)
                            let la = (sh_a_hi >> 59) as usize;
                            let len = sh_sum_hi >> 59;
                            wr64(base, top, aw);
                            wr64(base, top + la, bw);
                            cw = len | (top as u64) << 32;
                            top += len as usize;
                            if PREV {
                                prev_aw = aw;
                                prev_bw = bw;
                                prev_cw = cw;
                            }
                        }
                    } else {
                        let a_imm = (aw as i64) < 0;
                        let b_imm = (bw as i64) < 0;
                        let la = if a_imm { (aw >> 59) & 7 } else { aw & M };
                        let lb = if b_imm { (bw >> 59) & 7 } else { bw & M };
                        let len = la + lb;
                        if len <= SMALL as u64 {
                            if PREV && aw == prev_aw && bw == prev_bw {
                                cw = prev_cw;
                            } else {
                                if a_imm {
                                    wr64(base, top, aw);
                                } else {
                                    copy16(base.add(top), base.add((aw >> 32) as usize));
                                }
                                if b_imm {
                                    wr64(base, top + la as usize, bw);
                                } else {
                                    copy16(
                                        base.add(top + la as usize),
                                        base.add((bw >> 32) as usize),
                                    );
                                }
                                cw = len | (top as u64) << 32;
                                top += len as usize;
                                if PREV {
                                    prev_aw = aw;
                                    prev_bw = bw;
                                    prev_cw = cw;
                                }
                            }
                        } else {
                            wr64(base, rp, aw);
                            wr64(base, rp + 8, bw);
                            cw = len | (rp as u64) << 32;
                            rp += 16;
                        }
                    }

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

    // ==================== INDUCTION: VERBATIM LAZY BASE ====================

    #[inline(never)]
    fn induce_lazy_base(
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
                        self.rule_end = rp;
                        self.arena_end = top;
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

    // ==================== INDUCTION: LAZY W7 & W7+PREV ====================

    #[inline(never)]
    fn induce_lazy_w7<const PREV: bool>(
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
        unsafe {
            let first1_marked = (lay.arena as u64 + BYTES as u64) << 32 | (1 | MARK as u64);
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
            let (mut prev_aw, mut prev_bw, mut prev_cw) = (0u64, 0u64, 0u64);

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
                            na = 0;
                            ra = (e & ((1 << LEN_BITS) - 1)) as u64;
                            aw = if e & ROW == 0 {
                                IMM_ONE_PREFIX | (c as u64)
                            } else {
                                first1_marked + ((c as u64) << 32)
                            };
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
                            bw = if e & ROW == 0 {
                                IMM_ONE_PREFIX | c
                            } else {
                                first1_marked + (c << 32)
                            };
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
                    if (aw as i64) >= 0 && (aw as u32 & MARK) != 0 {
                        if top + 32 > lay.ends[2] || rp + 16 > lay.ends[3] {
                            return Err(Refusal::Invalid);
                        }
                        self.rule_end = rp;
                        self.arena_end = top;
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
                    if left == 0 {
                        return Err(Refusal::Budget);
                    }
                    left -= 1;

                    let cw: u64;
                    if ((aw & bw) as i64) < 0 {
                        let sh_a_hi = aw & SH_MASK_HI;
                        let sh_b_hi = bw & SH_MASK_HI;
                        let sh_sum_hi = sh_a_hi + sh_b_hi;
                        if sh_sum_hi <= MAX_IMM_SH_HI {
                            cw = (aw + sh_b_hi) | bw.wrapping_shl((aw >> 56) as u32);
                        } else if PREV && aw == prev_aw && bw == prev_bw {
                            cw = prev_cw;
                        } else {
                            let la = (sh_a_hi >> 59) as usize;
                            let len = sh_sum_hi >> 59;
                            wr64(base, top, aw);
                            wr64(base, top + la, bw);
                            cw = len | (top as u64) << 32;
                            top += len as usize;
                            if PREV {
                                prev_aw = aw;
                                prev_bw = bw;
                                prev_cw = cw;
                            }
                        }
                    } else {
                        let a_imm = (aw as i64) < 0;
                        let b_imm = (bw as i64) < 0;
                        let la = if a_imm { (aw >> 59) & 7 } else { aw & M };
                        let lb = if b_imm { (bw >> 59) & 7 } else { bw & M };
                        let len = la + lb;
                        if len <= SMALL as u64 {
                            if PREV && aw == prev_aw && bw == prev_bw {
                                cw = prev_cw;
                            } else {
                                if a_imm {
                                    wr64(base, top, aw);
                                } else {
                                    copy16(base.add(top), base.add((aw >> 32) as usize));
                                }
                                if b_imm {
                                    wr64(base, top + la as usize, bw);
                                } else {
                                    copy16(
                                        base.add(top + la as usize),
                                        base.add((bw >> 32) as usize),
                                    );
                                }
                                cw = len | (top as u64) << 32;
                                top += len as usize;
                                if PREV {
                                    prev_aw = aw;
                                    prev_bw = bw;
                                    prev_cw = cw;
                                }
                            }
                        } else {
                            wr64(base, rp, aw);
                            wr64(base, rp + 8, bw);
                            cw = len | (rp as u64) << 32;
                            rp += 16;
                        }
                    }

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

    // ==================== WRITERS: VERBATIM BASE ====================

    #[inline(never)]
    fn write_owned_base(&mut self, word: u32, len: u32, n: usize, out: &mut Vec<u8>) {
        let p = (len & !MARK) as usize;
        let ro = self.lay.rules;
        let nr = (self.rule_end - ro) / 16;
        if p != n || nr == 0 || word as usize != self.rule_end - 16 {
            return self.write_cells_base(word, len, n, out);
        }
        out.resize(n + 32, 0);
        let dst = out.as_mut_ptr();
        let base = self.buf.as_mut_ptr();
        let pos = self.positions_table(nr);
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
            let tail = owned_scan_base(base, dst, pos, ro, nr, p as u32);
            owned_copies_base(base, dst, pos, ro, tail, nr, p);
        }
        out.truncate(n);
    }

    #[inline(never)]
    fn write_cells_base(&mut self, word: u32, len: u32, n: usize, out: &mut Vec<u8>) {
        let p = (len & !MARK) as usize;
        out.resize(n + 32, 0);
        let dst = out.as_mut_ptr();
        let base = self.buf.as_mut_ptr();
        let ro = self.lay.rules;
        let nr = (self.rule_end - ro) / 16;
        let pos = self.positions_table(nr);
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
                    let x = pos.add(((plain >> 32) as usize - ro) / 16);
                    *x = (*x).min(d as u32);
                }
                if a as u32 & MARK == 0 {
                    q += la;
                }
                w = (next >> 32) as usize;
            }
            *dst.add((q + p - start) % p) = *base.add(w);
            for j in (0..nr).rev() {
                let q = *pos.add(j);
                if q == NIL {
                    continue;
                }
                let (a, b) = rule(ro + 16 * j);
                if a as u32 > SMALL {
                    let x = pos.add(((a >> 32) as usize - ro) / 16);
                    *x = (*x).min(q);
                }
                if b as u32 > SMALL {
                    let x = pos.add(((b >> 32) as usize - ro) / 16);
                    *x = (*x).min(q + a as u32);
                }
            }
            for j in 0..nr {
                let q = *pos.add(j);
                if q == NIL {
                    continue;
                }
                let (a, b) = rule(ro + 16 * j);
                let (ll, rr) = (a as u32 as usize, b as u32 as usize);
                let d = dst.add(q as usize);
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

    // ==================== WRITERS: W7 (UNMODIFIED OWNERSHIP!) ====================

    #[inline(never)]
    fn write_owned_w7(&mut self, word: u32, len: u32, n: usize, out: &mut Vec<u8>) {
        let p = (len & !MARK) as usize;
        let ro = self.lay.rules;
        let nr = (self.rule_end - ro) / 16;
        if p != n || nr == 0 || word as usize != self.rule_end - 16 {
            return self.write_cells_w7(word, len, n, out);
        }
        out.resize(n + 32, 0);
        let dst = out.as_mut_ptr();
        let base = self.buf.as_mut_ptr();
        let pos = self.positions_table(nr);
        unsafe {
            let rule = |w: usize| (rd64(base, w), rd64(base, w + 8));
            let (mut w, mut j) = (word as usize, 0usize);
            while w >= ro {
                let (a, b) = rule(w);
                if (a as i64) >= 0 && (a as u32 & MARK) != 0 {
                    w = (a >> 32) as usize;
                } else {
                    let la = if (a as i64) < 0 {
                        ((a >> 59) & 7) as usize
                    } else {
                        a as u32 as usize
                    };
                    j += la;
                    w = (b >> 32) as usize;
                }
            }
            let start = (j + SHIFT) % p;
            *pos.add(nr - 1) = ((p - start) % p) as u32;
            let tail = owned_scan_w7(base, dst, pos, ro, nr, p as u32);
            owned_copies_base(base, dst, pos, ro, tail, nr, p);
        }
        out.truncate(n);
    }

    #[inline(never)]
    fn write_cells_w7(&mut self, word: u32, len: u32, n: usize, out: &mut Vec<u8>) {
        let p = (len & !MARK) as usize;
        out.resize(n + 32, 0);
        let dst = out.as_mut_ptr();
        let base = self.buf.as_mut_ptr();
        let ro = self.lay.rules;
        let nr = (self.rule_end - ro) / 16;
        let pos = self.positions_table(nr);
        unsafe {
            let rule = |w: usize| (rd64(base, w), rd64(base, w + 8));
            let wlen = |x: u64| -> usize {
                if (x as i64) < 0 {
                    ((x >> 59) & 7) as usize
                } else {
                    (x as u32 & !MARK) as usize
                }
            };
            let is_marked = |x: u64| -> bool { (x as i64) >= 0 && (x as u32 & MARK) != 0 };

            let (mut w, mut j) = (word as usize, 0usize);
            while w >= ro {
                let (a, b) = rule(w);
                if is_marked(a) {
                    w = (a >> 32) as usize;
                } else {
                    j += wlen(a);
                    w = (b >> 32) as usize;
                }
            }
            let start = (j + SHIFT) % p;
            let (mut w, mut q) = (word as usize, 0usize);
            while w >= ro {
                let (a, b) = rule(w);
                let la = wlen(a);
                let (plain, at, next) = if is_marked(a) {
                    (b, q + la, a)
                } else {
                    (a, q, b)
                };
                let d = (at + p - start) % p;
                if (plain as i64) < 0 {
                    let lx = ((plain >> 59) & 7) as usize;
                    // Wrap-safe write on marked spine (when period < lx + d)
                    let bytes = plain.to_le_bytes();
                    if d + lx <= p {
                        write_imm(dst.add(d), plain, lx);
                    } else {
                        for (k, &byte) in bytes.iter().enumerate().take(lx) {
                            *dst.add((d + k) % p) = byte;
                        }
                    }
                } else {
                    let lx = plain as u32 as usize;
                    if lx <= SMALL as usize {
                        if d + lx <= p {
                            copy_small(dst.add(d), base.add((plain >> 32) as usize), lx);
                        } else {
                            let src = base.add((plain >> 32) as usize);
                            for k in 0..lx {
                                *dst.add((d + k) % p) = *src.add(k);
                            }
                        }
                    } else {
                        let x = pos.add(((plain >> 32) as usize - ro) / 16);
                        *x = (*x).min(d as u32);
                    }
                }
                if !is_marked(a) {
                    q += la;
                }
                w = (next >> 32) as usize;
            }
            *dst.add((q + p - start) % p) = *base.add(w);
            for j in (0..nr).rev() {
                let q = *pos.add(j);
                if q == NIL {
                    continue;
                }
                let (a, b) = rule(ro + 16 * j);
                let la = wlen(a) as u32;
                if (a as i64) >= 0 && a as u32 > SMALL {
                    let x = pos.add(((a >> 32) as usize - ro) / 16);
                    *x = (*x).min(q);
                }
                if (b as i64) >= 0 && b as u32 > SMALL {
                    let x = pos.add(((b >> 32) as usize - ro) / 16);
                    *x = (*x).min(q + la);
                }
            }
            for j in 0..nr {
                let q = *pos.add(j);
                if q == NIL {
                    continue;
                }
                let (a, b) = rule(ro + 16 * j);
                let ll = wlen(a);
                let rr = wlen(b);
                let d = dst.add(q as usize);
                if (a as i64) < 0 {
                    write_imm(d, a, ll);
                } else if ll <= SMALL as usize {
                    copy_small(d, base.add((a >> 32) as usize), ll);
                } else {
                    let f = *pos.add(((a >> 32) as usize - ro) / 16);
                    if f != q {
                        copy_long(d, dst.add(f as usize), ll);
                    }
                }
                let d = d.add(ll);
                if (b as i64) < 0 {
                    write_imm(d, b, rr);
                } else if rr <= SMALL as usize {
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
                let la = wlen(a);
                let (plain, at, next) = if is_marked(a) {
                    (b, q + la, a)
                } else {
                    (a, q, b)
                };
                let d = (at + p - start) % p;
                if (plain as i64) >= 0 {
                    let lx = plain as u32 as usize;
                    if lx > SMALL as usize {
                        let f = *pos.add(((plain >> 32) as usize - ro) / 16) as usize;
                        if f != d {
                            copy_long(dst.add(d), dst.add(f), lx);
                        }
                    }
                }
                if !is_marked(a) {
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

#[inline(never)]
unsafe fn owned_scan_base(
    base: *mut u8,
    dst: *mut u8,
    pos: *mut u32,
    ro: usize,
    nr: usize,
    p: u32,
) -> usize {
    let mut tail = nr;
    let (mut na, mut nb) = (u64::MAX, u64::MAX);
    unsafe {
        for j in (0..nr).rev() {
            let at = ro + 16 * j;
            let (a, b) = (rd64(base, at), rd64(base, at + 8));
            let q = *pos.add(j);
            if q < p {
                let mut right = q + (a as u32 & !MARK);
                if right >= p {
                    right -= p;
                }
                for (w, later, d) in [(a, na, q), (b, nb, right)] {
                    let r = (w >> 32) as usize;
                    if r < ro {
                        copy_small(dst.add(d as usize), base.add(r), (w as u32 & !MARK) as usize);
                    } else if w == later {
                        if tail > j {
                            tail -= 1;
                            wr64(base, ro + 16 * tail, w);
                            wr64(base, ro + 16 * tail + 8, d as u64);
                        }
                    } else {
                        *pos.add((r - ro) / 16) = d;
                    }
                }
            }
            (na, nb) = (a, b);
        }
    }
    tail
}

#[inline(never)]
unsafe fn owned_scan_w7(
    base: *mut u8,
    dst: *mut u8,
    pos: *mut u32,
    ro: usize,
    nr: usize,
    p: u32,
) -> usize {
    let mut tail = nr;
    let (mut na, mut nb) = (u64::MAX, u64::MAX);
    unsafe {
        for j in (0..nr).rev() {
            let at = ro + 16 * j;
            let (a, b) = (rd64(base, at), rd64(base, at + 8));
            let q = *pos.add(j);
            if q < p {
                let la = if (a as i64) < 0 {
                    ((a >> 59) & 7) as u32
                } else {
                    a as u32 & !MARK
                };
                let mut right = q + la;
                if right >= p {
                    right -= p;
                }
                for (w, later, d) in [(a, na, q), (b, nb, right)] {
                    if (w as i64) < 0 {
                        let len = ((w >> 59) & 7) as usize;
                        write_imm(dst.add(d as usize), w, len);
                    } else {
                        let r = (w >> 32) as usize;
                        if r < ro {
                            copy_small(
                                dst.add(d as usize),
                                base.add(r),
                                (w as u32 & !MARK) as usize,
                            );
                        } else if w == later {
                            if tail > j {
                                tail -= 1;
                                wr64(base, ro + 16 * tail, w);
                                wr64(base, ro + 16 * tail + 8, d as u64);
                            }
                        } else {
                            *pos.add((r - ro) / 16) = d;
                        }
                    }
                }
            }
            (na, nb) = (a, b);
        }
    }
    tail
}

#[inline(never)]
unsafe fn owned_copies_base(
    base: *mut u8,
    dst: *mut u8,
    pos: *mut u32,
    ro: usize,
    tail: usize,
    nr: usize,
    p: usize,
) {
    unsafe {
        for i in tail..nr {
            let at = ro + 16 * i;
            let (w, d) = (rd64(base, at), rd64(base, at + 8) as usize);
            let f = *pos.add(((w >> 32) as usize - ro) / 16) as usize;
            let l = w as u32 as usize;
            if f <= p && l <= p - f && d <= p && l <= p - d {
                copy_long(dst.add(d), dst.add(f), l);
            }
        }
    }
}

include!("w7_rescues.rs");
