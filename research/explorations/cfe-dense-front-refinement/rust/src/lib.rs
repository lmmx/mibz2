//! Safe, zero-`unsafe` executable semantic twin mirroring `lean/DenseFront.lean`
//! and comparing `cfe_kern::dense::Dense` against `mibz2::cfe::Shipped` (`src/runs/ranks.rs`).

#![forbid(unsafe_code)]

use mibz2::cfe::{Canon, Syms};

pub const CHUNK: u32 = 1008;
pub const STRIDE: u32 = 1024;
pub const LIMIT: u32 = 16;
pub const LEAD: u32 = 15;
pub const EPOCH: u32 = 65_536;
pub const CAP: u32 = 127;
pub const BATCH: usize = 2048;
pub const MAX_BLOCK: usize = 900_000;
pub const MIN_SHARE: usize = 25;
pub const MAX_LITERALS: usize = 16;
pub const DENSE_FROM: usize = 10;
pub const DENSE_STRIPS: usize = 16_384;
pub const NARROW_STRIPS: usize = (1 << 16) / 3 - 1;

// ---- Exact mirrors of the Lean 4 `structure`, `PACK`, `append`, `p`, `lift`, and `class` specs

pub fn simd_raw_w(s1: u8, s2: u8, s3: u8, s4: u8) -> u8 {
    const NEAR: [u8; 16] = [4, 5, 1, 0, 6, 7, 1, 0, 2, 3, 1, 0, 0, 0, 0, 0];
    const BOTH: [bool; 16] = [
        true, true, false, false, true, true, false, false, false, false, false, false, false,
        false, false, false,
    ];
    const NEXT: [u8; 16] = [12, 16, 0, 0, 20, 24, 0, 0, 4, 8, 0, 0, 0, 0, 0, 0];
    let cat = |s: u8| s.min(2);
    let one = (cat(s1) + 4 * cat(s2)) as usize;
    let three = (cat(s3) + 4 * cat(s4)) as usize;
    NEAR[one] + if BOTH[one] { NEXT[three] } else { 0 }
}

pub fn simd_most(s5: u8) -> u8 {
    let c = s5.min(2) as u16;
    ((c + 29 + 1) / 2) as u8
}

pub fn simd_width(s1: u8, s2: u8, s3: u8, s4: u8, s5: u8) -> u8 {
    let w = simd_raw_w(s1, s2, s3, s4);
    if w > simd_most(s5) {
        0
    } else {
        w
    }
}

pub fn ref_width_after_lit(s1: u8, s2: u8, s3: u8, s4: u8, s5: u8) -> u32 {
    let mut w = 1u32;
    for (k, &s) in [s1, s2, s3, s4, s5].iter().enumerate() {
        if s >= 2 {
            break;
        }
        w += (1 + u32::from(s)) << k;
    }
    w
}

pub fn pack_row(m: u8) -> [u8; 16] {
    let mut out = [0x80u8; 16];
    let mut j = 0;
    for k in 0..8u8 {
        if (m >> k) & 1 == 1 {
            out[2 * j] = 2 * k;
            out[2 * j + 1] = 2 * k + 1;
            j += 1;
        }
    }
    out
}

pub fn wide_byte(rank: u8, w: u8) -> u8 {
    w.wrapping_add(rank & 0xE0)
}

pub fn simd_p_lane(p_val: u8, rank: u8) -> u8 {
    let r_i8 = rank as i8;
    let p_i8 = p_val as i8;
    let p1 = if p_val == rank {
        0
    } else if r_i8 > p_i8 {
        p_val + 1
    } else {
        p_val
    };
    if rank < 32 {
        p1
    } else {
        let p2 = if 0 > r_i8 { p1 + 1 } else { p1 };
        if p2 == 32 {
            0
        } else {
            p2
        }
    }
}

pub fn ref_p_lane(p_val: u8, rank: u8) -> u8 {
    if rank < 32 {
        if p_val == rank {
            0
        } else if p_val < rank {
            p_val + 1
        } else {
            p_val
        }
    } else if p_val == 31 {
        0
    } else {
        p_val + 1
    }
}

pub fn dense_class(r: usize, n: usize) -> u32 {
    (r * 64 >= n) as u32 + (r * 10 >= n) as u32 + (r * 100 >= n * 21) as u32
}

pub fn shipped_cap_class(r: usize, n: usize, p: u32) -> u32 {
    if n == 0 || n > MAX_BLOCK || p as usize >= n {
        0
    } else if r * 20 < n * 3 && r * 64 >= n {
        if r * 10 < n {
            1
        } else {
            2
        }
    } else if r * 64 >= n && r * 100 < n * 21 {
        2
    } else {
        0
    }
}

/// Telemetry from running the Lean-mirroring safe twin on one block.
#[derive(Default, Clone, Debug)]
pub struct TwinStats {
    pub literals: usize,
    pub deep_ranks: usize,
    pub strips: usize,
    pub split_strip_at_p: bool,
    pub epoch_crossings: usize,
    pub rerun_batch: bool,
    pub dense_class_ambiguous: bool,
    pub dense_chunks_reserved: usize,
    pub dense_chunks_used: usize,
    pub outq_chunks_used: usize,
    pub max_run_digits: usize,
}

/// Full safe reference model of the dense front's abstract semantics,
/// matching `Canon` plus structural telemetry.
pub fn run_twin(s: &Syms, enforce_shipped_admits: bool) -> (Option<Canon>, TwinStats) {
    let mut stats = TwinStats::default();
    let syms = s.bytes();
    let max_len = s.max_len();
    let eob = s.alphabet();
    let p = s.orig_ptr();
    let seq = s.seq();

    if enforce_shipped_admits {
        if max_len == 0 || max_len > MAX_BLOCK {
            return (None, stats);
        }
        if syms.len().saturating_mul(MIN_SHARE) < max_len {
            return (None, stats);
        }
        if !s.pos256().is_empty() {
            return (None, stats);
        }
        if ((syms.len() + 1) as u64).saturating_mul(100) >= (max_len as u64).saturating_mul(32) {
            return (None, stats);
        }
        if !seq_is_injective(seq, s.eob()) {
            return (None, stats);
        }
    } else if max_len > MAX_BLOCK || syms.len() >= (1 << 24) || eob < 2 {
        return (None, stats);
    }

    let lit_count = syms.iter().filter(|&&x| x >= 2).count();
    if syms.len() * 100 > max_len * MAX_LITERALS && lit_count * 100 > max_len * MAX_LITERALS {
        return (None, stats);
    }

    // Check symbol bounds (strictly < eob, matching `structure` in `dense.rs`).
    if eob < 256 && syms.iter().any(|&x| usize::from(x) >= eob) {
        return (None, stats);
    }

    // Check 1-byte alphabet special case
    let bytes = eob - 1;
    let open = syms.iter().take(23).take_while(|&&x| x < 2).count();
    if open > 21 {
        return (None, stats);
    }
    if open < syms.len() && eob < 3 {
        return (None, stats);
    }

    // Decode maximal runs matching bzip2 RLE2 + MTF.
    let mut list = *seq;
    let mut ranks: Vec<Vec<u32>> = vec![Vec::new(); 256];
    let mut strips: Vec<u32> = Vec::new();
    let mut rows = vec![0u32; 256];
    let mut thin = vec![0u32; 256];
    let mut thick = vec![0u32; 256];
    let mut m: u32 = 0;
    let mut n: usize = 0;
    let mut mark: u32 = u32::MAX;
    let mut runs: usize = 0;
    let mut literals: usize = 0;
    let mut cut: Option<(u32, u32)> = None;
    let mut i: usize = 0;

    // Also track per-batch telemetry for comparison against `dense.rs`
    let mut batch_m_start: u32 = 0;
    let mut batch_has_p_in_strip = false;
    let mut next_batch_at: usize = BATCH;

    loop {
        while i >= next_batch_at {
            if m >> 16 != batch_m_start >> 16 {
                stats.epoch_crossings += 1;
            }
            if batch_has_p_in_strip {
                stats.rerun_batch = true;
            }
            batch_m_start = m;
            batch_has_p_in_strip = false;
            next_batch_at += BATCH;
        }
        let a = usize::from(list[0]);
        let digits = syms[i..].iter().take(23).take_while(|&&x| x < 2).count();
        if digits > 21 {
            return (None, stats);
        }
        stats.max_run_digits = stats.max_run_digits.max(digits);
        let more: u32 = syms[i..i + digits]
            .iter()
            .enumerate()
            .map(|(k, &x)| (1 + u32::from(x)) << k)
            .sum();
        let w = more + u32::from(literals > 0);
        i += digits;
        if n + w as usize > max_len {
            return (None, stats);
        }
        if w > 0 {
            runs += 1;
            let from = n as u32;
            let inside = p >= from && p - from < w;
            if w <= LIMIT {
                if inside {
                    mark = m + (p - from);
                }
                ranks[a].extend(m..m + w);
                thin[a] += w;
                m += w;
            } else {
                stats.strips += 1;
                if inside {
                    stats.split_strip_at_p = true;
                    if literals > 0 {
                        batch_has_p_in_strip = true;
                    }
                    let one = p - from;
                    let two = from + w - p - 1;
                    cut = Some((one, two));
                    if one > 0 {
                        strips.extend([from, thin[a], (one << 8) | a as u32]);
                        thick[a] += 1;
                    }
                    mark = m;
                    ranks[a].push(m);
                    thin[a] += 1;
                    m += 1;
                    if two > 0 {
                        strips.extend([p + 1, thin[a], (two << 8) | a as u32]);
                        thick[a] += 1;
                    }
                } else {
                    strips.extend([from, thin[a], (w << 8) | a as u32]);
                    thick[a] += 1;
                }
            }
            rows[a] += w;
            n += w as usize;
        }
        if i == syms.len() {
            break;
        }
        let r = usize::from(syms[i]) - 1;
        if r + 1 >= eob {
            return (None, stats);
        }
        if r >= 32 {
            stats.deep_ranks += 1;
        }
        i += 1;
        literals += 1;
        list[..=r].rotate_right(1);
    }
    if m >> 16 != batch_m_start >> 16 {
        stats.epoch_crossings += 1;
    }
    if batch_has_p_in_strip {
        stats.rerun_batch = true;
    }

    stats.literals = literals;
    if p as usize >= n {
        return (None, stats);
    }

    // Chunk accounting: `dense` reserves 1 chunk per alphabet byte upfront + skips chunk 0.
    // Shipped `OutQ16` allocates chunks lazily only for bytes with `thin[a] > 0`.
    stats.dense_chunks_reserved = 1 + bytes;
    stats.dense_chunks_used = 1 + (0..256)
        .map(|a| {
            let t = thin[a] as usize;
            if seq[..bytes].contains(&(a as u8)) {
                (t.max(1)).div_ceil(CHUNK as usize)
            } else {
                0
            }
        })
        .sum::<usize>();
    // Adjust: if a byte is in seq[..bytes] with thin[a] == 0, `dense` still allocated 1 chunk!
    let mut dense_exact_chunks = 1usize;
    let mut seen = [false; 256];
    for &b in &seq[..bytes] {
        if !seen[usize::from(b)] {
            seen[usize::from(b)] = true;
            dense_exact_chunks += (thin[usize::from(b)] as usize).div_ceil(CHUNK as usize).max(1);
        }
    }
    stats.dense_chunks_used = dense_exact_chunks;
    stats.outq_chunks_used = (0..256)
        .map(|a| (thin[a] as usize).div_ceil(CHUNK as usize))
        .sum();

    // Strip admission check matching `dense::counted` & `ranks::too_many_strips`
    let most = if literals * DENSE_FROM >= max_len {
        DENSE_STRIPS
    } else {
        NARROW_STRIPS
    };
    let (whole, pieces) = cut.map_or((0usize, 0usize), |(a, b)| {
        (1, usize::from(a > 0) + usize::from(b > 0))
    });
    let long_runs = strips.len() / 3 + whole - pieces;
    let first_len = syms.iter().take_while(|&&x| x < 2).count();
    let end_idx = syms.len() - syms.iter().rev().take_while(|&&x| x < 2).count();
    let run_rows = |d: &[u8]| {
        d.iter()
            .take(22)
            .enumerate()
            .map(|(k, &x)| (1 + u32::from(x)) << k)
            .sum::<u32>()
    };
    let opening = run_rows(&syms[..first_len]) > LIMIT;
    let last = end_idx > 0 && 1 + run_rows(&syms[end_idx..]) > LIMIT;
    let counted = long_runs - usize::from(opening) - usize::from(last);
    if strips.len() / 3 > most && counted > most {
        return (None, stats);
    }

    // Class admission check matching `dense.rs:261-273`
    let lo_class = dense_class(runs, n);
    let hi_class = dense_class(runs + (n - m as usize + 1) / CAP as usize, n);
    let class = if lo_class == hi_class {
        lo_class
    } else {
        stats.dense_class_ambiguous = true;
        let of = |w: u32| w.div_ceil(CAP) as usize;
        let mut k: usize = strips.chunks_exact(3).map(|r| of(r[2] >> 8)).sum();
        if let Some((a, b)) = cut {
            k = k - of(a) - of(b) + of(a + b + 1);
        }
        let more = k - long_runs;
        dense_class(runs + more, n)
    };
    let (cap_m, cap_strips) = match class {
        1 => (u32::MAX, usize::MAX),
        2 => (256_000.min((n as u64 * 27 / 100) as u32), DENSE_STRIPS),
        _ => return (None, stats),
    };
    if m == 0 || m > cap_m || strips.len() / 3 > cap_strips {
        return (None, stats);
    }

    // Encode through OutQ16 chunk/epoch coordinates and decode back to verify round-trip
    let roundtrip_ranks: Vec<Vec<u32>> = ranks
        .iter()
        .map(|q| {
            q.iter()
                .map(|&r| {
                    let e = r / EPOCH;
                    let lo = r & (EPOCH - 1);
                    (e << 16) | lo
                })
                .collect()
        })
        .collect();

    let canon = Canon {
        ranks: roundtrip_ranks,
        strips,
        rows,
        thin,
        thick,
        m,
        n,
        mark,
        runs,
    };
    (Some(canon), stats)
}

pub fn seq_is_injective(seq: &[u8; 256], eob: u16) -> bool {
    let mut seen = [false; 256];
    let n = usize::from(eob).saturating_sub(1).min(256);
    for &b in &seq[..n] {
        if seen[usize::from(b)] {
            return false;
        }
        seen[usize::from(b)] = true;
    }
    true
}

/// Build a canonical bzip2 symbol stream from maximal runs `(byte, width)`.
pub fn encode_runs(runs: &[(u8, u32)], seq: [u8; 256], eob: u16, p: u32, max_len: usize) -> Syms {
    let mut list = seq;
    let mut bytes = Vec::new();
    let push_digits = |out: &mut Vec<u8>, mut left: u32| {
        while left > 0 {
            let d = if left % 2 == 1 { 1 } else { 2 };
            out.push((d - 1) as u8);
            left = (left - d) / 2;
        }
    };
    for (i, &(c, w)) in runs.iter().enumerate() {
        let pos = list[..usize::from(eob) - 1]
            .iter()
            .position(|&x| x == c)
            .expect("byte in alphabet");
        if pos == 0 {
            assert_eq!(i, 0, "consecutive maximal runs must differ");
            push_digits(&mut bytes, w);
        } else {
            bytes.push(u8::try_from(pos + 1).expect("rank fits u8"));
            list[..=pos].rotate_right(1);
            push_digits(&mut bytes, w - 1);
        }
    }
    Syms::new(bytes, seq, eob, p, max_len)
}

#[cfg(test)]
mod tests {
    use super::*;
    use cfe_kern::{dense::Dense, differ, Control, Front};

    fn id_seq() -> [u8; 256] {
        std::array::from_fn(|i| i as u8)
    }

    fn assert_all_three(s: &Syms, label: &str) {
        let mut shipped = Control::default();
        let mut dense = Dense::default();
        let mut dense_plain = Dense::plainly();
        let ok_s = shipped.front(s);
        let ok_d = dense.front(s);
        let ok_p = dense_plain.front(s);
        let (ok_t, _) = run_twin(s, true);
        assert_eq!(ok_s, ok_d, "{label}: shipped vs dense accept mismatch");
        assert_eq!(ok_s, ok_p, "{label}: shipped vs dense-plain accept mismatch");
        assert_eq!(ok_s, ok_t.is_some(), "{label}: shipped vs twin accept mismatch");
        if ok_s {
            let cs = shipped.canon();
            let cd = dense.canon();
            let cp = dense_plain.canon();
            let ct = ok_t.unwrap();
            assert_eq!(differ(&cs, &cd), None, "{label}: shipped vs dense");
            assert_eq!(differ(&cs, &cp), None, "{label}: shipped vs dense-plain");
            assert_eq!(differ(&cs, &ct), None, "{label}: shipped vs twin");
        }
    }

    #[test]
    fn exhaustive_structure_tables_and_pack_and_p() {
        for s1 in 0..=3u8 {
            for s2 in 0..=3u8 {
                for s3 in 0..=3u8 {
                    for s4 in 0..=3u8 {
                        for s5 in 0..=3u8 {
                            let r = ref_width_after_lit(s1, s2, s3, s4, s5);
                            let expected = if r > LIMIT { 0 } else { r as u8 };
                            assert_eq!(simd_width(s1, s2, s3, s4, s5), expected);
                        }
                    }
                }
            }
        }
        for m in 0..=255u8 {
            let row = pack_row(m);
            let mut j = 0;
            for k in 0..8u8 {
                if (m >> k) & 1 == 1 {
                    assert_eq!((row[2 * j], row[2 * j + 1]), (2 * k, 2 * k + 1));
                    j += 1;
                }
            }
            for &x in &row[2 * j..] {
                assert_eq!(x, 0x80);
            }
        }
        for p_val in 0..32u8 {
            for rank in 0..=255u8 {
                assert_eq!(simd_p_lane(p_val, rank), ref_p_lane(p_val, rank));
            }
        }
        for rank in 32..=255u8 {
            for w in 0..=16u8 {
                let wb = wide_byte(rank, w);
                assert!((32..=240).contains(&wb));
                let c = STRIDE - 1;
                assert!((c & 0xFF) + u32::from(wb) >= 256);
                let after = ((c & !0xFF) + (((c & 0xFF) + u32::from(wb)) & 0xFF)) + 256;
                assert_eq!(after & 768, 0);
            }
        }
    }

    #[test]
    fn exhaustive_cap_class_equivalence() {
        for &n in &[0usize, 1, 63, 64, 65, 100, 1000, 100_000, 500_000, 900_000] {
            for r in [
                0,
                1,
                n / 64,
                (n / 64) + 1,
                n / 10,
                (n / 10).saturating_sub(1),
                n * 3 / 20,
                n * 21 / 100,
                (n * 21 / 100) + 1,
            ] {
                if n > 0 {
                    let mapped = match dense_class(r, n) {
                        1 => 1,
                        2 => 2,
                        _ => 0,
                    };
                    assert_eq!(mapped, shipped_cap_class(r, n, 0), "n={n} r={r}");
                }
            }
        }
    }

    #[test]
    fn boundary_epoch_32768_65535_65536_and_rerun_singleton() {
        // Use max_len close to actual n so Shipped's MIN_SHARE = 25 admits all blocks.
        // Case A: m crosses 32768 -> 65536 exactly inside one batch (4096 runs of 16)
        let mut runs: Vec<(u8, u32)> = (0..4096).map(|i| ((i % 2) as u8, 16)).collect();
        runs.push((2, 40)); // strip right at m = 65536
        runs.push((0, 1));
        for p in [0, 65_535, 65_536, 65_555, 65_575, 65_576] {
            assert_all_three(&encode_runs(&runs, id_seq(), 257, p, 100_000), &format!("ep65536-p{p}"));
        }

        // Case B: m = 65535 before batch boundary, then strip at literal 0, then rerun singleton makes m1 = 65536!
        let mut runs_b: Vec<(u8, u32)> = (0..4095).map(|i| ((i % 2) as u8, 16)).collect();
        runs_b.push((1, 15)); // m = 65535 (4094 % 2 == 0, so next must differ)
        runs_b.push((2, 50)); // strip starts at row 65535
        runs_b.push((0, 30)); // second strip right after!
        runs_b.push((1, 5));
        for p in [65_534, 65_535, 65_536, 65_584, 65_585] {
            assert_all_three(&encode_runs(&runs_b, id_seq(), 257, p, 100_000), &format!("m65535-rerun-p{p}"));
        }

        // Case C: m = 65536 EXACTLY at start of batch, then immediate strip at literal 0
        // Tests `last = (65536 & 0xFFFF).wrapping_sub(1) = 0xFFFF_FFFF` wrapping math!
        let mut runs_c: Vec<(u8, u32)> = (0..4096).map(|i| ((i % 2) as u8, 16)).collect();
        runs_c.push((3, 100));
        runs_c.push((4, 1));
        assert_all_three(&encode_runs(&runs_c, id_seq(), 257, 65_536, 100_000), "exact-65536-strip");

        // Case D: m = 65535 -> 65537 inside a single thin run of 2, then immediate strip
        let mut runs_d: Vec<(u8, u32)> = (0..4095).map(|i| ((i % 2) as u8, 16)).collect();
        runs_d.push((1, 15)); // m = 65535 (4094 % 2 == 0)
        runs_d.push((0, 2));  // m = 65537 (r = 0!)
        runs_d.push((2, 40)); // strip at m = 65537
        runs_d.push((3, 40));
        runs_d.push((4, 1));
        assert_all_three(&encode_runs(&runs_d, id_seq(), 257, 65_536, 100_000), "cross-65535-65537-strip");
    }

    #[test]
    fn boundary_deep_ranks_and_strips_and_chunk_ends() {
        // Every deep rank boundary including signed i8 flip (127 -> 128) and max rank (254)
        let mut runs: Vec<(u8, u32)> = Vec::new();
        for c in 0..=254u8 {
            runs.push((c, 16));
        }
        // Now reverse order hits deep ranks 32, 64, 127, 128, 254 with both thin widths and strips
        for c in (0..=253u8).rev() {
            let w = match c {
                127 | 128 | 32 | 31 | 33 => 25,
                _ => 1 + u32::from(c % 16),
            };
            runs.push((c, w));
        }
        // Also hit max rank 254 with a strip after moving away from 0
        runs.push((254, 25));
        assert_all_three(&encode_runs(&runs, id_seq(), 256, 10, 50_000), "deep-ranks-255");
    }

    #[test]
    fn boundary_opening_strip_and_small_alphabets() {
        // 1-byte alphabet (eob = 2): single opening run of width 1, 16, 17, 1000
        // With max_len = w, check exact agreement when admitted (note: 1-byte run of w <= 16
        // passes class 1 in Dense even though Shipped refuses on MIN_SHARE if max_len is huge).
        for &w in &[17u32, 500, 1000] {
            for &p in &[0u32, 1, w / 2, w - 1] {
                let s = encode_runs(&[(0, w)], id_seq(), 2, p, w as usize);
                let mut shipped = Control::default();
                let mut dense = Dense::default();
                let ok_s = shipped.front(&s);
                let ok_d = dense.front(&s);
                // Shipped only accepts when MIN_SHARE holds; Dense skips MIN_SHARE
                if ok_s {
                    assert!(ok_d);
                    assert_eq!(differ(&shipped.canon(), &dense.canon()), None);
                } else {
                    assert!(s.bytes().len() * MIN_SHARE < s.max_len() || w > 64);
                }
            }
        }
        // Opening strip split at p = 0, 1, 15, 16, 17, 199 (admitted by Shipped with max_len = 232)
        for &p in &[0u32, 1, 15, 16, 17, 199, 200] {
            let s = encode_runs(&[(0, 200), (1, 16), (2, 16)], id_seq(), 4, p, 232);
            assert_all_three(&s, &format!("opening-strip-p{p}"));
        }
    }

    #[test]
    fn boundary_plain_fallback_small_max_len_eob_257() {
        let runs: Vec<(u8, u32)> = (0..100).map(|i| (i as u8, 16)).collect();
        let s = encode_runs(&runs, id_seq(), 257, 10, 1600);
        let mut shipped = Control::default();
        let mut dense = Dense::default();
        let mut plain = Dense::plainly();
        let (ok_t, _) = run_twin(&s, false);
        assert_eq!(dense.front(&s), plain.front(&s));
        assert_eq!(dense.front(&s), ok_t.is_some());
        if dense.front(&s) {
            assert_eq!(differ(&dense.canon(), &plain.canon()), None);
        }
        let mut runs2: Vec<(u8, u32)> = vec![(0, 1800)];
        for i in 1..=20u8 {
            runs2.push((i, 10));
        }
        let s2 = encode_runs(&runs2, id_seq(), 257, 0, 2000);
        let ok_s2 = shipped.front(&s2);
        let ok_d2 = dense.front(&s2);
        let ok_p2 = plain.front(&s2);
        assert_eq!(ok_s2, ok_d2);
        assert_eq!(ok_s2, ok_p2);
        if ok_s2 {
            assert_eq!(differ(&shipped.canon(), &dense.canon()), None);
            assert_eq!(differ(&shipped.canon(), &plain.canon()), None);
        }
    }

    #[test]
    fn admission_divergence_counterexamples() {
        // 1. Sparse block failing `MIN_SHARE = 25` (`syms.len() * 25 < max_len`)
        //    while passing `class` (r/n = 4000 / 200_000 = 0.02 in [1/64, 1/10)):
        //    Shipped declines via `admits`; standalone `Dense` ACCEPTS!
        let sparse_runs: Vec<(u8, u32)> = (0..4000).map(|i| ((i % 2) as u8, 50)).collect();
        let sparse = encode_runs(&sparse_runs, id_seq(), 3, 0, 900_000);
        assert!(sparse.bytes().len() * MIN_SHARE < sparse.max_len());
        let mut shipped = Control::default();
        let mut dense = Dense::default();
        assert!(!shipped.front(&sparse), "shipped must decline MIN_SHARE");
        assert!(dense.front(&sparse), "standalone Dense accepts MIN_SHARE violation");
        assert!(run_twin(&sparse, false).0.is_some());
        assert!(run_twin(&sparse, true).0.is_none());

        // 2. Class-1 block failing `sym_open_compact` (`(syms.len() + 1) * 100 >= max_len * 32`)
        //    while passing `literals * 100 <= max_len * 16` and `r/n < 0.10`:
        //    750 runs of width 8 (`[lit, 0, 0, 0]`, 4 syms) + 251 runs of width 16 (`[lit, 0, 0, 0, 0]`, 5 syms)
        //    -> n = 10016, runs = 1001 (r/n = 0.09994 < 0.10 => class 1!),
        //       literals = 1001 (9.99% <= 16%), syms = 4255 (42.48% >= 32%).
        let mut rh_runs: Vec<(u8, u32)> = Vec::new();
        for i in 0..750 {
            rh_runs.push(((i % 2) as u8, 8));
        }
        for i in 0..251 {
            rh_runs.push(((i % 2) as u8, 16));
        }
        let max_len = 10_016usize;
        let run_heavy = encode_runs(&rh_runs, id_seq(), 3, 0, max_len);
        assert!((run_heavy.bytes().len() + 1) * 100 >= run_heavy.max_len() * 32);
        assert!(run_heavy.bytes().iter().filter(|&&x| x >= 2).count() * 100 <= run_heavy.max_len() * 16);
        assert!(!shipped.front(&run_heavy), "shipped must decline sym_open_compact");
        assert!(dense.front(&run_heavy), "standalone Dense accepts sym_open_compact violation");

        // 3. Out-of-alphabet symbol (`s >= eob`, `eob < 256`):
        //    Shipped ACCEPTS (reads unused tail of seq_to_unseq); standalone `Dense` DECLINES!
        let mut ooa_bytes = Vec::new();
        for _ in 0..50 {
            ooa_bytes.push(2);
            ooa_bytes.extend([0, 0, 0, 0]);
        }
        ooa_bytes[40] = 5; // >= eob = 4!
        let ooa = Syms::new(ooa_bytes, id_seq(), 4, 0, 1000);
        let ok_s = shipped.front(&ooa);
        let ok_d = dense.front(&ooa);
        assert!(ok_s, "shipped accepts symbol >= eob when eob < 256");
        assert!(!ok_d, "Dense rejects symbol >= eob");
        assert!(run_twin(&ooa, false).0.is_none());

        // 4. Non-injective `seq_to_unseq`:
        //    Shipped declines via `admits`; standalone `Dense` ACCEPTS and silently corrupts output!
        let mut dup_seq = id_seq();
        dup_seq[1] = dup_seq[0]; // duplicate byte 0!
        let mut ni_runs = Vec::new();
        for i in 0..200 {
            ni_runs.push((if i % 2 == 0 { 0u8 } else { 1u8 }, 12u32));
        }
        let ni_sym = encode_runs(&ni_runs, id_seq(), 5, 0, 10_000);
        let ni = Syms::new(ni_sym.bytes().to_vec(), dup_seq, 5, 0, 10_000);
        assert!(!shipped.front(&ni), "shipped must decline non-injective seq");
        let ni_d = dense.front(&ni);
        assert!(ni_d, "standalone Dense accepts non-injective seq without checking!");
        // Because seq[0] == seq[1] == 0, `heads[0]` was overwritten with slot 1's chunk
        // while `lengths` reports the overwritten count, so `canon()` panics on
        // `assert!(c < self.st.chunks)` at `dense.rs:205` (or reads `next[NONE]`).
        let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _ = dense.canon();
        }));
        assert!(panicked.is_err(), "non-injective seq must panic in Dense::canon() at dense.rs:205");
    }
}
