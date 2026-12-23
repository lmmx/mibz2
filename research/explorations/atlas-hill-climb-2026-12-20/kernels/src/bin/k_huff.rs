//! Isolated micro-kernel for Family A (Huffman decoding):
//! - A0: Verbatim port of `src/huff.rs::Huff::decode_run` (`LUT_BITS=10`, `BATCH_SYMS=12`, `CHUNK_LEN=1042`)
//! - A2: Batch overshoot + exact `sym_len` bit-rewind (zero extra regs in hot batch body!)
//! - A2_4k: `A2` + 4 KiB chunk (`CHUNK_STOP=4096`) to reduce mid-run flushes
//! - A6_1blk: Hybrid `B=10` (top-2 hot tables) + `B=9` (4 cold tables) = 16 KiB/block
//! - A6_2blk: True lookup-interleaved 2-block decode using hybrid `B=10/9` (32 KiB total L1d)
//!
//! Exact symbol-for-symbol + EOB + pos256 parity verified on ALL blocks of:
//!   wikidata (431), text (52), records (43), random (36).

use std::fs;
use std::hint::black_box;
use std::time::Instant;

const BLOCK_MAGIC: u64 = 0x3141_5926_5359;
const END_MAGIC: u64 = 0x1772_4538_5090;
const MAX_ALPHA: usize = 258;
const MAX_CODE_LEN: usize = 23;
const GROUP: usize = 50;
const SUB_CAP: usize = 1024;
const SUB_BAD_U16: u16 = 0xffff;

const SYM256: u32 = 1 << 26;
const SUB_PTR: u32 = 1 << 27;
const BAD: u32 = 1 << 28;
const EOB_FAST: u32 = 1 << 29;
const SYM1: u32 = 6;
const SYM2: u32 = 14;
const SYM3: u32 = 22;
const CNT_SH: u32 = 30;
const BATCH_SYMS: usize = 12;
const SINGLE_STEPS: usize = 5;

const CHUNK_LEN: usize = 1042;
const CHUNK_MASK: usize = 1023;
const CHUNK_STOP: usize = 1000;

const CHUNK4K_LEN: usize = 4128;
const CHUNK4K_STOP: usize = 4096;

#[derive(Clone, Copy)]
struct Reg {
    pos: usize,
    buf: u64,
    live: u32,
}

impl Reg {
    #[inline(always)]
    fn at(data: &[u8], bit: usize) -> Self {
        let mut r = Self { pos: bit >> 3, buf: 0, live: 0 };
        let skip = (bit & 7) as u32;
        if skip != 0 {
            r.refill(data);
            r.skip_short(skip);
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
        if self.live < n { self.refill(data); }
        (self.buf >> (64 - n)) as u32
    }

    #[inline(always)]
    fn peek_live(&self, n: u32) -> u32 {
        (self.buf >> (64 - n)) as u32
    }

    #[inline(always)]
    fn skip_short(&mut self, n: u32) {
        self.buf <<= n & 63;
        self.live -= n;
    }

    #[inline(always)]
    fn skip_short_shl_low4(&mut self, e: u32) {
        self.buf = self.buf.wrapping_shl(e);
        self.live -= e & 15;
    }

    #[inline(always)]
    fn bits(&mut self, data: &[u8], n: u32) -> u32 {
        let v = self.peek(data, n);
        self.skip_short(n);
        v
    }

    #[inline(always)]
    fn bit_pos(&self) -> usize {
        self.pos * 8 - self.live as usize
    }
}

#[cold]
#[inline(always)]
fn cold() {}

#[derive(Clone)]
struct HuffTable {
    lut_bits: u32,
    lut: Vec<u32>,
    sub_lut: [u16; SUB_CAP],
    limit: [i32; MAX_CODE_LEN],
    base: [i32; MAX_CODE_LEN],
    perm: [u16; MAX_ALPHA],
    sym_len: [u8; 256],
    min_len: u32,
    multi: bool,
    alpha: i32,
    eob: u16,
}

impl HuffTable {
    fn symbol(&self, len: u32, code: i32) -> Option<u16> {
        let i = code - self.base[len as usize];
        if (0..self.alpha).contains(&i) { Some(self.perm[i as usize]) } else { None }
    }

    fn build(lens: &[u8], lut_bits: u32) -> Self {
        let lut_len = 1usize << lut_bits;
        let mut h = Self {
            lut_bits,
            lut: vec![0u32; lut_len],
            sub_lut: [0u16; SUB_CAP],
            limit: [0i32; MAX_CODE_LEN],
            base: [0i32; MAX_CODE_LEN],
            perm: [0u16; MAX_ALPHA],
            sym_len: [0u8; 256],
            min_len: 1,
            multi: false,
            alpha: lens.len() as i32,
            eob: (lens.len() - 1) as u16,
        };
        let n = lens.len().min(256);
        h.sym_len[..n].copy_from_slice(&lens[..n]);
        let mut counts = [0i32; MAX_CODE_LEN];
        let (mut min_l, mut max_l) = (23usize, 0usize);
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
        for (j, &l) in lens.iter().enumerate() {
            let lu = l as usize;
            let idx = pos[lu] as usize;
            h.perm[idx] = j as u16;
            pos[lu] = (idx + 1) as u16;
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
        h.limit = limit;
        h.base = base;
        h.min_len = min_l as u32;

        // 1-symbol fill
        let mut end_at_len = [0usize; 11];
        let mut zn_ranges = [(0i64, -1i64); 11];
        let mut a = 0i64;
        let mut filled_to = 0usize;
        for zn in min_l as u32..=lut_bits {
            let top = (1i64 << zn) - 1;
            let hi = (h.limit[zn as usize] as i64).min(top);
            zn_ranges[zn as usize] = (a, hi);
            let sh = lut_bits - zn;
            for p in a..=hi {
                let e = match h.symbol(zn, p as i32) {
                    Some(s) if s == h.eob => EOB_FAST | zn,
                    Some(256) => SYM256 | zn,
                    Some(s) => (1u32 << CNT_SH) | ((s as u32) << SYM1) | zn,
                    None => BAD,
                };
                let end_idx = ((p + 1) << sh) as usize;
                h.lut[(p << sh) as usize..end_idx].fill(e);
                filled_to = end_idx;
            }
            end_at_len[zn as usize] = filled_to;
            a = 2 * a.max(hi + 1);
        }

        // SubLut for codes > lut_bits (note: sub_lut supports 11..=20 for B=10, 10..=20 for B=9)
        if filled_to < lut_len {
            if max_l <= lut_bits as usize {
                h.lut[filled_to..].fill(BAD);
            } else {
                h.lut[filled_to..].fill(0);
                let mut ranges = [(0u32, 0i64, -1i64); 12];
                let mut d_arr = vec![0u8; lut_len];
                let mut max_root_w = filled_to;
                let start_zn = (lut_bits + 1).max(min_l as u32);
                let mut a_hi = a;
                for zn in start_zn..=(max_l as u32) {
                    let top = (1i64 << zn) - 1;
                    let hi = (h.limit[zn as usize] as i64).min(top);
                    ranges[(zn - lut_bits - 1) as usize] = (zn, a_hi, hi);
                    if hi >= a_hi {
                        let sh = zn - lut_bits;
                        let w_lo = (a_hi >> sh) as usize;
                        let w_hi = ((hi >> sh) as usize).min(lut_len - 1);
                        d_arr[w_lo..=w_hi].fill(sh as u8);
                        if w_hi + 1 > max_root_w { max_root_w = w_hi + 1; }
                    }
                    a_hi = 2 * a_hi.max(hi + 1);
                }
                let mut sub_used = 0usize;
                for (w, &d_b) in d_arr[filled_to..max_root_w].iter().enumerate() {
                    let d_w = d_b as u32;
                    if d_w != 0 && d_w <= 10 && sub_used + (1usize << d_w) <= SUB_CAP {
                        h.lut[filled_to + w] = SUB_PTR | (d_w << 16) | (sub_used as u32);
                        sub_used += 1usize << d_w;
                    }
                }
                if sub_used > 0 {
                    h.sub_lut[..sub_used].fill(SUB_BAD_U16);
                    for &(zn, lo_c, hi_c) in &ranges {
                        if zn == 0 || lo_c > hi_c { continue; }
                        let sh = zn - lut_bits;
                        for p in lo_c..=hi_c {
                            let e_root = h.lut[(p >> sh) as usize];
                            if (e_root & SUB_PTR) == 0 { continue; }
                            let d_w = (e_root >> 16) & 15;
                            let sub_off = (e_root & 0xffff) as usize;
                            let idx_sym = (p as i32) - h.base[zn as usize];
                            let se = if (0..h.alpha).contains(&idx_sym) {
                                (h.perm[idx_sym as usize] << 6) | (zn as u16)
                            } else { SUB_BAD_U16 };
                            let pad = d_w - sh;
                            let local = ((p as usize) & ((1usize << sh) - 1)) << pad;
                            h.sub_lut[sub_off + local..sub_off + local + (1usize << pad)].fill(se);
                        }
                    }
                }
            }
        }

        // Pack 2- and 3-symbol entries within `lut_bits`
        let mask = lut_len - 1;
        let max_pair_l1 = lut_bits.saturating_sub(h.min_len);
        for zn in h.min_len..=max_pair_l1 {
            let (lo_p, hi_p) = zn_ranges[zn as usize];
            if lo_p > hi_p { continue; }
            let sh = (lut_bits - zn) as usize;
            let u_lim = end_at_len[sh] >> zn;
            if u_lim == 0 { continue; }
            for p in lo_p..=hi_p {
                let off_p = (p as usize) << sh;
                let e0 = h.lut[off_p];
                if (e0 >> CNT_SH) == 0 { continue; }
                let s1 = (e0 >> SYM1) & 0xff;
                for u in 0..u_lim {
                    let w = off_p + u;
                    let e2 = h.lut[(u << zn) & mask];
                    if (e2 >> CNT_SH) == 0 { continue; }
                    let s2 = (e2 >> SYM1) & 0xff;
                    let l2 = h.sym_len[s2 as usize] as usize;
                    if (zn as usize) + l2 > lut_bits as usize { continue; }
                    let rem = lut_bits as usize - (zn as usize + l2);
                    let mut entry = (2u32 << CNT_SH) | (s2 << SYM2) | (s1 << SYM1) | ((zn as usize + l2) as u32);
                    if rem >= h.min_len as usize {
                        let e3 = h.lut[(u << (zn as usize + l2)) & mask];
                        if (e3 >> CNT_SH) != 0 {
                            let s3 = (e3 >> SYM1) & 0xff;
                            let l3 = h.sym_len[s3 as usize] as usize;
                            if l3 <= rem {
                                entry = (3u32 << CNT_SH) | (s3 << SYM3) | (s2 << SYM2) | (s1 << SYM1) | ((zn as usize + l2 + l3) as u32);
                            }
                        }
                    }
                    h.lut[w] = entry;
                    h.multi = true;
                }
            }
        }
        h
    }

    #[cold]
    #[inline(never)]
    fn decode_entry_slow(&self, e: u32, mut r: Reg, data: &[u8]) -> (u16, Reg) {
        if (e & SUB_PTR) != 0 {
            let _ = r.peek(data, 20);
            let sub_off = (e & 0xffff) as usize;
            let d_w = (e >> 16) & 15;
            let sh_base = 64 - self.lut_bits - d_w;
            let idx = ((r.buf >> sh_base) as usize) & ((1usize << d_w) - 1);
            let se = self.sub_lut[sub_off + idx];
            if se != SUB_BAD_U16 {
                r.skip_short((se & 31) as u32);
                r.refill(data);
                return (se >> 6, r);
            }
        } else if (e & EOB_FAST) != 0 {
            r.skip_short(e & 63);
            return (self.eob, r);
        } else if (e & SYM256) != 0 {
            r.skip_short(e & 63);
            return (256, r);
        }
        let mut zn = self.min_len;
        let mut zvec = r.peek(data, zn) as i32;
        while zvec > self.limit[zn as usize] {
            zn += 1;
            assert!(zn <= 20, "bad huff code");
            zvec = r.peek(data, zn) as i32;
        }
        r.skip_short(zn);
        let s = self.symbol(zn, zvec).expect("valid sym");
        r.refill(data);
        (s, r)
    }
}

struct Patches {
    pos: Vec<u16>,
}
impl Patches {
    fn new(cap: usize) -> Self { Self { pos: Vec::with_capacity(cap) } }
    #[inline(always)]
    fn push(&mut self, at: usize) { self.pos.push(at as u16); }
    #[inline(never)]
    fn flush(&mut self, chunk: &[u8], syms: &mut Vec<u16>) {
        let base = syms.len();
        syms.extend(chunk.iter().map(|&b| b as u16));
        for &p in &self.pos { syms[base + p as usize] = 256; }
        self.pos.clear();
    }
}

struct HuffBlock {
    start_bit: usize,
    eob: u16,
    tables10: Vec<HuffTable>,
    tables_hyb: Vec<HuffTable>,
    runs: Vec<(u8, usize)>, // coalesced (group, sym_count)
}

fn load_blocks(path: &str) -> (Vec<u8>, Vec<HuffBlock>) {
    let data = fs::read(path).expect("read");
    let mut blocks = Vec::new();
    let mut off = 0usize;
    while off + 10 <= data.len() {
        if &data[off..off + 3] != b"BZh" || !(b'1'..=b'9').contains(&data[off + 3]) { break; }
        let mut r = Reg::at(&data, (off + 4) * 8);
        loop {
            let hi = r.bits(&data, 24) as u64;
            let lo = r.bits(&data, 24) as u64;
            let magic = (hi << 24) | lo;
            if magic == END_MAGIC || magic != BLOCK_MAGIC { break; }
            let _ = r.bits(&data, 32);
            let _ = r.bits(&data, 1);
            let _ = r.bits(&data, 24);
            let in16 = r.bits(&data, 16) as u16;
            let mut nseq = 0usize;
            for i in 0..16 {
                if (in16 & (1 << (15 - i))) != 0 {
                    nseq += r.bits(&data, 16).count_ones() as usize;
                }
            }
            let alpha = nseq + 2;
            let eob = (alpha - 1) as u16;
            let ng = r.bits(&data, 3) as usize;
            let ns = r.bits(&data, 15) as usize;
            let mut gm = [0u8, 1, 2, 3, 4, 5];
            let mut runs: Vec<(u8, usize)> = Vec::with_capacity(ns / 2 + 1);
            let mut g_cnt = [0usize; 6];
            for _ in 0..ns {
                let mut j = 0usize;
                while r.bits(&data, 1) == 1 { j += 1; }
                let v = gm[j];
                for k in (1..=j).rev() { gm[k] = gm[k - 1]; }
                gm[0] = v;
                g_cnt[v as usize] += 1;
                if let Some(last) = runs.last_mut() {
                    if last.0 == v { last.1 += GROUP; continue; }
                }
                runs.push((v, GROUP));
            }
            let mut lens_all = Vec::with_capacity(ng);
            for _ in 0..ng {
                let mut curr = r.bits(&data, 5) as i32;
                let mut lens = vec![0u8; alpha];
                for l in &mut lens {
                    while r.bits(&data, 1) == 1 {
                        if r.bits(&data, 1) == 0 { curr += 1; } else { curr -= 1; }
                    }
                    *l = curr as u8;
                }
                lens_all.push(lens);
            }
            // Pick top-2 hot tables by selector count (known from header before decoding!)
            let mut order: Vec<usize> = (0..ng).collect();
            order.sort_by_key(|&g| std::cmp::Reverse(g_cnt[g]));
            let mut is_hot = [false; 6];
            for &g in order.iter().take(2) { is_hot[g] = true; }
            let tables10: Vec<HuffTable> = lens_all.iter().map(|ls| HuffTable::build(ls, 10)).collect();
            let tables_hyb: Vec<HuffTable> = lens_all
                .iter()
                .enumerate()
                .map(|(g, ls)| HuffTable::build(ls, if is_hot[g] { 10 } else { 9 }))
                .collect();

            let start_bit = r.bit_pos();
            // Advance `r` past block payload using A0 so we locate the next block header
            let mut tmp_syms = Vec::with_capacity(120_000);
            let mut tmp_p = Patches::new(CHUNK_LEN);
            let mut tmp_ck = [0u8; CHUNK_LEN];
            let mut ck = 0usize;
            for &(g, cnt) in &runs {
                if unsafe { decode_run_a0(&tables10[g as usize], &mut r, &data, &mut tmp_ck, &mut tmp_p, &mut ck, &mut tmp_syms, cnt) } {
                    break;
                }
            }
            blocks.push(HuffBlock { start_bit, eob, tables10, tables_hyb, runs });
        }
        let end_bit = r.bit_pos() + 32;
        off = (end_bit + 7) / 8;
        while off + 4 <= data.len() && &data[off..off + 3] != b"BZh" { off += 1; }
    }
    (data, blocks)
}

#[target_feature(enable = "bmi2")]
unsafe fn decode_run_a0(
    h: &HuffTable,
    r_out: &mut Reg,
    data: &[u8],
    chunk: &mut [u8; CHUNK_LEN],
    patches: &mut Patches,
    ck_out: &mut usize,
    syms: &mut Vec<u16>,
    target: usize,
) -> bool {
    let mut r = *r_out;
    let mut ck = *ck_out;
    let eob = h.eob;
    let mut rem_syms = target;
    let lut = h.lut.as_ptr();
    let lb = h.lut_bits;

    macro_rules! slow {
        ($e:expr, $at:expr, $place:expr) => {{
            if ($e & SYM256) != 0 {
                r.skip_short($e & 63);
                patches.push($at);
                $place = 0;
            } else {
                let (s, after) = h.decode_entry_slow($e, r, data);
                r = after;
                let at = $at;
                if s == eob {
                    patches.flush(&chunk[..at], syms);
                    syms.push(s);
                    *ck_out = 0;
                    *r_out = r;
                    return true;
                }
                if s > 255 { patches.push(at); }
                $place = s as u8;
            }
        }};
    }
    macro_rules! step {
        ($batch:ident, $bk:ident, $refill:expr, $wide:expr) => {{
            let e = *lut.add(r.peek_live(lb) as usize);
            if $refill { r.refill(data); }
            let c = (e >> CNT_SH) as usize;
            if c != 0 {
                r.skip_short_shl_low4(e);
                let idx = $bk & 15;
                if $wide {
                    $batch[idx..idx + 4].copy_from_slice(&(e >> SYM1).to_le_bytes());
                } else {
                    $batch[idx] = (e >> SYM1) as u8;
                }
                $bk += c;
            } else {
                cold();
                slow!(e, ck + $bk, $batch[$bk & 15]);
                $bk += 1;
            }
        }};
    }
    macro_rules! batches {
        ($most:expr, |$batch:ident, $bk:ident| $body:block) => {
            while rem_syms >= $most {
                let stop_ck = (ck + (rem_syms - $most)).min(CHUNK_STOP);
                let before_ck = ck;
                while ck <= stop_ck {
                    let $batch: &mut [u8; 20] = (&mut chunk[ck..ck + 20]).try_into().unwrap();
                    let mut $bk = 0usize;
                    $body
                    ck += $bk;
                }
                rem_syms -= ck - before_ck;
                if ck > CHUNK_STOP {
                    patches.flush(&chunk[..ck], syms);
                    ck = 0;
                }
            }
        };
    }

    r.refill(data);
    if h.multi {
        batches!(BATCH_SYMS, |batch, bk| {
            step!(batch, bk, false, true);
            step!(batch, bk, false, true);
            step!(batch, bk, false, true);
            step!(batch, bk, true, true);
        });
    } else {
        batches!(SINGLE_STEPS, |batch, bk| {
            step!(batch, bk, false, false);
            step!(batch, bk, false, false);
            step!(batch, bk, false, false);
            step!(batch, bk, false, false);
            step!(batch, bk, false, false);
            r.refill(data);
        });
    }
    while rem_syms >= 3 {
        if r.live < lb { r.refill(data); }
        let e = *lut.add(r.peek_live(lb) as usize);
        let c = (e >> CNT_SH) as usize;
        if c != 0 {
            r.skip_short_shl_low4(e);
            let idx = ck & CHUNK_MASK;
            chunk[idx..idx + 4].copy_from_slice(&(e >> SYM1).to_le_bytes());
            ck += c;
            rem_syms -= c;
        } else {
            slow!(e, ck, chunk[ck & CHUNK_MASK]);
            ck += 1;
            rem_syms -= 1;
        }
    }
    while rem_syms > 0 {
        let e = *lut.add(r.peek(data, lb) as usize);
        if (e >> CNT_SH) != 0 {
            let s = (e >> SYM1) as u8;
            r.skip_short(h.sym_len[s as usize] as u32);
            chunk[ck & CHUNK_MASK] = s;
        } else {
            slow!(e, ck, chunk[ck & CHUNK_MASK]);
        }
        ck += 1;
        rem_syms -= 1;
    }
    if ck > CHUNK_STOP {
        patches.flush(&chunk[..ck], syms);
        ck = 0;
    }
    *ck_out = ck;
    *r_out = r;
    false
}

#[cold]
#[inline(never)]
fn rewind_reg(h: &HuffTable, r: Reg, data: &[u8], chunk: &[u8], from: usize, to: usize) -> Reg {
    let mut over_bits = 0usize;
    for &sym in &chunk[to..from] {
        over_bits += h.sym_len[sym as usize] as usize;
    }
    let bp = r.bit_pos() - over_bits;
    Reg::at(data, bp)
}

/// A2: Batch overshoot + exact `sym_len` bit-rewind.
/// Hot batch body is 100% identical to A0 (zero extra regs/checks per step!).
#[target_feature(enable = "bmi2")]
unsafe fn decode_run_a2<const CSTOP: usize, const CLEN: usize>(
    h: &HuffTable,
    r_out: &mut Reg,
    data: &[u8],
    chunk: &mut [u8; CLEN],
    patches: &mut Patches,
    ck_out: &mut usize,
    syms: &mut Vec<u16>,
    target: usize,
) -> bool {
    let mut r = *r_out;
    let mut ck = *ck_out;
    let eob = h.eob;
    let lut = h.lut.as_ptr();
    let lb = h.lut_bits;
    let data_len = data.len();

    let mut rem_syms = target;
    let safe_overshoot = r.pos + 24 <= data_len;
    if safe_overshoot {
        r.refill(data);
        let mut target_ck = ck + rem_syms;
        macro_rules! slow_ov {
            ($e:expr, $at:expr, $place:expr, $bk:expr) => {{
                let at = $at;
                if at >= target_ck {
                    // Cold: batch overshot run end before hitting a slow entry.
                    // Do NOT decode `$e`, do NOT push patch; rewind `at - target_ck` symbols!
                    r = rewind_reg(h, r, data, chunk, at, target_ck);
                    ck = target_ck;
                    if ck > CSTOP {
                        patches.flush(&chunk[..ck], syms);
                        ck = 0;
                    }
                    *ck_out = ck;
                    *r_out = r;
                    return false;
                }
                if ($e & SYM256) != 0 {
                    r.skip_short($e & 63);
                    patches.push(at);
                    $place = 0;
                } else {
                    let (s, after) = h.decode_entry_slow($e, r, data);
                    r = after;
                    if s == eob {
                        patches.flush(&chunk[..at], syms);
                        syms.push(s);
                        *ck_out = 0;
                        *r_out = r;
                        return true;
                    }
                    if s > 255 { patches.push(at); }
                    $place = s as u8;
                }
            }};
        }
        macro_rules! step_ov {
            ($batch:ident, $bk:ident, $refill:expr, $wide:expr) => {{
                let e = *lut.add(r.peek_live(lb) as usize);
                if $refill { r.refill(data); }
                let c = (e >> CNT_SH) as usize;
                if c != 0 {
                    r.skip_short_shl_low4(e);
                    let idx = $bk & 15;
                    if $wide {
                        $batch[idx..idx + 4].copy_from_slice(&(e >> SYM1).to_le_bytes());
                    } else {
                        $batch[idx] = (e >> SYM1) as u8;
                    }
                    $bk += c;
                } else {
                    cold();
                    slow_ov!(e, ck + $bk, $batch[$bk & 15], $bk);
                    $bk += 1;
                }
            }};
        }
        while ck < target_ck && r.pos + 24 <= data_len {
            let stop_ck = (target_ck - 1).min(CSTOP);
            if h.multi {
                while ck <= stop_ck {
                    let batch: &mut [u8; 20] = (&mut chunk[ck..ck + 20]).try_into().unwrap();
                    let mut bk = 0usize;
                    step_ov!(batch, bk, false, true);
                    step_ov!(batch, bk, false, true);
                    step_ov!(batch, bk, false, true);
                    step_ov!(batch, bk, true, true);
                    ck += bk;
                }
            } else {
                while ck <= stop_ck {
                    let batch: &mut [u8; 20] = (&mut chunk[ck..ck + 20]).try_into().unwrap();
                    let mut bk = 0usize;
                    step_ov!(batch, bk, false, false);
                    step_ov!(batch, bk, false, false);
                    step_ov!(batch, bk, false, false);
                    step_ov!(batch, bk, false, false);
                    step_ov!(batch, bk, false, false);
                    r.refill(data);
                    ck += bk;
                }
            }
            if ck >= target_ck {
                if ck > target_ck {
                    r = rewind_reg(h, r, data, chunk, ck, target_ck);
                    ck = target_ck;
                }
                if ck > CSTOP {
                    patches.flush(&chunk[..ck], syms);
                    ck = 0;
                }
                *ck_out = ck;
                *r_out = r;
                return false;
            }
            if ck > CSTOP {
                patches.flush(&chunk[..ck], syms);
                target_ck -= ck;
                ck = 0;
            }
        }
        rem_syms = target_ck.saturating_sub(ck);
    }

    // Near EOF (last 24 bytes of file) fallback: exact scalar tail
    while rem_syms > 0 {
        let e = *lut.add(r.peek(data, lb) as usize);
        if (e >> CNT_SH) != 0 {
            let s = (e >> SYM1) as u8;
            r.skip_short(h.sym_len[s as usize] as u32);
            chunk[ck] = s;
        } else if (e & SYM256) != 0 {
            r.skip_short(e & 63);
            patches.push(ck);
            chunk[ck] = 0;
        } else {
            let (s, after) = h.decode_entry_slow(e, r, data);
            r = after;
            if s == eob {
                patches.flush(&chunk[..ck], syms);
                syms.push(s);
                *ck_out = 0;
                *r_out = r;
                return true;
            }
            if s > 255 { patches.push(ck); }
            chunk[ck] = s as u8;
        }
        ck += 1;
        rem_syms -= 1;
        if ck > CSTOP {
            patches.flush(&chunk[..ck], syms);
            ck = 0;
        }
    }
    if ck > CSTOP {
        patches.flush(&chunk[..ck], syms);
        ck = 0;
    }
    *ck_out = ck;
    *r_out = r;
    false
}

struct StreamState<'a> {
    blk: &'a HuffBlock,
    r: Reg,
    ri: usize,
    rem: usize,
    ck: usize,
    done: bool,
    chunk: [u8; CHUNK_LEN],
    patches: Patches,
    syms: Vec<u16>,
}

/// A6_2blk: True lookup-interleaved 2-block decode using hybrid `B=10/9` tables (`32 KiB` L1d).
/// Steps block A and block B lookups alternately so the 7-cycle serial dependency chains overlap!
#[target_feature(enable = "bmi2")]
unsafe fn decode_pair_a6<'a>(a: &mut StreamState<'a>, b: &mut StreamState<'a>, data: &[u8]) {
    while !a.done && !b.done {
        if a.rem == 0 {
            if a.ri >= a.blk.runs.len() { a.done = true; break; }
            a.rem = a.blk.runs[a.ri].1;
        }
        if b.rem == 0 {
            if b.ri >= b.blk.runs.len() { b.done = true; break; }
            b.rem = b.blk.runs[b.ri].1;
        }
        let ha = &a.blk.tables_hyb[a.blk.runs[a.ri].0 as usize];
        let hb = &b.blk.tables_hyb[b.blk.runs[b.ri].0 as usize];
        if a.rem >= BATCH_SYMS && b.rem >= BATCH_SYMS && a.ck <= CHUNK_STOP && b.ck <= CHUNK_STOP && ha.multi && hb.multi {
            let mut ar = a.r;
            let mut br = b.r;
            let mut ack = a.ck;
            let mut bck = b.ck;
            let mut arem = a.rem;
            let mut brem = b.rem;
            let mut adone = false;
            let mut bdone = false;
            ar.refill(data);
            br.refill(data);
            let lpa = ha.lut.as_ptr();
            let lpb = hb.lut.as_ptr();
            let lba = ha.lut_bits;
            let lbb = hb.lut_bits;
            let aeob = a.blk.eob;
            let beob = b.blk.eob;
            while arem >= BATCH_SYMS && brem >= BATCH_SYMS && ack <= CHUNK_STOP && bck <= CHUNK_STOP {
                let mut bka = 0usize;
                let mut bkb = 0usize;
                let mut slow_a = false;
                let mut slow_b = false;
                macro_rules! pair_step {
                    ($refill:expr) => {{
                        let ea = *lpa.add(ar.peek_live(lba) as usize);
                        let eb = *lpb.add(br.peek_live(lbb) as usize);
                        if $refill {
                            ar.refill(data);
                            br.refill(data);
                        }
                        let ca = (ea >> CNT_SH) as usize;
                        if ca != 0 && !slow_a {
                            ar.skip_short_shl_low4(ea);
                            let idx = ack + bka;
                            a.chunk[idx..idx + 4].copy_from_slice(&(ea >> SYM1).to_le_bytes());
                            bka += ca;
                        } else if !slow_a {
                            cold();
                            slow_a = true;
                            if (ea & SYM256) != 0 {
                                ar.skip_short(ea & 63);
                                a.patches.push(ack + bka);
                                a.chunk[ack + bka] = 0;
                                bka += 1;
                            } else {
                                let (s, after) = ha.decode_entry_slow(ea, ar, data);
                                ar = after;
                                if s == aeob {
                                    a.patches.flush(&a.chunk[..ack + bka], &mut a.syms);
                                    a.syms.push(s);
                                    ack = 0;
                                    adone = true;
                                } else {
                                    if s > 255 { a.patches.push(ack + bka); }
                                    a.chunk[ack + bka] = s as u8;
                                    bka += 1;
                                }
                            }
                        }
                        let cb = (eb >> CNT_SH) as usize;
                        if cb != 0 && !slow_b {
                            br.skip_short_shl_low4(eb);
                            let idx = bck + bkb;
                            b.chunk[idx..idx + 4].copy_from_slice(&(eb >> SYM1).to_le_bytes());
                            bkb += cb;
                        } else if !slow_b {
                            cold();
                            slow_b = true;
                            if (eb & SYM256) != 0 {
                                br.skip_short(eb & 63);
                                b.patches.push(bck + bkb);
                                b.chunk[bck + bkb] = 0;
                                bkb += 1;
                            } else {
                                let (s, after) = hb.decode_entry_slow(eb, br, data);
                                br = after;
                                if s == beob {
                                    b.patches.flush(&b.chunk[..bck + bkb], &mut b.syms);
                                    b.syms.push(s);
                                    bck = 0;
                                    bdone = true;
                                } else {
                                    if s > 255 { b.patches.push(bck + bkb); }
                                    b.chunk[bck + bkb] = s as u8;
                                    bkb += 1;
                                }
                            }
                        }
                    }};
                }
                pair_step!(false);
                pair_step!(false);
                pair_step!(false);
                pair_step!(true);
                if !adone { ack += bka; arem -= bka; }
                if !bdone { bck += bkb; brem -= bkb; }
                if adone || bdone || slow_a || slow_b { break; }
            }
            a.r = ar; a.ck = ack; a.rem = arem; a.done = adone;
            if !a.done && a.rem == 0 { a.ri += 1; }
            if !a.done && a.ck > CHUNK_STOP { a.patches.flush(&a.chunk[..a.ck], &mut a.syms); a.ck = 0; }
            b.r = br; b.ck = bck; b.rem = brem; b.done = bdone;
            if !b.done && b.rem == 0 { b.ri += 1; }
            if !b.done && b.ck > CHUNK_STOP { b.patches.flush(&b.chunk[..b.ck], &mut b.syms); b.ck = 0; }
        } else {
            // Advance whichever stream is at a tail/single-symbol run using A0
            if a.rem > 0 && !a.done {
                if decode_run_a0(ha, &mut a.r, data, &mut a.chunk, &mut a.patches, &mut a.ck, &mut a.syms, a.rem) {
                    a.done = true;
                } else { a.rem = 0; a.ri += 1; }
            }
            if b.rem > 0 && !b.done {
                if decode_run_a0(hb, &mut b.r, data, &mut b.chunk, &mut b.patches, &mut b.ck, &mut b.syms, b.rem) {
                    b.done = true;
                } else { b.rem = 0; b.ri += 1; }
            }
        }
    }
    for st in [a, b] {
        while !st.done {
            if st.rem == 0 {
                if st.ri >= st.blk.runs.len() { st.done = true; break; }
                st.rem = st.blk.runs[st.ri].1;
            }
            let h = &st.blk.tables_hyb[st.blk.runs[st.ri].0 as usize];
            if decode_run_a0(h, &mut st.r, data, &mut st.chunk, &mut st.patches, &mut st.ck, &mut st.syms, st.rem) {
                st.done = true;
            } else { st.rem = 0; st.ri += 1; }
        }
    }
}

fn decode_blk_a0(b: &HuffBlock, data: &[u8], ck_buf: &mut [u8; CHUNK_LEN], p: &mut Patches, syms: &mut Vec<u16>, use_hyb: bool) {
    syms.clear(); p.pos.clear();
    let mut r = Reg::at(data, b.start_bit);
    let mut ck = 0usize;
    let tbls = if use_hyb { &b.tables_hyb } else { &b.tables10 };
    for &(g, cnt) in &b.runs {
        if unsafe { decode_run_a0(&tbls[g as usize], &mut r, data, ck_buf, p, &mut ck, syms, cnt) } { break; }
    }
}

fn decode_blk_a2<const CSTOP: usize, const CLEN: usize>(b: &HuffBlock, data: &[u8], ck_buf: &mut [u8; CLEN], p: &mut Patches, syms: &mut Vec<u16>) {
    syms.clear(); p.pos.clear();
    let mut r = Reg::at(data, b.start_bit);
    let mut ck = 0usize;
    for &(g, cnt) in &b.runs {
        if unsafe { decode_run_a2::<CSTOP, CLEN>(&b.tables10[g as usize], &mut r, data, ck_buf, p, &mut ck, syms, cnt) } { break; }
    }
}

fn bench_corpus(name: &str, path: &str, rounds: usize) {
    let (data, blocks) = load_blocks(path);
    let mut ck1 = [0u8; CHUNK_LEN];
    let mut ck1b = [0u8; CHUNK_LEN + 32];
    let mut ck4 = [0u8; CHUNK4K_LEN + 32];
    let mut p0 = Patches::new(CHUNK4K_LEN + 32);
    let mut p1 = Patches::new(CHUNK4K_LEN + 32);
    let mut s0 = Vec::with_capacity(910_000);
    let mut s1 = Vec::with_capacity(910_000);

    // Exact parity across EVERY block for A2, A2_4k, A6_1blk, and A6_2blk!
    for (bi, b) in blocks.iter().enumerate() {
        decode_blk_a0(b, &data, &mut ck1, &mut p0, &mut s0, false);
        decode_blk_a2::<CHUNK_STOP, { CHUNK_LEN + 32 }>(b, &data, &mut ck1b, &mut p1, &mut s1);
        assert_eq!(s0, s1, "A2 mismatch {} blk {}", name, bi);
        decode_blk_a2::<CHUNK4K_STOP, { CHUNK4K_LEN + 32 }>(b, &data, &mut ck4, &mut p1, &mut s1);
        assert_eq!(s0, s1, "A2_4k mismatch {} blk {}", name, bi);
        decode_blk_a0(b, &data, &mut ck1, &mut p1, &mut s1, true);
        assert_eq!(s0, s1, "A6_1blk mismatch {} blk {}", name, bi);
    }
    let mut sa = StreamState { blk: &blocks[0], r: Reg::at(&data, 0), ri: 0, rem: 0, ck: 0, done: false, chunk: [0; CHUNK_LEN], patches: Patches::new(CHUNK_LEN), syms: Vec::with_capacity(910_000) };
    let mut sb = StreamState { blk: &blocks[0], r: Reg::at(&data, 0), ri: 0, rem: 0, ck: 0, done: false, chunk: [0; CHUNK_LEN], patches: Patches::new(CHUNK_LEN), syms: Vec::with_capacity(910_000) };
    for pair in blocks.chunks_exact(2) {
        sa.blk = &pair[0]; sa.r = Reg::at(&data, pair[0].start_bit); sa.ri = 0; sa.rem = 0; sa.ck = 0; sa.done = false; sa.patches.pos.clear(); sa.syms.clear();
        sb.blk = &pair[1]; sb.r = Reg::at(&data, pair[1].start_bit); sb.ri = 0; sb.rem = 0; sb.ck = 0; sb.done = false; sb.patches.pos.clear(); sb.syms.clear();
        unsafe { decode_pair_a6(&mut sa, &mut sb, &data); }
        decode_blk_a0(&pair[0], &data, &mut ck1, &mut p0, &mut s0, false);
        assert_eq!(s0, sa.syms, "A6_2blk A mismatch {}", name);
        decode_blk_a0(&pair[1], &data, &mut ck1, &mut p0, &mut s0, false);
        assert_eq!(s0, sb.syms, "A6_2blk B mismatch {}", name);
    }

    let mut ts: [Vec<f64>; 5] = Default::default();
    let pairs = blocks.len() / 2;
    for r in 0..rounds {
        for off in 0..5 {
            let arm = (r + off) % 5;
            let t0 = Instant::now();
            let mut acc = 0usize;
            match arm {
                0 => for b in &blocks { decode_blk_a0(black_box(b), &data, &mut ck1, &mut p0, &mut s0, false); acc += s0.len(); },
                1 => for b in &blocks { decode_blk_a2::<CHUNK_STOP, { CHUNK_LEN + 32 }>(black_box(b), &data, &mut ck1b, &mut p0, &mut s0); acc += s0.len(); },
                2 => for b in &blocks { decode_blk_a2::<CHUNK4K_STOP, { CHUNK4K_LEN + 32 }>(black_box(b), &data, &mut ck4, &mut p0, &mut s0); acc += s0.len(); },
                3 => for b in &blocks { decode_blk_a0(black_box(b), &data, &mut ck1, &mut p0, &mut s0, true); acc += s0.len(); },
                _ => {
                    for pair in blocks.chunks_exact(2) {
                        sa.blk = &pair[0]; sa.r = Reg::at(&data, pair[0].start_bit); sa.ri = 0; sa.rem = 0; sa.ck = 0; sa.done = false; sa.patches.pos.clear(); sa.syms.clear();
                        sb.blk = &pair[1]; sb.r = Reg::at(&data, pair[1].start_bit); sb.ri = 0; sb.rem = 0; sb.ck = 0; sb.done = false; sb.patches.pos.clear(); sb.syms.clear();
                        unsafe { decode_pair_a6(&mut sa, &mut sb, &data); }
                        acc += sa.syms.len() + sb.syms.len();
                    }
                    if blocks.len() % 2 == 1 {
                        decode_blk_a0(&blocks[pairs * 2], &data, &mut ck1, &mut p0, &mut s0, true);
                        acc += s0.len();
                    }
                }
            }
            black_box(acc);
            ts[arm].push(t0.elapsed().as_secs_f64() * 1000.0);
        }
    }
    for v in &mut ts { v.sort_by(|a, b| a.total_cmp(b)); }
    let base = ts[0][rounds / 2];
    println!(
        "{:10} ({:3} blks) | A0={:6.2} ms | A2={:6.2} ({:.3}x) | A2_4k={:6.2} ({:.3}x) | A6_1blk={:6.2} ({:.3}x) | A6_2blk={:6.2} ({:.3}x)",
        name, blocks.len(), base,
        ts[1][rounds/2], ts[1][rounds/2]/base,
        ts[2][rounds/2], ts[2][rounds/2]/base,
        ts[3][rounds/2], ts[3][rounds/2]/base,
        ts[4][rounds/2], ts[4][rounds/2]/base,
    );
}

fn main() {
    let rounds = 11;
    bench_corpus("wikidata", "target/corpora/wikidata.bz2", rounds);
    bench_corpus("text", "target/corpora/breadth/text.bz2", rounds);
    bench_corpus("records", "target/corpora/breadth/records.bz2", rounds);
    bench_corpus("random", "target/corpora/breadth/random.bz2", rounds);
}
