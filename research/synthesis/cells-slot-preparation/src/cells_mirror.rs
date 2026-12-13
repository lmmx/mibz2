//! Verbatim mirror of shipped `src/cells.rs` (`Kernel::slots`, `induce_cells`, `write_cells`),
//! `src/cells_lazy.rs` (`census`, `Kernel::slots_lazy`, `induce_lazy`), and `src/cells_owned.rs`
//! (`write_owned`) at base commit `01f755059330939e6123cd03e259dd2d09336798`.
//!
//! Used for 0%-unclassified PC-level Callgrind+Cachegrind attribution of slot preparation and
//! exact byte-for-byte prepared-state & output verification against unmodified production kernels.
#![deny(unsafe_op_in_unsafe_fn)]

pub const SLOT: usize = 20;
pub const BSLOT: usize = 8;
const FAR: usize = 12;
const NEAR: usize = 6;
pub const PAD: usize = 4096;
pub const BPAD: usize = 128;
pub const MARK: u32 = 1 << 31;
const SHIFT: usize = 1;
const SMALL: u32 = 16;
pub const BYTES: u32 = 16;
const NIL: u32 = u32::MAX;
pub const GAP: usize = if cfg!(any(miri, debug_assertions)) {
    64
} else {
    0
};

pub const LAZY_DENSITY: (usize, usize) = (3, 20);
pub const LAZY_BUDGET: (usize, usize) = (8, 25);
pub const TAG: u32 = 1 << 31;
pub const ROW: u32 = 1 << 30;
pub const LEN_BITS: u32 = 22;

pub fn eager_budget(n: usize) -> usize {
    n / 25 * 4 + n % 25 * 4 / 25
}

pub fn lazy_budget(n: usize) -> usize {
    n / LAZY_BUDGET.1 * LAZY_BUDGET.0 + n % LAZY_BUDGET.1 * LAZY_BUDGET.0 / LAZY_BUDGET.1
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Density,
    Sparse,
    Floor,
    Budget,
    Invalid,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Layout {
    pub tops: usize,
    pub bots: usize,
    pub bout: bool,
    pub arena: usize,
    pub rules: usize,
    pub ends: [usize; 4],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lazy {
    pub tby: usize,
    pub bend: usize,
    pub nt: [u32; 256],
    pub peak: usize,
}

impl Default for Lazy {
    fn default() -> Self {
        Lazy {
            tby: 0,
            bend: 0,
            nt: [0; 256],
            peak: 0,
        }
    }
}

/// # Safety
/// Caller must ensure `base.add(at)` is valid for an unaligned `u64` read.
#[inline(always)]
pub unsafe fn rd64(base: *const u8, at: usize) -> u64 {
    unsafe { (base.add(at) as *const u64).read_unaligned() }
}

/// # Safety
/// Caller must ensure `base.add(at)` is valid for an unaligned `u32` read.
#[inline(always)]
pub unsafe fn rd32(base: *const u8, at: usize) -> u32 {
    unsafe { (base.add(at) as *const u32).read_unaligned() }
}

/// # Safety
/// Caller must ensure `base.add(at)` is valid for an unaligned `u64` write.
#[inline(always)]
pub unsafe fn wr64(base: *mut u8, at: usize, v: u64) {
    unsafe { (base.add(at) as *mut u64).write_unaligned(v) }
}

/// # Safety
/// Caller must ensure `base.add(at)` is valid for an unaligned `u32` write.
#[inline(always)]
pub unsafe fn wr32(base: *mut u8, at: usize, v: u32) {
    unsafe { (base.add(at) as *mut u32).write_unaligned(v) }
}

#[inline(always)]
unsafe fn rd_other(base: *const u8, slot: usize) -> usize {
    unsafe { rd32(base, slot + 16) as usize }
}

/// # Safety
/// Caller must ensure `base.add(slot + 16)` is valid for an unaligned `u32` write.
#[inline(always)]
pub unsafe fn wr_other(base: *mut u8, slot: usize, other: usize) {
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

/// Snapshot of prepared eager slots for exact byte-for-byte parity checks.
#[derive(Debug, PartialEq, Eq)]
pub struct EagerSnapshot {
    pub lay: Layout,
    pub letters: usize,
    pub tops_bytes: Vec<u8>,
    pub bots_bytes: Vec<u8>,
    pub alphabet_bytes: Vec<u8>,
}

/// Snapshot of prepared lazy entries/top-bytes for exact byte-for-byte parity checks.
#[derive(Debug, PartialEq, Eq)]
pub struct LazySnapshot {
    pub lay: Layout,
    pub letters: usize,
    pub lz: Lazy,
    pub entries_and_tby: Vec<u8>,
    pub alphabet_bytes: Vec<u8>,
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

fn census(n: usize, recs: &[u16], p: u32, forced: bool) -> Result<Census, Refusal> {
    if n == 0 || n >= 1 << 24 || p as usize >= n {
        return Err(Refusal::Invalid);
    }
    if !forced && recs.len() * LAZY_DENSITY.1 >= n * LAZY_DENSITY.0 {
        return Err(Refusal::Density);
    }
    if !forced && recs.len() * 64 < n {
        return Err(Refusal::Sparse);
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
pub struct MirrorKernel {
    pub buf: Vec<u8>,
    pub lay: Layout,
    pub rule_end: usize,
    pub letters: usize,
    pub lz: Lazy,
    pub bottom_laid: bool,
    pub pos: Vec<u32>,
}

impl MirrorKernel {
    pub fn eager_snapshot(&self, out: &[u8]) -> EagerSnapshot {
        let lay = self.lay;
        EagerSnapshot {
            lay,
            letters: self.letters,
            tops_bytes: self.buf[lay.tops..lay.ends[0]].to_vec(),
            bots_bytes: out[lay.bots..lay.ends[1]].to_vec(),
            alphabet_bytes: self.buf[lay.arena + BYTES as usize..lay.arena + BYTES as usize + 256]
                .to_vec(),
        }
    }

    pub fn lazy_snapshot(&self, out: &[u8]) -> LazySnapshot {
        let lay = self.lay;
        LazySnapshot {
            lay,
            letters: self.letters,
            lz: self.lz,
            entries_and_tby: out[BPAD..lay.ends[1]].to_vec(),
            alphabet_bytes: self.buf[lay.arena + BYTES as usize..lay.arena + BYTES as usize + 256]
                .to_vec(),
        }
    }

    /// Verbatim copy of shipped `Kernel::slots` (`src/cells.rs:583-797`, release config).
    #[inline(never)]
    pub fn slots_baseline(
        &mut self,
        n: usize,
        recs: &[u16],
        p: u32,
        budget: usize,
        forced: bool,
        out: &mut Vec<u8>,
    ) -> Result<(), Refusal> {
        self.bottom_laid = false;
        if n == 0 || n >= 1 << 24 || p as usize >= n {
            return Err(Refusal::Invalid);
        }
        if !forced && recs.len() * 10 >= n {
            return Err(Refusal::Density);
        }
        if !forced && recs.len() * 64 < n {
            return Err(Refusal::Sparse);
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
        let room = letters;
        let bslot = BSLOT;
        let cap = room * SLOT;
        let bcap = room * bslot;
        let bout = true;
        let tops = PAD;
        let (bots, arena) = (BPAD, tops + cap + GAP);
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
            bout,
            arena,
            rules,
            ends: [tops + cap, bots + bcap, rules - GAP, allocation - GAP],
        };
        if self.buf.len() < allocation {
            self.buf = Vec::new();
            self.buf = vec![0; allocation];
        }
        if bout && out.len() < bots + bcap + GAP {
            out.resize(bots + bcap + GAP, 0);
        }
        self.bottom_laid = bout;
        self.lay = lay;
        self.letters = letters;
        for b in 0..256 {
            self.buf[arena + BYTES as usize + b] = b as u8;
        }
        for (i, end) in lay.ends.into_iter().enumerate() {
            if i == 1 && bout {
                out[end..end + GAP].fill(0xA5);
            } else {
                self.buf[end..end + GAP].fill(0xA5);
            }
        }
        for k in 0..256 {
            cnt[k + 1] += cnt[k];
            cnt[k] = (lay.bots + cnt[k] as usize * bslot) as u32;
        }
        debug_assert_eq!(self.letters, cnt[256] as usize);
        let base = self.buf.as_mut_ptr();
        let bb = out.as_mut_ptr();
        let first = lay.arena as u64 + BYTES as u64;
        let mut t = PAD;
        unsafe {
            macro_rules! letter {
                ($lam:expr, $c:expr) => {{
                    let (lam, c): (u64, usize) = ($lam as u64, $c);
                    let k = *cnt.get_unchecked(c) as usize;
                    *cnt.get_unchecked_mut(c) = (k + bslot) as u32;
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

    /// Verbatim copy of shipped `Kernel::slots_lazy` (`src/cells_lazy.rs:261-404`, release config).
    #[inline(never)]
    pub fn slots_lazy_baseline(
        &mut self,
        n: usize,
        recs: &[u16],
        p: u32,
        budget: usize,
        forced: bool,
        out: &mut Vec<u8>,
    ) -> Result<(), Refusal> {
        self.bottom_laid = false;
        self.lz.bend = 0;
        let Census {
            mut cnt,
            letters,
            ia,
            ib,
            cz,
            off,
            total,
        } = census(n, recs, p, forced)?;
        if n >= 1 << LEN_BITS {
            return Err(Refusal::Invalid);
        }
        let room = letters;
        let cap = room * SLOT;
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
            bout: true,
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
        self.bottom_laid = true;
        self.lay = lay;
        self.letters = letters;
        for b in 0..256 {
            self.buf[arena + BYTES as usize + b] = b as u8;
        }
        for (i, end) in lay.ends.into_iter().enumerate() {
            if i == 1 {
                out[end..end + GAP].fill(0xA5);
            } else {
                self.buf[end..end + GAP].fill(0xA5);
            }
        }
        out[bend..bend + GAP].fill(0xA5);
        for k in 0..256 {
            cnt[k + 1] += cnt[k];
        }
        debug_assert_eq!(letters, cnt[256] as usize);
        let bb = out.as_mut_ptr();
        let mut t = 0usize;
        unsafe {
            macro_rules! letter {
                ($lam:expr, $c:expr, $row:expr) => {{
                    let (lam, c): (u32, usize) = ($lam, $c);
                    let k = *cnt.get_unchecked(c) as usize;
                    *cnt.get_unchecked_mut(c) = k as u32 + 1;
                    debug_assert!(k < letters && t < letters && lam < 1 << LEN_BITS);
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
        debug_assert_eq!(t, letters);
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

    #[inline(never)]
    pub fn induce_cells(
        &mut self,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(u32, u32, usize), Refusal> {
        const M: u64 = 0xFFFF_FFFF;
        let rr = self.letters;
        let lay = self.lay;
        if rr == 0 || self.buf.len() < lay.rules + 16 {
            return Err(Refusal::Invalid);
        }
        if lay.bout && out.len() < lay.ends[1] + GAP {
            return Err(Refusal::Invalid);
        }
        let base = self.buf.as_mut_ptr();
        let bb = if lay.bout { out.as_mut_ptr() } else { base };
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

    #[inline(never)]
    pub fn induce_lazy(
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
            || !self.bottom_laid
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
            let tail = owned_scan(base, dst, pos, ro, nr, p as u32);
            owned_copies(base, dst, pos, ro, tail, nr, p);
        }
        out.truncate(n);
    }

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

    #[inline(never)]
    fn write_cells(&mut self, word: u32, len: u32, n: usize, out: &mut Vec<u8>) {
        let p = (len & !MARK) as usize;
        out.resize(n + 32, 0);
        let dst = out.as_mut_ptr();
        let base = self.buf.as_mut_ptr();
        let ro = self.lay.rules;
        unsafe {
            let rule = |w: usize| (rd64(base, w), rd64(base, w + 8));
            let nr = (self.rule_end - ro) / 16;
            let pos = self.positions_table(nr);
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
}

unsafe fn owned_scan(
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
            (na, nb) = (a, b);
        }
    }
    tail
}

unsafe fn owned_copies(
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
