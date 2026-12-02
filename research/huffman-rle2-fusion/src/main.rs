#![deny(unsafe_op_in_unsafe_fn)]
//! Standalone research probe for Huffman + RLE2 bijective run-collapse fusion (`A3 + M`).
//!
//! Phase 0 (`census`): exact structural census across all 7 corpora (`wikidata`, `text`,
//! `runs`, `records`, `random`, `pattern`, `onebyte`) comparing lookup counts and handover
//! buffer footprints before building/tuning candidate decoders.

use mibz2::bits::Bits;
use mibz2::block::{read_item_with_scratch, Item, ScanScratch, BLOCK_MAGIC, END_MAGIC};
use mibz2::runs::{self, Runs};
use mibz2::{ErrorKind, Kernels};
use std::path::Path;

const MAX_GROUPS: usize = 6;
const MAX_SELECTORS: usize = 18002;
const MAX_ALPHA: usize = 258;
const MAX_CODE_LEN: usize = 23;
const GROUP: usize = 50;

#[derive(Clone, Copy)]
struct Reg {
    pos: usize,
    buf: u64,
    live: u32,
}

impl Reg {
    #[inline(always)]
    fn at(data: &[u8], bit: u64) -> Self {
        let mut r = Reg {
            pos: (bit / 8) as usize,
            buf: 0,
            live: 0,
        };
        let rem = (bit % 8) as u32;
        if rem != 0 {
            r.refill(data);
            r.skip_short(rem);
        }
        r
    }

    #[inline(always)]
    fn refill(&mut self, data: &[u8]) {
        if let Some(w) = data.get(self.pos..self.pos + 8) {
            let v = u64::from_be_bytes(w.try_into().unwrap());
            self.buf |= v >> self.live;
            let take = (63 - self.live) >> 3;
            self.pos += take as usize;
            self.live += take * 8;
        } else {
            *self = self.refill_slow(data);
        }
    }

    #[cold]
    #[inline(never)]
    fn refill_slow(mut self, data: &[u8]) -> Reg {
        while self.live <= 56 {
            let b = data.get(self.pos).copied().unwrap_or(0);
            self.pos += 1;
            self.buf |= (b as u64) << (56 - self.live);
            self.live += 8;
        }
        self
    }

    #[inline(always)]
    fn peek(&mut self, data: &[u8], n: u32) -> u32 {
        if self.live < n {
            self.refill(data);
        }
        (self.buf >> (64 - n)) as u32
    }

    #[inline(always)]
    fn skip_short(&mut self, n: u32) {
        self.buf <<= n & 63;
        self.live -= n;
    }

    #[inline(always)]
    fn bits(&mut self, data: &[u8], n: u32) -> u32 {
        let v = self.peek(data, n);
        self.skip_short(n);
        v
    }

    #[inline(always)]
    fn bit(&mut self, data: &[u8]) -> bool {
        self.bits(data, 1) == 1
    }

    #[inline(always)]
    fn bit_pos(&self) -> u64 {
        self.pos as u64 * 8 - self.live as u64
    }
}

struct SimpleTable {
    limit: [i32; MAX_CODE_LEN],
    base: [i32; MAX_CODE_LEN],
    perm: [u16; MAX_ALPHA],
    lens: [u8; MAX_ALPHA],
    min_len: u32,
    alpha: usize,
    eob: u16,
}

impl SimpleTable {
    fn build(lens: &[u8]) -> Self {
        let alpha = lens.len();
        let eob = (alpha - 1) as u16;
        let mut counts = [0i32; MAX_CODE_LEN];
        let mut min_l = 23usize;
        let mut max_l = 0usize;
        for &l in lens {
            let lu = l as usize;
            counts[lu] += 1;
            min_l = min_l.min(lu);
            max_l = max_l.max(lu);
        }
        let mut base = [0i32; MAX_CODE_LEN];
        let mut pos = [0u16; MAX_CODE_LEN];
        let mut acc = 0i32;
        for i in 1..MAX_CODE_LEN {
            base[i] = acc;
            pos[i] = acc as u16;
            acc += counts[i];
        }
        let mut perm = [0u16; MAX_ALPHA];
        for (j, &l) in lens.iter().enumerate() {
            let idx = pos[l as usize] as usize;
            perm[idx] = j as u16;
            pos[l as usize] = (idx + 1) as u16;
        }
        let mut limit = [0i32; MAX_CODE_LEN];
        let mut vec = 0i32;
        for i in min_l..=max_l {
            vec += counts[i];
            limit[i] = vec - 1;
            vec <<= 1;
        }
        for i in min_l + 1..=max_l {
            base[i] = ((limit[i - 1] + 1) << 1) - base[i];
        }
        let mut lcopy = [0u8; MAX_ALPHA];
        lcopy[..alpha].copy_from_slice(lens);
        SimpleTable {
            limit,
            base,
            perm,
            lens: lcopy,
            min_len: min_l as u32,
            alpha,
            eob,
        }
    }

    fn decode_one(&self, r: &mut Reg, data: &[u8]) -> Result<(u16, u32), ErrorKind> {
        let mut zn = self.min_len;
        let mut zvec = r.peek(data, zn) as i32;
        while zvec > self.limit[zn as usize] {
            zn += 1;
            if zn > 20 {
                return Err(ErrorKind::BadHuffmanCode);
            }
            zvec = r.peek(data, zn) as i32;
        }
        r.skip_short(zn);
        let idx = zvec - self.base[zn as usize];
        if idx < 0 || idx as usize >= self.alpha {
            return Err(ErrorKind::BadHuffmanCode);
        }
        Ok((self.perm[idx as usize], zn))
    }
}

struct BlockParsed {
    runs: Vec<(u8, u16)>,
    tables: Vec<SimpleTable>,
    syms: Vec<u16>,
    sym_bits: Vec<u8>,
    eob: u16,
    takes_runs: bool,
    run_records: usize,
}

fn parse_stream_blocks(data: &[u8]) -> Vec<BlockParsed> {
    let kernels = Kernels::detect();
    let mut blocks = Vec::new();
    let mut off = 0usize;
    let mut scratch = ScanScratch::default();
    let mut r_obj = Runs::default();
    while off + 4 <= data.len() {
        assert_eq!(&data[off..off + 3], b"BZh");
        let level = (data[off + 3] - b'0') as u32;
        let mut br = Bits::at(data, (off + 4) as u64 * 8);
        let mut syms_buf = Vec::new();
        loop {
            let start_bit = br.bit_pos();
            let item = read_item_with_scratch(&mut br, level, syms_buf, &mut scratch)
                .expect("control read_item failed");
            match item {
                Item::End(_) => {
                    let end_bit = br.bit_pos();
                    off = end_bit.div_ceil(8) as usize;
                    break;
                }
                Item::Block(b) => {
                    let tr = runs::takes_runs(&b);
                    let run_records = if tr {
                        runs::front(&b, &mut r_obj, kernels).expect("runs::front failed");
                        r_obj.records().len()
                    } else {
                        0
                    };
                    // Also re-parse header to capture exact Huffman tables & per-symbol bit lengths
                    let mut r = Reg::at(data, start_bit);
                    let magic = (r.bits(data, 24) as u64) << 24 | r.bits(data, 24) as u64;
                    assert_eq!(magic, BLOCK_MAGIC);
                    let _crc = r.bits(data, 32);
                    assert!(!r.bit(data));
                    let _orig_ptr = r.bits(data, 24);
                    let in_use16 = r.bits(data, 16) as u16;
                    let mut n_in_use = 0usize;
                    for i in 0..16 {
                        if in_use16 & (0x8000 >> i) != 0 {
                            let w = r.bits(data, 16) as u16;
                            n_in_use += w.count_ones() as usize;
                        }
                    }
                    let alpha = n_in_use + 2;
                    let n_groups = r.bits(data, 3) as usize;
                    let n_sel = r.bits(data, 15) as usize;
                    let mut mtf: [u8; MAX_GROUPS] = [0, 1, 2, 3, 4, 5];
                    let mut sel_runs: Vec<(u8, u16)> = Vec::new();
                    for i in 0..n_sel {
                        let mut j = 0usize;
                        while r.bit(data) {
                            j += 1;
                        }
                        if i < MAX_SELECTORS {
                            let g = mtf[j];
                            mtf.copy_within(0..j, 1);
                            mtf[0] = g;
                            if let Some(last) = sel_runs.last_mut() {
                                if last.0 == g {
                                    last.1 += 1;
                                    continue;
                                }
                            }
                            sel_runs.push((g, 1));
                        }
                    }
                    let mut tables = Vec::with_capacity(n_groups);
                    let mut lens = [0u8; MAX_ALPHA];
                    for _ in 0..n_groups {
                        let mut curr = r.bits(data, 5) as i32;
                        for l in &mut lens[..alpha] {
                            while r.bit(data) {
                                if r.bit(data) {
                                    curr -= 1;
                                } else {
                                    curr += 1;
                                }
                            }
                            *l = curr as u8;
                        }
                        tables.push(SimpleTable::build(&lens[..alpha]));
                    }
                    // Decode symbols and record exact bit length of each symbol
                    let mut dec_syms = Vec::with_capacity(b.syms.len());
                    let mut sym_bits = Vec::with_capacity(b.syms.len());
                    'outer: for &(g, cnt) in &sel_runs {
                        let t = &tables[g as usize];
                        for _ in 0..(cnt as usize * GROUP) {
                            let (s, nb) = t.decode_one(&mut r, data).expect("decode_one failed");
                            dec_syms.push(s);
                            sym_bits.push(nb as u8);
                            if s == t.eob {
                                break 'outer;
                            }
                        }
                    }
                    assert_eq!(dec_syms, b.syms, "symbol parity mismatch in census parser");
                    assert_eq!(r.bit_pos(), br.bit_pos(), "bit_pos mismatch");
                    blocks.push(BlockParsed {
                        runs: sel_runs,
                        tables,
                        syms: dec_syms,
                        sym_bits,
                        eob: b.eob,
                        takes_runs: tr,
                        run_records,
                    });
                    syms_buf = b.syms;
                }
            }
        }
    }
    let _ = END_MAGIC;
    blocks
}

#[derive(Default)]
struct LookupCounts {
    k3_b10: u64,
    v1_uniform_b10: u64,
    v2_hybrid_b10: u64,
    v2_plus_b10: u64,
    v2_hybrid_b11: u64,
    v2_hybrid_b12: u64,
    superset_b10: u64,
    superset_b10_run4_hits: u64,
    v2_slow_exits_b10: u64,
    k3_slow_exits_b10: u64,
    /// Number of lookups in V2_hybrid that were pure-run (tag=run, no lit), run+lit, or multi-lit
    v2_tag_run_only: u64,
    v2_tag_run_lit: u64,
    v2_tag_lit_only: u64,
}

/// Simulate exact lookup counts on a block's coalesced selector runs.
fn simulate_lookups(b: &BlockParsed, out: &mut LookupCounts) {
    let eob = b.eob;
    let syms = &b.syms;
    let bits = &b.sym_bits;

    // Helper: simulate a single policy across coalesced selector runs
    let sim_k3 = |lut_bits: u32| -> (u64, u64) {
        let mut pos = 0usize;
        let mut lookups = 0u64;
        let mut slow = 0u64;
        for &(_g, n) in &b.runs {
            let mut rem = n as usize * GROUP;
            while rem > 0 && pos < syms.len() {
                let s0 = syms[pos];
                let b0 = bits[pos] as u32;
                lookups += 1;
                if s0 == eob {
                    return (lookups, slow);
                }
                if s0 > 255 || b0 > lut_bits {
                    slow += 1;
                    pos += 1;
                    rem -= 1;
                    continue;
                }
                if rem < 3 {
                    pos += 1;
                    rem -= 1;
                    continue;
                }
                let mut take = 1usize;
                let mut tot = b0;
                while take < 3 && take < rem && pos + take < syms.len() {
                    let sn = syms[pos + take];
                    let bn = bits[pos + take] as u32;
                    if sn == eob || sn > 255 || tot + bn > lut_bits {
                        break;
                    }
                    tot += bn;
                    take += 1;
                }
                pos += take;
                rem -= take;
            }
        }
        (lookups, slow)
    };

    let (lk, sl) = sim_k3(10);
    out.k3_b10 += lk;
    out.k3_slow_exits_b10 += sl;

    // Strict superset of K=3 (B=10): if leading >=4 RUNA/RUNB fit in 10 bits, take up to 10 RUNA/RUNB
    // (+ optional terminating lit if fits); otherwise take standard K=3 (up to 3 arbitrary symbols).
    {
        let lut_bits = 10u32;
        let mut pos = 0usize;
        'sup: for &(_g, n) in &b.runs {
            let mut rem = n as usize * GROUP;
            while rem > 0 && pos < syms.len() {
                let s0 = syms[pos];
                let b0 = bits[pos] as u32;
                out.superset_b10 += 1;
                if s0 == eob {
                    break 'sup;
                }
                if s0 > 255 || b0 > lut_bits {
                    pos += 1;
                    rem -= 1;
                    continue;
                }
                if rem >= 10 && s0 <= 1 {
                    let mut r_take = 1usize;
                    let mut r_tot = b0;
                    while r_take < rem && pos + r_take < syms.len() {
                        let sn = syms[pos + r_take];
                        let bn = bits[pos + r_take] as u32;
                        if sn > 1 || r_tot + bn > lut_bits {
                            break;
                        }
                        r_tot += bn;
                        r_take += 1;
                    }
                    if r_take >= 4 {
                        // Optional terminating literal if it also fits
                        if r_take < rem && pos + r_take < syms.len() {
                            let sn = syms[pos + r_take];
                            let bn = bits[pos + r_take] as u32;
                            if sn >= 2 && sn != eob && sn <= 255 && r_tot + bn <= lut_bits {
                                r_take += 1;
                            }
                        }
                        out.superset_b10_run4_hits += 1;
                        pos += r_take;
                        rem -= r_take;
                        continue;
                    }
                }
                if rem < 3 {
                    pos += 1;
                    rem -= 1;
                    continue;
                }
                let mut take = 1usize;
                let mut tot = b0;
                while take < 3 && take < rem && pos + take < syms.len() {
                    let sn = syms[pos + take];
                    let bn = bits[pos + take] as u32;
                    if sn == eob || sn > 255 || tot + bn > lut_bits {
                        break;
                    }
                    tot += bn;
                    take += 1;
                }
                pos += take;
                rem -= take;
            }
        }
    }

    // V1 uniform (B=10): 0..=10 RUNA/RUNB + optional 1 lit (<=255, !=eob), capped by rem
    {
        let lut_bits = 10u32;
        let mut pos = 0usize;
        'v1: for &(_g, n) in &b.runs {
            let mut rem = n as usize * GROUP;
            while rem > 0 && pos < syms.len() {
                let s0 = syms[pos];
                let b0 = bits[pos] as u32;
                out.v1_uniform_b10 += 1;
                if s0 == eob {
                    break 'v1;
                }
                if s0 > 255 || b0 > lut_bits {
                    pos += 1;
                    rem -= 1;
                    continue;
                }
                if rem < 10 {
                    // tail single-symbol safe fallback
                    pos += 1;
                    rem -= 1;
                    continue;
                }
                if s0 <= 1 {
                    let mut take = 1usize;
                    let mut tot = b0;
                    while take < rem && pos + take < syms.len() {
                        let sn = syms[pos + take];
                        let bn = bits[pos + take] as u32;
                        if sn == eob || sn > 255 || tot + bn > lut_bits {
                            break;
                        }
                        tot += bn;
                        take += 1;
                        if sn >= 2 {
                            break; // terminating literal
                        }
                    }
                    pos += take;
                    rem -= take;
                } else {
                    // literal only (1 sym)
                    pos += 1;
                    rem -= 1;
                }
            }
        }
    }

    // V2 hybrid (B=10, 11, 12): if s0 <= 1 -> up to B RUNA/RUNB + optional 1 lit; else up to 3 lits (stopping before RUNA/RUNB)
    let sim_v2 = |lut_bits: u32, plus_trailing_run: bool, record_tags: bool, out: &mut LookupCounts| -> (u64, u64) {
        let mut pos = 0usize;
        let mut lookups = 0u64;
        let mut slow = 0u64;
        for &(_g, n) in &b.runs {
            let mut rem = n as usize * GROUP;
            while rem > 0 && pos < syms.len() {
                let s0 = syms[pos];
                let b0 = bits[pos] as u32;
                lookups += 1;
                if s0 == eob {
                    return (lookups, slow);
                }
                if s0 > 255 || b0 > lut_bits {
                    slow += 1;
                    pos += 1;
                    rem -= 1;
                    continue;
                }
                if rem < lut_bits as usize {
                    pos += 1;
                    rem -= 1;
                    continue;
                }
                if s0 <= 1 {
                    let mut take = 1usize;
                    let mut tot = b0;
                    let mut has_lit = false;
                    while take < rem && pos + take < syms.len() {
                        let sn = syms[pos + take];
                        let bn = bits[pos + take] as u32;
                        if sn == eob || sn > 255 || tot + bn > lut_bits {
                            break;
                        }
                        tot += bn;
                        take += 1;
                        if sn >= 2 {
                            has_lit = true;
                            break;
                        }
                    }
                    if record_tags {
                        if has_lit {
                            out.v2_tag_run_lit += 1;
                        } else {
                            out.v2_tag_run_only += 1;
                        }
                    }
                    pos += take;
                    rem -= take;
                } else {
                    // starts with literal
                    let mut take = 1usize;
                    let mut tot = b0;
                    if plus_trailing_run
                        && pos + 1 < syms.len()
                        && syms[pos + 1] <= 1
                        && tot + bits[pos + 1] as u32 <= lut_bits
                    {
                        // lit0 + trailing RUNA/RUNB streak (no 2nd literal)
                        while take < rem && pos + take < syms.len() {
                            let sn = syms[pos + take];
                            let bn = bits[pos + take] as u32;
                            if sn > 1 || tot + bn > lut_bits {
                                break;
                            }
                            tot += bn;
                            take += 1;
                        }
                    } else {
                        // up to 3 consecutive literals
                        while take < 3 && take < rem && pos + take < syms.len() {
                            let sn = syms[pos + take];
                            let bn = bits[pos + take] as u32;
                            if sn <= 1 || sn == eob || sn > 255 || tot + bn > lut_bits {
                                break;
                            }
                            tot += bn;
                            take += 1;
                        }
                    }
                    if record_tags {
                        out.v2_tag_lit_only += 1;
                    }
                    pos += take;
                    rem -= take;
                }
            }
        }
        (lookups, slow)
    };

    let (lk2, sl2) = sim_v2(10, false, true, out);
    out.v2_hybrid_b10 += lk2;
    out.v2_slow_exits_b10 += sl2;
    let (lk2p, _) = sim_v2(10, true, false, out);
    out.v2_plus_b10 += lk2p;
    let (lk11, _) = sim_v2(11, false, false, out);
    out.v2_hybrid_b11 += lk11;
    let (lk12, _) = sim_v2(12, false, false, out);
    out.v2_hybrid_b12 += lk12;
}

fn run_census(dir: &Path) {
    let corpora = ["wikidata", "text", "runs", "records", "random", "pattern", "onebyte"];
    println!(
        "{:<9} {:>4} {:>10} {:>7} {:>9} {:>8} {:>9} | {:>10} {:>7} {:>7} {:>7} {:>7} | {:>7} {:>7} {:>7} {:>7} {:>7}",
        "corpus",
        "blks",
        "syms",
        "run%",
        "lits",
        "nz_runs",
        "long>=255",
        "K3_lk",
        "V1/K3",
        "V2/K3",
        "V2+/K3",
        "B11/K3",
        "u16_MB",
        "u8_MB",
        "u32_MB",
        "u16t_MB",
        "cmpB_MB"
    );
    println!("{}", "-".repeat(158));

    for name in corpora {
        let p = dir.join(format!("{name}.bz2"));
        let data = std::fs::read(&p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()));
        let blocks = parse_stream_blocks(&data);

        let mut total_syms = 0u64;
        let mut run_syms = 0u64;
        let mut lits = 0u64;
        let mut n256 = 0u64;
        let mut nz_runs = 0u64;
        let mut long_runs = 0u64;
        let mut streak_hist = [0u64; 7]; // 1, 2, 3, 4, 5, 6..=10, >=11
        let mut lk = LookupCounts::default();
        let mut tr_blocks = 0usize;
        let mut total_run_recs = 0u64;

        for b in &blocks {
            if b.takes_runs {
                tr_blocks += 1;
            }
            total_run_recs += b.run_records as u64;
            simulate_lookups(b, &mut lk);
            let mut cur_streak = 0usize;
            let mut cur_run = 0u64;
            let mut weight = 1u64;
            for &s in &b.syms {
                if s == b.eob {
                    if cur_streak > 0 {
                        nz_runs += 1;
                        if cur_run >= 255 {
                            long_runs += 1;
                        }
                        let bin = match cur_streak {
                            1 => 0,
                            2 => 1,
                            3 => 2,
                            4 => 3,
                            5 => 4,
                            6..=10 => 5,
                            _ => 6,
                        };
                        streak_hist[bin] += 1;
                    }
                    break;
                }
                total_syms += 1;
                if s <= 1 {
                    run_syms += 1;
                    cur_streak += 1;
                    cur_run += (s as u64 + 1) * weight;
                    weight <<= 1;
                } else {
                    lits += 1;
                    if s == 256 {
                        n256 += 1;
                    }
                    if cur_streak > 0 {
                        nz_runs += 1;
                        if cur_run >= 255 {
                            long_runs += 1;
                        }
                        let bin = match cur_streak {
                            1 => 0,
                            2 => 1,
                            3 => 2,
                            4 => 3,
                            5 => 4,
                            6..=10 => 5,
                            _ => 6,
                        };
                        streak_hist[bin] += 1;
                        cur_streak = 0;
                        cur_run = 0;
                        weight = 1;
                    }
                }
            }
        }

        let run_pct = 100.0 * run_syms as f64 / total_syms.max(1) as f64;
        let mb = |bytes: u64| bytes as f64 / (1024.0 * 1024.0);
        let u16_b = (total_syms + blocks.len() as u64) * 2;
        let u8_b = total_syms + n256 * 4;
        let u32_b = (lits + blocks.len() as u64) * 4;
        let u16t_b = (lits + blocks.len() as u64) * 2 + long_runs * 4 + n256 * 4;
        let cmp_b = lits + (nz_runs - long_runs) * 2 + long_runs * 5 + n256 * 4;

        println!(
            "{:<9} {:>4} {:>10} {:>6.1}% {:>9} {:>8} {:>9} | {:>10} {:>7.3} {:>7.3} {:>7.3} {:>7.3} | {:>7.2} {:>7.2} {:>7.2} {:>7.2} {:>7.2}",
            name,
            blocks.len(),
            total_syms,
            run_pct,
            lits,
            nz_runs,
            long_runs,
            lk.k3_b10,
            lk.v1_uniform_b10 as f64 / lk.k3_b10.max(1) as f64,
            lk.v2_hybrid_b10 as f64 / lk.k3_b10.max(1) as f64,
            lk.v2_plus_b10 as f64 / lk.k3_b10.max(1) as f64,
            lk.v2_hybrid_b11 as f64 / lk.k3_b10.max(1) as f64,
            mb(u16_b),
            mb(u8_b),
            mb(u32_b),
            mb(u16t_b),
            mb(cmp_b),
        );
        if name == "wikidata" || name == "text" || name == "runs" {
            let tot_tags = (lk.v2_tag_run_only + lk.v2_tag_run_lit + lk.v2_tag_lit_only).max(1) as f64;
            println!(
                "   [detail {name}] takes_runs={tr_blocks}/{} run_recs={total_run_recs} streaks(1,2,3,4,5,6-10,11+)={:?} V2_tags(runOnly={:.1}%, runLit={:.1}%, litOnly={:.1}%) Superset/K3={:.4} (run4_hits={} = {:.2}%) B12/K3={:.3}",
                blocks.len(),
                streak_hist,
                100.0 * lk.v2_tag_run_only as f64 / tot_tags,
                100.0 * lk.v2_tag_run_lit as f64 / tot_tags,
                100.0 * lk.v2_tag_lit_only as f64 / tot_tags,
                lk.superset_b10 as f64 / lk.k3_b10.max(1) as f64,
                lk.superset_b10_run4_hits,
                100.0 * lk.superset_b10_run4_hits as f64 / lk.superset_b10.max(1) as f64,
                lk.v2_hybrid_b12 as f64 / lk.k3_b10.max(1) as f64,
            );
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(|s| s.as_str()) {
        Some("census") => {
            let dir = args.get(2).expect("usage: huffman-rle2-fusion census DIR");
            run_census(Path::new(dir));
        }
        _ => {
            eprintln!("usage: huffman-rle2-fusion census DIR");
            std::process::exit(1);
        }
    }
}
