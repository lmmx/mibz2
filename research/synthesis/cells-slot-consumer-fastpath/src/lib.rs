//! Consumer-side slot preparation dissection & invariant-hoisted fast path for Cells / LazyCells.
//!
//! Zero edits to `src/` or `runs::front`: mirrors shipped `Kernel::slots` (`src/cells.rs:583-797`)
//! and `Kernel::slots_lazy` + `census` (`src/cells_lazy.rs:151-404`) verbatim (`C0`), provides
//! split-stage `#[inline(never)]` attribution (`Attr`), and prototypes consumer-only hoisted
//! fast paths (`C1` scalar, `C2` AVX2 Pass 1 + `C1` Pass 2) using `trusted` + O(1)
//! `s2u_injective` while leaving `runs::front` and the writer untouched.

pub const SLOT: usize = 20;
pub const BSLOT: usize = 8;
pub const PAD: usize = 4096;
pub const BPAD: usize = 128;
pub const BYTES: u32 = 16;
pub const MARK: u32 = 1 << 31;
pub const ROW: u32 = 1 << 30;
pub const LEN_BITS: u32 = 22;
pub const LAZY_DENSITY: (usize, usize) = (3, 20);
pub const LAZY_BUDGET: (usize, usize) = (8, 25);

pub const GAP: usize = if cfg!(any(miri, debug_assertions)) {
    64
} else {
    0
};

#[inline]
pub fn eager_budget(n: usize) -> usize {
    n / 25 * 4 + n % 25 * 4 / 25
}

#[inline]
pub fn lazy_budget(n: usize) -> usize {
    n / LAZY_BUDGET.1 * LAZY_BUDGET.0 + n % LAZY_BUDGET.1 * LAZY_BUDGET.0 / LAZY_BUDGET.1
}

/// O(1) per-block check (`<= 256` bytes) whether `s2u[..used]` contains all distinct bytes.
/// When true on a trusted `runs::front` output (where every literal MTF index is `< used`),
/// consecutive maximal runs never share a byte, so no record with `len < 127` ever merges with
/// its successor.
#[inline(never)]
pub fn s2u_injective(s2u: &[u8; 256], eob: u16) -> bool {
    let used = usize::from(eob).saturating_sub(1).min(256);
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Density,
    Sparse,
    Floor,
    Budget,
    Invalid,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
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

pub struct SlotKernel {
    pub buf: Vec<u8>,
    pub lay: Layout,
    pub letters: usize,
    pub bottom_laid: bool,
    pub lz: Lazy,
    pub buf_grows: u64,
    pub buf_grow_bytes: u64,
    pub out_grows: u64,
    pub out_grow_bytes: u64,
}

impl Default for SlotKernel {
    fn default() -> Self {
        Self {
            buf: Vec::new(),
            lay: Layout::default(),
            letters: 0,
            bottom_laid: false,
            lz: Lazy::default(),
            buf_grows: 0,
            buf_grow_bytes: 0,
            out_grows: 0,
            out_grow_bytes: 0,
        }
    }
}

impl SlotKernel {
    pub fn reset_stats(&mut self) {
        self.buf_grows = 0;
        self.buf_grow_bytes = 0;
        self.out_grows = 0;
        self.out_grow_bytes = 0;
    }
}

#[inline(always)]
unsafe fn wr32(base: *mut u8, at: usize, v: u32) {
    unsafe { (base.add(at) as *mut u32).write_unaligned(v) };
}

#[inline(always)]
unsafe fn wr64(base: *mut u8, at: usize, v: u64) {
    unsafe { (base.add(at) as *mut u64).write_unaligned(v) };
}

#[inline(always)]
unsafe fn wr_other(base: *mut u8, at: usize, o: usize) {
    unsafe { wr32(base, at + 16, o as u32) };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Census {
    pub cnt: [u32; 257],
    pub letters: usize,
    pub ia: usize,
    pub ib: usize,
    pub cz: usize,
    pub off: u32,
    pub total: u32,
}

// ============================================================================
// C0: VERBATIM SHIPPED MIRROR (src/cells.rs:583-797, src/cells_lazy.rs:151-404)
// ============================================================================

#[inline(never)]
pub fn census_c0(
    n: usize,
    recs: &[u16],
    p: u32,
    forced: bool,
    lazy: bool,
) -> Result<Census, Refusal> {
    if n == 0 || n >= 1 << 24 || p as usize >= n {
        return Err(Refusal::Invalid);
    }
    if lazy {
        if !forced && recs.len() * LAZY_DENSITY.1 >= n * LAZY_DENSITY.0 {
            return Err(Refusal::Density);
        }
    } else if !forced && recs.len() * 10 >= n {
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

impl SlotKernel {
    /// Verbatim mirror of `src/cells.rs:583-797` (`Kernel::slots`, production `bout = true, wide = false`).
    #[inline(never)]
    pub fn slots_c0(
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
            self.buf_grows += 1;
            self.buf_grow_bytes += allocation as u64;
            self.buf = Vec::new();
            self.buf = vec![0; allocation];
        }
        if bout && out.len() < bots + bcap + GAP {
            self.out_grows += 1;
            self.out_grow_bytes += (bots + bcap + GAP - out.len()) as u64;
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

    /// Verbatim mirror of `src/cells_lazy.rs:261-404` (`Kernel::slots_lazy`).
    #[inline(never)]
    pub fn slots_lazy_c0(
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
        } = census_c0(n, recs, p, forced, true)?;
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
            self.buf_grows += 1;
            self.buf_grow_bytes += allocation as u64;
            self.buf = Vec::new();
            self.buf = vec![0; allocation];
        }
        if out.len() < bend + GAP {
            self.out_grows += 1;
            self.out_grow_bytes += (bend + GAP - out.len()) as u64;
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
}

// ============================================================================
// ATTR: SPLIT-STAGE ATTRIBUTION HARNESS (EXACT C0 LOGIC, #[inline(never)] BUCKETS)
// ============================================================================

#[inline(never)]
fn attr_pass1_counts_and_primary(
    n: usize,
    recs: &[u16],
    p: u32,
    forced: bool,
    lazy: bool,
) -> Result<Census, Refusal> {
    census_c0(n, recs, p, forced, lazy)
}

#[inline(never)]
fn attr_grow_buffers(buf: &mut Vec<u8>, out: &mut Vec<u8>, allocation: usize, out_need: usize) {
    if buf.len() < allocation {
        *buf = Vec::new();
        *buf = vec![0; allocation];
    }
    if out.len() < out_need {
        out.resize(out_need, 0);
    }
}

#[inline(never)]
fn attr_fixed_setup_eager(buf: &mut [u8], out: &mut [u8], lay: &Layout, cnt: &mut [u32; 257]) {
    for b in 0..256 {
        buf[lay.arena + BYTES as usize + b] = b as u8;
    }
    for (i, end) in lay.ends.into_iter().enumerate() {
        if i == 1 && lay.bout {
            out[end..end + GAP].fill(0xA5);
        } else {
            buf[end..end + GAP].fill(0xA5);
        }
    }
    for k in 0..256 {
        cnt[k + 1] += cnt[k];
        cnt[k] = (lay.bots + cnt[k] as usize * BSLOT) as u32;
    }
}

#[inline(never)]
fn attr_fixed_setup_lazy(
    buf: &mut [u8],
    out: &mut [u8],
    lay: &Layout,
    bend: usize,
    cnt: &mut [u32; 257],
) {
    for b in 0..256 {
        buf[lay.arena + BYTES as usize + b] = b as u8;
    }
    for (i, end) in lay.ends.into_iter().enumerate() {
        if i == 1 {
            out[end..end + GAP].fill(0xA5);
        } else {
            buf[end..end + GAP].fill(0xA5);
        }
    }
    out[bend..bend + GAP].fill(0xA5);
    for k in 0..256 {
        cnt[k + 1] += cnt[k];
    }
}

#[inline(never)]
fn attr_pass2_eager_merge_and_stores(
    recs: &[u16],
    buf: &mut [u8],
    out: &mut [u8],
    lay: &Layout,
    cnt: &mut [u32; 257],
    ia: usize,
    ib: usize,
    cz: usize,
    off: u32,
    total: u32,
) {
    let base = buf.as_mut_ptr();
    let bb = out.as_mut_ptr();
    let first = lay.arena as u64 + BYTES as u64;
    let mut t = PAD;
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

#[inline(never)]
fn attr_pass2_lazy_merge_and_stores(
    recs: &[u16],
    out: &mut [u8],
    tby: usize,
    cnt: &mut [u32; 257],
    ia: usize,
    ib: usize,
    cz: usize,
    off: u32,
    total: u32,
) -> [u32; 256] {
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
    nt
}

/// Diagnostic sub-split of Pass 2: identical loop/merge control WITHOUT writing the slot/entry
/// buffers (only accumulates a checksum so LLVM cannot DCE the merge/decode loop), isolating
/// Pass-2 record merging & loop control from the actual slot/entry stores.
#[inline(never)]
pub fn attr_pass2_merge_only_floor(recs: &[u16], ia: usize, ib: usize) -> u64 {
    let mut acc = 0u64;
    let nrec = recs.len();
    let mut i = 0usize;
    unsafe {
        while i < nrec {
            if i == ia {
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
            acc = acc.wrapping_add(((c as u64) << 24) | lam as u64);
        }
    }
    acc
}

impl SlotKernel {
    #[inline(never)]
    pub fn slots_attr(
        &mut self,
        n: usize,
        recs: &[u16],
        p: u32,
        budget: usize,
        forced: bool,
        out: &mut Vec<u8>,
    ) -> Result<(), Refusal> {
        self.bottom_laid = false;
        let Census {
            mut cnt,
            letters,
            ia,
            ib,
            cz,
            off,
            total,
        } = attr_pass1_counts_and_primary(n, recs, p, forced, false)?;
        let cap = letters * SLOT;
        let bcap = letters * BSLOT;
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
            bout: true,
            arena,
            rules,
            ends: [tops + cap, bots + bcap, rules - GAP, allocation - GAP],
        };
        attr_grow_buffers(&mut self.buf, out, allocation, bots + bcap + GAP);
        self.bottom_laid = true;
        self.lay = lay;
        self.letters = letters;
        attr_fixed_setup_eager(&mut self.buf, out, &lay, &mut cnt);
        attr_pass2_eager_merge_and_stores(
            recs,
            &mut self.buf,
            out,
            &lay,
            &mut cnt,
            ia,
            ib,
            cz,
            off,
            total,
        );
        Ok(())
    }

    #[inline(never)]
    pub fn slots_lazy_attr(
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
        } = attr_pass1_counts_and_primary(n, recs, p, forced, true)?;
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
            bout: true,
            arena,
            rules,
            ends: [tops + cap, streams, rules - GAP, allocation - GAP],
        };
        attr_grow_buffers(&mut self.buf, out, allocation, bend + GAP);
        self.bottom_laid = true;
        self.lay = lay;
        self.letters = letters;
        attr_fixed_setup_lazy(&mut self.buf, out, &lay, bend, &mut cnt);
        let nt = attr_pass2_lazy_merge_and_stores(recs, out, tby, &mut cnt, ia, ib, cz, off, total);
        self.lz = Lazy {
            tby,
            bend,
            nt,
            peak: 0,
        };
        Ok(())
    }
}

// ============================================================================
// C1: CONSUMER-SIDE HOISTED SCALAR FAST PATH (ZERO PRODUCER CHANGE)
// ============================================================================

/// Cold helper to consume a maximal run starting at a `len == 127` record (`recs[i0]`),
/// returning `(next_i, lam)`.
#[cold]
#[inline(never)]
unsafe fn consume_127_run(recs: &[u16], i0: usize, c: usize) -> (usize, u32) {
    let nrec = recs.len();
    let mut i = i0 + 1;
    let mut lam = 127u32;
    while i < nrec {
        let r = unsafe { *recs.get_unchecked(i) };
        if (r >> 8) as usize != c {
            break;
        }
        lam += (r & 0xFF) as u32;
        i += 1;
    }
    (i, lam)
}

/// Consumer-side Pass 1 exploiting `trusted && injective`:
/// - No per-record `empty |= len == 0 || len > 127`, `checked_add`, or `row != n` checks
/// - 256-record `NO_MARK` batch hoisting: 99.6%+ of chunks skip `p` check completely
/// - `len < 127` guaranteed complete maximal run (no `prev` comparison or lookahead)
/// - Exact direct `(ia, ib, cz, off, total)` capture on the single marked run (no post-scan)
#[inline(never)]
pub fn census_c1_trusted_injective(
    n: usize,
    recs: &[u16],
    p: u32,
    forced: bool,
    lazy: bool,
) -> Result<Census, Refusal> {
    if n == 0 || n >= 1 << 24 || p as usize >= n {
        return Err(Refusal::Invalid);
    }
    if lazy {
        if !forced && recs.len() * LAZY_DENSITY.1 >= n * LAZY_DENSITY.0 {
            return Err(Refusal::Density);
        }
    } else if !forced && recs.len() * 10 >= n {
        return Err(Refusal::Density);
    }
    if !forced && recs.len() * 64 < n {
        return Err(Refusal::Sparse);
    }
    const BATCH: usize = 256;
    let nrec = recs.len();
    let mut cnt = [0u32; 257];
    let mut letters = 0usize;
    let mut row = 0u32;
    let mut ia = 0usize;
    let mut ib = 0usize;
    let mut cz = 0usize;
    let mut off = 0u32;
    let mut total = 0u32;

    let mut i = 0usize;
    unsafe {
        while i < nrec {
            let end_i = (i + BATCH).min(nrec);
            let chunk_recs = (end_i - i) as u32;
            let no_mark = row > p || (p - row) >= chunk_recs * 127;
            if no_mark {
                while i < end_i {
                    let rec = *recs.get_unchecked(i);
                    let len = (rec & 0xFF) as u32;
                    let c = (rec >> 8) as usize;
                    if len < 127 {
                        *cnt.get_unchecked_mut(c + 1) += 1;
                        letters += 1;
                        row += len;
                        i += 1;
                    } else {
                        let i0 = i;
                        let run_start = row;
                        let (next_i, lam) = consume_127_run(recs, i0, c);
                        *cnt.get_unchecked_mut(c + 1) += 1;
                        letters += 1;
                        if p.wrapping_sub(run_start) < lam {
                            ia = i0;
                            ib = next_i;
                            cz = c;
                            off = p - run_start;
                            total = lam;
                        }
                        row = run_start + lam;
                        i = next_i;
                    }
                }
            } else {
                while i < end_i {
                    let rec = *recs.get_unchecked(i);
                    let len = (rec & 0xFF) as u32;
                    let c = (rec >> 8) as usize;
                    let i0 = i;
                    let run_start = row;
                    let (next_i, lam) = if len < 127 {
                        (i0 + 1, len)
                    } else {
                        consume_127_run(recs, i0, c)
                    };
                    *cnt.get_unchecked_mut(c + 1) += 1;
                    letters += 1;
                    if p.wrapping_sub(run_start) < lam {
                        ia = i0;
                        ib = next_i;
                        cz = c;
                        off = p - run_start;
                        total = lam;
                    }
                    row = run_start + lam;
                    i = next_i;
                }
            }
        }
    }
    debug_assert_eq!(row as usize, n);
    let extra = (off > 0) as u32 + (total - off > 1) as u32;
    cnt[cz + 1] += extra;
    letters += extra as usize;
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

/// Pass 2 eager helper for a non-marked maximal-run segment `recs[start..end]`:
/// zero `i == ia` branch and zero lookahead on `len < 127`.
#[inline(always)]
unsafe fn fill_eager_segment(
    recs: &[u16],
    mut i: usize,
    end: usize,
    base: *mut u8,
    bb: *mut u8,
    first: u64,
    cnt: &mut [u32; 257],
    mut t: usize,
) -> usize {
    unsafe {
        while i < end {
            let rec = *recs.get_unchecked(i);
            let len = (rec & 0xFF) as u32;
            let c = (rec >> 8) as usize;
            let lam = if len < 127 {
                i += 1;
                len
            } else {
                let (next_i, merged) = consume_127_run(recs, i, c);
                i = next_i;
                merged
            };
            let k = *cnt.get_unchecked(c) as usize;
            *cnt.get_unchecked_mut(c) = (k + BSLOT) as u32;
            let lw = 1 | (first + c as u64) << 32;
            wr64(
                base,
                t,
                t.wrapping_sub(SLOT) as u32 as u64 | (lam as u64) << 32,
            );
            wr64(base, t + 8, lw);
            wr_other(base, t, k);
            wr64(
                bb,
                k,
                k.wrapping_sub(BSLOT) as u32 as u64 | (t as u64) << 32,
            );
            t += SLOT;
        }
    }
    t
}

/// Pass 2 lazy helper for a non-marked maximal-run segment `recs[start..end]`:
/// zero `i == ia` branch, zero lookahead on `len < 127`, disjoint `entries` and `tby` slices.
#[inline(always)]
unsafe fn fill_lazy_segment(
    recs: &[u16],
    mut i: usize,
    end: usize,
    entries_base: *mut u8,
    tby_base: *mut u8,
    cnt: &mut [u32; 257],
    mut t: usize,
) -> usize {
    unsafe {
        while i < end {
            let rec = *recs.get_unchecked(i);
            let len = (rec & 0xFF) as u32;
            let c = (rec >> 8) as usize;
            let lam = if len < 127 {
                i += 1;
                len
            } else {
                let (next_i, merged) = consume_127_run(recs, i, c);
                i = next_i;
                merged
            };
            let k = *cnt.get_unchecked(c) as usize;
            *cnt.get_unchecked_mut(c) = k as u32 + 1;
            wr32(entries_base, 4 * k, lam | (c as u32) << LEN_BITS);
            *tby_base.add(t) = c as u8;
            t += 1;
        }
    }
    t
}

impl SlotKernel {
    /// Consumer-side hoisted eager `slots` (`C1`). Falls back to verbatim `C0` if `!trusted || !injective`.
    #[inline(never)]
    pub fn slots_c1(
        &mut self,
        n: usize,
        recs: &[u16],
        p: u32,
        budget: usize,
        forced: bool,
        trusted: bool,
        injective: bool,
        out: &mut Vec<u8>,
    ) -> Result<(), Refusal> {
        if !(trusted && injective) {
            return self.slots_c0(n, recs, p, budget, forced, out);
        }
        self.bottom_laid = false;
        let Census {
            mut cnt,
            letters,
            ia,
            ib,
            cz,
            off,
            total,
        } = census_c1_trusted_injective(n, recs, p, forced, false)?;
        self.slots_finish_hoisted(recs, letters, &mut cnt, ia, ib, cz, off, total, budget, out)
    }

    /// Consumer-side hoisted lazy `slots_lazy` (`C1`). Falls back to verbatim `C0` if `!trusted || !injective`.
    #[inline(never)]
    pub fn slots_lazy_c1(
        &mut self,
        n: usize,
        recs: &[u16],
        p: u32,
        budget: usize,
        forced: bool,
        trusted: bool,
        injective: bool,
        out: &mut Vec<u8>,
    ) -> Result<(), Refusal> {
        if !(trusted && injective) {
            return self.slots_lazy_c0(n, recs, p, budget, forced, out);
        }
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
        } = census_c1_trusted_injective(n, recs, p, forced, true)?;
        self.slots_lazy_finish_hoisted(
            n, recs, letters, &mut cnt, ia, ib, cz, off, total, budget, out,
        )
    }

    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    fn slots_finish_hoisted(
        &mut self,
        recs: &[u16],
        letters: usize,
        cnt: &mut [u32; 257],
        ia: usize,
        ib: usize,
        cz: usize,
        off: u32,
        total: u32,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(), Refusal> {
        let room = letters;
        let cap = room * SLOT;
        let bcap = room * BSLOT;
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
            bout: true,
            arena,
            rules,
            ends: [tops + cap, bots + bcap, rules - GAP, allocation - GAP],
        };
        if self.buf.len() < allocation {
            self.buf_grows += 1;
            self.buf_grow_bytes += allocation as u64;
            self.buf = Vec::new();
            self.buf = vec![0; allocation];
        }
        if out.len() < bots + bcap + GAP {
            self.out_grows += 1;
            self.out_grow_bytes += (bots + bcap + GAP - out.len()) as u64;
            out.resize(bots + bcap + GAP, 0);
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
        for k in 0..256 {
            cnt[k + 1] += cnt[k];
            cnt[k] = (lay.bots + cnt[k] as usize * BSLOT) as u32;
        }
        let base = self.buf.as_mut_ptr();
        let bb = out.as_mut_ptr();
        let first = lay.arena as u64 + BYTES as u64;
        unsafe {
            let mut t = fill_eager_segment(recs, 0, ia, base, bb, first, cnt, PAD);
            // Marked run ia..ib: at most 3 letters (before, marked singleton, after)
            macro_rules! emit_marked_part {
                ($lam:expr, $mark:expr) => {{
                    let lam = $lam as u64;
                    let k = *cnt.get_unchecked(cz) as usize;
                    *cnt.get_unchecked_mut(cz) = (k + BSLOT) as u32;
                    let lw = (1u64 | $mark as u64) | (first + cz as u64) << 32;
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
            if off > 0 {
                emit_marked_part!(off, 0u32);
            }
            emit_marked_part!(1u32, MARK);
            if total - off > 1 {
                emit_marked_part!(total - off - 1, 0u32);
            }
            let _t = fill_eager_segment(recs, ib, recs.len(), base, bb, first, cnt, t);
            debug_assert_eq!(_t, PAD + letters * SLOT);
            wr32(base, PAD, PAD as u32);
            wr32(bb, lay.bots, lay.bots as u32);
        }
        Ok(())
    }

    #[inline(always)]
    #[allow(clippy::too_many_arguments)]
    fn slots_lazy_finish_hoisted(
        &mut self,
        n: usize,
        recs: &[u16],
        letters: usize,
        cnt: &mut [u32; 257],
        ia: usize,
        ib: usize,
        cz: usize,
        off: u32,
        total: u32,
        budget: usize,
        out: &mut Vec<u8>,
    ) -> Result<(), Refusal> {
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
            self.buf_grows += 1;
            self.buf_grow_bytes += allocation as u64;
            self.buf = Vec::new();
            self.buf = vec![0; allocation];
        }
        if out.len() < bend + GAP {
            self.out_grows += 1;
            self.out_grow_bytes += (bend + GAP - out.len()) as u64;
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
        let bb = out.as_mut_ptr();
        unsafe {
            let entries_base = bb.add(BPAD);
            let tby_base = bb.add(tby);
            let mut t = fill_lazy_segment(recs, 0, ia, entries_base, tby_base, cnt, 0);
            macro_rules! emit_marked_lazy {
                ($lam:expr, $row:expr) => {{
                    let k = *cnt.get_unchecked(cz) as usize;
                    *cnt.get_unchecked_mut(cz) = k as u32 + 1;
                    wr32(entries_base, 4 * k, $lam | (cz as u32) << LEN_BITS | $row);
                    *tby_base.add(t) = cz as u8;
                    t += 1;
                }};
            }
            if off > 0 {
                emit_marked_lazy!(off, 0u32);
            }
            emit_marked_lazy!(1u32, ROW);
            if total - off > 1 {
                emit_marked_lazy!(total - off - 1, 0u32);
            }
            let _t = fill_lazy_segment(recs, ib, recs.len(), entries_base, tby_base, cnt, t);
            debug_assert_eq!(_t, letters);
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
}

// ============================================================================
// C2: AVX2 SIMD PASS 1 + C1 HOISTED PASS 2 (ZERO PRODUCER CHANGE)
// ============================================================================

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
#[inline(never)]
unsafe fn census_c2_avx2_inner(
    n: usize,
    recs: &[u16],
    p: u32,
    forced: bool,
    lazy: bool,
) -> Result<Census, Refusal> {
    use std::arch::x86_64::*;

    if n == 0 || n >= 1 << 24 || p as usize >= n {
        return Err(Refusal::Invalid);
    }
    if lazy {
        if !forced && recs.len() * LAZY_DENSITY.1 >= n * LAZY_DENSITY.0 {
            return Err(Refusal::Density);
        }
    } else if !forced && recs.len() * 10 >= n {
        return Err(Refusal::Density);
    }
    if !forced && recs.len() * 64 < n {
        return Err(Refusal::Sparse);
    }

    const BATCH: usize = 256;
    let nrec = recs.len();
    let ptr = recs.as_ptr();
    let mut cnt = [0u32; 257];
    let mut letters = 0usize;
    let mut row = 0u32;
    let mut ia = 0usize;
    let mut ib = 0usize;
    let mut cz = 0usize;
    let mut off = 0u32;
    let mut total = 0u32;

    let low_mask = _mm256_set1_epi16(0x00FF);
    let v127 = _mm256_set1_epi16(127);
    let zero = _mm256_setzero_si256();

    let mut i = 0usize;
    unsafe {
        while i < nrec {
            let end_i = (i + BATCH).min(nrec);
            let chunk_recs = (end_i - i) as u32;
            let no_mark = row > p || (p - row) >= chunk_recs * 127;
            if no_mark {
                let mut row_acc = zero;
                while i + 16 <= end_i {
                    let v = _mm256_loadu_si256(ptr.add(i) as *const __m256i);
                    let lens = _mm256_and_si256(v, low_mask);
                    let eq = _mm256_cmpeq_epi16(lens, v127);
                    if _mm256_movemask_epi8(eq) == 0 {
                        // All 16 records have len < 127 => 16 complete maximal runs, zero branches!
                        row_acc = _mm256_add_epi64(row_acc, _mm256_sad_epu8(lens, zero));
                        // Unrolled 16x byte-bucket increments directly from the L1-hot record line
                        let b = ptr.add(i) as *const u8;
                        *cnt.get_unchecked_mut(*b.add(1) as usize + 1) += 1;
                        *cnt.get_unchecked_mut(*b.add(3) as usize + 1) += 1;
                        *cnt.get_unchecked_mut(*b.add(5) as usize + 1) += 1;
                        *cnt.get_unchecked_mut(*b.add(7) as usize + 1) += 1;
                        *cnt.get_unchecked_mut(*b.add(9) as usize + 1) += 1;
                        *cnt.get_unchecked_mut(*b.add(11) as usize + 1) += 1;
                        *cnt.get_unchecked_mut(*b.add(13) as usize + 1) += 1;
                        *cnt.get_unchecked_mut(*b.add(15) as usize + 1) += 1;
                        *cnt.get_unchecked_mut(*b.add(17) as usize + 1) += 1;
                        *cnt.get_unchecked_mut(*b.add(19) as usize + 1) += 1;
                        *cnt.get_unchecked_mut(*b.add(21) as usize + 1) += 1;
                        *cnt.get_unchecked_mut(*b.add(23) as usize + 1) += 1;
                        *cnt.get_unchecked_mut(*b.add(25) as usize + 1) += 1;
                        *cnt.get_unchecked_mut(*b.add(27) as usize + 1) += 1;
                        *cnt.get_unchecked_mut(*b.add(29) as usize + 1) += 1;
                        *cnt.get_unchecked_mut(*b.add(31) as usize + 1) += 1;
                        letters += 16;
                        i += 16;
                    } else {
                        // Flush row_acc before handling a 127-containing 16-rec sub-chunk
                        let lo = _mm256_castsi256_si128(row_acc);
                        let hi = _mm256_extracti128_si256::<1>(row_acc);
                        let s2 = _mm_add_epi64(lo, hi);
                        let s1 = _mm_add_epi64(s2, _mm_srli_si128::<8>(s2));
                        row += _mm_cvtsi128_si64(s1) as u32;
                        row_acc = zero;

                        let sub_end = i + 16;
                        while i < sub_end {
                            let rec = *ptr.add(i);
                            let len = (rec & 0xFF) as u32;
                            let c = (rec >> 8) as usize;
                            if len < 127 {
                                *cnt.get_unchecked_mut(c + 1) += 1;
                                letters += 1;
                                row += len;
                                i += 1;
                            } else {
                                let i0 = i;
                                let run_start = row;
                                let (next_i, lam) = consume_127_run(recs, i0, c);
                                *cnt.get_unchecked_mut(c + 1) += 1;
                                letters += 1;
                                if p.wrapping_sub(run_start) < lam {
                                    ia = i0;
                                    ib = next_i;
                                    cz = c;
                                    off = p - run_start;
                                    total = lam;
                                }
                                row = run_start + lam;
                                i = next_i;
                            }
                        }
                    }
                }
                let lo = _mm256_castsi256_si128(row_acc);
                let hi = _mm256_extracti128_si256::<1>(row_acc);
                let s2 = _mm_add_epi64(lo, hi);
                let s1 = _mm_add_epi64(s2, _mm_srli_si128::<8>(s2));
                row += _mm_cvtsi128_si64(s1) as u32;

                while i < end_i {
                    let rec = *ptr.add(i);
                    let len = (rec & 0xFF) as u32;
                    let c = (rec >> 8) as usize;
                    if len < 127 {
                        *cnt.get_unchecked_mut(c + 1) += 1;
                        letters += 1;
                        row += len;
                        i += 1;
                    } else {
                        let i0 = i;
                        let run_start = row;
                        let (next_i, lam) = consume_127_run(recs, i0, c);
                        *cnt.get_unchecked_mut(c + 1) += 1;
                        letters += 1;
                        if p.wrapping_sub(run_start) < lam {
                            ia = i0;
                            ib = next_i;
                            cz = c;
                            off = p - run_start;
                            total = lam;
                        }
                        row = run_start + lam;
                        i = next_i;
                    }
                }
            } else {
                while i < end_i {
                    let rec = *ptr.add(i);
                    let len = (rec & 0xFF) as u32;
                    let c = (rec >> 8) as usize;
                    let i0 = i;
                    let run_start = row;
                    let (next_i, lam) = if len < 127 {
                        (i0 + 1, len)
                    } else {
                        consume_127_run(recs, i0, c)
                    };
                    *cnt.get_unchecked_mut(c + 1) += 1;
                    letters += 1;
                    if p.wrapping_sub(run_start) < lam {
                        ia = i0;
                        ib = next_i;
                        cz = c;
                        off = p - run_start;
                        total = lam;
                    }
                    row = run_start + lam;
                    i = next_i;
                }
            }
        }
    }
    debug_assert_eq!(row as usize, n);
    let extra = (off > 0) as u32 + (total - off > 1) as u32;
    cnt[cz + 1] += extra;
    letters += extra as usize;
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

#[inline(never)]
pub fn census_c2_trusted_injective(
    n: usize,
    recs: &[u16],
    p: u32,
    forced: bool,
    lazy: bool,
) -> Result<Census, Refusal> {
    #[cfg(target_arch = "x86_64")]
    {
        if std::is_x86_feature_detected!("avx2") {
            return unsafe { census_c2_avx2_inner(n, recs, p, forced, lazy) };
        }
    }
    census_c1_trusted_injective(n, recs, p, forced, lazy)
}

impl SlotKernel {
    /// Consumer-side AVX2 Pass 1 + hoisted Pass 2 eager `slots` (`C2`).
    #[inline(never)]
    pub fn slots_c2(
        &mut self,
        n: usize,
        recs: &[u16],
        p: u32,
        budget: usize,
        forced: bool,
        trusted: bool,
        injective: bool,
        out: &mut Vec<u8>,
    ) -> Result<(), Refusal> {
        if !(trusted && injective) {
            return self.slots_c0(n, recs, p, budget, forced, out);
        }
        self.bottom_laid = false;
        let Census {
            mut cnt,
            letters,
            ia,
            ib,
            cz,
            off,
            total,
        } = census_c2_trusted_injective(n, recs, p, forced, false)?;
        self.slots_finish_hoisted(recs, letters, &mut cnt, ia, ib, cz, off, total, budget, out)
    }

    /// Consumer-side AVX2 Pass 1 + hoisted Pass 2 lazy `slots_lazy` (`C2`).
    #[inline(never)]
    pub fn slots_lazy_c2(
        &mut self,
        n: usize,
        recs: &[u16],
        p: u32,
        budget: usize,
        forced: bool,
        trusted: bool,
        injective: bool,
        out: &mut Vec<u8>,
    ) -> Result<(), Refusal> {
        if !(trusted && injective) {
            return self.slots_lazy_c0(n, recs, p, budget, forced, out);
        }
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
        } = census_c2_trusted_injective(n, recs, p, forced, true)?;
        self.slots_lazy_finish_hoisted(
            n, recs, letters, &mut cnt, ia, ib, cz, off, total, budget, out,
        )
    }
}

/// Bit-exact comparison of eager `SlotKernel` state + `out` bottom-slots slice.
pub fn verify_eager_equal(
    a: &SlotKernel,
    out_a: &[u8],
    b: &SlotKernel,
    out_b: &[u8],
) -> Result<(), String> {
    if a.letters != b.letters {
        return Err(format!("letters mismatch: {} vs {}", a.letters, b.letters));
    }
    if a.lay != b.lay {
        return Err(format!("layout mismatch: {:?} vs {:?}", a.lay, b.lay));
    }
    let tops_end = a.lay.tops + a.letters * SLOT;
    if a.buf[a.lay.tops..tops_end] != b.buf[b.lay.tops..tops_end] {
        return Err("top slots bytes differ".into());
    }
    let arena_a = a.lay.arena + BYTES as usize;
    if a.buf[arena_a..arena_a + 256] != b.buf[arena_a..arena_a + 256] {
        return Err("single-byte arena differs".into());
    }
    let bots_end = a.lay.bots + a.letters * BSLOT;
    if out_a[a.lay.bots..bots_end] != out_b[b.lay.bots..bots_end] {
        return Err("bottom slots bytes differ".into());
    }
    Ok(())
}

/// Bit-exact comparison of lazy `SlotKernel` state + `out` entries/tby slices.
pub fn verify_lazy_equal(
    a: &SlotKernel,
    out_a: &[u8],
    b: &SlotKernel,
    out_b: &[u8],
) -> Result<(), String> {
    if a.letters != b.letters {
        return Err(format!("letters mismatch: {} vs {}", a.letters, b.letters));
    }
    if a.lay != b.lay {
        return Err(format!("layout mismatch: {:?} vs {:?}", a.lay, b.lay));
    }
    if a.lz != b.lz {
        return Err(format!("lazy meta mismatch: {:?} vs {:?}", a.lz, b.lz));
    }
    let arena_a = a.lay.arena + BYTES as usize;
    if a.buf[arena_a..arena_a + 256] != b.buf[arena_a..arena_a + 256] {
        return Err("single-byte arena differs".into());
    }
    let streams_end = a.lz.tby + a.letters;
    if out_a[BPAD..streams_end] != out_b[BPAD..streams_end] {
        return Err("lazy entries or tby bytes differ".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_rec(c: u8, len: u8) -> u16 {
        ((c as u16) << 8) | (len as u16)
    }

    fn check_all_arms(
        recs: &[u16],
        n: usize,
        p: u32,
        trusted: bool,
        injective: bool,
        forced: bool,
    ) {
        let eb = eager_budget(n);
        let lb = lazy_budget(n);
        let (mut k0, mut k1, mut k2, mut ka) = (
            SlotKernel::default(),
            SlotKernel::default(),
            SlotKernel::default(),
            SlotKernel::default(),
        );
        let (mut o0, mut o1, mut o2, mut oa) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());

        let r0 = k0.slots_c0(n, recs, p, eb, forced, &mut o0);
        let r1 = k1.slots_c1(n, recs, p, eb, forced, trusted, injective, &mut o1);
        let r2 = k2.slots_c2(n, recs, p, eb, forced, trusted, injective, &mut o2);
        let ra = ka.slots_attr(n, recs, p, eb, forced, &mut oa);
        assert_eq!(r0, r1, "eager C1 refusal mismatch");
        assert_eq!(r0, r2, "eager C2 refusal mismatch");
        assert_eq!(r0, ra, "eager Attr refusal mismatch");
        if r0.is_ok() {
            verify_eager_equal(&k0, &o0, &k1, &o1).unwrap();
            verify_eager_equal(&k0, &o0, &k2, &o2).unwrap();
            verify_eager_equal(&k0, &o0, &ka, &oa).unwrap();
        }

        let (mut l0, mut l1, mut l2, mut la) = (
            SlotKernel::default(),
            SlotKernel::default(),
            SlotKernel::default(),
            SlotKernel::default(),
        );
        let (mut lo0, mut lo1, mut lo2, mut loa) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let lr0 = l0.slots_lazy_c0(n, recs, p, lb, forced, &mut lo0);
        let lr1 = l1.slots_lazy_c1(n, recs, p, lb, forced, trusted, injective, &mut lo1);
        let lr2 = l2.slots_lazy_c2(n, recs, p, lb, forced, trusted, injective, &mut lo2);
        let lra = la.slots_lazy_attr(n, recs, p, lb, forced, &mut loa);
        assert_eq!(lr0, lr1, "lazy C1 refusal mismatch");
        assert_eq!(lr0, lr2, "lazy C2 refusal mismatch");
        assert_eq!(lr0, lra, "lazy Attr refusal mismatch");
        if lr0.is_ok() {
            verify_lazy_equal(&l0, &lo0, &l1, &lo1).unwrap();
            verify_lazy_equal(&l0, &lo0, &l2, &lo2).unwrap();
            verify_lazy_equal(&l0, &lo0, &la, &loa).unwrap();
        }
    }

    #[test]
    fn exact_127_multiples_and_mark_boundaries() {
        // Build a trusted injective record stream spanning > 600 records with 127-chains
        // crossing 16-record and 256-record batch boundaries, plus exact multiples of 127.
        let mut recs = Vec::new();
        let mut n = 0usize;
        for idx in 0..600usize {
            let c = ((idx * 7) % 251) as u8;
            // Make sure consecutive bytes differ
            let prev_c = recs.last().map(|&r| (r >> 8) as u8);
            let c = if prev_c == Some(c) {
                c.wrapping_add(1)
            } else {
                c
            };
            if idx == 15 || idx == 254 || idx == 255 || idx == 256 || idx == 511 {
                // Multi-record >127 run crossing batch/SIMD boundary
                recs.push(mk_rec(c, 127));
                recs.push(mk_rec(c, 127));
                recs.push(mk_rec(c, 33));
                n += 287;
            } else if idx == 40 || idx == 300 {
                // Exact multiple of 127 (254 = 127 + 127)
                recs.push(mk_rec(c, 127));
                recs.push(mk_rec(c, 127));
                n += 254;
            } else if idx == 90 {
                // Single 127 record followed by different byte
                recs.push(mk_rec(c, 127));
                n += 127;
            } else {
                let len = (1 + (idx % 40)) as u8;
                recs.push(mk_rec(c, len));
                n += len as usize;
            }
        }
        // Test primary row p at start, middle, end, inside 127-chains, and at chunk seams
        for &p in &[0u32, 1, 2, 300, 400, 500, (n / 2) as u32, (n - 1) as u32] {
            check_all_arms(&recs, n, p, true, true, false);
            check_all_arms(&recs, n, p, true, true, true);
        }
        // Also sweep around the 254..256 boundary run
        let mut row = 0u32;
        for &r in &recs[..265] {
            row += (r & 0xFF) as u32;
        }
        for delta in 0..400u32 {
            let p = row.saturating_sub(200) + delta;
            if (p as usize) < n {
                check_all_arms(&recs, n, p, true, true, false);
            }
        }
    }

    #[test]
    fn non_injective_and_malformed_fallbacks() {
        // Non-injective adjacent identical byte with len < 127
        let non_inj = vec![mk_rec(b'a', 10), mk_rec(b'a', 15), mk_rec(b'b', 20)];
        check_all_arms(&non_inj, 45, 0, true, false, true);
        check_all_arms(&non_inj, 45, 12, true, false, true);
        check_all_arms(&non_inj, 45, 24, true, false, true);

        // Malformed records (must be rejected when untrusted)
        let zero_len = vec![mk_rec(b'a', 0), mk_rec(b'b', 10)];
        check_all_arms(&zero_len, 10, 0, false, true, true);
        let over_cap = vec![mk_rec(b'a', 128), mk_rec(b'b', 10)];
        check_all_arms(&over_cap, 138, 0, false, true, true);
        let wrong_sum = vec![mk_rec(b'a', 10), mk_rec(b'b', 10)];
        check_all_arms(&wrong_sum, 21, 0, false, true, true);
        check_all_arms(&wrong_sum, 0, 0, true, true, true);
        check_all_arms(&wrong_sum, 20, 20, true, true, true);

        // Sparse and dense refusals
        let sparse = vec![mk_rec(b'a', 100)];
        check_all_arms(&sparse, 100, 50, true, true, false);
        let dense = vec![mk_rec(b'a', 1), mk_rec(b'b', 1), mk_rec(b'c', 1)];
        check_all_arms(&dense, 3, 1, true, true, false);
    }

    #[test]
    fn s2u_injective_soundness() {
        let mut s2u = [0u8; 256];
        for i in 0..256 {
            s2u[i] = i as u8;
        }
        assert!(s2u_injective(&s2u, 257));
        assert!(s2u_injective(&s2u, 2));
        s2u[5] = s2u[2];
        assert!(!s2u_injective(&s2u, 10));
        // Duplicate past used (eob = 6 => used = 5 => indices 0..5 are distinct)
        assert!(s2u_injective(&s2u, 6));
    }
}
