//! Executable Rust semantic twin mirroring the Lean 4 `CfeLanes` formalization 1:1.
//!
//! Checks `ValidBuf`, exact packed-`acc` identities, tight `k`-budget invariants,
//! `RUNEND` giveback, `ODD` (`11..16` vs `17..20` vs `sym=256`), `go` split/cut restoration,
//! and differential parity against `mibz2::cfe::Stage`.

use cfe_lanes::tree::{Build, Plain, Tree};
use cfe_lanes::GROUP;
use mibz2::cfe::Stage;

pub const MARGIN: usize = 16;
pub const SLACK: usize = 4;
pub const TABLES: usize = 6;
pub const MAX_SELECTORS: usize = 18002;
pub const MAX_OUT: usize = MAX_SELECTORS * GROUP;

/// Read a single MSB-first bit from `data` (zero-padded past EOF).
#[inline]
pub fn stream_bit(data: &[u8], pos: usize) -> bool {
    let byte = pos / 8;
    if byte >= data.len() {
        return false;
    }
    ((data[byte] >> (7 - (pos % 8))) & 1) == 1
}

/// Big-endian 64-bit load at byte offset `byte` (zero-padded past EOF).
#[inline]
pub fn word64(data: &[u8], byte: usize) -> u64 {
    let mut w = 0u64;
    for i in 0..8 {
        let b = data.get(byte + i).copied().unwrap_or(0);
        w = (w << 8) | u64::from(b);
    }
    w
}

/// Exact mirror of Lean 4 `CfeLanes.laneBitPos`.
#[inline]
pub fn lane_bit_pos(inp: usize, k: u32) -> usize {
    8 * inp + k as usize - 63
}

/// Exact mirror of Lean 4 `CfeLanes.ValidBuf`.
pub fn valid_buf(data: &[u8], inp: usize, k: u32, buf: u64) -> bool {
    if k > 63 || 8 * inp + (k as usize) < 63 {
        return false;
    }
    for i in 0..64u32 {
        let got = ((buf >> i) & 1) == 1;
        let want = stream_bit(data, 8 * inp + k as usize - i as usize);
        if i > k {
            if got != want {
                return false;
            }
        } else if got && !want {
            return false;
        }
    }
    true
}

/// Exact mirror of Lean 4 `CfeLanes.packAcc`.
#[inline]
pub fn pack_acc(place: i64, k: u32) -> i64 {
    (place << 6) | (k as i64 & 63)
}

/// Exact mirror of `lanes.s` `andn rbx, acc, -1` masked to 6 bits (`shrx` shift count).
#[inline]
pub fn acc_andn_neg1_low6(acc: i64) -> u32 {
    (!(acc as u64) & 63) as u32
}

/// Exact mirror of `lanes.s` `rorx ebx, accd, 3; and ebx, 7`.
#[inline]
pub fn acc_rorx3_and7(acc: i64) -> usize {
    ((acc as u32).rotate_right(3) & 7) as usize
}

/// Exact mirror of `lanes.s` `and acc, -57`.
#[inline]
pub fn acc_and_neg57(acc: i64) -> i64 {
    acc & -57i64
}

/// Exact mirror of `lanes.s` `sarx rbx, acc, 6`.
#[inline]
pub fn acc_sarx6(acc: i64) -> i64 {
    acc >> 6
}

/// Exact mirror of `lanes.s` `add acc, rbp` with unsigned carry detection.
#[inline]
pub fn acc_add_with_carry(acc: i64, nsym: u32, bits: u32) -> (i64, bool) {
    let delta = ((nsym << 6) | bits) as u64;
    let (res, carry) = (acc as u64).overflowing_add(delta);
    (res as i64, carry)
}

/// Exact mirror of `lanes.s:62-77` / `three.s:56-74` `RUNEND` giveback.
#[inline]
pub fn run_end_giveback(len_table: &[u8; 256], bswapped_eax: u32, place: i64, acc: i64) -> u32 {
    let sh = ((-place) as u32).wrapping_shl(3) & 31;
    let shifted = bswapped_eax >> sh;
    let mut b0 = u32::from(len_table[(shifted & 0xff) as usize]);
    let mut b1 = u32::from(len_table[((shifted >> 8) & 0xff) as usize]);
    if (acc as u64) < 128 {
        b1 = 0;
    }
    if (acc as u64) < 64 {
        b0 = 0;
    }
    b1 + b0
}

/// Exact mirror of `lanes.rs:162-189` split/restore helper.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RunPair {
    pub active: usize,
    pub deferred: usize,
    pub tab: usize,
}

pub fn split_run(active: usize, tab: usize, room: usize) -> RunPair {
    let left = active / GROUP;
    if room < left {
        let rest = (left - room) * GROUP;
        RunPair { active: active - rest, deferred: rest, tab }
    } else {
        RunPair { active, deferred: 0, tab }
    }
}

pub fn restore_run(p: RunPair) -> usize {
    p.active + p.deferred
}

/// Exact mirror of `lanes.s:18-27` (`REFILL`).
#[inline]
pub fn lane_refill(data: &[u8], buf: u64, acc: i64, inp: usize) -> (u64, i64, usize) {
    let sh = acc_andn_neg1_low6(acc);
    let w = word64(data, inp);
    let buf2 = buf | (w >> sh);
    let advance = acc_rorx3_and7(acc);
    (buf2, acc_and_neg57(acc), inp + advance)
}

/// Exact mirror of `lanes.s:78-81` (`RUNEND` reload).
#[inline]
pub fn lane_runend_reload(data: &[u8], inp: usize, k_new: u32) -> u64 {
    let w = word64(data, inp - 8);
    w.wrapping_add(w) << (k_new & 63)
}

/// Exact mirror of `lanes.rs:190-193` (`go`).
#[inline]
pub fn lane_go_init(data: &[u8], at: usize) -> (u64, usize, u32) {
    let byte = at / 8;
    let r = (at & 7) as u32;
    let w = word64(data, byte);
    (w << r, byte + 7, 7 + r)
}

/// Minimal bzip2 block header parser producing the exact inputs (`trees`, `list`, `head_bit`, `alpha`, `crc`, `orig_ptr`, `seq`)
/// so the instrumented semantic twin can trace real corpus blocks independently of `lanes`'s private `head` module.
pub struct ParsedHeader {
    pub crc: u32,
    pub orig_ptr: u32,
    pub seq: [u8; 256],
    pub alpha: usize,
    pub max_len: usize,
    pub bit: u64,
    pub trees: Vec<Tree>,
    pub list: Vec<(usize, usize)>, // (table_idx, num_syms)
}

struct BitReader<'a> {
    data: &'a [u8],
    bit: u64,
}

impl<'a> BitReader<'a> {
    fn at(data: &'a [u8], bit: u64) -> Self {
        Self { data, bit }
    }
    fn bits(&mut self, n: u32) -> u64 {
        let mut v = 0u64;
        for _ in 0..n {
            v = (v << 1) | u64::from(stream_bit(self.data, self.bit as usize));
            self.bit += 1;
        }
        v
    }
}

pub fn parse_header<B: Build>(data: &[u8], start_bit: u64, level: u32, builder: &mut B) -> Option<ParsedHeader> {
    if data.len() < 8 || start_bit / 8 >= data.len() as u64 {
        return None;
    }
    let mut r = BitReader::at(data, start_bit);
    if r.bits(48) != 0x3141_5926_5359 {
        return None;
    }
    let crc = r.bits(32) as u32;
    let orig_ptr = r.bits(25) as u32;
    let max_len = 100_000 * level as usize;
    if orig_ptr as usize > 10 + max_len {
        return None;
    }
    let mut rows = r.bits(16) as u16;
    let mut seq = [0u8; 256];
    let mut n = 0usize;
    while rows != 0 {
        let hi = rows.leading_zeros();
        rows ^= 0x8000 >> hi;
        let mut w = r.bits(16) as u16;
        while w != 0 {
            let lo = w.leading_zeros();
            w ^= 0x8000 >> lo;
            seq[n & 255] = (hi * 16 + lo) as u8;
            n += 1;
        }
    }
    let tables = r.bits(3) as usize;
    let sels = r.bits(15) as usize;
    if n == 0 || !(2..=TABLES).contains(&tables) || sels == 0 {
        return None;
    }
    let alpha = n + 2;
    let mut order = [0usize, 1, 2, 3, 4, 5];
    let mut list: Vec<(usize, usize)> = Vec::new();
    let mut used = [false; TABLES];
    let mut cur_t = 0usize;
    let mut cur_g = 0usize;
    for i in 0..sels {
        let mut j = 0usize;
        while r.bits(1) == 1 {
            j += 1;
            if j >= tables {
                return None;
            }
        }
        if i >= MAX_SELECTORS {
            continue;
        }
        order[..=j].rotate_right(1);
        let t = order[0];
        if cur_g > 0 && t != cur_t {
            list.push((cur_t, cur_g * GROUP));
            cur_g = 0;
        }
        cur_t = t;
        used[t] = true;
        cur_g += 1;
    }
    list.push((cur_t, cur_g * GROUP));
    list.push((TABLES, GROUP)); // sentinel end mark

    let mut trees: Vec<Tree> = (0..=TABLES).map(|_| Tree::default()).collect();
    let mut lens = vec![0u8; alpha];
    for t in 0..tables {
        let mut now = r.bits(5) as i32;
        for l in &mut lens {
            loop {
                if !(1..=20).contains(&now) || r.bit > data.len() as u64 * 8 + 64 {
                    return None;
                }
                if r.bits(1) == 0 {
                    break;
                }
                now += 1 - 2 * r.bits(1) as i32;
            }
            *l = now as u8;
        }
        if used[t] {
            builder.build(&lens, &mut trees[t]);
        }
    }
    if r.bit > data.len() as u64 * 8 {
        return None;
    }
    Some(ParsedHeader { crc, orig_ptr, seq, alpha, max_len, bit: r.bit, trees, list })
}

/// Telemetry collected by the Lean-mirrored instrumented twin over a block or corpus.
#[derive(Clone, Debug)]
pub struct TwinStats {
    pub blocks: u64,
    pub fast_batches: u64,
    pub lookups: u64,
    pub refills_step3: u64,
    pub refills_odd: u64,
    pub refills_256: u64,
    pub odd_short_long: u64, // len in 11..=16 (no refill)
    pub odd_long: u64,       // len in 17..=20 (refill)
    pub odd_256: u64,        // sym == 256 (refill)
    pub odd_to_runend: u64,
    pub run_ends: u64,
    pub runend_surplus: [u64; 3],
    pub guard_exits: u64,
    pub splits: u64,
    pub careful_entries: u64,
    pub looked_exits: u64,
    pub max_k_batch_start: u32,
    pub max_k_step0_end: u32,
    pub max_k_step1_end: u32,
    pub max_k_step2_end: u32,
    pub max_k_step3_peek: u32,
    pub max_k_step3_after: u32,
    pub max_k_runend_enter: u32,
    pub max_k_runend_exit: u32,
    pub max_k_odd_enter: u32,
    pub max_k_odd_before_refill: u32,
    pub max_k_odd_no_refill_exit: u32,
    pub k_step3_hist: [u64; 64],
    pub min_inp_minus_8: usize,
    pub valid_buf_checks: u64,
    pub valid_buf_failures: u64,
}

impl Default for TwinStats {
    fn default() -> Self {
        Self {
            blocks: 0,
            fast_batches: 0,
            lookups: 0,
            refills_step3: 0,
            refills_odd: 0,
            refills_256: 0,
            odd_short_long: 0,
            odd_long: 0,
            odd_256: 0,
            odd_to_runend: 0,
            run_ends: 0,
            runend_surplus: [0; 3],
            guard_exits: 0,
            splits: 0,
            careful_entries: 0,
            looked_exits: 0,
            max_k_batch_start: 0,
            max_k_step0_end: 0,
            max_k_step1_end: 0,
            max_k_step2_end: 0,
            max_k_step3_peek: 0,
            max_k_step3_after: 0,
            max_k_runend_enter: 0,
            max_k_runend_exit: 0,
            max_k_odd_enter: 0,
            max_k_odd_before_refill: 0,
            max_k_odd_no_refill_exit: 0,
            k_step3_hist: [0; 64],
            min_inp_minus_8: usize::MAX,
            valid_buf_checks: 0,
            valid_buf_failures: 0,
        }
    }
}

impl TwinStats {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn merge(&mut self, o: &TwinStats) {
        self.blocks += o.blocks;
        self.fast_batches += o.fast_batches;
        self.lookups += o.lookups;
        self.refills_step3 += o.refills_step3;
        self.refills_odd += o.refills_odd;
        self.refills_256 += o.refills_256;
        self.odd_short_long += o.odd_short_long;
        self.odd_long += o.odd_long;
        self.odd_256 += o.odd_256;
        self.odd_to_runend += o.odd_to_runend;
        self.run_ends += o.run_ends;
        for i in 0..3 {
            self.runend_surplus[i] += o.runend_surplus[i];
        }
        self.guard_exits += o.guard_exits;
        self.splits += o.splits;
        self.careful_entries += o.careful_entries;
        self.looked_exits += o.looked_exits;
        self.max_k_batch_start = self.max_k_batch_start.max(o.max_k_batch_start);
        self.max_k_step0_end = self.max_k_step0_end.max(o.max_k_step0_end);
        self.max_k_step1_end = self.max_k_step1_end.max(o.max_k_step1_end);
        self.max_k_step2_end = self.max_k_step2_end.max(o.max_k_step2_end);
        self.max_k_step3_peek = self.max_k_step3_peek.max(o.max_k_step3_peek);
        self.max_k_step3_after = self.max_k_step3_after.max(o.max_k_step3_after);
        self.max_k_runend_enter = self.max_k_runend_enter.max(o.max_k_runend_enter);
        self.max_k_runend_exit = self.max_k_runend_exit.max(o.max_k_runend_exit);
        self.max_k_odd_enter = self.max_k_odd_enter.max(o.max_k_odd_enter);
        self.max_k_odd_before_refill = self.max_k_odd_before_refill.max(o.max_k_odd_before_refill);
        self.max_k_odd_no_refill_exit = self.max_k_odd_no_refill_exit.max(o.max_k_odd_no_refill_exit);
        for i in 0..64 {
            self.k_step3_hist[i] += o.k_step3_hist[i];
        }
        self.min_inp_minus_8 = self.min_inp_minus_8.min(o.min_inp_minus_8);
        self.valid_buf_checks += o.valid_buf_checks;
        self.valid_buf_failures += o.valid_buf_failures;
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum TwinEnd {
    Whole { bit: u64, bytes: Vec<u8>, pos256: Vec<u32> },
    Bad,
}

/// Run the exact Lean-mirrored `lanes.s` / `lanes.rs` single-lane state machine with optional
/// per-step `ValidBuf` checking and full `k`-budget telemetry.
pub fn run_instrumented_twin(data: &[u8], start_bit: u64, level: u32, check_valid_buf: bool) -> (TwinEnd, TwinStats) {
    let mut stats = TwinStats::new();
    let mut builder = Plain;
    let Some(h) = parse_header(data, start_bit, level, &mut builder) else {
        return (TwinEnd::Bad, stats);
    };
    stats.blocks += 1;
    let mut list = h.list;
    let trees = &h.trees;
    let end_limit = data.len().saturating_sub(MARGIN);

    let mut out = Vec::<u8>::with_capacity(MAX_OUT + SLACK);
    let mut pos256 = Vec::<u32>::new();
    let mut next_idx = 0usize;
    let mut tab_idx = 0usize;
    let mut stop_off = 0usize;
    let mut acc = 0i64;
    let mut inp: usize;
    let mut buf: u64;
    let mut cut_idx = usize::MAX;

    let step_run = |list: &[(usize, usize)], next_idx: &mut usize, tab_idx: &mut usize, stop_off: &mut usize, acc: &mut i64| {
        let (t, syms) = list[*next_idx];
        *tab_idx = t;
        *stop_off += syms;
        *acc -= (syms as i64) << 6;
        *next_idx += 1;
    };

    let check_vb = |stats: &mut TwinStats, data: &[u8], inp: usize, k: u32, buf: u64| {
        if check_valid_buf {
            stats.valid_buf_checks += 1;
            if !valid_buf(data, inp, k, buf) {
                stats.valid_buf_failures += 1;
            }
        }
        if inp >= 8 {
            stats.min_inp_minus_8 = stats.min_inp_minus_8.min(inp - 8);
        }
    };

    let left_of = |acc: i64| -> usize { (-(acc >> 6)) as usize };
    let written_of = |stop_off: usize, acc: i64| -> usize { stop_off - (-(acc >> 6)) as usize };

    let peek20 = |at: u64| -> u32 {
        let byte = (at / 8) as usize;
        let w = (0..4).fold(0u32, |v, k| v << 8 | u32::from(data.get(byte + k).copied().unwrap_or(0)));
        (w << (at & 7)) >> 12
    };

    let put_one = |out: &mut Vec<u8>, pos256: &mut Vec<u32>, t: &Tree, s: u16, at: u64, acc: &mut i64, stop_off: usize| -> Option<TwinEnd> {
        let n = written_of(stop_off, *acc);
        if u32::from(s) + 1 == t.alpha {
            out.truncate(n);
            return Some(TwinEnd::Whole { bit: at, bytes: std::mem::take(out), pos256: std::mem::take(pos256) });
        }
        if n >= MAX_OUT {
            return Some(TwinEnd::Bad);
        }
        if s == 256 {
            pos256.push(n as u32);
        }
        if n >= out.len() {
            out.resize(n + 1, 0);
        }
        out[n] = s.min(255) as u8;
        *acc += 64;
        None
    };

    step_run(&list, &mut next_idx, &mut tab_idx, &mut stop_off, &mut acc);
    let mut at = h.bit;

    'outer: loop {
        // `go(at)`
        if next_idx == cut_idx {
            let rest = list[cut_idx].1;
            stop_off += rest;
            acc -= (rest as i64) << 6;
            next_idx += 1;
        }
        cut_idx = usize::MAX;
        let (left_g, part) = (left_of(acc) / GROUP, left_of(acc) % GROUP);
        let byte = (at / 8) as usize;
        let need_base = byte + 7 + MARGIN + usize::from(part > 0) * 125;
        let fits = data.len() >= need_base;
        let room = data.len().saturating_sub(need_base) / 125;
        if !fits || (left_g > 0 && room == 0) {
            stats.careful_entries += 1;
            // `careful(at)`
            while tab_idx < TABLES {
                let t = &trees[tab_idx];
                while left_of(acc) > 0 {
                    let Some((s, l)) = t.walk(peek20(at)) else {
                        return (TwinEnd::Bad, stats);
                    };
                    at += u64::from(l);
                    if let Some(done) = put_one(&mut out, &mut pos256, t, s, at, &mut acc, stop_off) {
                        return (done, stats);
                    }
                    if left_of(acc) % GROUP == 0 && at > data.len() as u64 * 8 {
                        return (TwinEnd::Bad, stats);
                    }
                }
                if left_of(acc) > 0 || at > data.len() as u64 * 8 {
                    return (TwinEnd::Bad, stats);
                }
                step_run(&list, &mut next_idx, &mut tab_idx, &mut stop_off, &mut acc);
            }
            return (TwinEnd::Bad, stats);
        }
        if room < left_g {
            stats.splits += 1;
            let k = next_idx - 1;
            let rest = (left_g - room) * GROUP;
            list[k].1 = rest;
            cut_idx = k;
            stop_off -= rest;
            acc += (rest as i64) << 6;
            next_idx = k;
        }
        let (b0, i0, k0) = lane_go_init(data, at as usize);
        buf = b0;
        inp = i0;
        acc = (acc & !63) | k0 as i64;
        assert!(inp >= 8, "header must leave inp >= 8");
        check_vb(&mut stats, data, inp, (acc & 63) as u32, buf);

        // Fast loop: 4-step batch (`lanes.s:203-212`)
        loop {
            stats.fast_batches += 1;
            let k_start = (acc & 63) as u32;
            stats.max_k_batch_start = stats.max_k_batch_start.max(k_start);
            assert!(k_start <= 23, "batch start k={k_start} > 23");

            for step_i in 0..4usize {
                stats.lookups += 1;
                if step_i == 3 {
                    let kp = (acc & 63) as u32;
                    stats.max_k_step3_peek = stats.max_k_step3_peek.max(kp);
                    stats.k_step3_hist[kp as usize] += 1;
                    assert!(kp <= 53, "step 3 peek k={kp} > 53");
                }
                let idx = (buf >> 54) as usize;
                let e = trees[tab_idx].root[idx];
                if step_i == 3 {
                    stats.refills_step3 += 1;
                    let (b2, a2, i2) = lane_refill(data, buf, acc, inp);
                    buf = b2;
                    acc = a2;
                    inp = i2;
                    let kr = (acc & 63) as u32;
                    assert!(kr <= 7, "post-refill k={kr} > 7");
                    check_vb(&mut stats, data, inp, kr, buf);
                }
                let meta = (e & 0xff) as u32;
                let bits = meta & 63;
                let nsym = meta >> 6;
                buf = buf.wrapping_shl(e & 63);
                let place_before = acc_sarx6(acc);
                let write_at = (stop_off as i64 + place_before) as usize;
                let eax_bswap = e.swap_bytes();
                if write_at + 4 > out.len() {
                    out.resize(write_at + 4, 0);
                }
                out[write_at..write_at + 4].copy_from_slice(&eax_bswap.to_le_bytes());

                let (acc_new, carry) = acc_add_with_carry(acc, nsym, bits);
                acc = acc_new;
                let k_after = (acc & 63) as u32;
                match step_i {
                    0 => stats.max_k_step0_end = stats.max_k_step0_end.max(k_after),
                    1 => stats.max_k_step1_end = stats.max_k_step1_end.max(k_after),
                    2 => stats.max_k_step2_end = stats.max_k_step2_end.max(k_after),
                    3 => stats.max_k_step3_after = stats.max_k_step3_after.max(k_after),
                    _ => unreachable!(),
                }

                let mut odd_runend = false;
                let mut odd_eax = eax_bswap;
                let mut do_runend = carry;

                if !carry && step_i == 3 && meta == 0 {
                    // `ODD` (`lanes.s:101-140`)
                    let k_odd = (acc & 63) as u32;
                    stats.max_k_odd_enter = stats.max_k_odd_enter.max(k_odd);
                    assert!(k_odd <= 7, "ODD enter k={k_odd} > 7");
                    let d_sh = eax_bswap & 63;
                    let sub_base = (eax_bswap >> 8) as usize;
                    let sub_off = ((buf << 10) >> d_sh) as usize;
                    let se = trees[tab_idx].sub[sub_base + sub_off];
                    let smeta = (se & 0xff) as u32;
                    if smeta == 0 {
                        let sbits = (se >> 8) as u32;
                        if sbits == 0 {
                            // `_look` exit
                            stats.looked_exits += 1;
                            at = lane_bit_pos(inp, (acc & 63) as u32) as u64;
                            if tab_idx >= TABLES {
                                return (TwinEnd::Bad, stats);
                            }
                            let t = &trees[tab_idx];
                            let Some((s, l)) = t.walk(peek20(at)) else {
                                return (TwinEnd::Bad, stats);
                            };
                            at += u64::from(l);
                            if let Some(done) = put_one(&mut out, &mut pos256, t, s, at, &mut acc, stop_off) {
                                return (done, stats);
                            }
                            if left_of(acc) == 0 {
                                step_run(&list, &mut next_idx, &mut tab_idx, &mut stop_off, &mut acc);
                            }
                            continue 'outer;
                        } else {
                            // `_256`
                            stats.odd_256 += 1;
                            stats.refills_256 += 1;
                            buf = buf.wrapping_shl(sbits);
                            acc = acc.wrapping_add(sbits as i64).wrapping_add(64);
                            let k_br = (acc & 63) as u32;
                            stats.max_k_odd_before_refill = stats.max_k_odd_before_refill.max(k_br);
                            assert!(k_br <= 27, "ODD 256 before refill k={k_br} > 27");
                            out[write_at] = 255;
                            pos256.push(write_at as u32);
                            let (b2, a2, i2) = lane_refill(data, buf, acc, inp);
                            buf = b2;
                            acc = a2;
                            inp = i2;
                            check_vb(&mut stats, data, inp, (acc & 63) as u32, buf);
                            odd_eax = 0;
                            if acc >= 0 {
                                odd_runend = true;
                                do_runend = true;
                            }
                        }
                    } else {
                        let slen = smeta & 63;
                        let ssym = (se >> 8) as u8;
                        buf = buf.wrapping_shl(slen);
                        out[write_at] = ssym;
                        acc = acc.wrapping_add(smeta as i64);
                        if smeta >= 64 + 17 {
                            stats.odd_long += 1;
                            stats.refills_odd += 1;
                            let k_br = (acc & 63) as u32;
                            stats.max_k_odd_before_refill = stats.max_k_odd_before_refill.max(k_br);
                            assert!(k_br <= 27, "ODD long before refill k={k_br} > 27");
                            let (b2, a2, i2) = lane_refill(data, buf, acc, inp);
                            buf = b2;
                            acc = a2;
                            inp = i2;
                            check_vb(&mut stats, data, inp, (acc & 63) as u32, buf);
                        } else {
                            stats.odd_short_long += 1;
                            let k_nr = (acc & 63) as u32;
                            stats.max_k_odd_no_refill_exit = stats.max_k_odd_no_refill_exit.max(k_nr);
                            assert!(k_nr <= 23, "ODD short-long exit k={k_nr} > 23");
                            check_vb(&mut stats, data, inp, k_nr, buf);
                        }
                        if acc >= 0 {
                            odd_eax = ssym as u32;
                            odd_runend = true;
                            do_runend = true;
                        }
                    }
                } else if !carry {
                    check_vb(&mut stats, data, inp, (acc & 63) as u32, buf);
                }

                if do_runend {
                    stats.run_ends += 1;
                    if odd_runend {
                        stats.odd_to_runend += 1;
                        assert!((acc as u64) < 64);
                    } else {
                        let surplus = acc_sarx6(acc) as usize;
                        assert!(surplus <= 2, "surplus={surplus} > 2");
                        stats.runend_surplus[surplus] += 1;
                    }
                    let k_in = (acc & 63) as u32;
                    stats.max_k_runend_enter = stats.max_k_runend_enter.max(k_in);
                    let gb = run_end_giveback(&trees[tab_idx].len, odd_eax, if odd_runend { -1 } else { place_before }, acc);
                    assert!(gb <= k_in, "giveback {gb} > k_in {k_in}");
                    let k_new = k_in - gb;
                    stats.max_k_runend_exit = stats.max_k_runend_exit.max(k_new);
                    acc = k_new as i64;
                    buf = lane_runend_reload(data, inp, k_new);
                    check_vb(&mut stats, data, inp, k_new, buf);

                    let (next_t, next_syms) = list[next_idx];
                    next_idx += 1;
                    tab_idx = next_t;
                    stop_off += next_syms;
                    acc -= (next_syms as i64) << 6;
                    if inp + next_syms * 4 > end_limit {
                        stats.guard_exits += 1;
                        at = lane_bit_pos(inp, (acc & 63) as u32) as u64;
                        continue 'outer;
                    }
                }
            }
        }
    }
}

/// Collect all blocks `(level, start_bit, end_bit)` in a bzip2 file using the shipped stage.
pub fn scan_blocks(data: &[u8]) -> Vec<(u32, u64, u64)> {
    let mut s = Stage::default();
    let mut v = Vec::new();
    let mut at = 0usize;
    while at + 4 <= data.len() && &data[at..at + 3] == b"BZh" {
        let level = u32::from(data[at + 3] - b'0');
        let mut bit = (at as u64 + 4) * 8;
        loop {
            let (r, end) = s.read(data, bit, level);
            match r {
                Some(Ok(b)) => {
                    v.push((level, bit, end));
                    s.give(b);
                    bit = end;
                }
                Some(Err(e)) => panic!("shipped error {e} at bit {bit}"),
                None => {
                    at = end.div_ceil(8) as usize;
                    break;
                }
            }
        }
    }
    v
}
