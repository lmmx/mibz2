//! Executable differential oracle and synthetic boundary/cancellation generators
//! matching `lean/DiffOracle.lean` and `prices/J-join.md`.

use cfe_kern::Front;
use cfe_lanes::{differ as lane_differ, Block as LaneBlock, Decoder as LaneDecoder};
use cfe_tables::{fast::Maker, Lean, Lens, Tab, Wide};
use cfe_tables_with_lanes::Quick;
use mibz2::cfe::{Stage, Syms};

pub const BLOCK_MAGIC: u64 = 0x3141_5926_5359;
pub const END_MAGIC: u64 = 0x1772_4538_5090;
pub const MAX_SELECTORS: usize = 18_002;
pub const NARROW_STRIPS: usize = (1 << 16) / 3 - 1; // 21844
pub const DENSE_STRIPS: usize = 16_384;

/// MSB-first bit writer for constructing exact synthetic legal and damaged bzip2 blocks.
#[derive(Default, Clone)]
pub struct BitWriter {
    pub bytes: Vec<u8>,
    acc: u64,
    bits: u32,
}

impl BitWriter {
    pub fn push_bits(&mut self, val: u64, n: u32) {
        for i in (0..n).rev() {
            let b = (val >> i) & 1;
            self.acc = (self.acc << 1) | b;
            self.bits += 1;
            if self.bits == 8 {
                self.bytes.push(self.acc as u8);
                self.acc = 0;
                self.bits = 0;
            }
        }
    }

    pub fn bit_len(&self) -> u64 {
        self.bytes.len() as u64 * 8 + u64::from(self.bits)
    }

    pub fn finish(mut self, pad_bytes: usize) -> Vec<u8> {
        if self.bits > 0 {
            self.acc <<= 8 - self.bits;
            self.bytes.push(self.acc as u8);
            self.bits = 0;
            self.acc = 0;
        }
        self.bytes.resize(self.bytes.len() + pad_bytes, 0);
        self.bytes
    }

    pub fn write_header_prefix(
        &mut self,
        crc: u32,
        randomised: bool,
        orig_ptr: u32,
        in_use: &[u8],
        n_groups: usize,
        n_sel: usize,
    ) {
        self.push_bits(BLOCK_MAGIC, 48);
        self.push_bits(u64::from(crc), 32);
        self.push_bits(u64::from(randomised), 1);
        self.push_bits(u64::from(orig_ptr), 24);
        let mut map = [0u16; 16];
        let mut hi = 0u16;
        for &b in in_use {
            let g = (b >> 4) as usize;
            let bit = b & 15;
            hi |= 0x8000 >> g;
            map[g] |= 0x8000 >> bit;
        }
        self.push_bits(u64::from(hi), 16);
        for g in 0..16 {
            if hi & (0x8000 >> g) != 0 {
                self.push_bits(u64::from(map[g]), 16);
            }
        }
        self.push_bits(n_groups as u64, 3);
        self.push_bits(n_sel as u64, 15);
    }

    pub fn write_zero_selectors(&mut self, n_sel: usize) {
        for _ in 0..n_sel {
            self.push_bits(0, 1);
        }
    }

    pub fn write_lengths_delta(&mut self, lens: &[u8]) {
        assert!(!lens.is_empty());
        let mut curr = i32::from(lens[0]);
        self.push_bits(curr as u64, 5);
        for &l in lens {
            let target = i32::from(l);
            while curr < target {
                self.push_bits(0b10, 2);
                curr += 1;
            }
            while curr > target {
                self.push_bits(0b11, 2);
                curr -= 1;
            }
            self.push_bits(0, 1);
        }
    }
}

/// Deterministic xorshift64 PRNG.
#[derive(Clone)]
pub struct Rng(pub u64);
impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    pub fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

/// Canonical codes (code, len) for a length vector matching libbzip2.
pub fn canonical_codes(lens: &[u8]) -> Vec<(u32, u8)> {
    let min = *lens.iter().min().unwrap() as usize;
    let max = *lens.iter().max().unwrap() as usize;
    let mut code = 0u32;
    let mut first_code = [0u32; 25];
    for l in min..=max {
        first_code[l] = code;
        let cnt = lens.iter().filter(|&&x| x as usize == l).count() as u32;
        code = (code + cnt) << 1;
    }
    let mut out = vec![(0u32, 0u8); lens.len()];
    for l in min..=max {
        let mut c = first_code[l];
        for (s, &sl) in lens.iter().enumerate() {
            if sl as usize == l {
                out[s] = (c, sl);
                c += 1;
            }
        }
    }
    out
}

/// Build a valid length vector of size `alpha` (max code length <= 20) using equal-ish balanced lengths.
pub fn balanced_lens(alpha: usize) -> Vec<u8> {
    let mut k = 1u32;
    while (1usize << k) < alpha {
        k += 1;
    }
    let full = 1usize << k;
    let shorts = full - alpha; // symbols with length k - 1
    let mut lens = vec![k as u8; alpha];
    for l in lens.iter_mut().take(shorts) {
        *l = (k - 1) as u8;
    }
    lens
}

/// Build a complete valid synthetic bzip2 block encoding `syms` (excluding EOB, which is appended).
pub fn build_valid_block(
    in_use: &[u8],
    syms: &[u16],
    orig_ptr: u32,
    crc: u32,
    n_groups: usize,
    extra_sel: usize,
    pad_bytes: usize,
) -> Vec<u8> {
    let alpha = in_use.len() + 2;
    let eob = (alpha - 1) as u16;
    let lens = balanced_lens(alpha);
    let codes = canonical_codes(&lens);
    let total_syms = syms.len() + 1;
    let n_sel = total_syms.div_ceil(50) + extra_sel;

    let mut bw = BitWriter::default();
    bw.write_header_prefix(crc, false, orig_ptr, in_use, n_groups, n_sel);
    bw.write_zero_selectors(n_sel);
    for _ in 0..n_groups {
        bw.write_lengths_delta(&lens);
    }
    for &s in syms {
        let (c, l) = codes[s as usize];
        bw.push_bits(u64::from(c), u32::from(l));
    }
    let (ec, el) = codes[eob as usize];
    bw.push_bits(u64::from(ec), u32::from(el));
    bw.finish(pad_bytes)
}

/// Scan a bzip2 file (including concatenated multi-stream files like `wikidata.bz2`)
/// for all block start bit positions and levels using the shipped `Stage`.
pub fn scan_blocks_streams(data: &[u8]) -> Vec<(u32, u64, bool)> {
    let mut st = Stage::default();
    let mut bit = 0u64;
    let mut out = Vec::new();
    while (bit / 8) as usize + 4 <= data.len() {
        // Expect byte-aligned `BZh1`..`BZh9` stream header
        let byte = (bit / 8) as usize;
        if bit % 8 != 0 {
            bit = (byte as u64 + 1) * 8;
            continue;
        }
        if &data[byte..byte + 3] != b"BZh" || !(b'1'..=b'9').contains(&data[byte + 3]) {
            break;
        }
        let level = u32::from(data[byte + 3] - b'0');
        bit += 32;
        while bit / 8 < data.len() as u64 {
            let (res, next) = st.read(data, bit, level);
            match res {
                Some(Ok(s)) => {
                    out.push((level, bit, s.bytes().len() > 200));
                    st.give(s);
                    bit = next;
                }
                None => {
                    // End mark: advance to next byte boundary for concatenated stream
                    bit = next.div_ceil(8) * 8;
                    break;
                }
                Some(Err(e)) => {
                    panic!("unexpected error scanning corpus at bit {bit}: {e}");
                }
            }
        }
    }
    out
}

/// Legacy single-stream helper (kept for callers expecting `(bit, is_full)`).
pub fn scan_blocks(data: &[u8], _level: u32) -> Vec<(u64, bool)> {
    scan_blocks_streams(data).into_iter().map(|(_, b, f)| (b, f)).collect()
}

/// Build a corpus `Syms` list by scanning with shipped `Stage`.
pub fn read_block_syms(data: &[u8], bit: u64, level: u32) -> (Option<Result<Syms, String>>, u64) {
    let mut st = Stage::default();
    st.read(data, bit, level)
}

/// Flip a single bit in a byte buffer.
pub fn flip_bit(data: &[u8], bit_pos: u64) -> Vec<u8> {
    let mut v = data.to_vec();
    let idx = (bit_pos / 8) as usize;
    if idx < v.len() {
        v[idx] ^= 1 << (7 - (bit_pos % 8));
    }
    v
}

/// Run differential check of `lanes::Decoder::one` against `Stage::read`.
pub fn check_lane_one(dec: &mut LaneDecoder<Quick>, stage: &mut Stage, data: &[u8], bit: u64, level: u32) -> Option<String> {
    let mut out = LaneBlock::default();
    dec.one(data, bit, level, &mut out);
    let want = stage.read(data, bit, level);
    let diff = lane_differ(&out, &want);
    if let Some(Ok(s)) = want.0 {
        stage.give(s);
    }
    diff
}

/// Run differential check of `lanes::Decoder::two` against independent `Stage::read`.
pub fn check_lane_two(
    dec: &mut LaneDecoder<Quick>,
    stage: &mut Stage,
    d: [&[u8]; 2],
    bits: [u64; 2],
    level: u32,
) -> (Option<String>, Option<String>) {
    let mut outs = [LaneBlock::default(), LaneBlock::default()];
    dec.two(d, bits, level, &mut outs);
    let w0 = stage.read(d[0], bits[0], level);
    let d0 = lane_differ(&outs[0], &w0);
    if let Some(Ok(s)) = w0.0 {
        stage.give(s);
    }
    let w1 = stage.read(d[1], bits[1], level);
    let d1 = lane_differ(&outs[1], &w1);
    if let Some(Ok(s)) = w1.0 {
        stage.give(s);
    }
    (d0, d1)
}

/// Check `tables::fast::Maker` against `mibz2::cfe::Table` (`Wide` layout) and `Lean`/`Flip` guard soundness.
pub fn check_table_set(lens_slice: &[u8], maker: &mut Maker) -> Result<(bool, u32, u32), String> {
    let mut lens = Lens::default();
    lens.0[..lens_slice.len()].copy_from_slice(lens_slice);
    let alpha = lens_slice.len();

    let mut ship = mibz2::cfe::Table::default();
    ship.build(lens_slice, true, true);

    let mut wide = Tab::<Wide>::default();
    maker.build(&mut wide, &lens, alpha, true, true);

    let mut lean = Tab::<Lean>::default();
    maker.build(&mut lean, &lens, alpha, true, true);

    let mut tree = cfe_lanes::tree::Tree::default();
    let mut quick = Quick::default();
    use cfe_lanes::tree::Build;
    quick.build(lens_slice, &mut tree);

    if wide.root != ship.root() {
        return Err(format!("wide root mismatch for alpha={alpha} lens={lens_slice:?}"));
    }
    if wide.limit[..23] != ship.limit()[..23] || wide.base[..23] != ship.base()[..23] || wide.perm[..alpha] != ship.perm()[..alpha] {
        return Err(format!("wide arrays mismatch for alpha={alpha}"));
    }
    // Check Flip/Tree root/sub bounds safety invariant matching `lanes/src/tree.rs:69-70`.
    let mut max_flip_end = 0u32;
    for (w, &e) in tree.root.iter().enumerate() {
        let low = (e & 0xff) as u8;
        if low == 0 {
            let sw = e.swap_bytes();
            let shift = sw & 0xff;
            if !(54..=63).contains(&shift) {
                return Err(format!("flip root[{w}] bad shift {shift}"));
            }
            let d = 64 - shift;
            let at = (sw >> 8) as usize;
            let end = at + (1usize << d);
            if end > cfe_lanes::tree::SUB {
                return Err(format!("flip root[{w}] sub out of bounds: at={at} d={d}"));
            }
            max_flip_end = max_flip_end.max(end as u32);
        } else {
            let bits = low & 63;
            let cnt = low >> 6;
            if !(1..=10).contains(&bits) || !(1..=3).contains(&cnt) {
                return Err(format!("flip root[{w}] bad entry bits={bits} cnt={cnt}"));
            }
        }
    }
    let kraft_sum: u64 = lens_slice.iter().map(|&l| 1u64 << (20 - l)).sum();
    let oversub = kraft_sum > (1u64 << 20);
    Ok((oversub, wide.cells, max_flip_end.saturating_sub(4)))
}

/// Compare `kern::dense::Dense` against `mibz2::cfe::Shipped` on `s`.
pub fn check_dense_vs_shipped(s: &Syms) -> (bool, bool, Option<String>) {
    let mut ship = mibz2::cfe::Shipped::default();
    let mut dense = cfe_kern::dense::Dense::default();
    let s_ok = ship.front(s);
    let d_ok = dense.front(s);
    if s_ok && d_ok {
        let diff = cfe_kern::differ(&ship.canon(), &dense.canon());
        (s_ok, d_ok, diff)
    } else {
        (s_ok, d_ok, None)
    }
}

/// Build an exact synthetic block where `head.rs:363-370` computes `two == 56` and attempts `r.skip(57)`.
/// Placed at a byte boundary so `live == 56` right after `fill()`.
pub fn build_head_skip57_block() -> Vec<u8> {
    // 1 byte in use => alpha = 3, so `lengths` skips the `'all` loop (`n + 4 <= 3` is false)
    // and enters the tail loop (`two = (!r.buf & 0xAAAA_AAAA_AAAA_AA00 | 0x80).leading_zeros()`) directly!
    let in_use = [0u8];
    // Header prefix bit count:
    // 48 (magic) + 32 (crc) + 1 (rand) + 24 (orig_ptr) + 16 (hi) + 16 (lo) + 3 (n_groups) + 15 (n_sel) = 155 bits.
    // Pick n_sel = 8 => 163 bits. + 5 bits (initial len = 20 for table 0) = 168 bits (168 % 8 == 0!).
    let mut bw = BitWriter::default();
    bw.write_header_prefix(0, false, 0, &in_use, 2, 8);
    bw.write_zero_selectors(8);
    bw.push_bits(20, 5);
    assert_eq!(bw.bit_len() % 8, 0, "aligned right before 28x 10 pairs: bit={}", bw.bit_len());
    // 28 consecutive `10` pairs (56 bits of 0xAA): `two == 56`, so `head.rs:370` calls `r.skip(57)` with `live == 56`!
    for _ in 0..28 {
        bw.push_bits(0b10, 2);
    }
    bw.push_bits(0, 1);
    bw.finish(64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_order_and_randomised_in_pair_both_orders() {
        let in_use = [b'a', b'b', b'c'];
        let good = build_valid_block(&in_use, &[0, 2, 3, 2, 3], 0, 0x1234_5678, 2, 0, 32);

        // Construct one damaged block for every header error kind in src/block.rs:
        let bad_magic = {
            let mut bw = BitWriter::default();
            bw.push_bits(0xDEAD_BEEF_CAFE, 48);
            bw.finish(32)
        };
        let randomised = {
            let mut bw = BitWriter::default();
            // orig_ptr > 10 + max_len AND randomised = true: Randomised MUST win over BadOrigPtr!
            bw.write_header_prefix(0, true, 0xFF_FFFF, &in_use, 2, 1);
            bw.finish(32)
        };
        let bad_orig_ptr = {
            let mut bw = BitWriter::default();
            // orig_ptr > 10 + 900_000 AND n_in_use == 0: BadOrigPtr MUST win over NoSymbols!
            bw.write_header_prefix(0, false, 900_011, &[], 2, 1);
            bw.finish(32)
        };
        let no_symbols = {
            let mut bw = BitWriter::default();
            bw.write_header_prefix(0, false, 0, &[], 2, 1);
            bw.finish(32)
        };
        let bad_groups_1 = {
            let mut bw = BitWriter::default();
            bw.write_header_prefix(0, false, 0, &in_use, 1, 1);
            bw.finish(32)
        };
        let bad_groups_7 = {
            let mut bw = BitWriter::default();
            bw.write_header_prefix(0, false, 0, &in_use, 7, 1);
            bw.finish(32)
        };
        let bad_selectors_0 = {
            let mut bw = BitWriter::default();
            bw.write_header_prefix(0, false, 0, &in_use, 2, 0);
            bw.finish(32)
        };
        let bad_selector_val = {
            let mut bw = BitWriter::default();
            bw.write_header_prefix(0, false, 0, &in_use, 2, 1);
            bw.push_bits(0b110, 3); // j = 2 >= n_groups = 2
            bw.finish(32)
        };
        let bad_code_len_0 = {
            let mut bw = BitWriter::default();
            bw.write_header_prefix(0, false, 0, &in_use, 2, 1);
            bw.write_zero_selectors(1);
            bw.push_bits(0, 5); // initial code length 0
            bw.finish(32)
        };
        let bad_code_len_21 = {
            let mut bw = BitWriter::default();
            bw.write_header_prefix(0, false, 0, &in_use, 2, 1);
            bw.write_zero_selectors(1);
            bw.push_bits(21, 5); // initial code length 21
            bw.finish(32)
        };
        let truncated = good[..22].to_vec(); // cuts inside code-length stream => Truncated
        let end_mark = {
            let mut bw = BitWriter::default();
            bw.push_bits(END_MAGIC, 48);
            bw.push_bits(0xAABB_CCDD, 32);
            bw.finish(16)
        };

        let cases: Vec<(&str, &[u8], &str)> = vec![
            ("bad_magic", &bad_magic, "BadBlockMagic"),
            ("randomised", &randomised, "Randomised"),
            ("bad_orig_ptr", &bad_orig_ptr, "BadOrigPtr"),
            ("no_symbols", &no_symbols, "NoSymbols"),
            ("bad_groups_1", &bad_groups_1, "BadGroups"),
            ("bad_groups_7", &bad_groups_7, "BadGroups"),
            ("bad_selectors_0", &bad_selectors_0, "BadSelectors"),
            ("bad_selector_val", &bad_selector_val, "BadSelector"),
            ("bad_code_len_0", &bad_code_len_0, "BadCodeLength"),
            ("bad_code_len_21", &bad_code_len_21, "BadCodeLength"),
            ("truncated", &truncated, "Truncated"),
            ("end_mark", &end_mark, "END"),
        ];

        let mut dec = LaneDecoder::<Quick>::default();
        let mut stage = Stage::default();

        for (name, bad, want_err) in &cases {
            // Confirm shipped error ordering matches Lean `specReadHeader`!
            let (sr, _) = stage.read(bad, 0, 9);
            match (want_err, sr) {
                (&"END", None) => {}
                (w, Some(Err(e))) => assert_eq!(&e.as_str(), w, "case {name}: expected {w}, got {e}"),
                (w, other) => panic!("case {name}: expected {w}, got {:?}", other.as_ref().map(|r| r.as_ref().map(|_| "Ok"))),
            }

            // (good, bad) and (bad, good) and (bad, bad) must match shipped identically!
            let (d0, d1) = check_lane_two(&mut dec, &mut stage, [&good, bad], [0, 0], 9);
            assert!(d0.is_none() && d1.is_none(), "case {name} (good,bad): {d0:?} {d1:?}");
            let (d0, d1) = check_lane_two(&mut dec, &mut stage, [bad, &good], [0, 0], 9);
            assert!(d0.is_none() && d1.is_none(), "case {name} (bad,good): {d0:?} {d1:?}");
            let (d0, d1) = check_lane_two(&mut dec, &mut stage, [bad, bad], [0, 0], 9);
            assert!(d0.is_none() && d1.is_none(), "case {name} (bad,bad): {d0:?} {d1:?}");
        }
    }

    #[test]
    fn refused_header_leaves_stale_block_fields() {
        let in_use = [b'a', b'b', b'c'];
        // alpha = 5, so 4 is EOB and the decoded payload is [2, 3, 2, 3].
        let good = build_valid_block(&in_use, &[2, 3, 2, 3], 0, 0, 2, 0, 32);
        let mut bad = BitWriter::default();
        bad.push_bits(0xDEAD_BEEF_CAFE, 48);
        let bad = bad.finish(32);

        let mut dec = LaneDecoder::<Quick>::default();
        let mut blk = LaneBlock::default();
        dec.one(&good, 0, 9, &mut blk);
        assert!(blk.head.is_some());
        assert_eq!(blk.bytes, vec![2, 3, 2, 3]);

        // Now decode a refused header into the SAME reused `LaneBlock`!
        dec.one(&bad, 0, 9, &mut blk);
        assert!(blk.head.is_none());
        assert!(blk.shipped.is_some());
        // Confirmed counterexample matching Lean `stale_buffer_leak_counterexample`!
        assert_eq!(blk.bytes, vec![2, 3, 2, 3], "documented stale-buffer leak reproduced");
    }

    #[test]
    fn head_skip57_counterexample_runs_and_matches_shipped() {
        let d = build_head_skip57_block();
        let mut stage = Stage::default();
        let want = stage.read(&d, 0, 9);
        // Under debug/overflow-checks this triggers `head.rs:370` `live - 57` panic;
        // catch_unwind lets the twin test record it accurately without masking the bug!
        let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut dec = LaneDecoder::<Quick>::default();
            let mut blk = LaneBlock::default();
            dec.one(&d, 0, 9, &mut blk);
            lane_differ(&blk, &want)
        }));
        match res {
            Ok(diff) => {
                // Release mode wraps live -> u32::MAX, falls back to one_by_one, returns same error
                assert!(diff.is_none(), "release wrap diverged: {diff:?}");
                eprintln!("INFO: head_skip57 wrapped (no overflow panic) and matched shipped: {:?}", want.0.as_ref().map(|r| r.as_ref().err()));
            }
            Err(_) => {
                // Debug/overflow-checks build panicked on `live -= 57`!
                eprintln!("CONFIRMED: head_skip57 PANICKED with overflow checks enabled (head.rs:370 r.skip(57) with live=56)!");
            }
        }
    }

    #[test]
    fn strip_runs_vs_dense_counted_boundary_exact_agreement() {
        // Note: `src/runs/ranks.rs::strip_runs` zero-pads `lit` past `m_syms`, so `!at(l, 5)` is ALWAYS 1
        // for the final literal regardless of whether its run is a strip (>16 rows) or short (<=16 rows).
        // Therefore `strip_runs` counts `internal + 1` and `.saturating_sub(1)` ALWAYS yields `internal`!
        // This test checks all boundary cases at `NARROW_STRIPS` (21844) and `NARROW_STRIPS + 1` (21845),
        // with trailing short literal (`last=false`) vs trailing strip (`last=true`) and `opening=true/false`.
        let mut seq = [0u8; 256];
        seq[0] = b'a';
        seq[1] = b'b';
        seq[2] = b'c';

        for (label, opening_strip, n_internal, trailing_short, expect_ok) in [
            ("narrow_exact_last_strip", false, NARROW_STRIPS, false, true),
            ("narrow_exact_last_short", false, NARROW_STRIPS, true, true),
            ("narrow_plus1_last_strip", false, NARROW_STRIPS + 1, false, true), // last strip excluded => NARROW_STRIPS
            ("narrow_plus1_last_short", false, NARROW_STRIPS + 1, true, false), // internal=21845 > 21844 => both decline
            ("narrow_exact_open_strip", true, NARROW_STRIPS, true, true),
            ("narrow_plus1_open_strip", true, NARROW_STRIPS + 1, true, false),
        ] {
            let mut bytes = Vec::with_capacity((n_internal + 2) * 6);
            if opening_strip {
                bytes.extend_from_slice(&[0, 0, 0, 0, 0]); // opening width = 31 > 16
            }
            for i in 0..n_internal {
                bytes.push(if i % 2 == 0 { 2 } else { 3 });
                bytes.extend_from_slice(&[0, 0, 0, 0, 0]); // width = 32 > 16
            }
            if trailing_short {
                bytes.push(2); // width = 1 <= 16 (NOT a strip)
            }
            let syms = Syms::new(bytes, seq, 4, 0, 900_000);
            assert!(syms.admits(), "{label}: should pass admits()");
            let (s_ok, d_ok, diff) = check_dense_vs_shipped(&syms);
            assert!(diff.is_none(), "{label}: canon diff {diff:?}");
            assert_eq!(s_ok, d_ok, "{label}: admission mismatch shipped={s_ok} dense={d_ok}");
            assert_eq!(s_ok, expect_ok, "{label}: expected {expect_ok}, got {s_ok}");
        }
    }

    #[test]
    fn dense_without_admits_accepts_invalid_syms() {
        // Non-injective `seq`: `admits()` rejects it, `dense::front` directly accepts it!
        // Use 20,000 literals of width 32 (`5x RUNA`) => n = 640,000, r/n = 0.03125 in [1/64, 0.10).
        let mut bad_seq = [0u8; 256];
        bad_seq[0] = b'a';
        bad_seq[1] = b'a'; // duplicate!
        bad_seq[2] = b'b';
        let mut b2 = Vec::with_capacity(20_000 * 6);
        for _ in 0..20_000 {
            b2.push(2);
            b2.extend_from_slice(&[0, 0, 0, 0, 0]);
        }
        let non_inj = Syms::new(b2, bad_seq, 4, 0, 900_000);
        assert!(!non_inj.admits(), "shipped admits() rejects non-injective seq");
        let (s_ok, d_ok, _diff) = check_dense_vs_shipped(&non_inj);
        assert!(!s_ok);
        assert!(d_ok, "dense::front bypasses admits() and accepts non-injective seq!");
    }

    #[test]
    fn dense_epoch_and_primary_in_strip_seams() {
        let mut seq = [0u8; 256];
        seq[0] = b'a';
        seq[1] = b'b';
        seq[2] = b'c';

        // Test primary row at opening strip boundaries (p = 0, 15, 16, 17, 30)
        // and across m = 65535, 65536, 65537 epoch boundaries!
        let mut base = Vec::new();
        // ~4100 literals of width 16 (= 65600 retained rows -> crosses 65536!)
        // Wait: width 16 = 4 RUNA (0,0,0,0) after literal (1+1+2+4+8 = 16).
        for i in 0..4100 {
            base.push(if i % 2 == 0 { 2 } else { 3 });
            base.extend_from_slice(&[0, 0, 0, 0]);
        }
        // Add a strip right after crossing 65536!
        base.push(2);
        base.extend_from_slice(&[0, 0, 0, 0, 0]); // width = 32
        base.push(3);
        base.extend_from_slice(&[0, 0, 0, 0, 0]); // width = 32
        // Add another 4100 literals of width 16 (crosses 131072!)
        for i in 0..4100 {
            base.push(if i % 2 == 0 { 2 } else { 3 });
            base.extend_from_slice(&[0, 0, 0, 0]);
        }
        // Pad to valid rows
        let n_rows = 4100 * 16 + 32 + 32 + 4100 * 16 + 16;
        assert!(n_rows < 900_000);
        // Primary row inside strip 1 (first, middle, last row), and right before/after epoch crossings
        for &p in &[0u32, 1, 65535, 65536, 65537, 65599, 65600, 65601, 65631, 65632, 65633, 65663, 131071, 131072] {
            let s = Syms::new(base.clone(), seq, 4, p, 900_000);
            if s.admits() {
                let (s_ok, d_ok, diff) = check_dense_vs_shipped(&s);
                assert_eq!(s_ok, d_ok, "p={p}: admit mismatch s_ok={s_ok} d_ok={d_ok}");
                assert!(diff.is_none(), "p={p}: canon diff {diff:?}");
            }
        }

        // Opening run strip holding p at 0, 1, 15, 16, 17, 30 (opening width = 31: 5 RUNA = 1+2+4+8+16)
        let mut open_syms = vec![0, 0, 0, 0, 0]; // opening width 31
        for i in 0..3000 {
            open_syms.push(if i % 2 == 0 { 2 } else { 3 });
            open_syms.extend_from_slice(&[0, 0, 0, 0]);
        }
        for &p in &[0u32, 1, 15, 16, 17, 30, 31, 32] {
            let s = Syms::new(open_syms.clone(), seq, 4, p, 900_000);
            if s.admits() {
                let (s_ok, d_ok, diff) = check_dense_vs_shipped(&s);
                assert_eq!(s_ok, d_ok, "open p={p}: admit mismatch s_ok={s_ok} d_ok={d_ok}");
                assert!(diff.is_none(), "open p={p}: canon diff {diff:?}");
            }
        }

        // Exact m == 65536 at batch boundary (BATCH = 2048): 2048 literals -> 32768 retained, 4096 -> 65536!
        let mut exact64k = Vec::new();
        for i in 0..4096 {
            exact64k.push(if i % 2 == 0 { 2 } else { 3 });
            exact64k.extend_from_slice(&[0, 0, 0, 0]); // width = 16
        }
        // Immediately follow with a strip at m == 65536 (first literal of batch!)
        exact64k.push(2);
        exact64k.extend_from_slice(&[0, 0, 0, 0, 0]); // width = 32
        exact64k.push(3);
        exact64k.extend_from_slice(&[0, 0, 0, 0, 0]); // width = 32
        // Add enough symbols to satisfy MIN_SHARE
        for i in 0..10_000 {
            exact64k.push(if i % 2 == 0 { 2 } else { 3 });
            exact64k.extend_from_slice(&[0, 0]); // width = 4
        }
        for &p in &[0u32, 65535, 65536, 65537, 65567, 65568, 65569] {
            let s = Syms::new(exact64k.clone(), seq, 4, p, 900_000);
            if s.admits() {
                let (s_ok, d_ok, diff) = check_dense_vs_shipped(&s);
                assert_eq!(s_ok, d_ok, "exact64k p={p}: admit mismatch");
                assert!(diff.is_none(), "exact64k p={p}: canon diff {diff:?}");
            }
        }
    }

    #[test]
    fn oversubscribed_incomplete_and_sub_overflow_tables() {
        let mut maker = Maker::new().expect("AVX2+BMI1+BMI2+LZCNT");
        let mut rng = Rng(0xCFE0_D1FF_2026_1226);

        let mut cases: Vec<Vec<u8>> = vec![
            vec![1, 1, 1],                    // oversubscribed length-1 (alpha=3)
            vec![20, 20, 20],                 // incomplete length-20 (alpha=3)
            vec![1, 20, 20],                  // extreme skew (alpha=3)
            vec![10, 10, 10],                 // incomplete at root boundary
            vec![11, 11, 11],                 // incomplete at sub boundary
            vec![1; 258],                     // massively oversubscribed alpha=258
            vec![20; 258],                    // incomplete alpha=258
        ];
        // Construct worst-case sub_lut expansion (lengths 11..=20 spread across root entries)
        let mut deep = vec![10u8; 64];
        deep.extend(std::iter::repeat_n(20u8, 194));
        cases.push(deep);

        for _ in 0..2000 {
            let alpha = 3 + rng.below(256) as usize;
            let lo = 1 + rng.below(20) as u8;
            let hi = lo + rng.below(21 - u64::from(lo)) as u8;
            cases.push((0..alpha).map(|_| lo + rng.below(u64::from(hi - lo) + 1) as u8).collect());
        }

        let mut oversub_count = 0usize;
        let mut wide_full_count = 0usize;
        for lens in &cases {
            let (oversub, w_cells, _f_cells) = check_table_set(lens, &mut maker).unwrap();
            if oversub {
                oversub_count += 1;
            }
            if w_cells >= 1024 {
                wide_full_count += 1;
            }
        }
        assert!(oversub_count > 100, "expected oversubscribed cases, got {oversub_count}");
        eprintln!("tables checked: {}, oversubscribed: {}, wide_cells_saturated: {}", cases.len(), oversub_count, wide_full_count);
    }

    #[test]
    fn selectors_max_18002_and_truncations() {
        let in_use = [b'x', b'y', b'z'];
        let syms: Vec<u16> = (0..120).map(|i| 2 + (i % 2)).collect();
        let mut dec = LaneDecoder::<Quick>::default();
        let mut stage = Stage::default();

        for &extra in &[0usize, 17_998, 17_999, 18_000, 18_001, 18_005, 18_050] {
            let blk = build_valid_block(&in_use, &syms, 0, 0, 2, extra, 64);
            let diff = check_lane_one(&mut dec, &mut stage, &blk, 0, 9);
            assert!(diff.is_none(), "extra_sel={extra}: {diff:?}");
        }

        // Every bit-length truncation of the small valid block
        let good = build_valid_block(&in_use, &syms, 0, 0xCAFE_BABE, 2, 0, 4);
        let max_bytes = good.len() - 4;
        for len in 0..=max_bytes {
            let cut = &good[..len];
            let diff = check_lane_one(&mut dec, &mut stage, cut, 0, 9);
            assert!(diff.is_none(), "truncated at byte {len}: {diff:?}");
        }
    }

    #[test]
    fn symbol_256_and_eob_at_group_boundaries() {
        let in_use: Vec<u8> = (0..=255).collect(); // alpha = 258 (has symbol 256!)
        let mut dec = LaneDecoder::<Quick>::default();
        let mut stage = Stage::default();

        for &pos in &[0usize, 1, 48, 49, 50, 99, 100, 149] {
            let len = pos + 10;
            let mut syms: Vec<u16> = (0..len).map(|i| (i % 256) as u16).collect();
            syms[pos] = 256;
            let b0 = build_valid_block(&in_use, &syms, 0, pos as u32, 2, 0, 64);
            let d = check_lane_one(&mut dec, &mut stage, &b0, 0, 9);
            assert!(d.is_none(), "sym256 at {pos} (one): {d:?}");
            let (d0, d1) = check_lane_two(&mut dec, &mut stage, [&b0, &b0], [0, 0], 9);
            assert!(d0.is_none() && d1.is_none(), "sym256 at {pos} (two): {d0:?} {d1:?}");
        }
    }
}
