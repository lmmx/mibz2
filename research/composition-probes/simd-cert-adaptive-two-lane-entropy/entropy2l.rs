//! Early Header Pre-Certification and L1d-Budgeted Adaptive Two-Lane Interleaved Huffman Decoder.
//!
//! Zero unsafe operations inside loop bodies (`#![deny(unsafe_op_in_unsafe_fn)]`; only the
//! block-level `#[target_feature(enable = "bmi2")]` dispatch mirrors `src/block.rs::decode_runs_bmi2`).
#![deny(unsafe_op_in_unsafe_fn)]

use crate::bits::{Bits, Reg};
use crate::block::{
    decode_runs_exposed, read_lengths_exposed, read_selectors_exposed, Item, ScanScratch, Symbols,
    BLOCK_MAGIC, END_MAGIC, MAX_GROUPS, MAX_SYMS, PAIR_GATE_SEL, TRIPLE_GATE_SEL,
};
use crate::huff::{Huff, Patches, CHUNK_LEN, CNT_SH, GROUP, LUT_BITS, MAX_ALPHA, SYM1, SYM256};
use crate::ErrorKind;

const BATCH_SYMS: usize = 12; // 4 steps x up to 3 symbols/step
const CHUNK_MASK: usize = 1023;
const CHUNK_STOP: usize = 1000;

#[cold]
#[inline(always)]
fn cold() {}

/// Certified block header parsed before allocating LUTs or decoding symbols.
/// Exposes exact `active_tables` (`1..=6`) and `n_sel` for L1d-budgeted 2-lane gating.
pub struct CertifiedHeader {
    pub crc: u32,
    pub orig_ptr: u32,
    pub seq_to_unseq: [u8; 256],
    pub alpha: usize,
    pub eob: u16,
    pub max_len: usize,
    pub n_groups: usize,
    pub n_sel: usize,
    pub n_runs: usize,
    pub used_groups: u8,
    pub active_tables: u8,
    pub(crate) payload_reg: Reg,
    pub lens: [[u8; MAX_ALPHA]; MAX_GROUPS],
}

/// Reusable dual-lane front-end scratch (`2 x ScanScratch`) for adaptive 2-lane entropy decoding.
pub struct TwoLaneScratch {
    pub a: ScanScratch,
    pub b: ScanScratch,
    pub hdr_a: Box<CertifiedHeader>,
    pub hdr_b: Box<CertifiedHeader>,
}

impl Default for CertifiedHeader {
    fn default() -> Self {
        Self {
            crc: 0,
            orig_ptr: 0,
            seq_to_unseq: [0; 256],
            alpha: 0,
            eob: 0,
            max_len: 0,
            n_groups: 0,
            n_sel: 0,
            n_runs: 0,
            used_groups: 0,
            active_tables: 0,
            payload_reg: Reg {
                pos: 0,
                buf: 0,
                live: 0,
            },
            lens: [[0; MAX_ALPHA]; MAX_GROUPS],
        }
    }
}

impl Default for TwoLaneScratch {
    fn default() -> Self {
        Self {
            a: ScanScratch::default(),
            b: ScanScratch::default(),
            hdr_a: Box::default(),
            hdr_b: Box::default(),
        }
    }
}

/// Result of header-only pre-certification.
pub enum CertResult {
    Block,
    End(u32, u64),
}

/// Parse ONLY the block header, selectors, and code lengths into `hdr` and `sc.runs`.
/// Does NOT build Huffman LUTs or decode any payload symbols.
pub fn certify_header(
    data: &[u8],
    bit: u64,
    level: u32,
    sc: &mut ScanScratch,
    hdr: &mut CertifiedHeader,
) -> Result<CertResult, ErrorKind> {
    let mut br = Bits::at(data, bit);
    let magic = (br.bits(24) as u64) << 24 | br.bits(24) as u64;
    if magic == END_MAGIC {
        let crc = br.bits(32);
        if br.overran() {
            return Err(ErrorKind::Truncated);
        }
        return Ok(CertResult::End(crc, br.bit_pos()));
    }
    if magic != BLOCK_MAGIC {
        return Err(ErrorKind::BadBlockMagic);
    }
    let crc = br.bits(32);
    if br.bit() {
        return Err(ErrorKind::Randomised);
    }
    let orig_ptr = br.bits(24);
    let max_len = 100_000 * level as usize;
    if orig_ptr as usize > 10 + max_len {
        return Err(ErrorKind::BadOrigPtr);
    }
    let (slice, mut r) = br.parts();
    let in_use16 = r.bits(slice, 16) as u16;
    let mut seq_to_unseq = [0u8; 256];
    let mut n_in_use = 0usize;
    for i in 0..16 {
        if in_use16 & (0x8000 >> i) != 0 {
            let mut w = (r.bits(slice, 16) as u16).reverse_bits();
            let base_b = (i * 16) as u8;
            while w != 0 {
                let tz = w.trailing_zeros() as u8;
                w &= w - 1;
                seq_to_unseq[n_in_use] = base_b + tz;
                n_in_use += 1;
            }
        }
    }
    if n_in_use == 0 {
        return Err(ErrorKind::NoSymbols);
    }
    let alpha = n_in_use + 2;
    let n_groups = r.bits(slice, 3) as usize;
    if !(2..=MAX_GROUPS).contains(&n_groups) {
        return Err(ErrorKind::BadGroups);
    }
    let n_sel = r.bits(slice, 15) as usize;
    if n_sel < 1 {
        return Err(ErrorKind::BadSelectors);
    }
    let (n_runs, used_groups) =
        read_selectors_exposed(&mut r, slice, n_groups, n_sel, &mut sc.runs)?;
    for g in 0..n_groups {
        read_lengths_exposed(&mut r, slice, &mut hdr.lens[g][..alpha])?;
    }
    if r.overran(slice) {
        return Err(ErrorKind::Truncated);
    }
    hdr.crc = crc;
    hdr.orig_ptr = orig_ptr;
    hdr.seq_to_unseq = seq_to_unseq;
    hdr.alpha = alpha;
    hdr.eob = (alpha - 1) as u16;
    hdr.max_len = max_len;
    hdr.n_groups = n_groups;
    hdr.n_sel = n_sel;
    hdr.n_runs = n_runs;
    hdr.used_groups = used_groups;
    hdr.active_tables = used_groups.count_ones() as u8;
    hdr.payload_reg = r;
    Ok(CertResult::Block)
}

#[inline]
fn build_tables_for_header(hdr: &CertifiedHeader, sc: &mut ScanScratch) {
    let build_pairs = hdr.n_sel >= PAIR_GATE_SEL;
    let build_triples = hdr.n_sel >= TRIPLE_GATE_SEL;
    for g in 0..hdr.n_groups {
        if (hdr.used_groups >> g) & 1 != 0 {
            sc.tables[g].build_into(&hdr.lens[g][..hdr.alpha], build_pairs, build_triples);
        }
    }
}

/// Finish a single already-certified block using standard 1-lane `decode_runs`.
pub fn decode_certified_single(
    data: &[u8],
    hdr: &CertifiedHeader,
    sc: &mut ScanScratch,
    mut syms: Vec<u16>,
) -> Result<(Symbols, u64), (ErrorKind, Vec<u16>)> {
    build_tables_for_header(hdr, sc);
    if syms.capacity() < MAX_SYMS {
        syms.clear();
        syms.reserve(MAX_SYMS);
    } else {
        syms.clear();
    }
    let (res, r) = decode_runs_exposed(
        &sc.tables,
        &sc.runs[..hdr.n_runs],
        hdr.payload_reg,
        data,
        &mut sc.chunk,
        &mut sc.patches,
        &mut syms,
    );
    if r.overran(data) {
        return Err((ErrorKind::Truncated, syms));
    }
    match res {
        Ok(()) => Ok((
            Symbols {
                crc: hdr.crc,
                orig_ptr: hdr.orig_ptr,
                seq_to_unseq: hdr.seq_to_unseq,
                syms,
                eob: hdr.eob,
                max_len: hdr.max_len,
            },
            r.bit_pos(),
        )),
        Err(k) => Err((k, syms)),
    }
}

/// Per-lane state for zero-selector-boundary two-lane interleaved decoding.
struct Lane<'a> {
    tables: &'a [Huff; MAX_GROUPS],
    runs: &'a [(u8, u16)],
    run_idx: usize,
    rem_syms: usize,
    cur_group: usize,
    r: Reg,
    chunk: &'a mut [u8; CHUNK_LEN],
    patches: &'a mut Patches,
    ck: usize,
    syms: &'a mut Vec<u16>,
    done: bool,
    err: Option<ErrorKind>,
}

impl<'a> Lane<'a> {
    #[inline(always)]
    fn load_next_run(&mut self) -> bool {
        if self.run_idx >= self.runs.len() {
            self.err = Some(ErrorKind::SelectorOverrun);
            self.done = true;
            return false;
        }
        let (g, n) = self.runs[self.run_idx];
        self.run_idx += 1;
        self.cur_group = g as usize;
        self.rem_syms = (n as usize) * GROUP;
        true
    }

    #[inline(always)]
    fn safe_for_batch(&self, data_len: usize) -> bool {
        // 1 batch consumes at most 12 * 20 bits = 30 bytes (+ 16B refill margin).
        self.rem_syms >= BATCH_SYMS && self.r.pos.saturating_add(48) <= data_len
    }

    /// Finish the remaining `0..BATCH_SYMS` symbols of the current run, advance to the next run.
    #[inline(always)]
    fn finish_run_tail_and_advance(&mut self, data: &[u8]) -> bool {
        let t = &self.tables[self.cur_group];
        let eob = t.eob_sym();
        while self.rem_syms >= 3 {
            if self.r.live < LUT_BITS {
                self.r.refill(data);
            }
            let e = t.lut[self.r.peek_live(LUT_BITS) as usize];
            let c = (e >> CNT_SH) as usize;
            if c != 0 {
                self.r.skip_short_shl_low4(e);
                let idx = self.ck & CHUNK_MASK;
                self.chunk[idx..idx + 4].copy_from_slice(&(e >> SYM1).to_le_bytes());
                self.ck += c;
                self.rem_syms -= c;
            } else {
                if !self.handle_slow(t, e, eob, data) {
                    return false;
                }
                self.rem_syms -= 1;
            }
        }
        while self.rem_syms > 0 {
            let e = t.lut[self.r.peek(data, LUT_BITS) as usize];
            if (e >> CNT_SH) != 0 {
                let s = (e >> SYM1) as u8;
                self.r.skip_short(t.sym_len[s as usize] as u32);
                self.chunk[self.ck & CHUNK_MASK] = s;
                self.ck += 1;
            } else if !self.handle_slow(t, e, eob, data) {
                return false;
            }
            self.rem_syms -= 1;
        }
        if self.ck > CHUNK_STOP {
            self.patches.flush_exposed(&self.chunk[..self.ck], self.syms);
            self.ck = 0;
        }
        if self.r.pos > data.len() && self.r.overran(data) {
            self.err = Some(ErrorKind::Truncated);
            self.done = true;
            return false;
        }
        self.load_next_run()
    }

    #[inline(always)]
    fn handle_slow(&mut self, t: &Huff, e: u32, eob: u16, data: &[u8]) -> bool {
        if (e & SYM256) != 0 {
            self.r.skip_short(e & 63);
            self.patches.push_exposed(self.ck);
            self.chunk[self.ck & CHUNK_MASK] = 0;
            self.ck += 1;
            return true;
        }
        let (s_res, after) = t.decode_entry_slow_exposed(e, self.r, data);
        self.r = after;
        let s = match s_res {
            Ok(s) => s,
            Err(k) => {
                self.err = Some(k);
                self.done = true;
                return false;
            }
        };
        if s == eob {
            self.patches.flush_exposed(&self.chunk[..self.ck], self.syms);
            self.syms.push(s);
            self.ck = 0;
            self.done = true;
            return false;
        }
        if s > 255 {
            self.patches.push_exposed(self.ck);
        }
        self.chunk[self.ck & CHUNK_MASK] = s as u8;
        self.ck += 1;
        true
    }

    /// Finish the rest of this lane using standard single-lane `decode_run` once the partner ends.
    fn finish_solo(&mut self, data: &[u8]) {
        if self.done {
            return;
        }
        let data_len = data.len();
        // Finish current partial run first
        if self.rem_syms > 0 {
            if self.rem_syms >= GROUP {
                let whole = (self.rem_syms / GROUP) * GROUP;
                let tail = self.rem_syms - whole;
                // Finish the `tail` symbols first so `rem_syms` is a multiple of GROUP? No, decode_run
                // accepts any `target >= GROUP`!
                let t = &self.tables[self.cur_group];
                match t.decode_run(
                    &mut self.r,
                    data,
                    self.chunk,
                    self.patches,
                    &mut self.ck,
                    self.syms,
                    self.rem_syms,
                ) {
                    Ok(true) => {
                        self.done = true;
                        return;
                    }
                    Ok(false) => {
                        let _ = tail;
                        self.rem_syms = 0;
                    }
                    Err(k) => {
                        self.err = Some(k);
                        self.done = true;
                        return;
                    }
                }
                if self.r.pos > data_len && self.r.overran(data) {
                    self.err = Some(ErrorKind::Truncated);
                    self.done = true;
                    return;
                }
            } else if !self.finish_run_tail_and_advance(data) {
                return;
            }
        }
        if self.rem_syms == 0 && !self.load_next_run() {
            return;
        }
        // Remaining runs via standard `decode_run`
        loop {
            let t = &self.tables[self.cur_group];
            let rem_groups = self.rem_syms / GROUP;
            let mut rem = rem_groups;
            while rem > 0 {
                let need = rem * 125 + 16;
                let (take, check_overran) = if self.r.pos.saturating_add(need) <= data_len {
                    (rem, false)
                } else {
                    let safe_m = data_len.saturating_sub(self.r.pos.saturating_add(16)) / 125;
                    if safe_m >= 1 {
                        (safe_m, false)
                    } else {
                        (1, true)
                    }
                };
                match t.decode_run(
                    &mut self.r,
                    data,
                    self.chunk,
                    self.patches,
                    &mut self.ck,
                    self.syms,
                    take * GROUP,
                ) {
                    Ok(true) => {
                        self.done = true;
                        return;
                    }
                    Ok(false) => {}
                    Err(k) => {
                        self.err = Some(k);
                        self.done = true;
                        return;
                    }
                }
                if check_overran && self.r.pos > data_len && self.r.overran(data) {
                    self.err = Some(ErrorKind::Truncated);
                    self.done = true;
                    return;
                }
                rem -= take;
            }
            if !self.load_next_run() {
                return;
            }
        }
    }
}

/// Zero-selector-boundary two-lane interleaved inner loop (BMI2-specialized via wrapper).
/// Both lanes stay in registers and issue independent L1d LUT loads in parallel.
#[inline(always)]
fn decode_two_lanes_inner(a: &mut Lane<'_>, b: &mut Lane<'_>, data: &[u8]) {
    let data_len = data.len();
    a.patches.clear();
    b.patches.clear();
    if !a.load_next_run() || !b.load_next_run() {
        a.finish_solo(data);
        b.finish_solo(data);
        return;
    }

    'outer: while !a.done && !b.done {
        // Advance either lane if its current run has < BATCH_SYMS left
        while !a.done && a.rem_syms < BATCH_SYMS {
            if !a.finish_run_tail_and_advance(data) {
                break 'outer;
            }
        }
        while !b.done && b.rem_syms < BATCH_SYMS {
            if !b.finish_run_tail_and_advance(data) {
                break 'outer;
            }
        }
        if !a.safe_for_batch(data_len) || !b.safe_for_batch(data_len) {
            break 'outer;
        }

        let ta = &a.tables[a.cur_group];
        let tb = &b.tables[b.cur_group];
        let lut_a = &ta.lut;
        let lut_b = &tb.lut;
        let eob_a = ta.eob_sym();
        let eob_b = tb.eob_sym();

        let mut ra = a.r;
        let mut rb = b.r;
        let mut cka = a.ck;
        let mut ckb = b.ck;
        let before_cka = cka;
        let before_ckb = ckb;
        let stop_cka = (cka + (a.rem_syms - BATCH_SYMS)).min(CHUNK_STOP);
        let stop_ckb = (ckb + (b.rem_syms - BATCH_SYMS)).min(CHUNK_STOP);

        ra.refill(data);
        rb.refill(data);

        macro_rules! pair_step {
            ($batch_a:ident, $bka:ident, $batch_b:ident, $bkb:ident, $refill:expr) => {{
                let ea = lut_a[ra.peek_live(LUT_BITS) as usize];
                let eb = lut_b[rb.peek_live(LUT_BITS) as usize];
                if $refill {
                    ra.refill(data);
                    rb.refill(data);
                }
                let ca = (ea >> CNT_SH) as usize;
                let cb = (eb >> CNT_SH) as usize;
                if (ca != 0) & (cb != 0) {
                    ra.skip_short_shl_low4(ea);
                    rb.skip_short_shl_low4(eb);
                    let ia = $bka & 15;
                    let ib = $bkb & 15;
                    $batch_a[ia..ia + 4].copy_from_slice(&(ea >> SYM1).to_le_bytes());
                    $batch_b[ib..ib + 4].copy_from_slice(&(eb >> SYM1).to_le_bytes());
                    $bka += ca;
                    $bkb += cb;
                } else {
                    cold();
                    // Handle Lane A
                    if ca != 0 {
                        ra.skip_short_shl_low4(ea);
                        let ia = $bka & 15;
                        $batch_a[ia..ia + 4].copy_from_slice(&(ea >> SYM1).to_le_bytes());
                        $bka += ca;
                    } else if (ea & SYM256) != 0 {
                        ra.skip_short(ea & 63);
                        a.patches.push_exposed(cka + $bka);
                        $batch_a[$bka & 15] = 0;
                        $bka += 1;
                    } else {
                        let (s_res, after) = ta.decode_entry_slow_exposed(ea, ra, data);
                        ra = after;
                        match s_res {
                            Ok(s) if s == eob_a => {
                                a.patches.flush_exposed(&a.chunk[..cka + $bka], a.syms);
                                a.syms.push(s);
                                a.ck = 0;
                                a.r = ra;
                                a.done = true;
                                // Still process Lane B for this step before exiting!
                                if cb != 0 {
                                    rb.skip_short_shl_low4(eb);
                                    let ib = $bkb & 15;
                                    $batch_b[ib..ib + 4]
                                        .copy_from_slice(&(eb >> SYM1).to_le_bytes());
                                    $bkb += cb;
                                } else if (eb & SYM256) != 0 {
                                    rb.skip_short(eb & 63);
                                    b.patches.push_exposed(ckb + $bkb);
                                    $batch_b[$bkb & 15] = 0;
                                    $bkb += 1;
                                } else {
                                    let (sb_res, after_b) =
                                        tb.decode_entry_slow_exposed(eb, rb, data);
                                    rb = after_b;
                                    match sb_res {
                                        Ok(sb) if sb == eob_b => {
                                            b.patches
                                                .flush_exposed(&b.chunk[..ckb + $bkb], b.syms);
                                            b.syms.push(sb);
                                            b.ck = 0;
                                            b.r = rb;
                                            b.done = true;
                                            break 'outer;
                                        }
                                        Ok(sb) => {
                                            if sb > 255 {
                                                b.patches.push_exposed(ckb + $bkb);
                                            }
                                            $batch_b[$bkb & 15] = sb as u8;
                                            $bkb += 1;
                                        }
                                        Err(kb) => {
                                            b.err = Some(kb);
                                            b.r = rb;
                                            b.done = true;
                                            break 'outer;
                                        }
                                    }
                                }
                                ckb += $bkb;
                                b.rem_syms -= ckb - before_ckb;
                                b.ck = ckb;
                                b.r = rb;
                                break 'outer;
                            }
                            Ok(s) => {
                                if s > 255 {
                                    a.patches.push_exposed(cka + $bka);
                                }
                                $batch_a[$bka & 15] = s as u8;
                                $bka += 1;
                            }
                            Err(ka) => {
                                a.err = Some(ka);
                                a.r = ra;
                                a.done = true;
                                ckb += $bkb;
                                b.rem_syms -= ckb - before_ckb;
                                b.ck = ckb;
                                b.r = rb;
                                break 'outer;
                            }
                        }
                    }
                    // Handle Lane B (Lane A did not hit EOB/Err)
                    if cb != 0 {
                        rb.skip_short_shl_low4(eb);
                        let ib = $bkb & 15;
                        $batch_b[ib..ib + 4].copy_from_slice(&(eb >> SYM1).to_le_bytes());
                        $bkb += cb;
                    } else if (eb & SYM256) != 0 {
                        rb.skip_short(eb & 63);
                        b.patches.push_exposed(ckb + $bkb);
                        $batch_b[$bkb & 15] = 0;
                        $bkb += 1;
                    } else {
                        let (sb_res, after_b) = tb.decode_entry_slow_exposed(eb, rb, data);
                        rb = after_b;
                        match sb_res {
                            Ok(sb) if sb == eob_b => {
                                b.patches.flush_exposed(&b.chunk[..ckb + $bkb], b.syms);
                                b.syms.push(sb);
                                b.ck = 0;
                                b.r = rb;
                                b.done = true;
                                cka += $bka;
                                a.rem_syms -= cka - before_cka;
                                a.ck = cka;
                                a.r = ra;
                                break 'outer;
                            }
                            Ok(sb) => {
                                if sb > 255 {
                                    b.patches.push_exposed(ckb + $bkb);
                                }
                                $batch_b[$bkb & 15] = sb as u8;
                                $bkb += 1;
                            }
                            Err(kb) => {
                                b.err = Some(kb);
                                b.r = rb;
                                b.done = true;
                                cka += $bka;
                                a.rem_syms -= cka - before_cka;
                                a.ck = cka;
                                a.r = ra;
                                break 'outer;
                            }
                        }
                    }
                }
            }};
        }

        while cka <= stop_cka && ckb <= stop_ckb && ra.pos.saturating_add(48) <= data_len && rb.pos.saturating_add(48) <= data_len {
            let batch_a: &mut [u8; 20] = (&mut a.chunk[cka..cka + 20]).try_into().unwrap();
            let batch_b: &mut [u8; 20] = (&mut b.chunk[ckb..ckb + 20]).try_into().unwrap();
            let mut bka = 0usize;
            let mut bkb = 0usize;
            pair_step!(batch_a, bka, batch_b, bkb, false);
            pair_step!(batch_a, bka, batch_b, bkb, false);
            pair_step!(batch_a, bka, batch_b, bkb, false);
            pair_step!(batch_a, bka, batch_b, bkb, true);
            cka += bka;
            ckb += bkb;
        }

        a.rem_syms -= cka - before_cka;
        b.rem_syms -= ckb - before_ckb;
        if cka > CHUNK_STOP {
            a.patches.flush_exposed(&a.chunk[..cka], a.syms);
            cka = 0;
        }
        if ckb > CHUNK_STOP {
            b.patches.flush_exposed(&b.chunk[..ckb], b.syms);
            ckb = 0;
        }
        a.ck = cka;
        b.ck = ckb;
        a.r = ra;
        b.r = rb;
    }

    a.finish_solo(data);
    b.finish_solo(data);
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "bmi2")]
unsafe fn decode_two_lanes_bmi2(a: &mut Lane<'_>, b: &mut Lane<'_>, data: &[u8]) {
    decode_two_lanes_inner(a, b, data);
}

fn decode_two_lanes(a: &mut Lane<'_>, b: &mut Lane<'_>, data: &[u8]) {
    #[cfg(target_arch = "x86_64")]
    if std::is_x86_feature_detected!("bmi2") {
        // SAFETY: BMI2 support verified at runtime; body executes only safe Rust.
        unsafe { decode_two_lanes_bmi2(a, b, data) };
        return;
    }
    decode_two_lanes_inner(a, b, data);
}

/// Outcome of decoding a pair of certified blocks `(A, B)` adaptively.
pub struct PairDecodeOut {
    pub a: Result<(Symbols, u64), (ErrorKind, Vec<u16>)>,
    pub b: Result<(Symbols, u64), (ErrorKind, Vec<u16>)>,
    pub used_two_lane: bool,
}

/// Adaptively decode two already-certified blocks `(hdr_a, hdr_b)` into `(syms_a, syms_b)`:
/// - If `hdr_a.active_tables + hdr_b.active_tables <= l1_table_budget` AND both `n_sel >= 64`,
///   builds both table sets (<= `l1_table_budget * 4 KiB`) and runs zero-selector-boundary
///   2-lane interleaved decoding.
/// - Otherwise runs standard single-lane `decode_certified_single` on `A` then `B`.
pub fn decode_two_certified_adaptive(
    data: &[u8],
    ts: &mut TwoLaneScratch,
    mut syms_a: Vec<u16>,
    mut syms_b: Vec<u16>,
    l1_table_budget: u8,
) -> PairDecodeOut {
    let sum_tables = ts.hdr_a.active_tables + ts.hdr_b.active_tables;
    let eligible = sum_tables <= l1_table_budget
        && ts.hdr_a.n_sel >= PAIR_GATE_SEL
        && ts.hdr_b.n_sel >= PAIR_GATE_SEL;
    if !eligible {
        let ra = decode_certified_single(data, &ts.hdr_a, &mut ts.a, syms_a);
        let rb = decode_certified_single(data, &ts.hdr_b, &mut ts.b, syms_b);
        return PairDecodeOut {
            a: ra,
            b: rb,
            used_two_lane: false,
        };
    }

    build_tables_for_header(&ts.hdr_a, &mut ts.a);
    build_tables_for_header(&ts.hdr_b, &mut ts.b);
    for syms in [&mut syms_a, &mut syms_b] {
        if syms.capacity() < MAX_SYMS {
            syms.clear();
            syms.reserve(MAX_SYMS);
        } else {
            syms.clear();
        }
    }

    let (end_a, err_a, end_b, err_b) = {
        let mut la = Lane {
            tables: &ts.a.tables,
            runs: &ts.a.runs[..ts.hdr_a.n_runs],
            run_idx: 0,
            rem_syms: 0,
            cur_group: 0,
            r: ts.hdr_a.payload_reg,
            chunk: &mut ts.a.chunk,
            patches: &mut ts.a.patches,
            ck: 0,
            syms: &mut syms_a,
            done: false,
            err: None,
        };
        let mut lb = Lane {
            tables: &ts.b.tables,
            runs: &ts.b.runs[..ts.hdr_b.n_runs],
            run_idx: 0,
            rem_syms: 0,
            cur_group: 0,
            r: ts.hdr_b.payload_reg,
            chunk: &mut ts.b.chunk,
            patches: &mut ts.b.patches,
            ck: 0,
            syms: &mut syms_b,
            done: false,
            err: None,
        };
        decode_two_lanes(&mut la, &mut lb, data);
        let ea = if la.r.overran(data) {
            Some(ErrorKind::Truncated)
        } else {
            la.err
        };
        let eb = if lb.r.overran(data) {
            Some(ErrorKind::Truncated)
        } else {
            lb.err
        };
        (la.r.bit_pos(), ea, lb.r.bit_pos(), eb)
    };

    let res_a = match err_a {
        None => Ok((
            Symbols {
                crc: ts.hdr_a.crc,
                orig_ptr: ts.hdr_a.orig_ptr,
                seq_to_unseq: ts.hdr_a.seq_to_unseq,
                syms: syms_a,
                eob: ts.hdr_a.eob,
                max_len: ts.hdr_a.max_len,
            },
            end_a,
        )),
        Some(k) => Err((k, syms_a)),
    };
    let res_b = match err_b {
        None => Ok((
            Symbols {
                crc: ts.hdr_b.crc,
                orig_ptr: ts.hdr_b.orig_ptr,
                seq_to_unseq: ts.hdr_b.seq_to_unseq,
                syms: syms_b,
                eob: ts.hdr_b.eob,
                max_len: ts.hdr_b.max_len,
            },
            end_b,
        )),
        Some(k) => Err((k, syms_b)),
    };

    PairDecodeOut {
        a: res_a,
        b: res_b,
        used_two_lane: true,
    }
}

/// Convenience wrapper for single-item decode compatible with `Item`.
pub fn read_item_certified_single(
    data: &[u8],
    bit: u64,
    level: u32,
    syms: Vec<u16>,
    sc: &mut ScanScratch,
    hdr: &mut CertifiedHeader,
) -> Result<(Item, u64), (ErrorKind, Vec<u16>)> {
    match certify_header(data, bit, level, sc, hdr) {
        Ok(CertResult::End(crc, end)) => Ok((Item::End(crc), end)),
        Ok(CertResult::Block) => {
            let (s, end) = decode_certified_single(data, hdr, sc, syms)?;
            Ok((Item::Block(s), end))
        }
        Err(k) => Err((k, syms)),
    }
}
