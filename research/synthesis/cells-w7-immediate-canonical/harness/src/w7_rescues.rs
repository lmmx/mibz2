// Rescue variants for W7 immediate value-packing (included in `kernels.rs`):
//
// 1. `w7_v2` (W16 + W7 immediate, branch-minimal):
//    - Branchless length extraction (`la`, `lb` via cmov on bit 63)
//    - Outer branch `len <= 16` (70/30, matching shipped Cells), inner branch `len <= 7` (78.5/21.5)
//    - Branchless `8..=16` B arena copy using stack `[aw, bw, 0]` + cmov source pointers
//    - Signed-i32 1-branch `owned_scan_w7_v2` (`(w >> 32) as i32 < ro as i32`) with cmov src/len
//
// 2. `w7_noarena` (Arena-free W7, threshold = 7):
//    - ONE single branch `len <= 7` in induction (matching shipped Cells' 1-branch structure)
//    - ZERO byte arena allocation (saves 16 * budget bytes!), ZERO `copy16`, ZERO `top` register
//    - Words `<= 7` B unmarked are immediate in `cw: u64`; words `> 7` B or `MARK` are 16 B rules
//    - Unmodified `write_owned` single-scan ownership rule (`w == later`)

impl Kernel {
    pub fn run_eager_w7_v2(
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
        let (word, len, cells) = self.induce_eager_w7_v2(budget, out)?;
        let period = (len & !MARK) as usize;
        if len & MARK == 0 || period == 0 || period > n {
            return Err(Refusal::Invalid);
        }
        self.write_owned_w7_v2::<16>(word, len, n, out);
        Ok(RunStats {
            cells,
            period,
            rules: (self.rule_end - self.lay.rules) / 16,
            arena_bytes: self.arena_end - (self.lay.arena + BYTES as usize + 256 + 16),
            peak_pool_slots: self.letters,
        })
    }

    pub fn run_lazy_w7_v2(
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
        let (word, len, cells) = self.induce_lazy_w7_v2(budget, out)?;
        let period = (len & !MARK) as usize;
        if len & MARK == 0 || period == 0 || period > n {
            return Err(Refusal::Invalid);
        }
        self.write_owned_w7_v2::<16>(word, len, n, out);
        Ok(RunStats {
            cells,
            period,
            rules: (self.rule_end - self.lay.rules) / 16,
            arena_bytes: self.arena_end - (self.lay.arena + BYTES as usize + 256 + 16),
            peak_pool_slots: self.lz.peak,
        })
    }

    pub fn run_eager_w7_noarena(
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
        self.slots_eager_noarena(n, recs, p, budget, forced, out)?;
        let (word, len, cells) = self.induce_eager_w7_noarena(budget, out)?;
        let period = (len & !MARK) as usize;
        if len & MARK == 0 || period == 0 || period > n {
            return Err(Refusal::Invalid);
        }
        self.write_owned_w7_v2::<7>(word, len, n, out);
        Ok(RunStats {
            cells,
            period,
            rules: (self.rule_end - self.lay.rules) / 16,
            arena_bytes: 0,
            peak_pool_slots: self.letters,
        })
    }

    pub fn run_eager_w7_noarena_inl(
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
        self.slots_eager_noarena(n, recs, p, budget, forced, out)?;
        let (word, len, cells) = self.induce_eager_w7_noarena(budget, out)?;
        let period = (len & !MARK) as usize;
        if len & MARK == 0 || period == 0 || period > n {
            return Err(Refusal::Invalid);
        }
        self.write_owned_w7_noarena_inl(word, len, n, out);
        Ok(RunStats {
            cells,
            period,
            rules: (self.rule_end - self.lay.rules) / 16,
            arena_bytes: 0,
            peak_pool_slots: self.letters,
        })
    }

    pub fn run_lazy_w7_noarena_inl(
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
        self.slots_lazy_noarena(n, recs, p, budget, forced, out)?;
        let (word, len, cells) = self.induce_lazy_w7_noarena(budget, out)?;
        let period = (len & !MARK) as usize;
        if len & MARK == 0 || period == 0 || period > n {
            return Err(Refusal::Invalid);
        }
        self.write_owned_w7_noarena_inl(word, len, n, out);
        Ok(RunStats {
            cells,
            period,
            rules: (self.rule_end - self.lay.rules) / 16,
            arena_bytes: 0,
            peak_pool_slots: self.lz.peak,
        })
    }

    pub fn run_lazy_w7_noarena(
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
        self.slots_lazy_noarena(n, recs, p, budget, forced, out)?;
        let (word, len, cells) = self.induce_lazy_w7_noarena(budget, out)?;
        let period = (len & !MARK) as usize;
        if len & MARK == 0 || period == 0 || period > n {
            return Err(Refusal::Invalid);
        }
        self.write_owned_w7_v2::<7>(word, len, n, out);
        Ok(RunStats {
            cells,
            period,
            rules: (self.rule_end - self.lay.rules) / 16,
            arena_bytes: 0,
            peak_pool_slots: self.lz.peak,
        })
    }

    #[inline(never)]
    fn slots_eager_noarena(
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
        // NO byte arena! Only the 256-byte single-byte table for the 1 MARKed byte.
        let rules = arena + BYTES as usize + 256 + 16 + GAP;
        let allocation = rules + 16 * budget + 16 + GAP;
        if allocation >= 1usize << 31 {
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
                    let lw = if !$marked {
                        IMM_ONE_PREFIX | (c as u64)
                    } else {
                        (1 | MARK as u64) | (first + c as u64) << 32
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
    fn slots_lazy_noarena(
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
        // NO byte arena! Only the 256-byte single-byte table for the 1 MARKed byte.
        let rules = arena + BYTES as usize + 256 + 16 + GAP;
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

    #[inline(never)]
    fn induce_eager_w7_v2(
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

                    let a_imm = (aw as i64) < 0;
                    let b_imm = (bw as i64) < 0;
                    let la = if a_imm { (aw >> 59) & 7 } else { aw & M };
                    let lb = if b_imm { (bw >> 59) & 7 } else { bw & M };
                    let len = la + lb;
                    let cw: u64;
                    if len <= SMALL as u64 {
                        if len <= 7 {
                            cw = (aw + (bw & SH_MASK_HI)) | bw.wrapping_shl((aw >> 56) as u32);
                        } else {
                            let tmp = [aw, bw, 0u64];
                            let pa = if a_imm {
                                tmp.as_ptr() as *const u8
                            } else {
                                base.add((aw >> 32) as usize)
                            };
                            let pb = if b_imm {
                                tmp.as_ptr().add(1) as *const u8
                            } else {
                                base.add((bw >> 32) as usize)
                            };
                            copy16(base.add(top), pa);
                            copy16(base.add(top + la as usize), pb);
                            cw = len | (top as u64) << 32;
                            top += len as usize;
                        }
                    } else {
                        wr64(base, rp, aw);
                        wr64(base, rp + 8, bw);
                        cw = len | (rp as u64) << 32;
                        rp += 16;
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

    #[inline(never)]
    fn induce_lazy_w7_v2(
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

                    let a_imm = (aw as i64) < 0;
                    let b_imm = (bw as i64) < 0;
                    let la = if a_imm { (aw >> 59) & 7 } else { aw & M };
                    let lb = if b_imm { (bw >> 59) & 7 } else { bw & M };
                    let len = la + lb;
                    let cw: u64;
                    if len <= SMALL as u64 {
                        if len <= 7 {
                            cw = (aw + (bw & SH_MASK_HI)) | bw.wrapping_shl((aw >> 56) as u32);
                        } else {
                            let tmp = [aw, bw, 0u64];
                            let pa = if a_imm {
                                tmp.as_ptr() as *const u8
                            } else {
                                base.add((aw >> 32) as usize)
                            };
                            let pb = if b_imm {
                                tmp.as_ptr().add(1) as *const u8
                            } else {
                                base.add((bw >> 32) as usize)
                            };
                            copy16(base.add(top), pa);
                            copy16(base.add(top + la as usize), pb);
                            cw = len | (top as u64) << 32;
                            top += len as usize;
                        }
                    } else {
                        wr64(base, rp, aw);
                        wr64(base, rp + 8, bw);
                        cw = len | (rp as u64) << 32;
                        rp += 16;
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

    #[inline(never)]
    fn induce_eager_w7_noarena(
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
                }};
            }
            macro_rules! ahead_bottom {
                ($s:expr) => {{
                    let far = $s - FAR * BSLOT;
                    prefetch(base.wrapping_add(rd32(bb, far + 4) as usize));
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
                    if (aw as i64) >= 0 && (aw as u32 & MARK) != 0 {
                        if rp + 16 > lay.ends[3] {
                            return Err(Refusal::Invalid);
                        }
                        self.rule_end = rp;
                        self.arena_end = lay.arena + BYTES as usize + 256 + 16;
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

                    let la = if (aw as i64) < 0 { (aw >> 59) & 7 } else { aw & M };
                    let lb = if (bw as i64) < 0 { (bw >> 59) & 7 } else { bw & M };
                    let len = la + lb;
                    let cw: u64;
                    if len <= 7 {
                        cw = (aw + (bw & SH_MASK_HI)) | bw.wrapping_shl((aw >> 56) as u32);
                    } else {
                        wr64(base, rp, aw);
                        wr64(base, rp + 8, bw);
                        cw = len | (rp as u64) << 32;
                        rp += 16;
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

    #[inline(never)]
    fn induce_lazy_w7_noarena(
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
                        if rp + 16 > lay.ends[3] {
                            return Err(Refusal::Invalid);
                        }
                        self.rule_end = rp;
                        self.arena_end = lay.arena + BYTES as usize + 256 + 16;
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

                    let la = if (aw as i64) < 0 { (aw >> 59) & 7 } else { aw & M };
                    let lb = if (bw as i64) < 0 { (bw >> 59) & 7 } else { bw & M };
                    let len = la + lb;
                    let cw: u64;
                    if len <= 7 {
                        cw = (aw + (bw & SH_MASK_HI)) | bw.wrapping_shl((aw >> 56) as u32);
                    } else {
                        wr64(base, rp, aw);
                        wr64(base, rp + 8, bw);
                        cw = len | (rp as u64) << 32;
                        rp += 16;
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

    #[inline(never)]
    fn write_owned_w7_v2<const LIM: u32>(&mut self, word: u32, len: u32, n: usize, out: &mut Vec<u8>) {
        let p = (len & !MARK) as usize;
        let ro = self.lay.rules;
        let nr = (self.rule_end - ro) / 16;
        if p != n || nr == 0 || word as usize != self.rule_end - 16 {
            return self.write_cells_w7_lim::<LIM>(word, len, n, out);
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
            let tail = owned_scan_w7_v2(base, dst, pos, ro, nr, p as u32);
            owned_copies_base(base, dst, pos, ro, tail, nr, p);
        }
        out.truncate(n);
    }

    #[inline(never)]
    fn write_cells_w7_lim<const LIM: u32>(&mut self, word: u32, len: u32, n: usize, out: &mut Vec<u8>) {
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
                    if lx <= LIM as usize {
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
                if (a as i64) >= 0 && a as u32 > LIM {
                    let x = pos.add(((a >> 32) as usize - ro) / 16);
                    *x = (*x).min(q);
                }
                if (b as i64) >= 0 && b as u32 > LIM {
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
                } else if ll <= LIM as usize {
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
                } else if rr <= LIM as usize {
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
                    if lx > LIM as usize {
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
    #[inline(never)]
    fn write_owned_w7_noarena_inl(&mut self, word: u32, len: u32, n: usize, out: &mut Vec<u8>) {
        let p = (len & !MARK) as usize;
        let ro = self.lay.rules;
        let nr = (self.rule_end - ro) / 16;
        if p != n || nr == 0 || word as usize != self.rule_end - 16 {
            return self.write_cells_w7_lim::<7>(word, len, n, out);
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
            let tail = owned_scan_noarena_inl(base, dst, pos, ro, nr, p as u32);
            owned_copies_base(base, dst, pos, ro, tail, nr, p);
        }
        out.truncate(n);
    }
}

/// Arena-free `owned_scan` with inline immediate emission:
/// Every child is either immediate (`(w as i64) < 0`, 1..=7 B in register -> inline `write_imm`,
/// zero memcpy calls and zero arena reads!), a rule (`r >= ro`), or the single MARKed byte
/// (`r < ro` and `(w as i64) >= 0`, occurs at most once per block!).
#[inline(never)]
unsafe fn owned_scan_noarena_inl(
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
                            // Only the single MARKed byte per block takes this cold path!
                            *dst.add(d as usize) = *base.add(r);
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

/// Signed-32-bit 1-branch `owned_scan`:
/// Since `ro < allocation < 1 << 31`:
///   - immediate word (`bit 63 == 1`): `(w >> 32) as i32 < 0 < ro as i32`
///   - arena word (`0 <= r < ro`):     `(w >> 32) as i32 < ro as i32`
///   - rule (`ro <= r < 1 << 31`):     `(w >> 32) as i32 >= ro as i32`
///
/// Unifies immediate + arena into the EXACT SAME single branch as `owned_scan_base`,
/// selecting `(src, len)` branchlessly via cmov!
#[inline(never)]
unsafe fn owned_scan_w7_v2(
    base: *mut u8,
    dst: *mut u8,
    pos: *mut u32,
    ro: usize,
    nr: usize,
    p: u32,
) -> usize {
    let mut tail = nr;
    let (mut na, mut nb) = (u64::MAX, u64::MAX);
    let ro_i32 = ro as i32;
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
                    let r_i32 = (w >> 32) as i32;
                    if r_i32 < ro_i32 {
                        let is_imm = r_i32 < 0;
                        let w_slot = w;
                        let src = if is_imm {
                            (&w_slot as *const u64) as *const u8
                        } else {
                            base.add(r_i32 as usize)
                        };
                        let len = if is_imm {
                            ((w >> 59) & 7) as usize
                        } else {
                            (w as u32 & !MARK) as usize
                        };
                        copy_small(dst.add(d as usize), src, len);
                    } else if w == later {
                        if tail > j {
                            tail -= 1;
                            wr64(base, ro + 16 * tail, w);
                            wr64(base, ro + 16 * tail + 8, d as u64);
                        }
                    } else {
                        *pos.add((r_i32 as usize - ro) / 16) = d;
                    }
                }
            }
            (na, nb) = (a, b);
        }
    }
    tail
}
